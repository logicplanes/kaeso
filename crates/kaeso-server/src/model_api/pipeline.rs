use std::collections::{BTreeSet, HashMap};
use std::net::IpAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::response::Response;
use bytes::Bytes;
use futures::StreamExt;
use kaeso_codecs::continuity::Unresolved;
use kaeso_codecs::gemini::GeminiAction;
use kaeso_codecs::{EgressCtx, EncodeCtx, HeaderList, dispatch};
use kaeso_core::assembler::Replaced;
use kaeso_core::catalogue::Entry;
use kaeso_core::catalogue::capability::EffortAt;
use kaeso_core::catalogue::resolve::{Access, Alias, Catalogue, ResolveError, Resolved, Via};
use kaeso_core::catalogue::route::{self, Failure as RouteFailure};
use kaeso_core::catalogue::{Availability, Effective, capability};
use kaeso_core::estimate::{self, OutputCap, Tally};
use kaeso_core::id::{
    ApiKeyId, CatalogueModelId, OrgId, ProjectId, RequestId, ServiceAccountId, UserId,
};
use kaeso_core::limits::{SessionKey, WorstCase};
use kaeso_core::provider::AuthMethod;
use kaeso_core::providers::{OrgProviders, ProviderRef};
use kaeso_kpp::{
    DialectId, ErrorKind, ImageOperation, KppError, Reply, Request, RequestKind, StreamMode,
    TranscriptionOperation,
};
use kaeso_store::pg::catalogue::{Answer, ProjectModels};
use kaeso_upstream::{Call, Outgoing, ResponseBody, Timeouts, UpstreamError};
use time::OffsetDateTime;
use url::Url;
use uuid::Uuid;

use super::affinity::{self, Affinity};
use super::auth;
use super::client_session;
use super::errors::{
    Served, TIMING_HEADER, Tried, Walked, error, respond, server_timing, stamp, stamp_route,
    unavailable,
};
use super::hooks::{
    Admission, CLIENT_DISCONNECTED, CLIENT_STALLED, Caller, Chose, ChoseBranch, FellBack, Outcome,
    Reservation, SESSION_STOPPED, SHUT_DOWN, Sink, Source,
};
use super::input_count::InputCounter;
use super::listing::project_models;
use super::stream;
use super::{in_box, made_in_box};
use crate::http::decompress::{self, Encoding, Failed, Refused};
use crate::services::availability::{self, Probe};
use crate::services::continuity;
use crate::services::cooldowns;
use crate::services::credentials::{self, ResolveError as CredentialError};
use crate::services::further_models;
use crate::services::guardrails::rules::LogMasks;
use crate::services::log_media::Keep;
use crate::services::log_parts;
use crate::services::measurements;
use crate::services::response_cache::{self, Verdict};
use crate::services::unbound_thinking;
use crate::services::usage::Price;
use crate::state::{AppState, CoreState};
use crate::telemetry::Said;

const MAX_ERROR_BODY: usize = 1 << 20;

pub const OFF_THREAD_BYTES: usize = 256 * 1024;
// A first guess at what a compressed body decodes to; JSON rarely shrinks more than this.
// A body that decodes to more is decoded again under a hold of the whole limit.
const GUESSED_RATIO: usize = 32;
const GUESS_FLOOR: usize = 1024 * 1024;

#[derive(Debug)]
pub struct Incoming {
    /// Whether the connection asks for the rest of a reply right after its first bytes. HTTP/2 only
    /// asks once the app has room for more.
    pub http1: bool,
    pub ingress: DialectId,
    pub kind: RequestKind,
    pub headers: HeaderMap,
    pub body: Body,
    pub request_id: RequestId,
    pub client_ip: Option<IpAddr>,
    pub caller: Option<Caller>,
    pub source: Source,
    pub stream_only: bool,
    pub max_body: usize,
    pub alias: Option<Alias>,
    pub gemini: Option<GeminiCall>,
    pub image: Option<ImageOperation>,
    pub transcription: Option<TranscriptionOperation>,
    pub elevenlabs: Option<kaeso_codecs::elevenlabs::ElevenLabsCall>,
    pub video: Option<super::videos::VideoIncoming>,
    pub generation: Option<super::hooks::GenerationCall>,
    /// The eval run the request is part of.
    pub eval_run: Option<uuid::Uuid>,
    pub classifying: Option<Classifying>,
}

/// A decision request a `classify` step sends: it goes to the step's model, never through a name
/// that could reach an alias, and skips the guardrails, which already checked the request it
/// labels, and the response cache, which the label cache stands in for.
#[derive(Clone, Debug)]
pub struct Classifying {
    pub model: Uuid,
    pub routed_for: RequestId,
    pub log_masks: LogMasks,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeminiCall {
    pub model: String,
    pub action: GeminiAction,
}

pub(super) struct Recording {
    state: AppState,
    sink: Arc<dyn Sink>,
    // Boxed: the whole record moves to the task that finishes the request.
    outcome: Option<Box<Outcome>>,
    started: Instant,
    // When the current attempt sent its request to its provider.
    sent_at: Option<Instant>,
    // How long the alias steps that failed waited for their providers, each from sending its
    // request until it failed. It is the providers' time, which their steps' durations show, so
    // Kaeso's overhead leaves it out (`own_time`).
    waited: Duration,
    reservation: Reservation,
    // A key of a pool can give way before its limits are asked, so a later try can't take a
    // reservation for granted.
    admitted: bool,
    // What the current attempt sent its provider, until the provider refuses it: what the request
    // is charged when it ends without an answer.
    sent: Option<SentInput>,
    held: Option<super::memory::Held>,
    keep_in_cache: Option<response_cache::Slot>,
    // A response the provider keeps for the project, recorded once the request succeeded.
    pub(super) kept: Option<crate::services::stored_responses::Kept>,
    logging: Option<LoggedEarly>,
    // A stream's first bytes can go ahead of the task that goes on with it.
    first_ahead: bool,
    // Moves into a stream's pump, so a stream counts until it ends.
    serving: Option<crate::metrics::Serving>,
    // How long the current step may take, from its first try: its retries share it.
    step_wait: Option<Duration>,
    // `kaeso-limits` and the app format's own limit headers for the attempt that answered, or
    // for the limit that refused it.
    limits: Vec<(HeaderName, HeaderValue)>,
    // The attempt's request counts as one its model is serving until the request ends.
    busy: Option<super::in_flight::Busy>,
    // A route compares the attempt's model by its measurements, so its answer adds to them.
    measuring: Option<measurements::Measuring>,
    // When the attempt saw its stream's first output, or had its whole reply.
    first_output: Option<Instant>,
    replied: Option<Instant>,
    // The request as the consoles watching running requests see it, until it ends.
    pub(super) live: Option<crate::services::running::Live>,
    // Every try of every step, so a later one knows it retries or falls back.
    attempts: u8,
    // Cancelled when the gateway shuts down, or when a person stops the request's session; a
    // stream ends on it too.
    pub(super) cut: tokio_util::sync::CancellationToken,
    // The request's session in its project, which a person's stop names, and its place among
    // the session's running requests while it runs.
    in_session: Option<Arc<crate::services::agent_protection::InSession>>,
}

impl Recording {
    /// Why the request ended early when a person stopped its session: the refusal later requests
    /// of the session get, also when the stop is lifted or over by now. `None` when it was cut
    /// short for another reason, such as a shutdown.
    pub(super) fn stopped(&self) -> Option<KppError> {
        let hold = self.in_session.as_ref()?.stopped()?;
        Some(limited(crate::services::agent_protection::refusal(&hold)))
    }

    fn stamp_limits(&self, resp: &mut Response) {
        for (name, value) in &self.limits {
            resp.headers_mut().insert(name.clone(), value.clone());
        }
    }

    // `admitted`: the request passed, so a request budget's count already holds it for the
    // formats' headers, which say what is left after the request.
    fn found_limits(&mut self, left: &[super::hooks::Left], admitted: bool) {
        let o = self.outcome();
        let (sees_limits, with_spend, ingress) = (o.sees_limits, o.sees_cost, o.ingress);
        self.limits.clear();
        if sees_limits && let Some(v) = super::errors::limits_header(left, with_spend) {
            self.limits
                .push((HeaderName::from_static(super::errors::LIMITS_HEADER), v));
            let now = self.state.clock.now();
            self.limits.extend(super::limit_headers::for_format(
                ingress, left, with_spend, admitted, now,
            ));
        }
    }

    pub(super) fn outcome(&mut self) -> &mut Outcome {
        self.outcome.get_or_insert_with(|| {
            let request_id = RequestId::new();
            made_in_box(|| blank_outcome(request_id))
        })
    }

    pub(super) fn state(&self) -> &AppState {
        &self.state
    }

    pub(super) fn arrived(&self) -> Instant {
        self.started
    }

    pub(super) fn reservation(&self) -> &Reservation {
        &self.reservation
    }

    // Kaeso's own time from the request's arrival until `at`: without the request upload and
    // without the failed steps' waits for their providers. Everything else stays in, as it is
    // Kaeso's work: routing, the cooldown and limit bookkeeping between steps, and each step's
    // own decoding, encoding and checks. Restarting the clock for each step would hide that.
    fn own_time(&mut self, at: Instant) -> Duration {
        let waited = self.waited;
        at.saturating_duration_since(self.started)
            .saturating_sub(self.outcome().upload.unwrap_or_default())
            .saturating_sub(waited)
    }

    // A request one of its further models answered counts and costs as that model, and says nothing
    // of how the requested one does.
    pub(super) fn note_answering(&mut self) {
        let state = self.state.clone();
        if let Some(o) = self.outcome.as_mut()
            && further_models::note_answering(&state, o)
        {
            self.measuring = None;
        }
    }

    // An attempt failed at `at`: the time since it sent its request was its provider's. An
    // attempt that failed before sending waited for no provider. Cooldowns only hold a step for
    // later requests and never wait, so no other wait of a step is the provider's.
    fn attempt_failed(&mut self, at: Instant) {
        self.busy = None;
        self.measuring = None;
        if let Some(sent) = self.sent_at.take() {
            self.waited = self
                .waited
                .saturating_add(at.saturating_duration_since(sent));
        }
    }

    // What a request a model answered adds to the model's measurements; a request it didn't
    // answer, or one the app left, adds nothing.
    fn sample(&self, o: &Outcome) -> Option<measurements::Sample> {
        if !(200..300).contains(&o.status) || o.cancelled {
            return None;
        }
        let timing = measurements::Timing {
            sent: self.sent_at?,
            first_output: self.first_output,
            replied: self.replied,
            ended: Instant::now(),
        };
        let usage = o.usage.as_ref().filter(|_| !o.usage_estimated);
        Some(measurements::Sample::of(o.stream, timing, usage))
    }

    fn timing(&mut self) -> HeaderValue {
        let own = self.own_time(Instant::now());
        let o = self.outcome();
        server_timing(o.upload, o.overhead.unwrap_or(own), o.ttfb)
    }

    fn time(&mut self, resp: &mut Response) {
        let timing = self.timing();
        resp.headers_mut().insert(TIMING_HEADER, timing);
    }

    // A request shows among the running ones once its project is known, from its key or session.
    fn start_live(&mut self) {
        if self.live.is_none()
            && let Some(o) = &self.outcome
        {
            self.live = self.state.running.start(o, self.started);
        }
    }

    fn learn(&self) {
        if let (Some(live), Some(o)) = (&self.live, &self.outcome) {
            live.learn(o);
        }
    }

    pub(super) async fn finish(mut self, status: u16) {
        if let Some(live) = self.live.take() {
            live.end(status);
        }
        let elapsed = self.started.elapsed();
        if let Some(mut o) = self.outcome.take() {
            o.status = status;
            if o.duration.is_zero() {
                o.duration = elapsed;
            }
            if let (Some(kept), Some(caller)) = (self.kept.take(), o.caller.as_ref())
                && (200..300).contains(&status)
            {
                let tokens = o.usage.as_ref().map_or(0, kaeso_core::cost::total_tokens);
                crate::services::stored_responses::record(
                    &self.state,
                    caller,
                    o.request_id.uuid(),
                    &kept,
                    tokens,
                )
                .await;
            }
            let (noted, charged) = self.hand_over(o);
            // The reply ends for the app only after this: a client that reports the request to a
            // source as soon as it has the reply must find it noted. The wait also holds in an
            // organization without a source: the note's task runs after the request's other
            // finishing work on this worker, so under load a reply's last write waits for that
            // work and goes out with the others. Without it the gateway spent about a tenth more
            // CPU per request at capacity, for about 50 µs less at one client.
            if let Some(noted) = noted {
                noted.wait().await;
            }
            if self.reservation.is_held() {
                let _ = charged.await;
            }
        }
    }

    fn hand_over(
        &mut self,
        mut o: Box<Outcome>,
    ) -> (
        Option<crate::services::observed::Noting>,
        tokio::sync::oneshot::Receiver<()>,
    ) {
        let (done, charged) = tokio::sync::oneshot::channel();
        // The start of a job costs nothing, answered or not.
        let unanswered = self.sent.take().filter(|_| {
            o.is_error() && o.usage.is_none() && !crate::services::usage::billed_when_done(&o)
        });
        self.state.recent_input.note(&o, self.state.clock.now());
        let noted = if o.sources_noted {
            None
        } else {
            o.sources_noted = true;
            crate::services::observed::GatewayRequest::of(&o)
                .map(|r| crate::services::observed::note_soon(&self.state, r))
        };
        let (sink, state) = (self.sink.clone(), self.state.clone());
        let logging = self.logging.take();
        let sample = self.measuring.take().and_then(|at| {
            let sample = self.sample(&o)?;
            Some((at, sample))
        });
        // A charge only lets go of what the model that answered held, not of what limits on the
        // request's other models did. A started job keeps its own model's until it is billed.
        let several = self.reservation.beside.clone().map(|beside| {
            let mut held = self.reservation.clone();
            if crate::services::usage::billed_when_done(&o) {
                held.holds = beside;
            }
            (held, o.request_id.to_string())
        });
        self.state.in_flight.finish(in_box(|| async move {
            if let Some(logging) = logging {
                match logging.await.and_then(|logged| logged) {
                    Ok((read, left)) => {
                        o.request_body = Some(read.text);
                        o.request_cuts = read.split.into();
                        o.request_logged = Some(left);
                    }
                    Err(e) => {
                        tracing::error!(error = %e, request_id = %o.request_id, "cannot prepare a request's body for the log; it is logged without it");
                    }
                }
            }
            crate::services::guardrails::rules::mask_logged(&mut o).await;
            if let Some(sent) = unanswered {
                sent.charge(&state, &mut o).await;
            }
            match several {
                None => sink.finish_charged(&state, *o, done).await,
                Some((held, request_id)) => {
                    let (counted, charged) = tokio::sync::oneshot::channel();
                    let releasing = async {
                        let _ = charged.await;
                        state.limits.release(&state, &held, &request_id).await;
                        let _ = done.send(());
                    };
                    tokio::join!(sink.finish_charged(&state, *o, counted), releasing);
                }
            }
            if let Some((at, sample)) = sample {
                state
                    .measurements
                    .add(at.key(&state.valkey), sample, state.clock.now());
            }
        }));
        (noted, charged)
    }

    pub(super) async fn finish_cancelled(mut self) {
        mark_cancelled(self.outcome());
        self.finish(499).await;
    }

    // An estimated input of a request the app left is priced with the provider's cache in mind.
    pub(super) fn price_estimate_as_cached(&mut self) {
        let now = self.state.clock.now();
        let state = self.state.clone();
        let o = self.outcome();
        if let Some(mut usage) = o.usage.take() {
            state.recent_input.price_as_cached(o, &mut usage, now);
            o.usage = Some(usage);
        }
    }

    pub(super) async fn finish_stalled(mut self) {
        let o = self.outcome();
        o.cancelled = true;
        o.error_kind = Some(CLIENT_STALLED.to_owned());
        o.error_message =
            Some("The app stopped reading the stream for too long; Kaeso ended it.".to_owned());
        self.finish(499).await;
    }

    pub(super) async fn fail(self, err: &KppError, status: u16) {
        self.fail_as(err.kind.as_str(), err, status).await;
    }

    pub(super) async fn fail_as(mut self, kind: &str, err: &KppError, status: u16) {
        let o = self.outcome();
        o.error_kind = Some(kind.to_owned());
        o.error_message = Some(err.message.clone());
        // Units are counted when the request is read; one refused before its model was known
        // made and asked nothing of any model.
        if o.model_id.is_none() {
            o.media = None;
        }
        self.finish(status).await;
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        if let Some(mut o) = self.outcome.take() {
            // Also when the stop ended it while its stream started, or the app left just then.
            if let Some(err) = self.stopped() {
                o.error_kind = Some(SESSION_STOPPED.to_owned());
                o.status = err.status.unwrap_or(429);
                o.error_message = Some(err.message);
            } else {
                mark_cancelled(&mut o);
                o.status = 499;
            }
            o.duration = self.started.elapsed();
            drop(self.hand_over(o));
        }
    }
}

// OpenAI's transcription models cost $0.006 a minute at $6 a million audio tokens:
// https://developers.openai.com/api/docs/pricing#transcription-and-speech
const AUDIO_TOKENS_PER_MINUTE: u64 = 1_000;

struct SentInput {
    request: Arc<Request>,
    bytes: u64,
}

impl SentInput {
    // A provider that got a request bills its input, also when no answer to it comes. Counting
    // walks the request, so it waits until one ends that way.
    async fn charge(self, state: &AppState, o: &mut Outcome) {
        let window = o.prices.as_ref().and_then(|p| p.context_limit);
        let size = usize::try_from(self.bytes).unwrap_or(usize::MAX);
        let mut usage = kaeso_kpp::Usage::default();
        if let Request::Transcription(_) = self.request.as_ref() {
            let heard = o.media.as_ref().map_or(0, |m| m.input_ms);
            usage.input_tokens = heard.saturating_mul(AUDIO_TOKENS_PER_MINUTE) / 60_000;
            usage.input_audio_tokens = Some(usage.input_tokens);
        } else {
            let tokens = off_thread(size, move || {
                estimate::sent_tokens(&self.request, self.bytes)
            })
            .await
            .unwrap_or_default();
            usage.input_tokens = window.map_or(tokens, |w| tokens.min(w));
        }
        state
            .recent_input
            .price_as_cached(o, &mut usage, state.clock.now());
        o.usage = Some(usage);
        o.usage_estimated = true;
    }
}

pub(super) fn shutting_down() -> KppError {
    error(
        ErrorKind::ProviderError,
        503,
        "Kaeso is restarting and ended this request. Send it again.",
    )
}

fn mark_cancelled(o: &mut Outcome) {
    o.cancelled = true;
    o.error_kind = Some(CLIENT_DISCONNECTED.to_owned());
    // An eval's call has no app: only cancelling the eval stops it.
    let message = if o.source == Source::Eval {
        "The eval was cancelled before the reply was complete."
    } else if o.source == Source::Route {
        "The route stopped waiting for the label after its step's timeout."
    } else {
        "The app closed the connection before the reply was complete."
    };
    o.error_message = Some(message.to_owned());
}

pub(crate) fn blank_outcome(request_id: RequestId) -> Outcome {
    Outcome {
        request_id,
        caller: None,
        sees_cost: false,
        sees_limits: false,
        source: Source::Api,
        source_id: None,
        ingress: DialectId::OpenAiChat,
        kind: RequestKind::Generate,
        egress: None,
        provider: None,
        custom_provider: None,
        credential_id: None,
        requested_model: None,
        catalogue_model_id: None,
        model_id: None,
        response_model: None,
        prices: None,
        price_origin: None,
        may_answer: Vec::new(),
        observed_cost: None,
        stream: false,
        status: 0,
        error_kind: None,
        error_message: None,
        usage: None,
        started_at: time::OffsetDateTime::UNIX_EPOCH,
        duration: std::time::Duration::ZERO,
        ttfb: None,
        upload: None,
        overhead: None,
        stream_processing: None,
        user_agent: None,
        tags: Vec::new(),
        trace: None,
        client_ip: None,
        upstream_request_id: None,
        request_body: None,
        request_logged: None,
        request_cuts: log_parts::Cuts::Unread,
        reply: None,
        cancelled: false,
        stream_progress: None,
        usage_estimated: false,
        answered: false,
        searches_held: 0,
        search_cap: 0,
        router: false,
        chosen_model: None,
        on_own_key: false,
        content_kept: false,
        media_kept: false,
        media_reply: None,
        media_reply_logged: None,
        cache_breakpoints: None,
        response_cache: None,
        alias: None,
        line: None,
        fallbacks: Vec::new(),
        chose: Vec::new(),
        classified: Vec::new(),
        routed_for: None,
        gemini: None,
        image: None,
        transcription: None,
        elevenlabs: None,
        realtime: None,
        settled: None,
        media: None,
        video: None,
        generation: None,
        budget_at: None,
        job_billed: false,
        content_type: None,
        guardrails: Vec::new(),
        log_masks: Default::default(),
        reasoning_effort: None,
        sources_noted: false,
        prompt: None,
        eval_run_id: None,
        client_session: None,
        tool_calls: 0,
        limit_session: None,
        limits: None,
        workspace: None,
        watch_session: false,
        agent_signals: crate::services::agent_protection::Signals::default(),
        agent_tripped: Vec::new(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    Caller,
    Request,
    Catalogue,
    UnknownModel(String),
    AmbiguousModel(String),
    /// An alias whose route only a newer release can read.
    UnreadableAlias,
    ModelAccess(String),
    Setup,
    CustomProvidersOff,
    Capability,
    Limits,
    MissingCredential(String),
    SignedOut(&'static str),
    NoApiAccess(&'static str),
    NeedsApiKey {
        product: &'static str,
        provider: String,
        api: &'static str,
    },
    Credential,
    Upstream,
    Provider,
    KeyRefused,
    Unserved(String),
    Reply,
    Guardrail,
    Shutdown,
    /// The model is past its shutdown day and the project doesn't answer with its replacement.
    Retired(String),
    /// An account's plan reached its usage limit: like a provider refusal, but it holds every
    /// model of the account.
    PlanLimit,
    /// `Cache-Control: only-if-cached` and nothing in the cache answers.
    NotCached,
}

#[derive(Clone, Debug)]
pub struct Failure {
    pub err: KppError,
    pub served: Served,
    pub stage: Stage,
    pub provider_said: Option<KppError>,
    /// The provider couldn't be reached or broke the connection: a second try may get
    /// through, unlike an address the install refuses or a reply too large to take.
    pub dropped: bool,
    // The provider's 404 is about something the request names, such as a file, while the
    // model is served: a refusal of this request, which holds no route step.
    pub not_found_in_request: bool,
    // The provider refused an account's token, and another try can end differently.
    pub renewed: bool,
    // The refused key is an account's sign-in, whose billing refusal is its plan's limit.
    pub account: bool,
}

impl Failure {
    fn new(err: KppError, stage: Stage) -> Failure {
        Failure {
            err,
            served: Served::default(),
            stage,
            provider_said: None,
            dropped: false,
            not_found_in_request: false,
            renewed: false,
            account: false,
        }
    }

    fn at(served: &Served, account: bool, stage: Stage) -> impl FnOnce(KppError) -> Failure + '_ {
        move |err| Failure {
            served: served.clone(),
            account,
            ..Failure::new(err, stage)
        }
    }

    pub fn logged(&self) -> &KppError {
        self.provider_said.as_ref().unwrap_or(&self.err)
    }
}

pub async fn serve(state: AppState, inc: Incoming) -> Response {
    let ingress = inc.ingress;
    let reader = super::client_session::error_reader(&inc.headers);
    serve_with(state, inc, move |f: &Failure| {
        super::errors::respond_for(ingress, reader, &f.err, &f.served)
    })
    .await
}

/// Serves a request, answering a failure with `answer`. Behind a pointer: a `classify` step calls
/// it from inside a request's own future, whose type would otherwise contain itself.
pub fn serve_with(
    state: AppState,
    inc: Incoming,
    answer: impl Fn(&Failure) -> Response + Send + Sync + 'static,
) -> futures::future::BoxFuture<'static, Response> {
    Box::pin(serve_here(state, inc, answer))
}

async fn serve_here(
    state: AppState,
    inc: Incoming,
    answer: impl Fn(&Failure) -> Response + Send + Sync + 'static,
) -> Response {
    // A provider bills a job it started even when the app hangs up, so starting one runs to its
    // end on a task of its own: Kaeso keeps track of every job its provider makes.
    let billed_later = inc.video.as_ref().is_some_and(|v| {
        matches!(
            v.call,
            super::hooks::VideoCall::Create | super::hooks::VideoCall::Remix
        )
    }) || inc.generation == Some(super::hooks::GenerationCall::Create);
    // The request's work is a large future: kept on the heap, it doesn't add its size to the
    // stack of every stream it polls.
    if !billed_later {
        return in_box(|| serve_attached(state, inc, answer)).await;
    }
    let ingress = inc.ingress;
    let (done, answered) = tokio::sync::oneshot::channel();
    let served = state.clone();
    let work = crate::http::request_id::within(in_box(|| serve_attached(served, inc, answer)));
    state.in_flight.spawn(async move {
        let _ = done.send(work.await);
    });
    answered
        .await
        .unwrap_or_else(|_| respond(ingress, &shutting_down(), &Served::default()))
}

#[inline(never)]
async fn serve_attached(
    state: AppState,
    inc: Incoming,
    answer: impl Fn(&Failure) -> Response,
) -> Response {
    let _in_flight = state.in_flight.token();
    let now = state.clock.now();
    let request_id = inc.request_id;
    let mut outcome = made_in_box(|| blank_outcome(request_id));
    outcome.ingress = inc.ingress;
    outcome.kind = inc.kind;
    outcome.gemini = inc.gemini.as_ref().map(|c| c.action);
    outcome.image = inc.image;
    outcome.transcription = inc.transcription;
    outcome.elevenlabs = inc.elevenlabs.as_ref().map(|c| c.operation);
    outcome.video = inc.video.as_ref().map(|v| v.call);
    outcome.generation = inc.generation;
    outcome.source = inc.source;
    outcome.eval_run_id = inc.eval_run;
    if let Some(c) = &inc.classifying {
        outcome.routed_for = Some(c.routed_for);
        outcome.log_masks.clone_from(&c.log_masks);
    }
    outcome.caller.clone_from(&inc.caller);
    outcome.started_at = now;
    outcome.client_ip = inc.client_ip;
    outcome.user_agent = inc
        .headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    outcome.trace = crate::services::otel::TraceParent::from_headers(&inc.headers);
    let started = Instant::now();
    let cut = state.in_flight.cut();
    let mut rec = Recording {
        first_ahead: inc.http1,
        cut: cut.clone(),
        in_session: None,
        state: state.clone(),
        sink: state.sink.clone(),
        outcome: Some(outcome),
        started,
        sent_at: None,
        waited: Duration::ZERO,
        reservation: Reservation::default(),
        admitted: false,
        sent: None,
        held: None,
        keep_in_cache: None,
        kept: None,
        logging: None,
        serving: Some(state.request_series.serving()),
        step_wait: None,
        limits: Vec::new(),
        busy: None,
        measuring: None,
        first_output: None,
        replied: None,
        live: None,
        attempts: 0,
    };
    let done = tokio::select! {
        done = in_box(|| run(&state, inc, &mut rec)) => Some(done),
        () = cut.cancelled() => None,
    };
    let Some(done) = done else {
        if let Some(err) = rec.stopped() {
            let failure = Failure::new(err, Stage::Limits);
            let mut resp = answer(&failure);
            rec.time(&mut resp);
            Box::pin(rec.fail_as(SESSION_STOPPED, &failure.err, resp.status().as_u16())).await;
            return resp;
        }
        let failure = Failure::new(shutting_down(), Stage::Shutdown);
        let mut resp = answer(&failure);
        rec.time(&mut resp);
        Box::pin(rec.fail_as(SHUT_DOWN, &failure.err, resp.status().as_u16())).await;
        return resp;
    };
    match done {
        Ok(Done::Complete(mut resp, status, price)) => {
            rec.time(&mut resp);
            stamp_guardrails(&mut resp, &rec.outcome().guardrails);
            rec.stamp_limits(&mut resp);
            let outcome = rec.outcome();
            // The start of a video job or an image generation is billed when the job ends.
            if (outcome.source.from_console() || outcome.sees_cost)
                && !crate::services::usage::billed_when_done(outcome)
            {
                outcome.status = status;
                cost_header(outcome, price, &mut resp);
            }
            rec.finish(status).await;
            resp
        }
        Ok(Done::Streaming(mut resp)) => {
            rec.outcome = None;
            rec.stamp_limits(&mut resp);
            resp
        }
        Ok(Done::Refused(failure)) => {
            rec.outcome = None;
            let mut resp = answer(&failure);
            rec.stamp_limits(&mut resp);
            resp
        }
        Err(failure) => {
            let mut resp = answer(&failure);
            rec.stamp_limits(&mut resp);
            if let Some(v) = rec.outcome().response_cache {
                resp.headers_mut()
                    .insert(response_cache::HEADER, v.header());
            }
            rec.time(&mut resp);
            stamp_guardrails(&mut resp, &rec.outcome().guardrails);
            let status = resp.status().as_u16();
            // Refused because its session is stopped: logged like the requests a stop ends.
            if rec.outcome().agent_signals.held {
                Box::pin(rec.fail_as(SESSION_STOPPED, failure.logged(), status)).await;
            } else {
                Box::pin(rec.fail(failure.logged(), status)).await;
            }
            resp
        }
    }
}

/// What a complete reply was charged, as its request log will say: the amount, `0` for a
/// response cache hit, or `unknown` where the model has no price for what it made. Playground
/// replies carry it, and model API replies whose key's owner may see the project's costs.
pub const COST_HEADER: &str = "kaeso-cost";

// What a reply's usage object says the request cost: the provider's own cost members never reach
// an app as written, and Kaeso's figure, which is what the provider charged where it says so,
// goes to whoever may see the project's costs, unless the project turned it off.
fn shown_cost<'a>(
    state: &AppState,
    settings: &response_cache::Settings,
    outcome: &'a Outcome,
    cached: bool,
) -> Option<crate::services::usage::ShownCost<'a>> {
    use crate::services::exchange_rates::Money;
    let sees = outcome.source.from_console() || outcome.sees_cost;
    outcome.caller.as_ref().filter(|_| sees)?;
    let currency = settings.usage_cost_currency()?;
    let local = Some(Money::of(state, currency)).filter(|m| !m.is_usd());
    crate::services::usage::ShownCost::of(outcome, cached, local)
}

// A whole reply says what its request log records, so it is priced once the usage is recorded,
// from the usage the log prices: Kaeso's estimate where the provider left counts out, with the
// searches it held.
fn reply_pricer(
    state: &AppState,
    settings: &response_cache::Settings,
    outcome: &Outcome,
    cached: bool,
) -> (kaeso_codecs::Pricer, Option<Price>) {
    let Some(shown) = shown_cost(state, settings, outcome, cached) else {
        return (kaeso_codecs::Pricer::fixed(None), None);
    };
    let price = Price::of(outcome);
    let usage = crate::services::usage::billed_usage(outcome);
    let cost = shown.cost_at(&usage, price);
    (kaeso_codecs::Pricer::fixed(cost), Some(price))
}

// A stream's cost follows the usage it ends with; a stream without one leaves the cost out, as
// Kaeso estimates its counts only after the app has the end. So does one that several models may
// answer, unless its provider said beforehand which one does: the end says it too late.
fn stream_pricer(
    state: &AppState,
    settings: &response_cache::Settings,
    outcome: &Outcome,
) -> kaeso_codecs::Pricer {
    let known = outcome.may_answer.is_empty() || outcome.chosen_model.is_some();
    match shown_cost(state, settings, outcome, false).filter(|_| known) {
        Some(shown) => {
            let shown = shown.into_owned();
            kaeso_codecs::Pricer::new(move |usage| shown.cost(usage))
        }
        None => kaeso_codecs::Pricer::fixed(None),
    }
}

// `price` is the one its reply was priced at, where it was.
fn cost_header(outcome: &Outcome, price: Option<Price>, resp: &mut Response) {
    debug_assert!(
        price.is_none_or(|p| p == Price::of(outcome)),
        "a priced reply's outcome changed its cost: {price:?}, {:?}",
        Price::of(outcome)
    );
    let price = price.unwrap_or_else(|| Price::of(outcome));
    let value = if price.known {
        price.cost.normalize().to_string()
    } else {
        "unknown".to_owned()
    };
    if let Ok(v) = HeaderValue::from_str(&value) {
        resp.headers_mut().insert(COST_HEADER, v);
    }
}

enum Done {
    // With what the reply's usage says it cost, where the reply says it.
    Complete(Response, u16, Option<Price>),
    Streaming(Response),
    // A stream that failed before its first byte: the stream's task logged it, and the app gets
    // the error in its own format.
    Refused(Failure),
}

pub(super) fn header_list(headers: &HeaderMap) -> HeaderList {
    headers
        .iter()
        .filter_map(|(n, v)| {
            v.to_str()
                .ok()
                .map(|v| (n.as_str().to_owned(), v.to_owned()))
        })
        .collect()
}

pub(crate) fn base_url<'a>(state: &'a CoreState, provider: &'a ProviderRef) -> Option<&'a Url> {
    match provider.custom() {
        Some(c) => Some(c.base_url()),
        None => state
            .config
            .providers
            .get(provider.id())
            .map(|p| &p.base_url),
    }
}

/// The app's own dialect, when the provider serves the model natively in it and the request can
/// go there as it came instead of being translated: a generation, or a token count where the
/// dialect counts them, of a model whose catalogue entry names no egress dialect. An entry that
/// names one, KPMR's or the organization's **Sends as**, always wins, so a model is kept on the
/// provider's `generation` API by sending it as that.
pub(super) fn native_egress(
    eff: &kaeso_core::catalogue::Effective,
    ingress: DialectId,
    kind: RequestKind,
) -> Option<DialectId> {
    if ingress == eff.dialect || eff.fields.egress_dialect.is_some() {
        return None;
    }
    let native = eff.provider.native(ingress, eff.sent_model())?;
    match kind {
        RequestKind::Generate => Some(ingress),
        RequestKind::CountTokens => native.counts_tokens.then_some(ingress),
        _ => None,
    }
}

pub(super) fn transport_kind(e: &UpstreamError) -> &'static str {
    match e {
        UpstreamError::Timeout(_) => "timeout",
        UpstreamError::Connect(_) => "connect",
        UpstreamError::Transfer(_) => "transfer",
        UpstreamError::TooLarge(_) => "too_large",
        UpstreamError::Refused(_) => "refused",
        UpstreamError::Path => "path",
        UpstreamError::Busy => "busy",
        UpstreamError::Client(_) | UpstreamError::Method(_) => "client",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EstimateReason {
    Unreported,
    Cancelled,
    Failed,
}

impl EstimateReason {
    fn as_str(self) -> &'static str {
        match self {
            EstimateReason::Unreported => "unreported",
            EstimateReason::Cancelled => "cancelled",
            EstimateReason::Failed => "failed",
        }
    }
}

pub(super) fn count_estimate(reason: EstimateReason, provider: &'static str) {
    metrics::counter!(crate::metrics::USAGE_ESTIMATES, "reason" => reason.as_str(), "provider" => provider)
        .increment(1);
}

pub(super) fn count_upstream_error(kind: &'static str, provider: &'static str) {
    metrics::counter!(crate::metrics::UPSTREAM_ERRORS, "kind" => kind, "provider" => provider)
        .increment(1);
}

pub(super) fn limited(refusal: super::hooks::Refusal) -> KppError {
    // A 503 is Kaeso's own: its limit counters can't be read. It reaches apps and the request
    // log as Kaeso being busy, like its other busy refusals, never as the provider's error.
    let kind = match refusal.status {
        503 => ErrorKind::Overloaded,
        403 => ErrorKind::PermissionDenied,
        _ => ErrorKind::RateLimited,
    };
    let mut e = error(kind, refusal.status, refusal.message);
    if let Some(r) = refusal.retry_after {
        e = e.with_retry_after(r);
    }
    e.retry = refusal.retry;
    if let Some(p) = refusal.param {
        e = e.with_param(p);
    }
    e
}

/// Counts a request that reaches the provider outside [`serve`] against the caller's request
/// rates.
pub(super) async fn admit_follow_up(
    state: &AppState,
    caller: &Caller,
    target: kaeso_core::limits::Target<'_>,
) -> Result<(), KppError> {
    crate::services::limits::admit_follow_up(state, caller, Some(target), state.clock.now())
        .await
        .map_err(limited)
}

pub(super) fn key_caller(key: &kaeso_store::pg::keys::KeyAuth) -> Caller {
    Caller {
        org_id: key.org_id,
        project_id: key.project_id,
        key_id: Some(key.id),
        user_id: key.user_id,
        service_account_id: key.service_account_id,
    }
}

/// Custom providers reach only the networks the install opened for them; built-in providers'
/// base URLs are the operator's own settings.
pub(crate) fn guard_for(provider: &ProviderRef) -> kaeso_upstream::Guard {
    if provider.custom().is_some() {
        kaeso_upstream::Guard::Install
    } else {
        kaeso_upstream::Guard::Off
    }
}

pub(crate) fn upstream_error(e: &UpstreamError) -> KppError {
    match e {
        UpstreamError::Path => error(
            ErrorKind::InvalidRequest,
            400,
            "An id in this request can't be part of the provider's URL; use the real id.",
        ),
        UpstreamError::Timeout(what) => error(
            ErrorKind::Timeout,
            504,
            format!(
                "The provider did not answer in time ({what}). Kaeso does not retry; try again or raise the model's timeout."
            ),
        ),
        UpstreamError::Connect(_) | UpstreamError::Refused(_) => error(
            ErrorKind::ProviderError,
            502,
            "Kaeso cannot reach the provider. Try again shortly.",
        ),
        UpstreamError::Transfer(_) => error(
            ErrorKind::ProviderError,
            502,
            "The connection to the provider failed before the response was complete.",
        ),
        UpstreamError::Client(_) | UpstreamError::Method(_) => {
            tracing::error!(error = %e, cause = ?std::error::Error::source(e), "cannot prepare a provider call");
            error(
                ErrorKind::ProviderError,
                500,
                "Kaeso cannot prepare the call to the provider.",
            )
        }
        UpstreamError::Busy => answers_busy(),
        UpstreamError::TooLarge(limit) => {
            tracing::warn!(
                limit,
                "a provider response was larger than body_limits.provider_response"
            );
            error(
                ErrorKind::ProviderError,
                502,
                "The provider's response is larger than this install accepts.",
            )
        }
    }
}

// A connection that couldn't be made or broke: the only transport failures a second try may
// get past.
fn dropped(e: &UpstreamError) -> bool {
    matches!(e, UpstreamError::Connect(_) | UpstreamError::Transfer(_))
}

pub(crate) fn upstream_error_from(e: &UpstreamError, provider: &ProviderRef) -> KppError {
    let Some(custom) = provider.custom() else {
        return upstream_error(e);
    };
    let id = custom.id();
    match e {
        UpstreamError::Connect(_) => error(
            ErrorKind::ProviderError,
            502,
            format!("Kaeso cannot reach the custom provider `{id}`; check its base URL."),
        ),
        UpstreamError::Refused(_) => error(
            ErrorKind::ProviderError,
            502,
            format!(
                "The custom provider `{id}` is at an address this install does not allow; ask its operator."
            ),
        )
        .with_retry(kaeso_kpp::Retry::Futile),
        other => upstream_error(other),
    }
}

fn refused_custom_key(err: &KppError, provider: &ProviderRef, keyless: bool) -> Option<KppError> {
    let id = provider.custom()?.id();
    let message = match (&err.kind, keyless) {
        (ErrorKind::Authentication, false) => format!(
            "The custom provider `{id}` refused this project's key; ask an organization admin to check it under Providers."
        ),
        (ErrorKind::Authentication, true) => format!(
            "The custom provider `{id}` asks for a key; an organization admin sets how it signs in under Providers."
        ),
        (ErrorKind::PermissionDenied, false) => format!(
            "The custom provider `{id}` doesn't allow this request with this project's key, for example for this model, plan or region; ask an organization admin to check it under Providers."
        ),
        (ErrorKind::PermissionDenied, true) => format!(
            "The custom provider `{id}` doesn't allow this request, for example for this model or without a key; an organization admin sets how it signs in under Providers."
        ),
        (ErrorKind::Billing, _) => format!(
            "The custom provider `{id}` refused this request for billing or quota reasons; ask an organization admin to check the account there."
        ),
        _ => return None,
    };
    Some(error(ErrorKind::ProviderError, 502, message).with_retry(kaeso_kpp::Retry::Futile))
}

fn unreadable(err: KppError, provider: &ProviderRef, dialect: DialectId) -> KppError {
    match provider.custom() {
        // A reply the codec read but can't carry, such as several choices, has its own status.
        Some(c)
            if err.kind == ErrorKind::ProviderError
                && err.raw.is_none()
                && err.status.is_none() =>
        {
            tracing::info!(provider = %c.id(), %dialect, error = %Said(&err.message), "a custom provider answered in a form its dialect cannot read");
            error(
                ErrorKind::ProviderError,
                502,
                format!(
                    "The custom provider `{}` answered in a form `{dialect}` cannot read; check its API format.",
                    c.id()
                ),
            )
        }
        _ => err,
    }
}

pub(super) const KEY_REFUSED: &str = "The provider refused this project's provider key. Ask an organization admin to check it under Providers.";

const PERMISSION_REFUSED: &str = "The provider doesn't allow this request with this project's provider key, for example for this model, plan or region. Ask an organization admin to check it under Providers.";

const AZURE_ROLE_REFUSED: &str = "Azure refused this project's Microsoft Entra ID service principal. It needs the Cognitive Services OpenAI User role on the resource; ask an organization admin to check it under Providers.";

const ENTRA_REFUSED: &str = "Microsoft Entra ID refused the service principal of this project's Azure key, so it is signed out. Ask an organization admin to replace it under Providers.";

const ENTRA_UNAVAILABLE: &str =
    "Kaeso can't get an access token from Microsoft Entra ID right now. Try again shortly.";

// The access token of an Azure key that is a service principal. A secret Entra ID refuses signs
// the key out, and the people who change provider keys are told.
async fn entra_token(
    state: &AppState,
    credential: &crate::services::credentials::Resolved,
    key: &crate::services::azure_auth::Principal,
) -> Result<secrecy::SecretString, (Stage, KppError)> {
    use crate::services::azure_auth::{self, TokenError};
    let org = key.org;
    match azure_auth::access_token(state, credential.id.uuid(), credential.revision, key).await {
        Ok(token) => Ok(token),
        Err(TokenError::Refused { .. }) => {
            let id = credential.id.uuid();
            if let Err(e) = kaeso_store::pg::credentials::sign_out(
                &state.pg,
                id,
                crate::services::credentials::SIGNED_OUT,
            )
            .await
            {
                tracing::error!(error = %e, "cannot mark a refused service principal signed out");
            }
            crate::services::credentials::forget_org(state, org).await;
            crate::services::notifications::system::account_signed_out(state, org, id).await;
            Err((
                Stage::SignedOut(crate::services::credentials::ENTRA_ID),
                error(ErrorKind::ProviderError, 502, ENTRA_REFUSED)
                    .with_retry(kaeso_kpp::Retry::Futile),
            ))
        }
        Err(e) => {
            tracing::warn!(error = %e, "cannot get an access token from Microsoft Entra ID");
            Err((
                Stage::Credential,
                error(ErrorKind::ProviderError, 503, ENTRA_UNAVAILABLE),
            ))
        }
    }
}

const ACCOUNT_REFUSED: &str = "The provider refused this project's provider key for billing or quota reasons. Ask an organization admin to check it under Providers.";

pub(crate) fn refused_key(err: &KppError) -> Option<KppError> {
    let message = match err.kind {
        ErrorKind::Authentication => KEY_REFUSED,
        ErrorKind::PermissionDenied => PERMISSION_REFUSED,
        ErrorKind::Billing => ACCOUNT_REFUSED,
        _ => return None,
    };
    Some(error(ErrorKind::ProviderError, 502, message).with_retry(kaeso_kpp::Retry::Futile))
}

// An `item_reference` to reasoning or text Kaeso no longer keeps for this key: kept for
// `continuity.reasoning_ttl`, or never, for another key or with continuity off. Of the messages,
// Kaeso keeps only the text right before a tool call.
fn unkept(unresolved: &Unresolved) -> KppError {
    let message = match unresolved {
        Unresolved::Reasoning(id) => format!(
            "Kaeso no longer keeps the reasoning `{id}` points to; send the items themselves in `input`, as SDKs do with `store: false`."
        ),
        Unresolved::Message(id) => format!(
            "Kaeso no longer keeps the text `{id}` points to; send the items themselves in `input`, as SDKs do with `store: false`."
        ),
        Unresolved::Conversation(id) => format!(
            "Kaeso keeps only the text before a tool call, not the message `{id}` points to; send the items themselves in `input`, as SDKs do with `store: false`."
        ),
        _ => "`item_reference` items point to state Kaeso does not keep; send the items themselves in `input`, as SDKs do with `store: false`.".to_owned(),
    };
    error(ErrorKind::InvalidRequest, 400, message).with_param("input")
}

fn text_not_kept(id: &str) -> KppError {
    error(
        ErrorKind::InvalidRequest,
        400,
        format!(
            "Kaeso keeps the text `{id}` points to only where the project allows responses stored at the provider; send the items themselves in `input`, as SDKs do with `store: false`."
        ),
    )
    .with_param("input")
}

// Kaeso keeps no conversations, and a thread at Anthropic under the organization's key could be
// continued from any of its projects; the SDKs' tool runners go on without one.
pub(super) fn no_threads() -> KppError {
    KppError::unsupported(
        kaeso_codecs::anthropic_messages::THREAD,
        "Kaeso keeps no message threads; send the whole conversation without `thread`.",
    )
    .with_status(400)
    .with_param(kaeso_codecs::anthropic_messages::THREAD)
}

fn redacted(mut err: KppError) -> KppError {
    err.message = kaeso_core::secret::redact_tokens(&err.message);
    err.raw = None;
    err
}

// For large work that borrows what it needs and so can't move to a blocking thread: the worker
// hands its other tasks to the rest of the runtime while it runs. A current-thread runtime, as
// in tests, has nowhere to hand them, so the work runs in place there.
pub(crate) fn in_place<T>(bytes: usize, work: impl FnOnce() -> T) -> T {
    let shared = tokio::runtime::Handle::try_current()
        .is_ok_and(|h| h.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread);
    if bytes >= OFF_THREAD_BYTES && shared {
        tokio::task::block_in_place(work)
    } else {
        work()
    }
}

type LoggedEarly = tokio::task::JoinHandle<Result<(log_parts::Read, Keep), tokio::task::JoinError>>;

// A large body is written as the log keeps it on a blocking thread while the request is
// decoded, so the raw body is let go once both are done instead of being held for the whole
// call. The allowance it leaves goes with it, so the record writes only the reply.
fn logged_early(body: Bytes, ingress: DialectId, keep_media: bool) -> LoggedEarly {
    let write = move || {
        let mut keep = if keep_media {
            Keep::media()
        } else {
            Keep::nothing()
        };
        let read = log_parts::read(body, log_parts::history_keys(ingress), Some(&mut keep));
        (read, keep)
    };
    tokio::spawn(crate::off_thread::compute(write))
}

// An upload as the log keeps it. Kept media is written as base64, which for a large upload is
// work for a blocking thread; the clone shares the upload's bytes.
async fn logged_upload<R: Clone + Send + 'static>(
    bytes: usize,
    request: &R,
    write: fn(&R, crate::services::log_media::Keep) -> Bytes,
    keep_media: bool,
) -> Option<Bytes> {
    let keep = if keep_media {
        crate::services::log_media::Keep::media()
    } else {
        crate::services::log_media::Keep::nothing()
    };
    let request = request.clone();
    off_thread(bytes, move || write(&request, keep)).await.ok()
}

pub(super) fn unread_body(e: &axum::Error, limit: usize) -> KppError {
    if crate::http::body_timeout::timed_out(e) {
        error(
            ErrorKind::InvalidRequest,
            400,
            "The request body did not arrive in time; send it again.",
        )
    } else if crate::http::body::over_limit(e) {
        error(
            ErrorKind::RequestTooLarge,
            413,
            format!("The request body is larger than {limit} bytes."),
        )
    } else {
        error(
            ErrorKind::InvalidRequest,
            400,
            "The request body broke off before it was complete; send it again.",
        )
    }
}

pub(super) fn unread_encoding(refused: Refused) -> KppError {
    let message = match refused {
        Refused::Unsupported(coding) => format!(
            "Kaeso reads request bodies sent as `gzip` or `zstd`, not `{}`.",
            coding.chars().take(40).collect::<String>()
        ),
        Refused::Stacked(codings) => format!(
            "Kaeso reads request bodies with one content encoding, not `{}`.",
            codings.chars().take(40).collect::<String>()
        ),
    };
    error(ErrorKind::InvalidRequest, 415, message)
}

// The hold goes into the blocking decompression and comes back with it, so a request that
// is dropped meanwhile keeps its memory counted until the decompression ends.
pub(super) async fn decompressed(
    encoding: Encoding,
    raw: Bytes,
    cap: usize,
    held: Option<super::memory::Held>,
) -> Result<(Result<Bytes, Failed>, Option<super::memory::Held>), KppError> {
    if encoding == Encoding::Identity {
        return Ok((Ok(raw), held));
    }
    // A small compressed body can decode to the whole limit, so it is never decoded inline.
    let bytes = raw.len().max(OFF_THREAD_BYTES);
    off_thread(bytes, move || {
        (decompress::decode(encoding, raw, cap), held)
    })
    .await
}

pub(super) fn undecodable(failed: Failed, encoding: Encoding, limit: usize) -> KppError {
    match failed {
        Failed::TooLarge => error(
            ErrorKind::RequestTooLarge,
            413,
            format!("The request body is larger than {limit} bytes once decoded."),
        ),
        Failed::Corrupt => error(
            ErrorKind::InvalidRequest,
            400,
            format!(
                "The request body is not valid `{}`; check its `Content-Encoding`.",
                encoding.name()
            ),
        ),
    }
}

pub(crate) async fn off_thread<T, F>(bytes: usize, work: F) -> Result<T, KppError>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    if bytes < OFF_THREAD_BYTES {
        return Ok(work());
    }
    crate::off_thread::compute(work).await.map_err(|e| {
        tracing::error!(error = %e, "a translation on a blocking thread did not finish");
        error(
            ErrorKind::ProviderError,
            500,
            "Kaeso cannot translate this request right now. Try again shortly.",
        )
    })
}

pub(super) fn refused(u: capability::Unsupported) -> KppError {
    let mut e = KppError::unsupported(u.capability, u.message).with_status(400);
    if let Some(p) = u.param {
        e = e.with_param(p);
    }
    e
}

// A model the key may not use answers like one that doesn't exist, so a restricted key
// can't list the project's catalogue by trying names.
pub(crate) fn no_such_model(model: &str) -> KppError {
    error(
        ErrorKind::NotFound,
        404,
        format!("The model `{model}` does not exist or this key may not use it."),
    )
    .with_param("model")
}

pub(super) fn usable(alias: &Alias, access: &Access<'_>) -> bool {
    alias.route.models().iter().any(|m| access.allows(m.uuid()))
}

// Refused rather than answered by the model whose name the alias may hide. A key that may use none
// of its models isn't told of the alias, as with any other.
pub(super) fn unreadable_alias(
    model: &str,
    refused: &ResolveError,
    models: &BTreeSet<CatalogueModelId>,
    access: &Access<'_>,
) -> KppError {
    if !models.is_empty() && !models.iter().any(|m| access.allows(m.uuid())) {
        return no_such_model(model);
    }
    // The kind apps try again after: in a rolling update another gateway may read the alias.
    error(ErrorKind::Overloaded, 503, refused.to_string()).with_param("model")
}

// Only aliases with a model the key may use are named, as `/v1/models` lists only those.
pub(super) fn spelled_like(
    model: &str,
    aliases: &[String],
    catalogue: &Catalogue,
    access: &Access<'_>,
) -> KppError {
    let mut usable: Vec<&str> = aliases
        .iter()
        .filter(|name| catalogue.alias(name).is_some_and(|a| usable(a, access)))
        .map(String::as_str)
        .collect();
    usable.sort_unstable();
    let spans: Vec<String> = usable.iter().map(|a| format!("`{a}`")).collect();
    let named = match spans.split_last() {
        None => return no_such_model(model),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
    };
    error(
        ErrorKind::NotFound,
        404,
        format!(
            "The model `{model}` does not exist or this key may not use it; it could mean {named}."
        ),
    )
    .with_param("model")
}

fn answers_busy() -> KppError {
    error(
        ErrorKind::Overloaded,
        503,
        "Kaeso is busy reading other providers' answers; try again shortly.",
    )
    .with_retry_after(super::memory::WAIT)
}

fn translating_busy() -> KppError {
    error(
        ErrorKind::Overloaded,
        503,
        "Kaeso is busy translating other requests; try again shortly.",
    )
    .with_retry_after(super::memory::WAIT)
}

pub(crate) fn unserved(eff: &Effective) -> KppError {
    error(
        ErrorKind::NotFound,
        404,
        format!(
            "{} does not serve `{}` to this project's key; check the key's access.",
            eff.provider.name(),
            eff.model_id
        ),
    )
    .with_param("model")
}

async fn run(state: &AppState, inc: Incoming, rec: &mut Recording) -> Result<Done, Failure> {
    let Incoming {
        ingress,
        kind,
        headers,
        body,
        client_ip,
        caller,
        stream_only,
        max_body,
        alias,
        gemini,
        image,
        transcription,
        elevenlabs,
        video,
        generation,
        source,
        classifying,
        ..
    } = inc;
    let (caller, identity_token) = match caller {
        Some(c) => (c, false),
        None => {
            let (key, identity_token) = match auth::identify(state, &headers, client_ip).await {
                Ok(identified) => identified,
                Err(refused) => {
                    if let Some(b) = refused.blocked
                        && let Some(project_id) = b.project_id
                    {
                        rec.outcome().caller = Some(Caller {
                            org_id: b.org_id,
                            project_id,
                            key_id: Some(b.key_id),
                            user_id: b.user_id,
                            service_account_id: b.service_account_id,
                        });
                    }
                    return Err(Failure::new(refused.err, Stage::Caller));
                }
            };
            let rights = crate::auth::keys::project_rights(&key);
            rec.outcome().sees_cost = rights.contains(kaeso_core::rights::ProjectRight::CostsView);
            rec.outcome().sees_limits =
                rights.contains(kaeso_core::rights::ProjectRight::LimitsView);
            (
                Caller {
                    org_id: key.org_id,
                    project_id: key.project_id,
                    key_id: Some(key.id),
                    user_id: key.user_id,
                    service_account_id: key.service_account_id,
                },
                identity_token,
            )
        }
    };
    rec.outcome().caller = Some(caller.clone());
    // The entry is shared for limits and logs. Conversation state belongs to one member.
    let continuity_id = if identity_token {
        caller
            .key_id
            .zip(caller.user_id)
            .and_then(|(entry, member)| crate::auth::model_tokens::continuity_id(entry, member))
    } else {
        caller.key_id
    };
    rec.outcome().tags = request_tags(&headers).map_err(|e| Failure::new(e, Stage::Request))?;
    let (client_session, workspace) = client_session::from_headers(&headers);
    rec.outcome().client_session = client_session.map(Box::new);
    rec.outcome().workspace = workspace.map(Box::new);
    rec.start_live();
    // A held session is refused, or waits, once, before any step of a route: a stopped session
    // never falls back to another model, and a slowed request waits only once. A person stops a
    // session in its project, a rule the key and member's session.
    let in_project = (kind == RequestKind::Generate && source == Source::Api)
        .then(|| rec.outcome().client_session.as_deref())
        .flatten()
        .map(|client| SessionKey::in_project(caller.project_id, &client.session));
    // Counted as running first, so a stop that comes while it is checked or waits still ends it.
    if let Some(k) = &in_project {
        let running = crate::services::agent_protection::running(&state.caches.stops, k, &rec.cut);
        rec.in_session = Some(Arc::new(running));
    }
    if let Some(h) = crate::services::agent_protection::held(state, || {
        let of_key = crate::services::limits::session_of(
            &caller,
            kind,
            source,
            rec.outcome().client_session.as_deref(),
        )?;
        Some((in_project.clone()?, of_key))
    }) {
        if h.action == kaeso_core::agent_protection::Action::Stop {
            rec.outcome().agent_signals.held = true;
            return Err(Failure::new(
                limited(crate::services::agent_protection::refusal(&h)),
                Stage::Limits,
            ));
        }
        tokio::time::sleep(Duration::from_secs(u64::from(h.delay))).await;
    }
    let at = |stage: Stage| move |e: KppError| Failure::new(e, stage.clone());

    let encoding = match source {
        Source::Api => decompress::encoding(&headers)
            .map_err(|r| Failure::new(unread_encoding(r), Stage::Request))?,
        Source::Playground | Source::Eval | Source::Observed | Source::Route => Encoding::Identity,
    };
    let decision_upload = kind == RequestKind::Decide
        && headers
            .get(axum::http::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|ct| kaeso_codecs::multipart::form_boundary(ct).is_ok());
    let limit = max_body;
    let reading = Instant::now();
    let ((read, upload), mut pre) = tokio::join!(
        async {
            let read = crate::http::body::read(body, limit).await;
            (read, reading.elapsed())
        },
        preload(
            state,
            caller.org_id,
            caller.project_id,
            caller.user_id,
            in_project.is_some()
        ),
    );
    rec.outcome().upload = Some(upload);
    if classifying.is_some() {
        pre.responses = response_cache::Settings::default();
    }
    let body = read.map_err(|e| Failure::new(unread_body(&e, limit), Stage::Request))?;
    let holder = caller
        .key_id
        .or(caller.user_id)
        .or(caller.service_account_id)
        .unwrap_or(caller.project_id);
    let kept = pre.kept;
    // `kaeso-log-content: off` keeps one request's content out of a project that logs it; it
    // never turns content on.
    let (keep_content, keep_media) = if content_off(&headers).map_err(at(Stage::Request))? {
        (false, false)
    } else {
        (kept.content, kept.media)
    };
    let uploads = transcription.is_some()
        || elevenlabs
            .as_ref()
            .is_some_and(|c| c.kind() == RequestKind::Transcription)
        || decision_upload;
    let logs_body =
        keep_content && image.is_none() && video.is_none() && generation.is_none() && !uploads;
    let logged = |request_bytes: usize| {
        u64::try_from(if keep_content { request_bytes } else { 0 }).unwrap_or(u64::MAX)
    };
    // Held for the whole call, after the translation's share is returned: the app's
    // decoded request, kept to encode the reply, the request sent while the input
    // counter may still need it, and the body's size again for its log entry, raw or written.
    let needs = |request_bytes: usize, shape: &kaeso_codecs::limits::RequestShape| {
        super::memory::estimate(kind, request_bytes, shape).saturating_add(
            super::memory::decoded(shape)
                .saturating_mul(2)
                .saturating_add(logged(request_bytes)),
        )
    };
    let busy = |_| Failure::new(translating_busy(), Stage::Limits);
    let deadline = state.translating.deadline();
    if keep_content {
        let o = rec.outcome();
        o.content_kept = true;
        o.media_kept = keep_media;
    }
    // A few kilobytes of gzip or zstd decompress to the whole body limit, so a compressed body is
    // decompressed only under a hold for what it may become, and never kept while its request waits.
    let compressed = encoding != Encoding::Identity;
    let window = if encoding == Encoding::Zstd {
        decompress::ZSTD_WINDOW
    } else {
        0
    };
    let room = |cap: usize| {
        u64::try_from(cap)
            .unwrap_or(u64::MAX)
            .saturating_add(window)
    };
    let mut cap = if compressed {
        body.len()
            .saturating_mul(GUESSED_RATIO)
            .clamp(GUESS_FLOOR.min(limit), limit)
    } else {
        limit
    };
    let mut admitted: Option<super::memory::Held> = None;
    let (checked, request_bytes, held) = loop {
        if compressed && admitted.is_none() {
            admitted = Some(
                state
                    .translating
                    .hold_until(holder, room(cap), deadline)
                    .await
                    .map_err(busy)?,
            );
        }
        let (result, kept) = decompressed(encoding, body.clone(), cap, admitted.take())
            .await
            .map_err(at(Stage::Request))?;
        admitted = kept;
        let decoded = match result {
            Ok(decoded) => decoded,
            Err(Failed::TooLarge) if cap < limit => {
                cap = limit;
                if let Some(held) = admitted.as_mut()
                    && !state.translating.try_grow(held, room(cap))
                {
                    admitted = None;
                }
                continue;
            }
            Err(failed) => {
                return Err(Failure::new(
                    undecodable(failed, encoding, limit),
                    Stage::Request,
                ));
            }
        };
        if logs_body {
            if decoded.len() < OFF_THREAD_BYTES {
                rec.outcome().request_body = Some(decoded.clone());
            } else {
                rec.logging = Some(logged_early(decoded.clone(), ingress, keep_media));
            }
        }
        let request_bytes = decoded.len();
        let checked = off_thread(request_bytes, move || {
            kaeso_codecs::limits::Checked::new(ingress, decoded)
        })
        .await
        .and_then(|r| r)
        .map_err(at(Stage::Request))?;
        let needed = needs(request_bytes, checked.shape());
        match admitted.take() {
            None => {
                let held = state.translating.hold(holder, needed).await.map_err(busy)?;
                break (checked, request_bytes, held);
            }
            Some(mut held) => {
                if state.translating.try_grow(&mut held, needed) {
                    break (checked, request_bytes, held);
                }
                rec.outcome().request_body = None;
                if let Some(writing) = rec.logging.take() {
                    let _ = writing.await;
                }
                drop((held, checked));
                admitted = Some(
                    state
                        .translating
                        .hold_until(holder, needed.saturating_add(window), deadline)
                        .await
                        .map_err(busy)?,
                );
            }
        }
    };
    drop(body);
    let logged = logged(request_bytes);
    let decoded = super::memory::decoded(checked.shape());
    rec.held = Some(held);
    let listed = header_list(&headers);
    let remix = video.as_ref().and_then(|v| v.remix.clone());
    let req = off_thread(request_bytes, move || {
        match (gemini, image, transcription) {
            _ if remix.is_some() => {
                kaeso_codecs::openai_videos::decode_remix(checked.body().as_ref(), &listed)
            }
            _ if elevenlabs.is_some() => match &elevenlabs {
                Some(call) => dispatch::decode_checked_elevenlabs_request(call, &checked, &listed),
                None => dispatch::decode_checked_request(kind, &checked, &listed),
            },
            (Some(call), _, _) => {
                dispatch::decode_checked_gemini_request(&call.model, call.action, &checked, &listed)
            }
            (None, Some(operation), _) => {
                dispatch::decode_checked_image_request(operation, &checked, &listed)
            }
            (None, None, Some(operation)) => {
                dispatch::decode_checked_transcription_request(operation, &checked, &listed)
            }
            (None, None, None) => dispatch::decode_checked_request(kind, &checked, &listed),
        }
    })
    .await
    .and_then(|r| r)
    .map_err(at(Stage::Request))?;
    let mut req = req;
    if identity_token && let Some(user) = caller.user_id {
        let user = kaeso_core::id::UserId::from_uuid(user);
        match &mut req {
            Request::Generate(generate) | Request::CountTokens(generate) => {
                // A response kept at the provider belongs to the project, so a token keeps one
                // only when it asks: `store` left out means false, as Open WebUI leaves it out.
                if ingress == DialectId::OpenAiResponses {
                    let asked = kaeso_codecs::openai_responses::stored_state(generate);
                    if asked.store.is_none() && asked.previous.is_none() {
                        kaeso_codecs::openai_responses::without_store(generate);
                    }
                }
                generate.user.get_or_insert_with(|| user.to_string());
            }
            Request::Embed(embed) => {
                embed.user.get_or_insert_with(|| user.to_string());
            }
            _ => {}
        }
    }
    if let (Request::Video(r), Some(source)) =
        (&mut req, video.as_ref().and_then(|v| v.remix.as_ref()))
    {
        source.fill(r);
    }
    if let Request::Generate(g) | Request::CountTokens(g) = &req
        && kaeso_codecs::anthropic_messages::asks_for_thread(g)
    {
        return Err(at(Stage::Request)(no_threads()));
    }
    // Filled in before anything reads the request, so the model, guardrails, limits, cache and
    // cost all see the prompt's text and settings.
    rec.outcome().prompt =
        crate::services::prompts::apply(state, caller.project_id, ingress, &headers, &mut req)
            .await
            .map_err(at(Stage::Request))?;
    req.validate().map_err(at(Stage::Request))?;
    if let Request::Video(r) = &req {
        super::videos::refuse_sora(r).map_err(at(Stage::Request))?;
    }
    match &req {
        // An upload is logged as its fields; its media as type and size, unless media is kept.
        Request::Image(r) => {
            if keep_content {
                rec.outcome().request_body =
                    logged_upload(request_bytes, r, super::media::logged_request, keep_media).await;
            }
            rec.outcome().media = Some(super::media::units_of_request(r));
        }
        Request::Transcription(r) => {
            if keep_content {
                rec.outcome().request_body = logged_upload(
                    request_bytes,
                    r,
                    super::media::logged_transcription,
                    keep_media,
                )
                .await;
            }
            rec.outcome().media = Some(super::media::units_of_transcription(r));
        }
        Request::Speech(r) => {
            if keep_content && r.audio.is_some() {
                rec.outcome().request_body =
                    logged_upload(request_bytes, r, super::media::logged_speech, keep_media).await;
            }
            rec.outcome().media = Some(super::media::units_of_speech(r));
        }
        Request::Video(r) => {
            if keep_content {
                rec.outcome().request_body =
                    logged_upload(request_bytes, r, super::videos::logged_request, keep_media)
                        .await;
            }
            rec.outcome().media = Some(super::videos::units_of_request(r));
        }
        // A System One upload is logged as its fields; a JSON body as sent, its media taken out
        // when the log is written. Decisions are billed by token, so they have no media units.
        Request::Decide(r) if keep_content && decision_upload => {
            rec.outcome().request_body =
                logged_upload(request_bytes, r, super::media::logged_decision, keep_media).await;
        }
        _ => {}
    }
    let stream = !req.stream_mode().is_off();
    rec.outcome().stream = stream;
    rec.outcome().requested_model = Some(req.model().to_owned());
    rec.learn();
    if stream_only && !stream {
        return Err(Failure::new(
            error(
                ErrorKind::InvalidRequest,
                400,
                "Only streamed requests are served here; send `stream: true`.",
            )
            .with_param("stream"),
            Stage::Request,
        ));
    }

    let timeout = requested_timeout(&headers).map_err(|e| Failure::new(e, Stage::Request))?;

    let models = match pre
        .models
        .take()
        .filter(|m| m.knows(caller.key_id, caller.service_account_id))
    {
        Some(m) => m,
        None => project_models(
            state,
            caller.project_id,
            caller.key_id,
            caller.service_account_id,
        )
        .await
        .map_err(|e| Failure::new(e, Stage::Catalogue))?,
    };
    let target = match (&alias, &classifying) {
        (_, Some(c)) => models
            .catalogue
            .entry(c.model)
            .map(|entry| Resolved::Model(entry, Via::Prefixed))
            .ok_or_else(|| {
                Failure::new(
                    no_such_model(req.model()),
                    Stage::UnknownModel(req.model().to_owned()),
                )
            })?,
        (Some(a), None) => Resolved::Alias(a),
        (None, None) => models
            .catalogue
            .resolve(req.model())
            .map_err(|e| match &e {
                ResolveError::NotInCatalogue(name) => {
                    Failure::new(no_such_model(name), Stage::UnknownModel(name.clone()))
                }
                ResolveError::Ambiguous { name, .. } => Failure::new(
                    error(ErrorKind::InvalidRequest, 400, e.to_string()).with_param("model"),
                    Stage::AmbiguousModel(name.clone()),
                ),
                ResolveError::SpelledLikeSeveral { name, aliases } => Failure::new(
                    spelled_like(
                        name,
                        aliases,
                        &models.catalogue,
                        &models.access(caller.key_id, caller.user_id, caller.service_account_id),
                    ),
                    Stage::UnknownModel(name.clone()),
                ),
                ResolveError::Unreadable { models: uses, .. } => Failure::new(
                    unreadable_alias(
                        req.model(),
                        &e,
                        uses,
                        &models.access(caller.key_id, caller.user_id, caller.service_account_id),
                    ),
                    Stage::UnreadableAlias,
                ),
            })?,
    };
    if let Resolved::Model(entry, _) = &target
        && !models
            .access(caller.key_id, caller.user_id, caller.service_account_id)
            .allows(entry.id)
    {
        return Err(Failure::new(
            no_such_model(req.model()),
            Stage::ModelAccess(req.model().to_owned()),
        ));
    }
    // Text a Responses app points to goes back in first, so the guardrails check it as any other.
    let mut restored_text = 0;
    if ingress == DialectId::OpenAiResponses
        && let Request::Generate(g) | Request::CountTokens(g) = &mut req
        && kaeso_codecs::openai_responses::has_message_reference(g)
    {
        let keeps_text = pre.responses.stores_responses();
        let resolved = if keeps_text {
            continuity::resolve_messages(state, continuity_id, g).await
        } else {
            kaeso_codecs::continuity::resolve_message_references(g, &[])
        };
        restored_text = resolved
            .map_err(|u| {
                let e = match &u {
                    Unresolved::Message(id) if !keeps_text => text_not_kept(id),
                    _ => unkept(&u),
                };
                Failure::new(e, Stage::Request)
            })?
            .restored_bytes;
    }
    let guards = match classifying {
        Some(_) => None,
        None => {
            in_box(|| {
                guard_request(
                    state,
                    rec,
                    &caller,
                    (source, ingress, request_bytes),
                    &mut req,
                )
            })
            .await?
        }
    };
    // Speech is priced by its characters, which the guardrails may have changed.
    if let (Some(_), Request::Speech(r)) = (&guards, &req) {
        rec.outcome().media = Some(super::media::units_of_speech(r));
    }
    rec.outcome().limits.clone_from(&pre.limits);
    let sh = Shared {
        ingress,
        kind,
        video: video.as_ref(),
        generation: generation.is_some(),
        headers: &headers,
        caller: &caller,
        continuity_id,
        models: &models,
        stream,
        keep_content,
        request_bytes,
        decoded,
        logged,
        timeout,
        guards: guards.as_ref(),
        restored_text,
        limits: pre.limits.as_deref(),
        responses: &pre.responses,
        protection: pre
            .protection
            .as_deref()
            .unwrap_or(&kaeso_core::agent_protection::Protection::OFF),
    };
    match target {
        Resolved::Model(entry, _) => {
            let app_req = Arc::new(req);
            // Boxed so every future around a request holds a pointer, not the attempt's own
            // state: the request's futures are moved whole each time one is wrapped.
            let mut fell = Vec::new();
            let model = format!("{}/{}", entry.provider, entry.model_id);
            let step = StepTry {
                path: "",
                model: &model,
                timeout: None,
                retries: models.retries,
                effort_later: false,
            };
            in_box(|| tries(state, rec, &sh, entry, &app_req, step, &mut fell))
                .await
                .0
        }
        Resolved::Alias(alias) => {
            rec.outcome().alias = Some(alias.name.clone());
            route(state, rec, &sh, alias, req).await
        }
    }
}

// After a pause a project's cached entries run out, not always together, and the request would
// wait for each load in turn. Each one is looked up beside the others while the body arrives, so
// a load runs for every entry that ran out, and one still cached costs a look in memory; the
// steps below then find them, and report a load that failed as they always did.
// What a request reads of its project, loaded together while its body arrives and read from here
// after, so that each is looked up once.
struct Preloaded {
    kept: crate::services::logs::Kept,
    models: Option<Arc<ProjectModels>>,
    limits: Option<Arc<crate::services::limits::Applying>>,
    responses: response_cache::Settings,
    // Read only for a request in an agent session, the only kind its rules brake.
    protection: Option<Arc<kaeso_core::agent_protection::Protection>>,
}

async fn preload(
    state: &AppState,
    org: Uuid,
    project: Uuid,
    user: Option<Uuid>,
    in_session: bool,
) -> Preloaded {
    in_box(|| async move {
        let (kept, models, limits, responses, protection) = tokio::join!(
            crate::services::logs::keeps(state, project),
            crate::services::catalogue::project_models(state, project),
            crate::services::limits::limits_for(state, org, project, user),
            response_cache::settings_of(state, project),
            futures::future::OptionFuture::from(
                in_session.then(|| crate::services::agent_protection::of(state, project))
            ),
        );
        Preloaded {
            kept,
            models: models.ok(),
            limits: limits.ok().map(Arc::new),
            responses,
            protection,
        }
    })
    .await
}

// The request phase: the project's guardrails see the decoded request once, before the response
// cache and the first step, so a blocked prompt is never answered, the cache keys on the checked
// text and every step of an alias gets the checked request. A request without text for them, a
// transcription or a voice change, passes unchecked.
#[inline(never)]
async fn guard_request(
    state: &AppState,
    rec: &mut Recording,
    caller: &Caller,
    (source, ingress, request_bytes): (Source, DialectId, usize),
    req: &mut Request,
) -> Result<Option<Guards>, Failure> {
    let Some(endpoint) = crate::services::guardrails::endpoints::Endpoint::of(req) else {
        return Ok(None);
    };
    let armed = crate::services::guardrails::of_project(state, caller.project_id)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "cannot load a project's guardrails");
            Failure::new(crate::services::guardrails::unloaded(), Stage::Guardrail)
        })?;
    if armed.is_empty() {
        return Ok(None);
    }
    let now = state.clock.now();
    crate::services::limits::within_request_rates(state, caller, now)
        .await
        .map_err(|r| Failure::new(limited(r), Stage::Limits))?;
    let ctx = crate::services::guardrails::Context {
        request_id: rec.outcome().request_id.to_string(),
        organization: OrgId::from_uuid(caller.org_id).to_string(),
        project: ProjectId::from_uuid(caller.project_id).to_string(),
        key: caller.key_id.map(|k| ApiKeyId::from_uuid(k).to_string()),
        member: caller.user_id.map(|u| UserId::from_uuid(u).to_string()),
        service_account: caller
            .service_account_id
            .map(|s| ServiceAccountId::from_uuid(s).to_string()),
        model: req.model().to_owned(),
        format: ingress.as_str(),
        source: source.as_str(),
        endpoint,
        request_bytes,
    };
    let mut runs = Vec::new();
    let mut restorer = None;
    let masks = &mut rec.outcome().log_masks;
    let checked = Box::pin(crate::services::guardrails::check_request(
        state,
        &armed,
        &ctx,
        req,
        &mut runs,
        masks,
        &mut restorer,
    ))
    .await;
    rec.outcome().guardrails = runs;
    if let Err(e) = checked {
        // A blocked request reached no provider; it still counts against the request rates.
        let _ = crate::services::limits::admit_follow_up(state, caller, None, now).await;
        return Err(Failure::new(e, Stage::Guardrail));
    }
    Ok(Some(Guards {
        armed,
        ctx,
        restorer,
    }))
}

// The reply phase, on a whole reply: the guardrails that check replies see it before it is
// encoded for the app.
#[inline(never)]
async fn guard_reply(
    state: &AppState,
    rec: &mut Recording,
    sh: &Shared<'_>,
    asked: &Request,
    reply: &mut Reply,
    held: Option<&Replaced>,
) -> Result<(), KppError> {
    let (Some(guards), Request::Generate(g), Reply::Generate(r)) = (sh.guards, asked, reply) else {
        return Ok(());
    };
    if !guards.armed.checks_replies(held.is_some()) {
        return Ok(());
    }
    let mut runs = std::mem::take(&mut rec.outcome().guardrails);
    let checked = Box::pin(crate::services::guardrails::check_reply(
        state,
        &guards.armed,
        &guards.ctx,
        g,
        r,
        held,
        &mut runs,
    ))
    .await;
    rec.outcome().guardrails = runs;
    checked
}

fn stamp_guardrails(resp: &mut Response, runs: &[crate::services::guardrails::Run]) {
    if let Some(v) = crate::services::guardrails::header_value(runs) {
        resp.headers_mut()
            .insert(crate::services::guardrails::HEADER, v);
    }
}

#[derive(Clone, Copy)]
struct Shared<'a> {
    ingress: DialectId,
    kind: RequestKind,
    video: Option<&'a super::videos::VideoIncoming>,
    generation: bool,
    headers: &'a HeaderMap,
    caller: &'a Caller,
    continuity_id: Option<Uuid>,
    models: &'a ProjectModels,
    stream: bool,
    keep_content: bool,
    request_bytes: usize,
    decoded: u64,
    logged: u64,
    timeout: Option<u32>,
    guards: Option<&'a Guards>,
    // The bytes of text put back for references before the guardrails, which the provider bills.
    restored_text: usize,
    // The project's limits as loaded when the request started; none when they couldn't be read.
    limits: Option<&'a crate::services::limits::Applying>,
    responses: &'a response_cache::Settings,
    // The project's agent protection as loaded when a request in a session started; off for every
    // other request, which its rules never act on.
    protection: &'a kaeso_core::agent_protection::Protection,
}

// A project's guardrails and what they are told about the request, for the reply phase.
struct Guards {
    armed: Arc<crate::services::guardrails::Armed>,
    ctx: crate::services::guardrails::Context,
    restorer: Option<kaeso_core::masking::Restorer>,
}

impl Guards {
    fn restore(&self, reply: &mut Reply) {
        if let (Some(r), Reply::Generate(g)) = (&self.restorer, reply) {
            crate::services::guardrails::rules::restore_reply(r, g);
        }
    }
}

impl Shared<'_> {
    fn retained(&self, copies: u64) -> u64 {
        self.decoded
            .saturating_mul(copies)
            .saturating_add(self.logged)
    }
}

/// `off` keeps a request's content and media out of the request log: `kaeso-log-content`.
pub const LOG_CONTENT_HEADER: &str = "kaeso-log-content";

pub(super) fn content_off(headers: &HeaderMap) -> Result<bool, KppError> {
    match headers.get(LOG_CONTENT_HEADER).map(|v| v.to_str().map(str::trim)) {
        None => Ok(false),
        Some(Ok(v)) if v.eq_ignore_ascii_case("off") => Ok(true),
        Some(_) => Err(error(
            ErrorKind::InvalidRequest,
            400,
            "The header `kaeso-log-content` takes only `off`, which keeps this request's content out of the request log.",
        )
        .with_param(LOG_CONTENT_HEADER)),
    }
}

/// The app's own labels for a request, such as a feature or an evaluation run: `kaeso-tags`.
pub const TAGS_HEADER: &str = "kaeso-tags";

/// The most tags one request carries.
pub const MAX_TAGS: usize = 10;

/// A tag is 1 to 64 lowercase letters, digits, `.`, `_`, `:` and `-`.
pub fn valid_tag(tag: &str) -> bool {
    (1..=64).contains(&tag.len())
        && tag.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b':' | b'-')
        })
}

// A bad tag is refused, never dropped, so an app learns its tags aren't recorded.
fn request_tags(headers: &HeaderMap) -> Result<Vec<String>, KppError> {
    let mut tags: Vec<String> = Vec::new();
    for value in headers.get_all(TAGS_HEADER) {
        let text = value.to_str().map_err(|_| tags_refused())?;
        for tag in text.split(',').map(str::trim) {
            if !valid_tag(tag) {
                return Err(tags_refused());
            }
            if !tags.iter().any(|t| t == tag) {
                tags.push(tag.to_owned());
            }
        }
    }
    if tags.len() > MAX_TAGS {
        return Err(tags_refused());
    }
    Ok(tags)
}

fn tags_refused() -> KppError {
    error(
        ErrorKind::InvalidRequest,
        400,
        "The header `kaeso-tags` takes up to 10 comma-separated tags of 1 to 64 lowercase letters, digits, `.`, `_`, `:` or `-`.",
    )
    .with_param(TAGS_HEADER)
}

/// How long the app lets each provider take, in seconds, at most: `kaeso-timeout`.
pub const TIMEOUT_HEADER: &str = "kaeso-timeout";

fn requested_timeout(headers: &HeaderMap) -> Result<Option<u32>, KppError> {
    let Some(value) = headers.get(TIMEOUT_HEADER) else {
        return Ok(None);
    };
    value
        .to_str()
        .ok()
        .and_then(|v| v.trim().parse::<u32>().ok())
        .filter(|s| (1..=3600).contains(s))
        .map(Some)
        .ok_or_else(|| {
            error(
                ErrorKind::InvalidRequest,
                400,
                "The header `kaeso-timeout` must be a whole number of seconds from 1 to 3600.",
            )
            .with_param(TIMEOUT_HEADER)
        })
}

/// The reasoning effort the request asks the provider for, once adapted to the model.
fn sent_effort(req: &Request) -> Option<String> {
    match req {
        Request::Generate(g) => g
            .reasoning
            .as_ref()
            .and_then(|r| r.effort.as_ref())
            .map(|e| e.as_wire().to_owned()),
        _ => None,
    }
}

fn begin_attempt(rec: &mut Recording) {
    rec.attempts = rec.attempts.saturating_add(1);
    rec.sent = None;
    rec.sent_at = None;
    rec.busy = None;
    rec.measuring = None;
    rec.first_output = None;
    rec.replied = None;
    rec.keep_in_cache = None;
    let o = rec.outcome();
    o.egress = None;
    o.provider = None;
    o.custom_provider = None;
    o.catalogue_model_id = None;
    o.model_id = None;
    o.prices = None;
    o.may_answer = Vec::new();
    o.price_origin = None;
    o.ttfb = None;
    o.overhead = None;
    o.upstream_request_id = None;
    o.cache_breakpoints = None;
    o.response_cache = None;
    o.reasoning_effort = None;
    o.answered = false;
}

/// A step as it is tried: where it sits in its route and what it calls, for its entries in the
/// request log, its own timeout, how many times it may try its model again and whether a later step
/// takes an effort this one's model can't ([`effort_later`]).
#[derive(Clone, Copy)]
struct StepTry<'a> {
    path: &'a str,
    model: &'a str,
    timeout: Option<u32>,
    retries: u8,
    effort_later: bool,
}

/// One try of a step: the step's own timeout and `effort_later`, and for a try after the first the
/// time the step has left. A later try keeps the first's reservation and skips the response cache.
#[derive(Clone, Copy)]
struct TryAt {
    step_timeout: Option<u32>,
    effort_later: bool,
    again: Option<Duration>,
}

const RETRY_WAIT_LEAST: Duration = Duration::from_millis(250);
const RETRY_WAIT_MOST: Duration = Duration::from_secs(2);
const LONGEST_RETRY_AFTER: Duration = Duration::from_secs(5);

// How long to wait before a step tries its model again, or none for a failure a second try
// won't change. Only a provider that couldn't be reached, answered 5xx or said it was
// overloaded; never a timeout, which the provider may still be working on and bill. A
// `Retry-After` of up to 5 seconds replaces the wait; a longer one ends the tries.
fn retry_wait(f: &Failure) -> Option<Duration> {
    // An error that says so itself, such as a reply with several choices.
    if f.err.retry == Some(kaeso_kpp::Retry::Futile) {
        return None;
    }
    let short_lived = match f.stage {
        Stage::Upstream => f.dropped,
        Stage::Provider => matches!(f.err.kind, ErrorKind::Overloaded | ErrorKind::ProviderError),
        _ => false,
    };
    if !short_lived {
        return None;
    }
    match f.err.retry_after {
        Some(after) => (after <= LONGEST_RETRY_AFTER).then_some(after),
        // Full jitter, so gateways that failed at once don't try again at once.
        None => {
            let [a, b] = kaeso_crypto::random_bytes::<2>();
            let share = f64::from(u16::from_be_bytes([a, b])) / f64::from(u16::MAX);
            Some(RETRY_WAIT_LEAST + (RETRY_WAIT_MOST - RETRY_WAIT_LEAST).mul_f64(share))
        }
    }
}

// One step: its model tried once, and again up to `retries` times after a short-lived failure.
// The tries share the step's deadline, its limit reservation and its one count against request
// rates; the response cache is looked up before the first only. Each try goes through the
// project's key pool for the provider. Each failed try that is tried again joins `fell`, so the
// request log shows it under the request. Gives the step's answer or its last failure, and how
// many times it sent the request, every key of the pool it tried included.
#[inline(never)]
async fn tries(
    state: &AppState,
    rec: &mut Recording,
    sh: &Shared<'_>,
    entry: &Entry,
    app_req: &Arc<Request>,
    step: StepTry<'_>,
    fell: &mut Vec<FellBack>,
) -> (Result<Done, Failure>, u32) {
    let entry = match instead_of_retired(state, sh, entry) {
        Retirement::Serves => entry,
        Retirement::Replaced(replacement, said) => {
            tracing::info!(model = step.model, replacement = %replacement.model_id, "a retired model's request goes to its replacement");
            metrics::counter!(crate::metrics::RETIRED_MODEL_REQUESTS, "outcome" => "replaced")
                .increment(1);
            fell.push(FellBack {
                catalogue_model_id: entry.id,
                path: step.path.to_owned(),
                model: step.model.to_owned(),
                status: 410,
                error_kind: said.kind.as_str().to_owned(),
                error_message: said.message.clone(),
                duration_ms: 0,
                skipped: true,
                retried: false,
            });
            rec.outcome().fallbacks.clone_from(fell);
            replacement
        }
        Retirement::Refused(err) => {
            metrics::counter!(crate::metrics::RETIRED_MODEL_REQUESTS, "outcome" => "refused")
                .increment(1);
            let served = Served {
                model: Some(entry.model_id.clone()),
                provider: Some(entry.provider.clone()),
                lifecycle: lifecycle_headers(state, entry),
                ..Served::default()
            };
            return (
                Err(Failure {
                    err,
                    served,
                    stage: Stage::Retired(format!("{}/{}", entry.provider, entry.model_id)),
                    provider_said: None,
                    dropped: false,
                    not_found_in_request: false,
                    renewed: false,
                    account: false,
                }),
                0,
            );
        }
    };
    let began = tokio::time::Instant::now();
    rec.step_wait = None;
    let mut again: Option<Duration> = None;
    // Tries of the step's model, and requests sent to the provider over every key of the pool.
    let mut round: u8 = 1;
    let mut sent: u32 = 0;
    let mut unbound_resent = false;
    loop {
        rec.outcome().fallbacks.clone_from(fell);
        let started = tokio::time::Instant::now();
        let (tried, keys) = in_box(|| {
            attempt_pool(
                state,
                rec,
                sh,
                entry,
                app_req,
                TryAt {
                    step_timeout: step.timeout,
                    effort_later: step.effort_later,
                    again,
                },
                began,
            )
        })
        .await;
        sent = sent.saturating_add(keys);
        let provider = crate::metrics::provider_label(&entry.provider);
        let failure = match tried {
            Ok(done) => {
                if round > 1 {
                    metrics::counter!(crate::metrics::UPSTREAM_RETRIES, "provider" => provider, "outcome" => "answered").increment(1);
                }
                return (Ok(done), sent);
            }
            Err(f) => f,
        };
        let now = tokio::time::Instant::now();
        let left = rec.step_wait.map_or(Duration::MAX, |w| {
            (began + w).saturating_duration_since(now)
        });
        // Claude's 400 for thinking whose conversation changed stays in the log as a try, and
        // the reply names the change in `kaeso-adapted`, as Anthropic asks of a gateway.
        if !unbound_resent
            && matches!(failure.stage, Stage::Provider)
            && unbound_thinking::resends(sh.caller.project_id, app_req, &failure.err).await
        {
            unbound_resent = true;
            rec.attempt_failed(Instant::now());
            tracing::info!(
                model = step.model,
                "Claude refused thinking whose conversation changed; sending the request again with such blocks dropped"
            );
            fell.push(FellBack {
                catalogue_model_id: entry.id,
                path: step.path.to_owned(),
                model: step.model.to_owned(),
                status: failure.err.status.unwrap_or(400),
                error_kind: failure.err.kind.as_str().to_owned(),
                error_message: failure.err.message.clone(),
                duration_ms: u64::try_from(now.duration_since(started).as_millis())
                    .unwrap_or(u64::MAX),
                skipped: false,
                retried: true,
            });
            again = Some(left);
            continue;
        }
        let wait = if round <= step.retries {
            retry_wait(&failure)
        } else {
            None
        };
        let Some(wait) = wait.filter(|w| *w < left) else {
            if round > 1 {
                metrics::counter!(crate::metrics::UPSTREAM_RETRIES, "provider" => provider, "outcome" => "gave_up").increment(1);
            }
            return (Err(failure), sent);
        };
        rec.attempt_failed(Instant::now());
        let said = failure.logged();
        let status = failure.err.status.unwrap_or(500);
        tracing::info!(model = step.model, status, error = %Said(&said.message), "a step's model failed for a moment; trying it again");
        fell.push(FellBack {
            catalogue_model_id: entry.id,
            path: step.path.to_owned(),
            model: step.model.to_owned(),
            status,
            error_kind: said.kind.as_str().to_owned(),
            error_message: said.message.clone(),
            duration_ms: u64::try_from(now.duration_since(started).as_millis()).unwrap_or(u64::MAX),
            skipped: false,
            retried: true,
        });
        tokio::time::sleep(wait).await;
        // The wait is the provider's doing, not Kaeso's work: its overhead leaves it out.
        rec.waited = rec.waited.saturating_add(wait);
        again = Some(left.saturating_sub(wait));
        round = round.saturating_add(1);
    }
}

enum Retirement<'a> {
    Serves,
    Replaced(&'a Entry, KppError),
    Refused(KppError),
}

// A step whose model is past its shutdown day fails with a clear error, so a route falls back,
// unless the project answers with the replacement and the caller may use it: the step then
// calls the replacement, and the request log keeps the retired model as a skipped try. The
// replacement is where the provider's recommendations lead, past those that are retired too.
fn instead_of_retired<'a>(state: &AppState, sh: &Shared<'a>, entry: &Entry) -> Retirement<'a> {
    let caller = sh.caller;
    let access = sh
        .models
        .access(caller.key_id, caller.user_id, caller.service_account_id);
    match answered_by(state, sh.models, &access, entry) {
        Answered::Itself => Retirement::Serves,
        Answered::Replacement(r, err) => Retirement::Replaced(r, err),
        Answered::Refused(err) => Retirement::Refused(err),
    }
}

pub(super) enum Answered<'a> {
    Itself,
    /// The model is retired; the replacement answers its requests.
    Replacement(&'a Entry, KppError),
    /// The model is retired, and nothing answers in its place.
    Refused(KppError),
}

// What answers a request for `entry`: the model itself, or once it is retired the replacement the
// project serves, when the setting is on and the caller may use it. Requests and the model lists
// decide here alike.
pub(super) fn answered_by<'a>(
    state: &AppState,
    models: &'a ProjectModels,
    access: &kaeso_core::catalogue::resolve::Access<'_>,
    entry: &Entry,
) -> Answered<'a> {
    let loaded = state.kpmr.current();
    let today = state.clock.now().date();
    if !entry.is_retired(&loaded.snapshot, today) {
        return Answered::Itself;
    }
    let lifecycle = entry
        .lifecycle(&loaded.snapshot)
        .cloned()
        .unwrap_or_default();
    let successor = successor_of(&loaded.snapshot, entry, &lifecycle, today);
    let err = retired_model(entry, &lifecycle, &successor);
    if !models.serve_replacement {
        return Answered::Refused(err);
    }
    match served_replacement(&loaded.snapshot, models, access, entry, &successor, today) {
        Some(r) => Answered::Replacement(r, err),
        None => Answered::Refused(err),
    }
}

fn served_replacement<'a>(
    snapshot: &kaeso_core::kpmr::Catalogue,
    models: &'a ProjectModels,
    access: &kaeso_core::catalogue::resolve::Access<'_>,
    entry: &Entry,
    successor: &kaeso_core::kpmr::Successor,
    today: time::Date,
) -> Option<&'a Entry> {
    let to = successor.served()?;
    models.catalogue.entries().iter().find(|e| {
        e.provider == entry.provider
            && e.model_id == to
            && !e.is_retired(snapshot, today)
            && access.allows(e.id)
    })
}

pub(super) fn successor_of(
    snapshot: &kaeso_core::kpmr::Catalogue,
    entry: &Entry,
    lifecycle: &kaeso_core::kpmr::Lifecycle,
    today: time::Date,
) -> kaeso_core::kpmr::Successor {
    snapshot.successor(
        &entry.provider,
        &entry.model_id,
        lifecycle.replacement.as_deref(),
        today,
    )
}

pub(super) fn retired_model(
    entry: &Entry,
    lifecycle: &kaeso_core::kpmr::Lifecycle,
    successor: &kaeso_core::kpmr::Successor,
) -> KppError {
    use kaeso_core::kpmr::Successor;
    let name = format!("{}/{}", entry.provider, entry.model_id);
    let day = lifecycle.shutdown_on.map(kaeso_core::kpmr::day::format);
    let message = match (day, successor) {
        (Some(d), Successor::Served(r)) => {
            format!("The model `{name}` was retired on {d}; its provider recommends `{r}`.")
        }
        (Some(d), Successor::Retired) => format!(
            "The model `{name}` was retired on {d}; its provider names no replacement still served."
        ),
        (Some(d), Successor::None) => format!("The model `{name}` was retired on {d}."),
        (None, Successor::Served(r)) => {
            format!("The model `{name}` is retired; its provider recommends `{r}`.")
        }
        (None, Successor::Retired) => format!(
            "The model `{name}` is retired; its provider names no replacement still served."
        ),
        (None, Successor::None) => format!("The model `{name}` is retired."),
    };
    error(ErrorKind::NotFound, 410, message).with_param("model")
}

// RFC 9745's `Deprecation` and RFC 8594's `Sunset` for a reply of a deprecated model, with a
// `Link` to the replacement's KPMR page and to the provider's announcement.
fn lifecycle_headers(state: &AppState, entry: &Entry) -> Option<super::errors::LifecycleHeaders> {
    let loaded = state.kpmr.current();
    let model = entry.kpmr_model(&loaded.snapshot)?;
    let lifecycle = model.lifecycle.clone().unwrap_or_default();
    let today = state.clock.now().date();
    let lifecycle = loaded
        .snapshot
        .followed(&entry.provider, &entry.model_id, &lifecycle, today);
    let headers = super::errors::LifecycleHeaders {
        deprecated_on: lifecycle.deprecated_on.or(lifecycle.announced_on),
        shutdown_on: lifecycle.shutdown_on,
        successor: lifecycle.replacement.as_ref().map(|r| {
            format!(
                "https://kpmr.kaeso.app/models/{}/{}",
                entry.provider,
                r.split('/')
                    .map(|p| url::form_urlencoded::byte_serialize(p.as_bytes()).collect::<String>())
                    .collect::<Vec<_>>()
                    .join("/")
            )
        }),
        announcement: lifecycle.source.clone(),
    };
    (headers.deprecated_on.is_some() || headers.shutdown_on.is_some()).then_some(headers)
}

// One try of a step through the keys of the project's pool for its provider, in the order this
// request tries them: by priority, and among keys of one priority a weighted draw that keeps each
// caller (its API key, service account or member) on one key, so the provider's prompt cache keeps
// working, with the keys held moments ago last. A key that is refused, out of credit, signed out or
// rate limited gives way to the next, which keeps the step's reservation and the time it has left
// since `began`, as a try made again does. Gives the answer or the last failure, and how many keys
// it sent the request to.
#[inline(never)]
async fn attempt_pool(
    state: &AppState,
    rec: &mut Recording,
    sh: &Shared<'_>,
    entry: &Entry,
    app_req: &Arc<Request>,
    at: TryAt,
    began: tokio::time::Instant,
) -> (Result<Done, Failure>, u32) {
    let caller = sh.caller;
    let provider = entry.provider.to_string();
    let pool = match credentials::pool(
        state,
        OrgId::from_uuid(caller.org_id),
        ProjectId::from_uuid(caller.project_id),
        &provider,
    )
    .await
    {
        // A video job is polled and fetched later with the project's first key, so it starts there.
        Ok(pool) if pool.len() > 1 && sh.kind != RequestKind::Video => pool,
        _ => {
            return (
                attempt_with(state, rec, sh, entry, app_req, at, None).await,
                1,
            );
        }
    };
    let seed = caller
        .key_id
        .or(caller.service_account_id)
        .or(caller.user_id)
        .map_or_else(|| rec.outcome().request_id.to_string(), |id| id.to_string());
    let drawn = crate::services::key_pool::order(&pool, &format!("{seed}:{provider}"));
    let now = state.clock.now();
    let free = || is_free(state, &sh.models.providers, entry);
    let held = state
        .cooldowns
        .held_keys(
            &state.valkey,
            caller.project_id,
            &drawn,
            entry.id,
            now,
            free,
        )
        .await;
    let (ready, waiting): (Vec<_>, Vec<_>) = drawn.iter().zip(held).partition(|(_, h)| !h);
    let order: Vec<Uuid> = ready.into_iter().chain(waiting).map(|(k, _)| *k).collect();
    let Some((last, before)) = order.split_last() else {
        return (
            attempt_with(state, rec, sh, entry, app_req, at, None).await,
            1,
        );
    };
    let mut at = at;
    let mut keys = 0;
    for key in before {
        keys += 1;
        match attempt_with(state, rec, sh, entry, app_req, at, Some(*key)).await {
            Err(f) => {
                if !hold_pool_key(state, caller.project_id, *key, entry.id, &f, now, free).await {
                    return (Err(f), keys);
                }
                rec.attempt_failed(Instant::now());
                tracing::info!(
                    provider,
                    kind = f.err.kind.as_str(),
                    "a key of the project's pool gave way to the next"
                );
                let left = rec.step_wait.map_or(Duration::MAX, |w| {
                    (began + w).saturating_duration_since(tokio::time::Instant::now())
                });
                at = TryAt {
                    again: Some(left),
                    ..at
                };
            }
            done => return (done, keys),
        }
    }
    let tried = attempt_with(state, rec, sh, entry, app_req, at, Some(*last)).await;
    if let Err(f) = &tried {
        hold_pool_key(state, caller.project_id, *last, entry.id, f, now, free).await;
    }
    (tried, keys + 1)
}

// One try with one key of the pool, or the project's own key for `None`. An account whose access
// token the provider refused is renewed and tried once more, before the pool or the route counts
// the refusal against it; the second try keeps the first's reservation and the time it has left.
async fn attempt_with(
    state: &AppState,
    rec: &mut Recording,
    sh: &Shared<'_>,
    entry: &Entry,
    app_req: &Arc<Request>,
    at: TryAt,
    key: Option<Uuid>,
) -> Result<Done, Failure> {
    let began = tokio::time::Instant::now();
    let tried = in_box(|| attempt(state, rec, sh, entry, Arc::clone(app_req), at, key)).await;
    if !matches!(&tried, Err(f) if f.renewed) {
        return tried;
    }
    rec.attempt_failed(Instant::now());
    let left = at.again.or(rec.step_wait).unwrap_or(Duration::MAX);
    let at = TryAt {
        again: Some(left.saturating_sub(began.elapsed())),
        ..at
    };
    in_box(|| attempt(state, rec, sh, entry, Arc::clone(app_req), at, key)).await
}

fn is_router(state: &AppState, entry: &Entry) -> bool {
    // A line such as `auto-latest` is a router when the model it stands for is one.
    state
        .kpmr
        .current()
        .snapshot
        .model(&entry.provider, entry.called())
        .or(entry.last_known.as_ref())
        .is_some_and(kaeso_core::kpmr::Model::is_router)
}

/// Whether a model's prices are known to be 0, those the project set for it included.
pub(super) fn is_free(state: &AppState, providers: &OrgProviders, entry: &Entry) -> bool {
    crate::services::catalogue::effective(state, entry, providers)
        .is_some_and(|eff| eff.fields.is_free())
}

// Which models of a request are free, each worked out once however often its route asks.
struct FreeModels<'a> {
    state: &'a AppState,
    providers: &'a OrgProviders,
    known: std::sync::Mutex<HashMap<Uuid, bool>>,
}

impl FreeModels<'_> {
    fn is(&self, entry: &Entry) -> bool {
        *self
            .known
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .entry(entry.id)
            .or_insert_with(|| is_free(self.state, self.providers, entry))
    }
}

// Whether a provider refused because the account behind the key is out of credit or quota. The
// plan limit of a signed-in account isn't that: it holds every model of the plan.
fn out_of_credit(f: &Failure) -> bool {
    !f.account
        && matches!(f.stage, Stage::KeyRefused | Stage::Provider)
        && f.logged().kind == ErrorKind::Billing
}

// Holds a key of a project's pool after a failure that is the key's own; returns whether it was.
// A free model runs into limits of its own, so there the key waits only for that model.
async fn hold_pool_key(
    state: &AppState,
    project: Uuid,
    key: Uuid,
    model: Uuid,
    f: &Failure,
    now: time::OffsetDateTime,
    free: impl FnOnce() -> bool,
) -> bool {
    let Some(hold) = crate::services::key_pool::gives_way(&f.stage, &f.err) else {
        return false;
    };
    if let Some(length) = hold {
        let said = f.logged();
        let credit = out_of_credit(f);
        let limited = matches!(f.stage, Stage::Provider) && said.kind == ErrorKind::RateLimited;
        let only = ((credit || limited) && free()).then_some(model);
        let held = cooldowns::Held {
            until: now + length,
            reason: match classify(f) {
                Next::Fall(reason) => reason,
                Next::Stop => RouteFailure::Unavailable,
            },
            status: f.err.status.unwrap_or(500),
            error_kind: said.kind.as_str().to_owned(),
            error_message: said.message.clone(),
            backoff_ms: None,
            credit,
        };
        state
            .cooldowns
            .hold_key(&state.valkey, project, key, only, held, now)
            .await;
    }
    true
}

// A step's timeouts with `left` of its time: for the first byte of a stream, else for the answer.
fn with_left(timeouts: Timeouts, left: Duration, stream: bool) -> Timeouts {
    Timeouts {
        first_byte: timeouts.first_byte.min(left),
        request: if stream {
            timeouts.request
        } else {
            timeouts.request.min(left)
        },
        ..timeouts
    }
}

fn attempt_model(
    state: &AppState,
    entry: &Entry,
    providers: &OrgProviders,
    ingress: DialectId,
    kind: RequestKind,
) -> Result<Effective, Failure> {
    let mut eff = crate::services::catalogue::effective(state, entry, providers).ok_or_else(|| {
        let turned_off = providers
            .get(&entry.provider)
            .is_some_and(|p| p.custom().is_some());
        if turned_off {
            return Failure::new(
                error(
                    ErrorKind::ProviderError,
                    500,
                    format!(
                        "Custom providers are turned off on this install, so `{}` cannot be called.",
                        entry.provider
                    ),
                )
                .with_retry(kaeso_kpp::Retry::Futile),
                Stage::CustomProvidersOff,
            );
        }
        Failure::new(
            error(
                ErrorKind::ProviderError,
                500,
                format!("The provider `{}` is not available.", entry.provider),
            )
            .with_retry(kaeso_kpp::Retry::Futile),
            Stage::Setup,
        )
    })?;
    if let Some(native) = native_egress(&eff, ingress, kind) {
        eff.dialect = native;
    }
    Ok(eff)
}

fn attempt_base<'a>(
    state: &'a AppState,
    provider: &'a ProviderRef,
    credential: &credentials::Resolved,
    account: Option<AuthMethod>,
    platform: Option<&'a Url>,
    regional: Option<&'a Url>,
    from_root: bool,
) -> Result<std::borrow::Cow<'a, Url>, (Stage, KppError)> {
    use std::borrow::Cow;
    let missing = || {
        (
            Stage::Setup,
            error(
                ErrorKind::ProviderError,
                500,
                "No base URL is configured for this provider.",
            )
            .with_retry(kaeso_kpp::Retry::Futile),
        )
    };
    let keyed = crate::services::key_endpoint::base(state, provider, credential)
        .map_err(|e| (Stage::Credential, e))?;
    let base = if let Some(method) = account {
        Cow::Owned(
            state
                .accounts
                .hosts(method)
                .and_then(|hosts| hosts.api_base().ok())
                .ok_or_else(missing)?,
        )
    } else if let Some(base) = platform.or(regional) {
        Cow::Borrowed(base)
    } else if let Some(base) = keyed {
        Cow::Owned(base)
    } else {
        Cow::Borrowed(base_url(state, provider).ok_or_else(missing)?)
    };
    Ok(if from_root {
        Cow::Owned(super::media::host_root(&base))
    } else {
        base
    })
}

async fn response_bytes(body: ResponseBody) -> Result<Bytes, UpstreamError> {
    match body {
        ResponseBody::Full(bytes) => Ok(bytes),
        ResponseBody::Stream(mut chunks) => {
            let mut buf = Vec::new();
            while let Some(chunk) = chunks.next().await {
                let chunk = chunk?;
                // The beginning says what went wrong, also of a body that is one line.
                let room = MAX_ERROR_BODY.saturating_sub(buf.len());
                buf.extend_from_slice(chunk.get(..room).unwrap_or(&chunk));
                if chunk.len() > room {
                    break;
                }
            }
            Ok(Bytes::from(buf))
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[inline(never)]
async fn attempt(
    state: &AppState,
    rec: &mut Recording,
    sh: &Shared<'_>,
    entry: &Entry,
    app_req: Arc<Request>,
    at: TryAt,
    member: Option<Uuid>,
) -> Result<Done, Failure> {
    // What this try sends: the app's request, and from its first change on a copy of its own.
    let mut req = Arc::clone(&app_req);
    let TryAt {
        step_timeout,
        effort_later,
        again,
    } = at;
    let Shared {
        ingress,
        kind,
        headers,
        caller,
        models,
        stream,
        keep_content,
        request_bytes,
        timeout,
        responses,
        ..
    } = *sh;
    let retained = |copies: u64| sh.retained(copies);
    begin_attempt(rec);
    let eff = attempt_model(state, entry, &models.providers, ingress, kind)?;
    let served = Served {
        model: Some(eff.model_id.clone()),
        provider: Some(eff.provider.id().to_owned()),
        left_out: Vec::new(),
        adapted: Vec::new(),
        route: Vec::new(),
        upstream_request_id: None,
        turn_state: None,
        lifecycle: lifecycle_headers(state, entry),
    };
    // `fail(stage)` is made for every step that may fail; only a failure takes a copy of `served`.
    let fail = |stage| Failure::at(&served, false, stage);
    {
        let o = rec.outcome();
        o.catalogue_model_id = Some(entry.id);
        o.model_id = Some(eff.model_id.clone());
        o.line = entry.is_line().then(|| entry.model_id.clone());
        o.provider = Some(eff.provider.metric_label());
        o.custom_provider = eff.provider.custom().map(|c| c.id().to_string());
        o.prices = Some(if kind == RequestKind::Decide {
            kaeso_core::cost::decision_prices(&eff.fields)
        } else {
            eff.fields.clone()
        });
        o.price_origin = Some(eff.price.clone());
        o.router = is_router(state, entry);
        o.chosen_model = None;
        o.on_own_key = false;
    }
    if effort_later && capability::effort_at(&eff, ingress) == capability::EffortAt::Unwritten {
        capability::refuse_effort(Arc::make_mut(&mut req), ingress, &eff)
            .map_err(|u| fail(Stage::Capability)(refused(u)))?;
    }
    let mut plan = capability::prepare_shared(&mut req, ingress, &eff)
        .map_err(|u| fail(Stage::Capability)(refused(u)))?;
    rec.outcome().egress = Some(plan.dialect);
    // A transcription model at chat completions bills the length of the audio it hears, and a
    // reranker the queries its provider counts; each step of a route sets this for its own model.
    let heard = match &*req {
        Request::Generate(g) => {
            let heard =
                eff.transcribes_only && kaeso_core::cost::priced_by_input_length(&eff.fields);
            rec.outcome().media = heard.then(|| kaeso_core::cost::units_heard(g));
            heard
        }
        Request::Rerank(r) => {
            rec.outcome().media = Some(super::media::units_of_rerank(&eff.provider, r));
            false
        }
        _ => false,
    };
    if sh.generation && plan.dialect != DialectId::ElevenLabs {
        return Err(fail(Stage::Capability)(super::generations::not_elevenlabs(
            &eff,
        )));
    }
    // The provider gets the model's `upstream_model`, such as an Azure deployment's name, when
    // it has one.
    if req.model() != eff.sent_model() {
        let sent_model = eff.sent_model().to_owned();
        match Arc::make_mut(&mut req) {
            Request::Generate(g) | Request::CountTokens(g) => g.model = sent_model,
            Request::Embed(e) => e.model = sent_model,
            Request::Image(i) => i.model = sent_model,
            Request::Speech(r) => r.model = sent_model,
            Request::Transcription(r) => r.model = sent_model,
            Request::Video(r) => r.model = sent_model,
            Request::Decide(d) => d.model = sent_model,
            Request::Rerank(r) => r.model = sent_model,
            _ => {}
        }
    }
    let playground = rec.outcome().source == super::hooks::Source::Playground;
    let fetch = super::links::Fetch::of(&mut req, &eff.provider, &eff.model_id, playground);
    if let Request::Image(r) = &*req
        && let Some(units) = rec.outcome().media.as_mut()
    {
        units.extended_prompt = eff
            .provider
            .images(&eff.model_id)
            .is_some_and(|e| e.extended_prompt_doubles)
            && kaeso_codecs::dashscope::images::extends_prompt(r);
    }
    if let Some(source) = sh.video.and_then(|v| v.remix.as_ref()) {
        source
            .check_provider(eff.provider.id())
            .map_err(fail(Stage::Capability))?;
    }
    // Only Chat Completions asks a provider for a stream's usage.
    if plan.dialect == DialectId::OpenAiChat
        && let Request::Generate(g) = &*req
        && matches!(
            g.stream,
            StreamMode::On {
                include_usage: false,
                ..
            }
        )
        && let Request::Generate(g) = Arc::make_mut(&mut req)
        && let StreamMode::On { include_usage, .. } = &mut g.stream
    {
        *include_usage = true;
    }

    let u = &state.config.upstream;
    let timeouts = Timeouts {
        request: u.request_timeout,
        first_byte: u.first_byte_timeout,
        idle: u.stream_idle_timeout,
    }
    .with_model_override(eff.fields.timeout_seconds)
    .with_step_override(step_timeout, stream)
    .shortened_to(timeout, stream);
    let timeouts = match again {
        Some(left) => with_left(timeouts, left, stream),
        None => {
            rec.step_wait = Some(if stream {
                timeouts.first_byte
            } else {
                timeouts.request
            });
            timeouts
        }
    };
    let wait = if stream {
        timeouts.first_byte
    } else {
        timeouts.request
    };
    let asked = tokio::time::Instant::now();
    let credential = credentials::for_provider_member(
        state,
        OrgId::from_uuid(caller.org_id),
        ProjectId::from_uuid(caller.project_id),
        &eff.provider,
        member,
        wait,
    )
    .await
    .map_err(|e| match e {
        CredentialError::Missing { .. } => fail(Stage::MissingCredential(eff.provider.name().to_owned()))(error(ErrorKind::ProviderError, 502, e.to_string()).with_retry(kaeso_kpp::Retry::Futile)),
        CredentialError::Crypto(_) => {
            tracing::error!(provider = eff.provider.id(), "a provider credential cannot be decrypted");
            fail(Stage::Credential)(error(ErrorKind::ProviderError, 500, "Kaeso cannot decrypt the provider credential. The operator must check the configured master keys.").with_retry(kaeso_kpp::Retry::Futile))
        }
        CredentialError::Store(err) => {
            tracing::error!(error = %err, "cannot load a provider credential");
            fail(Stage::Credential)(unavailable("Kaeso cannot load the provider credential right now. Try again shortly."))
        }
        CredentialError::SignedOut { product } if product == crate::services::credentials::ENTRA_ID => {
            fail(Stage::SignedOut(product))(error(ErrorKind::ProviderError, 502, ENTRA_REFUSED).with_retry(kaeso_kpp::Retry::Futile))
        }
        CredentialError::SignedOut { product } => fail(Stage::SignedOut(product))(error(
            ErrorKind::ProviderError,
            502,
            format!("The {product} account of this project's {provider} key is signed out. Ask an organization admin to sign in again under Providers.", provider = eff.provider.name()),
        ).with_retry(kaeso_kpp::Retry::Futile)),
        CredentialError::NoApiAccess { product } => fail(Stage::NoApiAccess(product))(error(
            ErrorKind::ProviderError,
            502,
            format!("The {product} plan of this project's {provider} key has no API access. Ask an organization admin to add an API key under Providers.", provider = eff.provider.name()),
        ).with_retry(kaeso_kpp::Retry::Futile)),
        CredentialError::Unrenewed { product } => fail(Stage::Credential)(error(
            ErrorKind::ProviderError,
            503,
            format!("Kaeso cannot renew the {product} account's access right now. Try again shortly."),
        )),
    })?;
    // What an account's renewal took is part of the step's time.
    let left_to_send = wait.saturating_sub(asked.elapsed());
    if !credential.is_keyless() {
        rec.outcome().credential_id = Some(credential.id.uuid());
    }
    let account = eff
        .provider
        .account()
        .filter(|a| a.method == credential.method);
    let keeping = crate::services::stored_responses::admit(
        state,
        &crate::services::stored_responses::Asked {
            caller,
            ingress,
            egress: plan.dialect,
            provider: &eff.provider,
            model: &eff.model_id,
            credential: &credential,
            resolves_references: true,
        },
        &req,
    )
    .await
    .map_err(|r| match r {
        crate::services::stored_responses::Refusal::Unsupported(e) => fail(Stage::Capability)(e),
        crate::services::stored_responses::Refusal::Final(e) => fail(Stage::Request)(e),
    })?;
    rec.kept =
        keeping
            .as_ref()
            .filter(|k| k.records)
            .map(|_| crate::services::stored_responses::Kept {
                credential: credential.id.uuid(),
                provider: eff.provider.id().to_owned(),
                model: eff.model_id.clone(),
                catalogue_model_id: entry.id,
                response_id: None,
            });
    if plan.dialect == DialectId::OpenAiResponses
        && eff.provider.responses().stores_responses
        && !keeping.as_ref().is_some_and(|k| k.records)
        && let Request::Generate(g) = &*req
        && g.extras.is_from(DialectId::OpenAiResponses)
        && kaeso_codecs::openai_responses::stored_state(g).store != Some(false)
        && let Request::Generate(g) = Arc::make_mut(&mut req)
    {
        kaeso_codecs::openai_responses::without_store(g);
    }
    let chatgpt = account.filter(|a| a.method == AuthMethod::ChatGpt);
    let mut output_cap = None;
    if let Some(a) = chatgpt {
        let stage = super::accounts::needs_api_key(kind).map_or(Stage::Capability, |api| {
            Stage::NeedsApiKey {
                product: a.product,
                provider: eff.provider.name().to_owned(),
                api,
            }
        });
        let req = Arc::make_mut(&mut req);
        if let Request::Generate(g) = req {
            // OpenAI's API reads the change as the app wrote it, so an API key may still answer.
            plan.apply_effort_changes(g, ingress, &eff).map_err(|u| {
                fail(Stage::NeedsApiKey {
                    product: a.product,
                    provider: eff.provider.name().to_owned(),
                    api: "support for this reasoning effort",
                })(refused(u))
            })?;
        }
        let prepared =
            super::accounts::prepare(req, a, eff.provider.name(), ingress).map_err(fail(stage))?;
        plan.dialect = prepared.dialect;
        plan.adapted.extend(prepared.adapted);
        if let Some((limit, field)) = prepared.output_limit {
            output_cap = Some(kaeso_core::estimate::OutputCap::new(limit));
            plan.adapted.push(field.to_owned());
        }
        rec.outcome().egress = Some(plan.dialect);
    }
    if plan.dialect == DialectId::OpenAiResponses && matches!(*req, Request::Generate(_)) {
        capability::fit_shared(&mut req, |g| {
            let fit = capability::fit_responses(g, ingress, &eff, output_cap.take());
            output_cap = fit.cap;
            plan.adapted.extend(fit.adapted);
            plan.left_out.extend(fit.left_out);
            if output_cap.is_some() {
                g.to_mut().stream = StreamMode::on(true);
            }
        });
    }
    // A reply Kaeso ends itself is read as a stream, so the provider stops when Kaeso does.
    let streams_upstream = chatgpt.is_some() || output_cap.is_some();

    // Whether to keep reasoning follows what the app sent: Kaeso itself may send `store: false`.
    let keeps_text = ingress == DialectId::OpenAiResponses && responses.stores_responses();
    let carry = continuity::carry(
        state,
        sh.continuity_id,
        (ingress, plan.dialect),
        &app_req,
        keeps_text,
    )
    .filter(|_| kind == RequestKind::Generate);
    if let Some(c) = carry.filter(|c| !c.every) {
        continuity::restore(state, c.key_id, &mut req).await;
    }
    // Reasoning put back is input the provider bills, so limits see it before admitting.
    let mut restored_bytes = sh.restored_text;
    if ingress == DialectId::OpenAiResponses
        && let Request::Generate(g) | Request::CountTokens(g) = &*req
        && kaeso_codecs::openai_responses::has_kept_reference(g)
        && let Request::Generate(g) | Request::CountTokens(g) = Arc::make_mut(&mut req)
    {
        // A Responses provider that keeps nothing of this request can't look reasoning up by id.
        // A count stands for the generation it counts, which the provider would keep alike.
        let kept_there = keeping.is_some()
            && kaeso_codecs::openai_responses::stored_state(g).store != Some(false);
        let stateless = plan.dialect == DialectId::OpenAiResponses && !kept_there;
        let resolved = continuity::resolve_references(state, sh.continuity_id, g, stateless)
            .await
            .map_err(|u| fail(Stage::Request)(unkept(&u)))?;
        if resolved.left_out > 0 {
            plan.left_out.push("item_reference".to_owned());
        }
        restored_bytes = restored_bytes.saturating_add(resolved.restored_bytes);
    }
    let restored_tokens =
        kaeso_core::estimate::tokens_of_bytes(u64::try_from(restored_bytes).unwrap_or(u64::MAX));

    let session = crate::services::limits::session_of(
        caller,
        kind,
        rec.outcome().source,
        rec.outcome().client_session.as_deref(),
    );
    // What goes out may name further models, such as a gateway's fallbacks: each is one the caller
    // may use, and may answer, count and cost in place of the step's own.
    let dialect = plan.dialect;
    let named;
    (req, named) = off_thread(request_bytes, move || {
        let named = kaeso_core::cost::further_models(&req, dialect);
        (req, named)
    })
    .await
    .map_err(fail(Stage::Request))?;
    // Another step's provider may have the model, or not get the field at all.
    let further = further_models::effective(state, models, caller, entry, named)
        .map_err(|f| fail(Stage::Capability)(further_models::refusal(&f)))?;
    if !further.models.is_empty() {
        rec.outcome().may_answer = std::iter::once(&eff)
            .chain(&further.models)
            .map(|m| further_models::MayAnswer::of(m, kind))
            .collect();
    }
    let targets: Vec<kaeso_core::limits::Target<'_>> = std::iter::once(&eff)
        .chain(&further.models)
        .map(|m| kaeso_core::limits::Target::new(m.id, &m.model_id, m.provider.id()))
        .collect();
    let mut provider_run =
        kaeso_core::cost::provider_run(&req, plan.dialect, eff.provider.responses(), &eff.fields);
    // A ChatGPT account's searches take no cap, so a price alone wouldn't let one through.
    if chatgpt.is_some()
        && let Err(u) = &mut provider_run
        && u.lacks == Some(kaeso_core::cost::Lacks::Price)
    {
        u.lacks = None;
    }
    // A spend budget can't hold a web search the app left uncapped, such as Codex's, so Kaeso
    // caps it at the project's setting and holds that, where refusing would break the app. A
    // ChatGPT account takes no cap, so such a search through one stays refused, as does a request
    // that something else keeps unpriced.
    rec.outcome().search_cap = 0;
    if let Err(u) = &provider_run
        && matches!(u.lacks, Some(kaeso_core::cost::Lacks::Cap(_)))
        && chatgpt.is_none()
        && let Some(cap) = responses.search_cap()
        && sh.limits.is_some_and(|all| {
            targets
                .iter()
                .any(|t| all.budgets_spend(caller, *t, timeouts.request, session.as_ref()))
        })
    {
        let mut capped = Arc::clone(&req);
        if let Some(field) = kaeso_core::cost::cap_searches(
            Arc::make_mut(&mut capped),
            plan.dialect,
            eff.provider.responses(),
            &eff.fields,
            cap,
        ) && let run @ Ok(_) = kaeso_core::cost::provider_run(
            &capped,
            plan.dialect,
            eff.provider.responses(),
            &eff.fields,
        ) {
            req = capped;
            plan.adapted.push(field.to_owned());
            rec.outcome().search_cap = cap;
            provider_run = run;
        }
    }
    let searches = provider_run.as_ref().map_or(0, |run| run.searches);
    rec.outcome().searches_held = searches;
    // A session's tool call budget counts its replies' tool calls, which a passthrough doesn't read.
    let counts_tool_calls = session.is_some()
        && sh.limits.is_some_and(|all| {
            targets
                .iter()
                .any(|t| all.counts_session_tool_calls(caller, *t))
        });
    if !rec.admitted {
        if session.is_some() && sh.protection.is_on() {
            rec.outcome().watch_session = true;
            if let Request::Generate(g) = &*req {
                rec.outcome().agent_signals.step = kaeso_core::agent_protection::step(g);
            }
        }
        // Admission has nothing to check when none of the project's limits counts the request, so
        // the worst case it would hold is not worked out.
        let unlimited = !state.limits.admits_unlimited()
            && sh.limits.is_some_and(|all| {
                targets.iter().all(|t| {
                    all.admitting(caller, *t, timeouts.request).is_empty()
                        && (session.is_none() || !all.limits_session(caller, *t))
                })
            });
        if !unlimited {
            let earlier = keeping
                .as_ref()
                .map_or(
                    0,
                    crate::services::stored_responses::Keeping::earlier_tokens,
                )
                .saturating_add(restored_tokens);
            let run_by = |m: &Effective| {
                kaeso_core::cost::provider_run(
                    &req,
                    plan.dialect,
                    m.provider.responses(),
                    &m.fields,
                )
            };
            let worst_of = |m: &Effective, req: &Request| {
                let worst = WorstCase::running(
                    req,
                    request_bytes,
                    earlier,
                    &kaeso_core::cost::as_asked(&m.fields, m.provider.id(), plan.dialect, req),
                    (&m.provider, m.sent_model()),
                    run_by(m).unwrap_or_default(),
                    m.input_limit,
                );
                match req {
                    Request::Generate(g) if heard => worst.hearing(g, &m.fields),
                    _ => (worst, worst.bounded),
                }
            };
            // Any of its models may answer the request, so it holds the most any would cost. Those
            // that Claude tries one after the other are each billed.
            let attempts = kaeso_core::cost::fallback_attempts(&req, plan.dialect);
            let (worst, spend_bounded) =
                further
                    .models
                    .iter()
                    .fold(worst_of(&eff, &req), |(worst, bounded), m| {
                        let attempt = attempts.iter().find(|a| a.model == m.sent_model());
                        let (other, other_bounded) = match attempt {
                            Some(attempt) => worst_of(m, &attempt.of(&req)),
                            None => worst_of(m, &req),
                        };
                        let worst = match attempt {
                            Some(_) => worst.and(other),
                            None => worst.or(other),
                        };
                        (worst, bounded && other_bounded)
                    });
            let unpriced = std::iter::once(&eff)
                .chain(&further.models)
                .find_map(|m| {
                    kaeso_core::cost::unpriced_model(
                        &m.fields,
                        &m.by_hand,
                        if heard {
                            RequestKind::Transcription
                        } else {
                            kind
                        },
                        &m.model_id,
                    )
                })
                .or_else(|| provider_run.err())
                .or_else(|| further.models.iter().find_map(|m| run_by(m).err()))
                .or_else(|| {
                    further
                        .unknown
                        .as_ref()
                        .map(kaeso_core::cost::Further::unpriced)
                });
            let admission = Admission {
                request_id: rec.outcome().request_id,
                caller: caller.clone(),
                catalogue_model_id: entry.id,
                model_id: eff.model_id.clone(),
                further: further
                    .models
                    .iter()
                    .map(|m| (m.id, m.model_id.clone()))
                    .collect(),
                provider: super::hooks::Serving::of(&eff.provider),
                kind,
                at: rec.outcome().started_at,
                timeout: timeouts.request,
                worst,
                spend_bounded,
                unpriced,
                sends_audio: match &*req {
                    Request::Transcription(_) => true,
                    Request::Speech(s) => s.audio.is_some(),
                    Request::Generate(_) => heard,
                    _ => false,
                },
                runs_searches: searches > 0,
                session,
            };
            rec.reservation = match state.limits.admit(state, &admission).await {
                Ok(held) => held,
                Err(refusal) => {
                    rec.found_limits(refusal.left.as_slice(), false);
                    return Err(fail(Stage::Limits)(limited(refusal)));
                }
            };
        }
        rec.admitted = true;
        rec.outcome().limit_session = rec.reservation.session.clone();
        let left = std::mem::take(&mut rec.reservation.left);
        rec.found_limits(&left, true);
    }

    if plan.estimates_count
        && let Request::CountTokens(g) = &*req
    {
        if entry.is_unavailable() {
            return Err(fail(Stage::Unserved(eff.model_id.clone()))(unserved(&eff)));
        }
        if response_cache::directive(headers).only_if_cached {
            return Err(fail(Stage::NotCached)(not_cached()));
        }
        let mut ectx = egress_ctx(
            &app_req,
            &eff.provider,
            plan.dialect,
            &eff.model_id,
            ModelFlags::of(&plan),
        );
        if let Some(family) = &eff.family {
            ectx = ectx.with_family(family.clone());
        }
        let mut generate = capability::Sent::Borrowed(g);
        // Anthropic's format needs an output limit, and OpenAI Responses refuses one below 16.
        generate
            .to_mut()
            .sampling
            .max_output_tokens
            .get_or_insert(16);
        if plan.dialect == DialectId::OpenAiResponses {
            let fit = kaeso_core::catalogue::capability::fit_responses(
                &mut generate,
                ingress,
                &eff,
                None,
            );
            plan.left_out.extend(fit.left_out);
        }
        let (dialect, generate) = (plan.dialect, generate.into_owned());
        let (tokens, left_out) = off_thread(request_bytes, move || {
            let tokens = kaeso_core::estimate::input_tokens(&generate);
            let generate = Request::Generate(generate);
            dispatch::check(dialect, &generate, &ectx)?;
            dispatch::left_out(dialect, &generate, &ectx).map(|left_out| (tokens, left_out))
        })
        .await
        .and_then(|checked| checked)
        .map_err(fail(Stage::Capability))?;
        let tokens = tokens
            .ok_or_else(|| fail(Stage::Capability)(refused(capability::cannot_estimate(&eff))))?;
        for name in left_out {
            if !plan.left_out.contains(&name) {
                plan.left_out.push(name);
            }
        }
        tracing::info!(
            adapted = capability::COUNT_ESTIMATED,
            "answered a token count with Kaeso's estimate; the provider can't count"
        );
        let reply = Reply::CountTokens(kaeso_kpp::CountTokensResponse::new(tokens));
        let out = dispatch::encode_response(
            ingress,
            &reply,
            &EncodeCtx::for_request(Arc::clone(&app_req)),
        )
        .map_err(fail(Stage::Reply))?;
        let mut served = served.clone();
        served.left_out.clone_from(&plan.left_out);
        served.adapted.clone_from(&plan.adapted);
        return answer_with(state, rec, reply, out, None, &served)
            .await
            .map_err(fail(Stage::Reply));
    }

    if entry.is_unavailable()
        && !state
            .availability
            .claim_recheck(credential.key(), entry, state.clock.now())
            .await
    {
        return Err(fail(Stage::Unserved(eff.model_id.clone()))(unserved(&eff)));
    }

    let platform = match crate::services::agent_platform::egress(
        state,
        &eff.provider,
        &credential,
        plan.dialect,
        &eff.model_id,
    )
    .await
    {
        Ok(p) => p,
        Err(crate::services::agent_platform::EgressError::Refused(e)) => {
            return Err(fail(Stage::Capability)(e));
        }
        Err(e) => {
            let Some((status, reason)) = e.refusal() else {
                return Err(fail(Stage::Credential)(e.into_kpp()));
            };
            let message = format!("Google refused the service account key: {reason}");
            credentials::refused(state, &credential);
            Box::pin(crate::services::notifications::system::key_refused(
                state,
                caller.org_id,
                credential.id.uuid(),
                crate::services::notifications::system::Refusal {
                    status,
                    message: &message,
                    billing: false,
                },
            ))
            .await;
            return Err(fail(Stage::KeyRefused)(e.into_kpp()));
        }
    };
    let mut ectx = egress_ctx(
        &app_req,
        &eff.provider,
        plan.dialect,
        &eff.model_id,
        ModelFlags::of(&plan),
    );
    if let Some(family) = &eff.family {
        ectx = ectx.with_family(family.clone());
    }
    let unbound = (plan.thinking_binding == Some(true))
        .then(|| unbound_thinking::of(caller.project_id, plan.dialect, &app_req))
        .flatten();
    if let Some(conversation) = unbound
        && unbound_thinking::is_unbound(conversation).await
    {
        ectx = ectx.with_thinking_unbound();
    }
    if let Some(videos) = eff.provider.videos(&eff.model_id) {
        ectx = ectx.with_videos_profile(videos.profile);
    }
    let media = super::media::egress_of(&eff.provider, kind, &eff.model_id);
    if let Some(p) = &platform {
        ectx = p.apply(ectx);
    }
    let scoped = crate::services::account_scope::of(&eff.provider, &credential)
        .map_err(fail(Stage::Credential))?;
    if let Some(s) = &scoped {
        ectx = s.apply(ectx);
    }
    let regional = crate::services::regional::egress(
        state,
        &eff.provider,
        &credential,
        plan.dialect,
        &eff.model_id,
        eff.fields.egress_dialect.is_some(),
    )
    .map_err(|e| match e {
        crate::services::regional::EgressError::Refused(e) => fail(Stage::Capability)(e),
        crate::services::regional::EgressError::Setup(e) => fail(Stage::Credential)(e),
    })?;
    if let Some(r) = &regional {
        ectx = r.apply(ectx);
    }
    let dialect = plan.dialect;
    let (req, mut ectx, encoded) = off_thread(request_bytes, move || {
        let encoded = dispatch::encode_request(dialect, &req, &mut ectx);
        (req, ectx, encoded)
    })
    .await
    .map_err(fail(Stage::Capability))?;
    let mut encoded = encoded.map_err(fail(Stage::Capability))?;
    if let Some(s) = &scoped {
        s.add_headers(&mut encoded.headers);
    }
    if let Some((name, value)) = kaeso_core::provider::charge_header(eff.provider.id()) {
        encoded.headers.push(name, value);
    }
    ectx.left_out.splice(0..0, plan.left_out.iter().cloned());
    ectx.adapted.splice(0..0, plan.adapted.iter().cloned());
    for named in [&mut ectx.left_out, &mut ectx.adapted] {
        let mut seen = std::collections::HashSet::new();
        named.retain(|field| seen.insert(field.clone()));
    }
    rec.outcome().cache_breakpoints = ectx.cache_breakpoints;
    rec.outcome().reasoning_effort = sent_effort(&req);
    if !ectx.left_out.is_empty() {
        tracing::info!(
            left_out = %ectx.left_out.join(", "),
            "left out of the request what the provider has no equivalent for"
        );
    }
    if !ectx.adapted.is_empty() {
        tracing::info!(
            adapted = %ectx.adapted.join(", "),
            "sent what the provider takes only in another form, such as a merged tool schema"
        );
    }
    let served = Served {
        left_out: ectx.left_out.clone(),
        adapted: ectx.adapted.clone(),
        ..served.clone()
    };
    let fail = |stage| Failure::at(&served, account.is_some(), stage);
    let cut_key = output_cap.as_ref().map(OutputCap::cache_key);
    // A retry or a stored response goes to its provider, which an answer from the cache would
    // skip; a stored one is counted as passing the cache by.
    let cached = if again.is_some() || keeping.is_some() {
        if keeping.is_some() && responses.active(state).is_some() {
            rec.outcome().response_cache = Some(Verdict::Bypass);
            response_cache::count_lookup(Verdict::Bypass);
        }
        Consulted::Skip
    } else {
        consult_cache(
            state,
            rec,
            headers,
            (
                response_cache::Request {
                    org: caller.org_id,
                    project: caller.project_id,
                    kind,
                    dialect: plan.dialect,
                    provider: eff.provider.id(),
                    entry: entry.id,
                    model: &eff.model_id,
                    encoded: &encoded,
                    cut: cut_key.as_deref(),
                },
                responses.active(state),
            ),
            stream,
        )
        .await
    };
    rec.keep_in_cache = match cached {
        Consulted::Hit(stored) => {
            let mut stored = *stored;
            in_box(|| guard_reply(state, rec, sh, &app_req, &mut stored.reply, None))
                .await
                .map_err(fail(Stage::Guardrail))?;
            if let Some(g) = sh.guards {
                g.restore(&mut stored.reply);
            }
            let encode_ctx = EncodeCtx::for_request(Arc::clone(&app_req))
                .with_created_at(
                    u64::try_from(rec.outcome().started_at.unix_timestamp()).unwrap_or(0),
                )
                .with_pricer(reply_pricer(state, responses, rec.outcome(), true).0);
            return replay(state, rec, stored, &encode_ctx, carry, &served)
                .await
                .map_err(fail(Stage::Reply));
        }
        Consulted::Store(slot) => Some(slot),
        Consulted::Skip => None,
        Consulted::NotCached => return Err(fail(Stage::NotCached)(not_cached())),
    };
    let sent_req = if counted_at_provider(account, &eff.provider, plan.dialect) {
        Some(req)
    } else {
        if !Arc::ptr_eq(&req, &app_req) {
            crate::off_thread::let_go(request_bytes, req);
        }
        None
    };
    // After the response cache, which answers equal requests of different conversations.
    let affinity = chatgpt.and_then(|_| Affinity::of(sh.continuity_id, caller, credential.key()));
    let answer = chatgpt.map(|_| {
        affinity::add_headers(
            affinity.as_ref(),
            &state.keyring,
            headers,
            rec.outcome().client_session.as_deref(),
            &app_req,
            &mut encoded.headers,
        )
    });
    // The app's request, and what was sent of it while the provider may be asked to count that. Two
    // also when they are one: asking makes a copy, and so does another try that changes something.
    let kept = retained(1 + u64::from(sent_req.is_some()));
    let sent_bytes = encoded.body.len();
    let sent = u64::try_from(sent_bytes).unwrap_or(u64::MAX);
    // The client keeps the body until the provider answers, however slowly it reads the upload:
    // over HTTP/2 the provider may refuse a request unread, and then it is sent again.
    if let Some(held) = &mut rec.held {
        held.keep(kept.saturating_add(sent));
    }
    let entra = match credential
        .azure
        .as_deref()
        .filter(|_| credential.method == AuthMethod::AzureServicePrincipal)
    {
        Some(principal) => Some(
            Box::pin(entra_token(state, &credential, principal))
                .await
                .map_err(|(stage, e)| fail(stage)(e))?,
        ),
        None => None,
    };
    let base = attempt_base(
        state,
        &eff.provider,
        &credential,
        account.map(|a| a.method),
        platform.as_ref().map(|p| &p.base),
        regional.as_ref().map(|r| &r.base),
        media.is_some_and(|m| m.from_root) || eff.provider.from_host_root(plan.dialect),
    )
    .map_err(|(stage, err)| fail(stage)(err))?;
    let provider = eff.provider.metric_label();
    // No provider bills a token count.
    if kind != RequestKind::CountTokens {
        rec.sent = Some(SentInput {
            request: Arc::clone(&app_req),
            bytes: sent,
        });
    }
    let sent_at = Instant::now();
    rec.sent_at = Some(sent_at);
    rec.outcome().overhead = Some(rec.own_time(sent_at));
    if let (Some(live), Some(o)) = (&rec.live, &rec.outcome) {
        use crate::services::running::Phase;
        let phase = match (again, rec.attempts) {
            (Some(_), _) => Phase::Retrying,
            (None, 0 | 1) => Phase::Waiting,
            (None, _) => Phase::FallingBack,
        };
        live.sending(o, phase, estimate::tokens_of_bytes(sent));
    }
    rec.busy = Some(state.in_flight.serve(measurements::busy_key(
        caller.org_id,
        &entry.provider,
        entry.called(),
    )));
    rec.measuring = models
        .catalogue
        .measured(entry)
        .then(|| measurements::Measuring::of(caller.org_id, entry));
    let gathers = streams_upstream && !stream && kind == RequestKind::Generate;
    let timeouts = with_left(timeouts, left_to_send, stream);
    let deadline = tokio::time::Instant::now() + timeouts.request;
    let late = |_: tokio::time::error::Elapsed| {
        let e = UpstreamError::Timeout("request");
        count_upstream_error(transport_kind(&e), provider);
        fail(Stage::Upstream)(upstream_error(&e))
    };
    let auth = match (&platform, &regional, media.and_then(|i| i.auth)) {
        (Some(p), _, _) => Some(p.auth),
        (None, Some(r), _) => Some(r.auth),
        (None, None, Some(auth)) => Some(auth),
        (None, None, None) => eff.provider.auth_for(plan.dialect),
    };
    // An Entra ID token goes as a bearer in place of the resource key's `api-key`.
    let auth = if entra.is_some() {
        Some(kaeso_core::provider::AuthStyle::Bearer)
    } else {
        auth
    };
    let secret = entra
        .as_ref()
        .or(platform.as_ref().map(|p| &p.secret))
        .unwrap_or(&credential.secret);
    // A key that signs with AWS credentials signs the request in place of an auth header, in
    // its own region whatever host the base URL names.
    let sigv4 = match (credential.method.is_aws(), credential.region.as_deref()) {
        (true, Some(region)) => Some(
            crate::services::aws_auth::signer(state, &credential, region)
                .await
                .map_err(fail(Stage::Credential))?,
        ),
        _ => None,
    };
    let auth = if sigv4.is_some() { None } else { auth };
    let sending = state.upstream.send(Call {
        base_url: &base,
        auth,
        guard: guard_for(&eff.provider),
        credential: secret,
        sigv4,
        request: Outgoing::from(encoded),
        stream: match kind {
            RequestKind::Generate => stream || streams_upstream,
            RequestKind::Image | RequestKind::Transcription => !ectx.stream.is_off(),
            RequestKind::Speech => dispatch::reads_reply_as_stream(plan.dialect, &ectx),
            RequestKind::Decide => false,
            _ => false,
        },
        timeouts,
        max_body: state.config.body_limits.provider_response.as_usize(),
    });
    let sent = if gathers {
        tokio::time::timeout_at(deadline, sending)
            .await
            .map_err(late)?
    } else {
        sending.await
    };
    let mut resp = sent.map_err(|e| {
        count_upstream_error(transport_kind(&e), provider);
        // A provider that is only slow has the request and may still work on it.
        if !matches!(e, UpstreamError::Timeout(of) if of != "connect") {
            rec.sent = None;
        }
        if let UpstreamError::Refused(r) = &e {
            tracing::warn!(provider = eff.provider.id(), host = %r.host, "a custom provider's address is not allowed on this install");
        }
        Failure {
            dropped: dropped(&e),
            not_found_in_request: false,
            ..fail(Stage::Upstream)(upstream_error_from(&e, &eff.provider))
        }
    })?;
    if let Some(answer) = answer {
        affinity::clear(answer, &mut resp);
    }
    if let Some(held) = &mut rec.held {
        held.keep(kept);
    }
    rec.outcome().ttfb = Some(sent_at.elapsed());
    if matches!(resp.body, ResponseBody::Full(_)) {
        rec.replied = Some(Instant::now());
    }
    rec.outcome().upstream_request_id = resp
        .headers
        .get("request-id")
        .or_else(|| resp.headers.get("x-request-id"))
        // Cloudflare AI Gateway's log entry for the request.
        .or_else(|| resp.headers.get("cf-aig-log-id"))
        .or_else(|| resp.headers.get("x-orca-request-id"))
        .or_else(|| kaeso_codecs::deepgram::request_id(&resp.headers))
        .map(str::to_owned);
    if eff.provider.id() == "orcarouter" {
        rec.outcome().on_own_key = kaeso_codecs::orcarouter::on_own_key(&resp.headers);
    }
    if eff.provider.id() == "orcarouter"
        && let Some(chosen) = kaeso_codecs::orcarouter::chosen_model(&resp.headers)
    {
        use kaeso_codecs::orcarouter::Choice;
        let o = rec.outcome();
        if (o.router || chosen.by != Choice::Route)
            && further_models::answered_by(
                state,
                o,
                &entry.provider,
                chosen.model,
                chosen.by == Choice::Fallback,
            )
        {
            rec.measuring = None;
        }
    }
    // Replies and errors from here on carry the provider's id for its support.
    let served = Served {
        upstream_request_id: rec.outcome().upstream_request_id.clone(),
        turn_state: affinity
            .filter(|_| ingress == DialectId::OpenAiResponses)
            .and_then(|a| a.sealed_state(&state.keyring, &resp.headers)),
        ..served.clone()
    };
    let fail = |stage| Failure::at(&served, account.is_some(), stage);
    let billed = match plan.dialect {
        DialectId::ElevenLabs => kaeso_codecs::elevenlabs::billed_characters(&resp.headers),
        DialectId::Deepgram => kaeso_codecs::deepgram::billed_characters(&resp.headers),
        _ => None,
    };
    if let Some(billed) = billed
        && let Some(media) = rec.outcome().media.as_mut()
        && kind == RequestKind::Speech
    {
        media.characters = billed;
    }
    let mut encode_ctx = EncodeCtx::for_request(Arc::clone(&app_req))
        .with_created_at(u64::try_from(rec.outcome().started_at.unix_timestamp()).unwrap_or(0));
    let status = resp.status;
    let success = (200..300).contains(&status);
    if !success {
        rec.sent = None;
    }
    let learnt = |availability: Availability| Answer {
        org_id: caller.org_id,
        project_id: caller.project_id,
        entry: entry.id,
        provider: eff.provider.id(),
        key: credential.key(),
        availability,
        at: state.clock.now(),
    };
    if success && entry.is_unavailable() {
        Box::pin(availability::record(
            state,
            &learnt(Availability::Available),
        ))
        .await;
    }
    if success {
        crate::services::notifications::system::key_answered(credential.id.uuid());
        credentials::taken(state, &credential);
    }

    let counter = InputCounter {
        state: state.clone(),
        credential: credential.clone(),
        provider: eff.provider.clone(),
        dialect: plan.dialect,
        asked: sent_req,
        platform: platform.clone(),
        flags: ModelFlags::of(&plan),
        family: eff.family.clone(),
        timeouts,
        sent_bytes,
    };

    match resp.body {
        ResponseBody::Stream(chunks) if success && streams_upstream && !stream => {
            ectx.gathered = true;
            let decoder =
                dispatch::stream_decoder(plan.dialect, &ectx).map_err(fail(Stage::Reply))?;
            let max = state.config.body_limits.provider_response.as_usize();
            let reply = tokio::time::timeout_at(
                deadline,
                stream::gather(chunks, decoder, plan.dialect, max, output_cap),
            )
            .await
            .map_err(late)?
            .map_err(|g| match g {
                stream::Gathered::Transport(e) => {
                    count_upstream_error(transport_kind(&e), provider);
                    if !matches!(e, UpstreamError::Timeout(_)) {
                        rec.sent = None;
                    }
                    Failure {
                        dropped: dropped(&e),
                        not_found_in_request: false,
                        ..fail(Stage::Upstream)(upstream_error(&e))
                    }
                }
                stream::Gathered::Provider(err) => {
                    count_upstream_error(err.kind.as_str(), provider);
                    rec.sent = None;
                    let (stage, err) = provider_failed(account, &eff.provider, err);
                    fail(stage)(err)
                }
                stream::Gathered::Broken(err) => fail(Stage::Reply)(err),
            })?;
            rec.replied = Some(Instant::now());
            let (mut reply, read) = reply;
            if let Err(e) = in_box(|| guard_reply(state, rec, sh, &app_req, &mut reply, None)).await
            {
                record_usage(rec, &reply, counter).await;
                return Err(fail(Stage::Guardrail)(e));
            }
            if let Some(g) = sh.guards {
                g.restore(&mut reply);
            }
            let estimated = !read.has_final_usage();
            if estimated && let Reply::Generate(r) = &mut reply {
                r.usage = estimate::complete(&r.usage, &read, None);
            }
            record_usage(rec, &reply, counter).await;
            // A reply Kaeso ended before the provider's usage came answers with the estimate.
            if estimated
                && let (Reply::Generate(r), Some(usage)) = (&mut reply, &rec.outcome().usage)
            {
                r.usage = usage.clone();
            }
            let (pricer, price) = reply_pricer(state, responses, rec.outcome(), false);
            encode_ctx.pricer = Some(pricer);
            let out = dispatch::encode_response(ingress, &reply, &encode_ctx);
            keep_and_answer(state, rec, reply, (out, price), carry, &served)
                .await
                .map_err(fail(Stage::Reply))
        }
        ResponseBody::Stream(mut chunks) if success => {
            ectx.preserve_wire = ingress == plan.dialect;
            encode_ctx.pricer = Some(stream_pricer(state, responses, rec.outcome()));
            let media_type = dispatch::stream_media_type(ingress, &encode_ctx);
            let is_sse = media_type.starts_with("text/event-stream");
            let checks_replies = kind == RequestKind::Generate
                && sh.guards.is_some_and(|g| g.armed.checks_replies(true));
            let restoring = sh
                .guards
                .and_then(|g| g.restorer.clone())
                .filter(|_| kind == RequestKind::Generate)
                .map(crate::services::guardrails::rules::Restoring::new);
            let passthrough = if is_sse
                && ingress == plan.dialect
                && !keep_content
                && !checks_replies
                && restoring.is_none()
                && output_cap.is_none()
                && !counts_tool_calls
                && !rec.outcome().watch_session
            {
                kaeso_codecs::passthrough::for_stream(ingress, &ectx, &encode_ctx)
            } else {
                None
            };
            // The reasoning a reply keeps comes from its events, which a passthrough doesn't
            // read; the decoder that reads them beside it needn't keep the wire's exact form.
            let mut observer = match (&passthrough, carry) {
                (Some(_), Some(_)) => {
                    let mut octx = ectx.clone();
                    octx.preserve_wire = false;
                    Some(
                        dispatch::stream_decoder(plan.dialect, &octx)
                            .map_err(fail(Stage::Reply))?,
                    )
                }
                _ => None,
            };
            // What the reply needs besides the first event is made while the provider still works on
            // it. An attempt that fails before any output drops it unseen.
            let mut set_up = stream::SetUp::new();
            let mut encoder = passthrough
                .is_none()
                .then(|| dispatch::stream_encoder(ingress, &encode_ctx));
            if let Some(Ok(encoder)) = &mut encoder {
                set_up.reading(rec, counter.dialect, keep_content, encoder.as_mut());
            }
            let head = |rec: &mut Recording| stream_head(rec, &media_type, &served);
            // Checking the reply adds to what its headers say.
            let early_head = (!checks_replies).then(|| head(rec));
            let mut peeked_decoder = None;
            let mut initial = None;
            let mut peeked_passthrough = None;
            let mut passthrough_initial = None;
            // An event stream answers once it carries output: one that fails before, such as an
            // account at its plan's limit, fails this attempt, and a route falls back.
            if is_sse {
                let peek_err = if let Some(pass) = passthrough {
                    match stream::peek_passthrough(
                        &mut chunks,
                        pass,
                        observer.as_mut(),
                        state.config.streams.keepalive_interval,
                    )
                    .await
                    {
                        Ok((pass, init)) => {
                            peeked_passthrough = Some(pass);
                            passthrough_initial = Some(init);
                            None
                        }
                        Err(err) => Some(err),
                    }
                } else {
                    let peeker = dispatch::stream_decoder(plan.dialect, &ectx)
                        .map_err(fail(Stage::Reply))?;
                    if checks_replies {
                        stream::peek(&mut chunks, peeker, state.config.streams.keepalive_interval)
                            .await
                    } else {
                        match stream::peek_keep(
                            &mut chunks,
                            peeker,
                            state.config.streams.keepalive_interval,
                        )
                        .await
                        {
                            Ok(stream::Peeked::Decoded {
                                decoder,
                                initial: init,
                            }) => {
                                peeked_decoder = Some(decoder);
                                initial = Some(init);
                                None
                            }
                            Ok(stream::Peeked::PutBack) => None,
                            Err(err) => Some(err),
                        }
                    }
                };
                // Output came, or Kaeso stopped waiting for it at the keepalive interval.
                rec.first_output = Some(Instant::now());
                if let Some(mut err) = peek_err {
                    rec.sent = None;
                    redact_key_fragments(&mut err);
                    count_upstream_error(err.kind.as_str(), provider);
                    let (stage, mut err) = provider_failed(account, &eff.provider, err);
                    // The status the app's format gives this kind, as the app will get it.
                    if err.status.is_none() {
                        err.status = Some(dispatch::encode_error(ingress, &err).status);
                    }
                    return Err(fail(stage)(err));
                }
            }
            let chunks = if checks_replies {
                let max = state.config.body_limits.provider_response.as_usize();
                let held = stream::hold(chunks, max).await.map_err(|e| {
                    count_upstream_error(transport_kind(&e), provider);
                    fail(Stage::Upstream)(upstream_error(&e))
                })?;
                let decoder =
                    dispatch::stream_decoder(plan.dialect, &ectx).map_err(fail(Stage::Reply))?;
                // A stream that ends in an error or breaks off goes to the app as it came once what
                // it said until then passed, and the app sees its end as without guardrails.
                let (said, dialect, cap) = (held.clone(), plan.dialect, output_cap.clone());
                let reply = off_thread(said.iter().map(Bytes::len).sum(), move || {
                    stream::said(&said, decoder, dialect, cap)
                })
                .await
                .map_err(fail(Stage::Reply))?;
                if let Some((reply, replaced)) = reply
                    && let mut reply = Reply::Generate(reply)
                    && let Err(e) = in_box(|| {
                        guard_reply(state, rec, sh, &app_req, &mut reply, Some(&replaced))
                    })
                    .await
                {
                    record_usage(rec, &reply, counter).await;
                    return Err(fail(Stage::Guardrail)(e));
                }
                kaeso_upstream::ByteStream::replay(held)
            } else {
                chunks
            };
            let mode = if let Some(passthrough) = peeked_passthrough {
                stream::Mode::Passthrough {
                    passthrough,
                    observer,
                    initial: passthrough_initial,
                }
            } else {
                let decoder = match peeked_decoder {
                    Some(d) => d,
                    None => {
                        dispatch::stream_decoder(plan.dialect, &ectx).map_err(fail(Stage::Reply))?
                    }
                };
                let encoder = encoder
                    .unwrap_or_else(|| dispatch::stream_encoder(ingress, &encode_ctx))
                    .map_err(fail(Stage::Reply))?;
                stream::Mode::Codec {
                    decoder,
                    encoder,
                    initial,
                }
            };
            let mut resp = early_head.unwrap_or_else(|| head(rec));
            let body = set_up.body();
            let task_rec = Recording {
                first_ahead: rec.first_ahead,
                state: rec.state.clone(),
                sink: rec.sink.clone(),
                outcome: rec.outcome.take(),
                started: rec.started,
                sent_at: rec.sent_at,
                waited: rec.waited,
                reservation: std::mem::take(&mut rec.reservation),
                admitted: rec.admitted,
                sent: None,
                held: rec.held.take(),
                keep_in_cache: None,
                kept: rec.kept.take(),
                logging: rec.logging.take(),
                serving: rec.serving.take(),
                step_wait: None,
                limits: Vec::new(),
                busy: rec.busy.take(),
                measuring: rec.measuring.take(),
                first_output: rec.first_output,
                replied: None,
                live: rec.live.take(),
                attempts: rec.attempts,
                cut: rec.cut.clone(),
                // Shared: a stop can still cut the request here while its stream starts.
                in_session: rec.in_session.clone(),
            };
            let keepalive = state.config.streams.keepalive_interval;
            let carry = carry.map(|c| continuity::StreamCarry::new(state.clone(), c));
            let parts = stream::Parts {
                chunks,
                mode,
                app: ingress,
                keepalive: stream::Keepalive::new(keepalive),
                counter,
                carry,
                keep_reply: keep_content,
                account,
                set_up,
                binary: None,
                restoring,
                output_cap,
            };
            // Audio has no room for an error once it has begun, so its status waits for the
            // provider's first bytes; event streams answer at once and carry errors as events.
            let rest = if is_sse {
                stream::start(parts, task_rec).await
            } else {
                let (binary, wait) = parts.set_up.binary();
                let parts = stream::Parts {
                    binary: Some(binary),
                    ..parts
                };
                state.in_flight.spawn(stream::pump(parts, task_rec));
                if let Ok(Some(err)) = wait.await {
                    let mut failure = Failure::new(err, Stage::Provider);
                    failure.served = served.clone();
                    return Ok(Done::Refused(failure));
                }
                None
            };
            // Dropping what isn't passed on starts it here.
            let rest = rest.filter(|_| rec.first_ahead);
            if let Some(body) = body {
                *resp.body_mut() = body.then(rest);
            }
            Ok(Done::Streaming(resp))
        }
        body => {
            let bytes = response_bytes(body).await.map_err(|e| {
                count_upstream_error(transport_kind(&e), provider);
                Failure {
                    dropped: dropped(&e),
                    ..fail(Stage::Upstream)(upstream_error(&e))
                }
            })?;
            if !success {
                let status = if (400..600).contains(&status) {
                    status
                } else {
                    502
                };
                let err = provider_error(
                    &eff.provider,
                    plan.dialect,
                    status,
                    &resp.headers,
                    &bytes,
                    &ectx,
                );
                count_upstream_error(err.kind.as_str(), provider);
                let (stage, err) = provider_failed(account, &eff.provider, err);
                if err.kind == ErrorKind::NotFound && !credential.is_keyless() {
                    match Box::pin(state.availability.probe(state, &credential, &eff)).await {
                        Probe::Unserved => {
                            tracing::info!(provider, model = %eff.model_id, upstream = %Said(&err.message), "the provider does not serve a catalogue model to the project's key");
                            Box::pin(availability::record(
                                state,
                                &learnt(Availability::Unavailable),
                            ))
                            .await;
                            return Err(fail(Stage::Unserved(eff.model_id.clone()))(unserved(
                                &eff,
                            )));
                        }
                        Probe::Served => {
                            let mut failure = fail(stage)(err);
                            // Only a 404 can be about something the request names, unless the
                            // error says that it is the model. A provider that lists a model and
                            // refuses it to this account answers so with any other status, and
                            // that holds the model.
                            failure.not_found_in_request =
                                status == 404 && failure.err.param.as_deref() != Some("model");
                            return Err(failure);
                        }
                        Probe::Inconclusive(_) | Probe::Failed(_) => {}
                    }
                }
                if err.kind == ErrorKind::Authentication
                    && account.is_some()
                    && Box::pin(credentials::renew_refused(
                        state,
                        OrgId::from_uuid(caller.org_id),
                        ProjectId::from_uuid(caller.project_id),
                        eff.provider.id(),
                        member,
                        &credential,
                        wait.saturating_sub(asked.elapsed()),
                    ))
                    .await
                {
                    let mut failure = fail(Stage::KeyRefused)(err);
                    failure.renewed = true;
                    return Err(failure);
                }
                if let Some(mut refused) =
                    refused_custom_key(&err, &eff.provider, credential.is_keyless())
                        .or_else(|| refused_key(&err))
                        .map(|r| {
                            if credential.method == AuthMethod::AzureServicePrincipal {
                                error(ErrorKind::ProviderError, 502, AZURE_ROLE_REFUSED)
                                    .with_retry(kaeso_kpp::Retry::Futile)
                            } else {
                                r
                            }
                        })
                {
                    // Temporary AWS credentials AWS refused, expired ones included, are fetched
                    // again for the next request, so a retry may pass.
                    if credential.method == kaeso_core::provider::AuthMethod::AwsRole {
                        crate::services::aws_auth::forget(&credential);
                        refused.retry = None;
                    }
                    let said = redacted(err);
                    tracing::warn!(provider, status, kind = said.kind.as_str(), upstream = %Said(&said.message), "the provider refused the project's provider key");
                    if said.kind == ErrorKind::Authentication {
                        credentials::refused(state, &credential);
                    }
                    if !credential.is_keyless() {
                        Box::pin(crate::services::notifications::system::key_refused(
                            state,
                            caller.org_id,
                            credential.id.uuid(),
                            crate::services::notifications::system::Refusal {
                                status,
                                message: &said.message,
                                billing: said.kind == ErrorKind::Billing,
                            },
                        ))
                        .await;
                    }
                    let mut failure = fail(Stage::KeyRefused)(refused);
                    failure.provider_said = Some(said);
                    return Err(failure);
                }
                if let Some(conversation) = unbound
                    && !ectx.thinking_unbound
                    && matches!(stage, Stage::Provider)
                {
                    unbound_thinking::note_refusal(conversation, &err).await;
                }
                return Err(fail(stage)(err));
            }
            if sh.generation {
                let generation =
                    kaeso_codecs::elevenlabs::decode_generation(status, &resp.headers, &bytes)
                        .map_err(|e| unreadable(e, &eff.provider, dialect))
                        .map_err(fail(Stage::Reply))?;
                let started = super::generations::Started {
                    caller,
                    entry: entry.id,
                    eff: &eff,
                    credential: credential.id,
                    dialect,
                    app: &app_req,
                };
                let out = super::generations::register(state, rec, &started, generation)
                    .await
                    .map_err(fail(Stage::Reply))?;
                let mut resp = Response::new(Body::from(out));
                resp.headers_mut().insert(
                    header::CONTENT_TYPE,
                    HeaderValue::from_static("application/json"),
                );
                stamp(&mut resp, &served);
                return Ok(Done::Complete(resp, StatusCode::OK.as_u16(), None));
            }
            let (status, headers, bytes) = match dispatch::pending_task(dialect, kind, &bytes) {
                Some(task) => {
                    let asked = super::media::Asked {
                        base: &base,
                        auth,
                        guard: guard_for(&eff.provider),
                        credential: secret,
                        timeouts,
                        max_body: state.config.body_limits.provider_response.as_usize(),
                    };
                    super::media::wait_for_task(state, &asked, dialect, &ectx, &task, deadline)
                        .await
                        .map_err(|e| without_key_fragments(redacted(e)))
                        .map_err(fail(Stage::Provider))?
                }
                None => (status, resp.headers, bytes),
            };
            if kind == RequestKind::Video {
                let reply = decode_reply(dialect, status, &headers, &bytes, &ectx)
                    .map_err(|e| unreadable(e, &eff.provider, dialect))
                    .map_err(fail(Stage::Reply))?;
                let Reply::Video(job) = reply else {
                    return Err(fail(Stage::Reply)(KppError::provider(
                        "The provider answered a video job with another kind of reply.",
                    )));
                };
                let started = super::videos::Started {
                    caller,
                    entry: entry.id,
                    eff: &eff,
                    credential: credential.id,
                    dialect,
                    app: &app_req,
                    remix: sh.video.and_then(|v| v.remix.as_ref()),
                };
                let job = super::videos::register(state, rec, &started, job)
                    .await
                    .map_err(fail(Stage::Reply))?;
                let reply = Reply::Video(job);
                let out = dispatch::encode_response(ingress, &reply, &encode_ctx);
                return reply_with(state, rec, reply, out, counter, carry, &served)
                    .await
                    .map_err(fail(Stage::Reply));
            }
            let decoded_by = eff.provider.clone();
            let model_id = eff.model_id.clone();
            let audio_format = ectx.audio_format.clone();
            let size = bytes.len();
            let mut reply = off_thread(size, move || {
                let mut reply = decode_reply(dialect, status, &headers, &bytes, &ectx)
                    .map_err(|e| unreadable(e, &decoded_by, dialect))?;
                // Gemini's embeddings replies and most image replies name no model.
                match &mut reply {
                    Reply::Embed(e) if e.model.is_empty() => e.model = model_id,
                    Reply::Image(i) if i.model.is_empty() => i.model = model_id,
                    Reply::Speech(r) if r.model.is_empty() => r.model = model_id,
                    Reply::Transcription(r) if r.model.is_empty() => r.model = model_id,
                    Reply::Decide(r) if r.model.is_empty() => r.model = model_id,
                    Reply::Rerank(r) if r.model.is_empty() => r.model = model_id,
                    _ => {}
                }
                Ok::<_, KppError>(reply)
            })
            .await
            .and_then(|r| r)
            .map_err(fail(Stage::Reply))?;
            if let Some(f) = &fetch {
                f.resolve(state, audio_format.as_ref(), &mut reply)
                    .await
                    .map_err(fail(Stage::Upstream))?;
            }
            if let Err(e) = in_box(|| guard_reply(state, rec, sh, &app_req, &mut reply, None)).await
            {
                record_usage(rec, &reply, counter).await;
                return Err(fail(Stage::Guardrail)(e));
            }
            if let Some(g) = sh.guards {
                g.restore(&mut reply);
            }
            record_usage(rec, &reply, counter).await;
            let (pricer, price) = reply_pricer(state, responses, rec.outcome(), false);
            encode_ctx.pricer = Some(pricer);
            let (reply, out, media_type) = off_thread(size, move || {
                let out = dispatch::encode_response(ingress, &reply, &encode_ctx);
                let media_type = dispatch::response_media_type(ingress, &reply, &encode_ctx);
                (reply, out, media_type)
            })
            .await
            .map_err(fail(Stage::Reply))?;
            if matches!(kind, RequestKind::Speech | RequestKind::Transcription) {
                rec.outcome().content_type = Some(media_type);
            }
            keep_and_answer(state, rec, reply, (out, price), carry, &served)
                .await
                .map_err(fail(Stage::Reply))
        }
    }
}

// Whether the route leads from the step at `at`, which calls `entry`, to a model that takes an effort
// Kaeso can't ask `entry` for yet. Only the providers of Converse have such models, so only their
// steps look further.
fn effort_later(
    state: &AppState,
    sh: &Shared<'_>,
    access: &Access<'_>,
    plan: &[route::Planned<'_>],
    at: usize,
    entry: &Entry,
) -> bool {
    let providers = &sh.models.providers;
    let converse = matches!(sh.kind, RequestKind::Generate | RequestKind::CountTokens)
        && providers
            .get(&entry.provider)
            .is_some_and(|p| p.dialects().contains(&DialectId::BedrockConverse));
    converse
        && route::effort_taken_later(plan, at, |model| {
            let entry = sh
                .models
                .catalogue
                .model(model)
                .filter(|e| access.allows(e.id))?;
            let entry = match answered_by(state, sh.models, access, entry) {
                Answered::Itself => entry,
                Answered::Replacement(replacement, _) => replacement,
                Answered::Refused(_) => return Some(EffortAt::LeftOut),
            };
            let eff = crate::services::catalogue::effective(state, entry, providers);
            Some(eff.map_or(EffortAt::LeftOut, |mut eff| {
                if let Some(native) = native_egress(&eff, sh.ingress, sh.kind) {
                    eff.dialect = native;
                }
                capability::effort_at(&eff, sh.ingress)
            }))
        })
}

// Whether a request that moves on to `from` reaches a model it can try now. It passes models
// as the route does: unknown ones and ones the caller may not use are passed, a held one is
// left by its exit for the reason it is held, and a held one without such an exit would be
// tried, so the request stops there.
#[allow(clippy::too_many_arguments)]
fn reaches_ready(
    free: &FreeModels<'_>,
    plan: &[route::Planned<'_>],
    from: usize,
    sh: &Shared<'_>,
    access: &Access<'_>,
    held: &cooldowns::Lookup,
    project: Uuid,
    now: OffsetDateTime,
) -> bool {
    let mut i = from;
    while let Some(p) = plan.get(i) {
        let Some(entry) = sh.models.catalogue.model(p.step.model) else {
            i += 1;
            continue;
        };
        if !access.allows(entry.id) {
            i += 1;
            continue;
        }
        let at = cooldowns::Step {
            project,
            provider: &entry.provider,
            model: entry.id,
        };
        match held.held(&at, now, || free.is(entry)) {
            None => return true,
            Some(h) => match p.next(h.reason) {
                Some(to) if to > i => i = to,
                _ => return false,
            },
        }
    }
    false
}

pub(super) async fn hold(
    state: &AppState,
    at: &cooldowns::Step<'_>,
    failure: &Failure,
    status: u16,
    free: impl FnOnce() -> bool,
) -> Option<(cooldowns::Reach, cooldowns::Held)> {
    let cause = match failure.stage {
        Stage::Upstream => cooldowns::Cause::Unreachable,
        Stage::KeyRefused => cooldowns::Cause::KeyRefused,
        Stage::Provider if failure.not_found_in_request => return None,
        Stage::Provider => cooldowns::Cause::Provider(&failure.err),
        Stage::PlanLimit => cooldowns::Cause::PlanLimit(&failure.err),
        _ => return None,
    };
    let (Some((reach, length)), Next::Fall(reason)) = (cooldowns::length(cause), classify(failure))
    else {
        return None;
    };
    let said = failure.logged();
    let now = state.clock.now();
    let (length, backoff_ms) = match cause {
        cooldowns::Cause::PlanLimit(err) => {
            state
                .cooldowns
                .plan_limit(&state.valkey, at, err, now)
                .await
        }
        _ => (length, None),
    };
    let credit = out_of_credit(failure);
    // A free model's own allowance says nothing about the provider's other models.
    let reach = if credit && free() {
        cooldowns::Reach::Model
    } else {
        reach
    };
    let held = cooldowns::Held {
        until: now + length,
        reason,
        status,
        error_kind: said.kind.as_str().to_owned(),
        error_message: said.message.clone(),
        backoff_ms,
        credit,
    };
    state
        .cooldowns
        .hold(&state.valkey, at, reach, held.clone(), now)
        .await;
    Some((reach, held))
}

// How long a hold keeps the step from being tried, as `Retry-After` tells an app: whole
// seconds, rounded up.
fn held_for(held: &cooldowns::Held, now: OffsetDateTime) -> Option<Duration> {
    let left = held.until - now;
    let secs = left.whole_seconds() + i64::from(left.subsec_nanoseconds() > 0);
    u64::try_from(secs)
        .ok()
        .filter(|s| *s > 0)
        .map(Duration::from_secs)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Next {
    Fall(RouteFailure),
    Stop,
}

// A provider's error as the attempt fails with it: an account's reached plan limit holds the
// whole account, an input its plan doesn't take needs an API key, any other error what its kind
// says.
fn provider_failed(
    account: Option<kaeso_core::provider::AccountSignIn>,
    provider: &kaeso_core::providers::ProviderRef,
    err: KppError,
) -> (Stage, KppError) {
    if let Some(limited) = super::accounts::plan_limit(account, &err) {
        return (Stage::PlanLimit, limited);
    }
    if let Some(product) = super::accounts::refused_input(account, &err) {
        let stage = Stage::NeedsApiKey {
            product,
            provider: provider.name().to_owned(),
            api: "support for this input",
        };
        return (stage, err);
    }
    (
        Stage::Provider,
        super::accounts::account_error(account, err),
    )
}

fn classify(f: &Failure) -> Next {
    match &f.stage {
        Stage::Setup
        | Stage::CustomProvidersOff
        | Stage::MissingCredential(_)
        | Stage::SignedOut(_)
        | Stage::NoApiAccess(_)
        | Stage::Credential
        | Stage::Upstream
        | Stage::KeyRefused
        | Stage::Retired(_)
        | Stage::Unserved(_) => Next::Fall(RouteFailure::Unavailable),
        Stage::Capability | Stage::NeedsApiKey { .. } => Next::Fall(RouteFailure::Unsupported),
        // Kaeso can't read the counters: every other step would be refused the same way.
        Stage::Limits if f.err.status == Some(503) => Next::Stop,
        Stage::Limits => Next::Fall(RouteFailure::Limited),
        Stage::Provider if f.not_found_in_request => Next::Fall(RouteFailure::Rejected),
        Stage::Provider => Next::Fall(provider_failure(&f.err)),
        Stage::PlanLimit => Next::Fall(RouteFailure::Limited),
        Stage::Caller
        | Stage::Request
        | Stage::Catalogue
        | Stage::UnknownModel(_)
        | Stage::AmbiguousModel(_)
        | Stage::UnreadableAlias
        | Stage::ModelAccess(_)
        | Stage::Reply
        | Stage::Guardrail
        | Stage::Shutdown
        // The app asked for no provider; another step would be refused the same way.
        | Stage::NotCached => Next::Stop,
    }
}

fn provider_failure(err: &KppError) -> RouteFailure {
    match err.kind {
        ErrorKind::RateLimited | ErrorKind::Billing => RouteFailure::Limited,
        ErrorKind::InvalidRequest
        | ErrorKind::ContextTooLong
        | ErrorKind::ContentFiltered
        | ErrorKind::RequestTooLarge
        | ErrorKind::Unsupported { .. } => RouteFailure::Rejected,
        _ => RouteFailure::Unavailable,
    }
}

fn removed_models(alias: &str) -> KppError {
    error(
        ErrorKind::NotFound,
        404,
        format!("The alias `{alias}` has no model left for this request; ask a project admin."),
    )
    .with_param("model")
}

async fn route(
    state: &AppState,
    rec: &mut Recording,
    sh: &Shared<'_>,
    alias: &Alias,
    req: Request,
) -> Result<Done, Failure> {
    let caller = sh.caller;
    let listed = header_list(sh.headers);
    let uses = route::features_of(&req);
    let unmeasured = route::Scores::default();
    let unlabelled = route::Labels::new();
    let before = route::Facts {
        alias: alias.id,
        request: rec.outcome().request_id.uuid(),
        caller: caller
            .key_id
            .or(caller.user_id)
            .or(caller.service_account_id),
        format: route::AppFormat::of(sh.ingress),
        headers: &listed,
        uses: &uses,
        input_tokens: estimate::tokens_of_bytes(
            u64::try_from(sh.request_bytes).unwrap_or(u64::MAX),
        ),
        scores: &unmeasured,
        labels: &unlabelled,
        key: caller.key_id.map(ApiKeyId::from_uuid),
        member: caller.user_id.map(UserId::from_uuid),
        service_account: caller.service_account_id.map(ServiceAccountId::from_uuid),
    };
    let asking = super::labels::Asking {
        state,
        caller,
        models: sh.models,
        request_id: rec.outcome().request_id,
        timeout: sh.timeout,
        content_off: content_off(sh.headers).unwrap_or(true),
        log_masks: rec.outcome().log_masks.clone(),
    };
    let pass = in_box(|| super::labels::label(&asking, alias, &req, before)).await;
    rec.waited = rec.waited.saturating_add(pass.waited);
    let facts = route::Facts {
        labels: &pass.labels,
        ..before
    };
    let catalogue = &sh.models.catalogue;
    let access = sh
        .models
        .access(caller.key_id, caller.user_id, caller.service_account_id);
    let compared =
        measurements::Compared::of(&state.valkey, caller.org_id, &alias.route, catalogue);
    // A route without a `best` step asks about the models this request can reach; one with
    // such a step reaches them in an order the numbers decide, so it asks about all.
    let unranked = match &compared {
        None => Some(alias.route.plan(&facts)),
        Some(_) => None,
    };
    let reached: Vec<CatalogueModelId> = match (&compared, &unranked) {
        (Some(c), _) => c.models().collect(),
        (None, Some(plan)) => plan.iter().map(|p| p.step.model).collect(),
        (None, None) => Vec::new(),
    };
    let app_req = Arc::new(req);
    // Counting tokens walks the whole request, megabytes from a coding agent: only a comparison
    // by cost needs it, and it runs off the runtime as a translation does.
    let input = match &compared {
        Some(c) if c.counts_input() => {
            let counted = app_req.clone();
            off_thread(sh.request_bytes, move || match counted.as_ref() {
                Request::Generate(g) => estimate::input_tokens(g),
                _ => None,
            })
            .await
            .ok()
            .flatten()
            .unwrap_or(facts.input_tokens)
        }
        _ => facts.input_tokens,
    };
    let ask = match app_req.as_ref() {
        Request::Generate(g) => measurements::Ask {
            input,
            cap: g.sampling.max_output_tokens.map(u64::from),
            streamed: uses.contains(&route::Feature::Streaming),
        },
        _ => measurements::Ask {
            input,
            ..measurements::Ask::default()
        },
    };
    let request_id = rec.outcome().request_id.to_string();
    let providers: Vec<(String, Uuid)> = reached
        .iter()
        .filter_map(|m| catalogue.model(*m))
        .map(|e| (e.provider.clone(), e.id))
        .collect();
    let steps: Vec<cooldowns::Step<'_>> = providers
        .iter()
        .map(|(provider, model)| cooldowns::Step {
            project: caller.project_id,
            provider,
            model: *model,
        })
        .collect();
    let measured = compared
        .as_ref()
        .map(measurements::Compared::keys)
        .unwrap_or_default();
    let stale = state.measurements.stale(&measured, state.clock.now());
    let (mut held_steps, read) = state
        .cooldowns
        .lookup_with(&state.valkey, &steps, &stale, state.clock.now())
        .await;
    let records = state
        .measurements
        .records(&measured, &stale, read, state.clock.now());
    let scores = compared.as_ref().map(|c| {
        c.scores(
            state,
            catalogue,
            &sh.models.providers,
            ask,
            records.as_deref(),
            state.clock.now(),
            &|m| access.allows(m.uuid()),
        )
    });
    let plan = match (unranked, &scores) {
        (Some(plan), _) => plan,
        (None, Some(scores)) => alias.route.plan(&route::Facts { scores, ..facts }),
        (None, None) => alias.route.plan(&facts),
    };
    let shows_cost = {
        let o = rec.outcome();
        o.chose.clear();
        o.sees_cost || o.source.from_console()
    };
    let free_models = FreeModels {
        state,
        providers: &sh.models.providers,
        known: std::sync::Mutex::default(),
    };
    let mut failed: Vec<FellBack> = Vec::new();
    let mut walked: Vec<Walked> = pass
        .classified
        .iter()
        .map(|c| Walked {
            path: c.path.clone(),
            model: c.model.clone(),
            tried: None,
            best: None,
            classified: Some(c.clone()),
        })
        .collect();
    rec.outcome().classified = pass.classified;
    let mut last: Option<Failure> = None;
    let mut refused = false;
    let mut i = 0;
    while let Some(planned) = plan.get(i) {
        for ranked in &planned.passed {
            let chose = chose(ranked, catalogue);
            walked.push(Walked {
                path: chose.path.clone(),
                model: None,
                tried: None,
                best: Some(if shows_cost {
                    chose.clone()
                } else {
                    chose.clone().without_costs()
                }),
                classified: None,
            });
            rec.outcome().chose.push(chose);
        }
        let step = planned.step;
        let Some(entry) = catalogue.model(step.model) else {
            walked.push(Walked {
                path: planned.path.clone(),
                model: None,
                tried: None,
                best: None,
                classified: None,
            });
            i += 1;
            continue;
        };
        if !access.allows(entry.id) {
            refused = true;
            walked.push(Walked {
                path: planned.path.clone(),
                model: None,
                tried: None,
                best: None,
                classified: None,
            });
            i += 1;
            continue;
        }
        let model = format!("{}/{}", entry.provider, entry.model_id);
        let provider_id = entry.provider.to_string();
        let at = cooldowns::Step {
            project: caller.project_id,
            provider: &provider_id,
            model: entry.id,
        };
        let now = state.clock.now();
        let free = || free_models.is(entry);
        if let Some(held) = held_steps.held(&at, now, free)
            && let Some(to) = planned.next(held.reason)
            && reaches_ready(
                &free_models,
                &plan,
                to,
                sh,
                &access,
                &held_steps,
                caller.project_id,
                now,
            )
        {
            tracing::debug!(alias = %alias.name, %model, reason = held.reason.as_str(), "an alias step failed moments ago; skipping it");
            metrics::counter!(crate::metrics::ALIAS_FALLBACKS, "provider" => crate::metrics::provider_label(&entry.provider), "reason" => held.reason.as_str())
                .increment(1);
            walked.push(Walked {
                path: planned.path.clone(),
                model: Some(model.clone()),
                tried: None,
                best: None,
                classified: None,
            });
            failed.push(FellBack {
                catalogue_model_id: entry.id,
                path: planned.path.clone(),
                model,
                status: held.status,
                error_kind: held.error_kind,
                error_message: held.error_message,
                duration_ms: 0,
                skipped: true,
                retried: false,
            });
            i = to;
            continue;
        }
        let began = Instant::now();
        let named = StepTry {
            path: &planned.path,
            model: &model,
            timeout: step.timeout_seconds,
            retries: step.retries.unwrap_or(sh.models.retries),
            effort_later: effort_later(state, sh, &access, &plan, i, entry),
        };
        let (tried, sent) =
            in_box(|| tries(state, rec, sh, entry, &app_req, named, &mut failed)).await;
        let ended = Instant::now();
        let took = u64::try_from(ended.duration_since(began).as_millis()).unwrap_or(u64::MAX);
        let mut failure = match tried {
            Ok(done) => {
                state
                    .cooldowns
                    .release(&state.valkey, &at, &held_steps, now, free)
                    .await;
                walked.push(Walked {
                    path: planned.path.clone(),
                    model: Some(model),
                    tried: Some(Tried {
                        status: done.status(),
                        duration_ms: None,
                        tries: sent,
                    }),
                    best: None,
                    classified: None,
                });
                return Ok(done.with_route(&walked));
            }
            Err(f) => {
                rec.attempt_failed(ended);
                f
            }
        };
        let status = failure.err.status.unwrap_or(500);
        walked.push(Walked {
            path: planned.path.clone(),
            model: Some(model.clone()),
            tried: Some(Tried {
                status,
                duration_ms: Some(took),
                tries: sent,
            }),
            best: None,
            classified: None,
        });
        if let Some((reach, held)) = hold(state, &at, &failure, status, free).await {
            if failure.stage == Stage::PlanLimit && failure.err.retry_after.is_none() {
                failure.err.retry_after = held_for(&held, state.clock.now());
            }
            held_steps.add(&at, reach, held);
        }
        let (why, next) = match classify(&failure) {
            Next::Fall(why) => (why.as_str(), planned.next(why)),
            Next::Stop => ("stop", None),
        };
        let Some(to) = next else {
            failure.served.route = walked;
            return Err(failure);
        };
        let said = failure.logged();
        tracing::info!(alias = %alias.name, %model, status, reason = why, error = %Said(&said.message), "an alias step failed; falling back");
        metrics::counter!(crate::metrics::ALIAS_FALLBACKS, "provider" => rec.outcome().provider.unwrap_or("unknown"), "reason" => why)
            .increment(1);
        failed.push(FellBack {
            catalogue_model_id: entry.id,
            path: planned.path.clone(),
            model,
            status,
            error_kind: said.kind.as_str().to_owned(),
            error_message: said.message.clone(),
            duration_ms: took,
            skipped: false,
            retried: false,
        });
        let held = std::mem::take(&mut rec.reservation);
        rec.admitted = false;
        state.limits.release(state, &held, &request_id).await;
        last = Some(failure);
        i = to;
    }
    match last {
        Some(mut failure) => {
            failed.pop();
            rec.outcome().fallbacks.clone_from(&failed);
            failure.served.route = walked;
            Err(failure)
        }
        // The name the app sent, never the alias's own: a key that may use none of its models
        // could otherwise learn an alias's name from a display name such as `Opus 5.5`.
        None if refused => {
            let asked = rec
                .outcome()
                .requested_model
                .clone()
                .unwrap_or_else(|| alias.name.clone());
            let mut f = Failure::new(no_such_model(&asked), Stage::ModelAccess(asked));
            f.served.route = walked;
            Err(f)
        }
        None => {
            let mut f = Failure::new(
                removed_models(&alias.name),
                Stage::UnknownModel(alias.name.clone()),
            );
            f.served.route = walked;
            Err(f)
        }
    }
}

// What a `best` step chose, naming only the models the caller may use.
pub(super) fn chose(
    ranked: &route::Ranked,
    catalogue: &kaeso_core::catalogue::resolve::Catalogue,
) -> Chose {
    Chose {
        path: ranked.path.clone(),
        by: ranked.by,
        branch: ranked
            .ranking
            .order
            .first()
            .and_then(|b| u32::try_from(*b).ok())
            .unwrap_or(0),
        explored: ranked.ranking.explored,
        branches: ranked
            .ranking
            .candidates
            .iter()
            .map(|c| ChoseBranch {
                model: c
                    .model
                    .filter(|_| c.usable)
                    .and_then(|m| catalogue.model(m))
                    .map(|e| format!("{}/{}", e.provider, e.model_id)),
                value: c.value,
                samples: c.samples,
            })
            .collect(),
    }
}

impl Done {
    fn status(&self) -> u16 {
        match self {
            Done::Complete(_, status, _) => *status,
            Done::Streaming(resp) => resp.status().as_u16(),
            Done::Refused(f) => f.err.status.unwrap_or(502),
        }
    }

    fn with_route(self, walked: &[Walked]) -> Done {
        match self {
            Done::Complete(mut resp, status, price) => {
                stamp_route(&mut resp, walked);
                Done::Complete(resp, status, price)
            }
            Done::Streaming(mut resp) => {
                stamp_route(&mut resp, walked);
                Done::Streaming(resp)
            }
            Done::Refused(mut f) => {
                f.served.route = walked.to_vec();
                Done::Refused(f)
            }
        }
    }
}

async fn reply_with(
    state: &AppState,
    rec: &mut Recording,
    reply: Reply,
    out: Result<Vec<u8>, KppError>,
    counter: InputCounter,
    carry: Option<continuity::Carry>,
    served: &Served,
) -> Result<Done, KppError> {
    record_usage(rec, &reply, counter).await;
    keep_and_answer(state, rec, reply, (out, None), carry, served).await
}

async fn keep_and_answer(
    state: &AppState,
    rec: &mut Recording,
    reply: Reply,
    (out, price): (Result<Vec<u8>, KppError>, Option<Price>),
    carry: Option<continuity::Carry>,
    served: &Served,
) -> Result<Done, KppError> {
    let out = out?;
    if let Some(slot) = rec.keep_in_cache.take() {
        let o = rec.outcome();
        let stored = response_cache::Stored {
            reply: reply.clone(),
            usage: o.usage.clone().unwrap_or_default(),
            usage_estimated: o.usage_estimated,
            stored_at_ms: response_cache::unix_ms(state.clock.now()),
        };
        response_cache::put(state, slot, stored);
    }
    let done = answer_with(state, rec, reply, out, carry, served).await?;
    Ok(match done {
        Done::Complete(resp, status, _) => Done::Complete(resp, status, price),
        done => done,
    })
}

async fn answer_with(
    state: &AppState,
    rec: &mut Recording,
    reply: Reply,
    out: Vec<u8>,
    carry: Option<continuity::Carry>,
    served: &Served,
) -> Result<Done, KppError> {
    if let Some(c) = carry
        && let Reply::Generate(r) = &reply
    {
        continuity::keep(state, c.key_id, &c.of_reply(&r.blocks)).await;
    }
    let reply_kind = reply.kind();
    // Speech is audio and a transcript may be plain text or events: the app's codec names the
    // media type of what it wrote.
    let media_type = rec.outcome().content_type.take();
    match reply {
        Reply::Generate(r) => {
            rec.outcome().tool_calls = tool_calls_in(&r);
            if rec.outcome().watch_session {
                rec.outcome().agent_signals.said =
                    Some(kaeso_core::agent_protection::reply_fingerprint(&r.blocks));
            }
            rec.outcome().reply = Some(r);
        }
        Reply::Image(_)
        | Reply::Speech(_)
        | Reply::Transcription(_)
        | Reply::Decide(_)
        | Reply::Rerank(_)
            if rec.outcome().content_kept =>
        {
            rec.outcome().media_reply = Some(reply);
        }
        _ => {}
    }
    // An image stream the provider answered whole is written as its finished events.
    let events = matches!(reply_kind, RequestKind::Image) && rec.outcome().stream;
    let mut resp = Response::new(Body::from(out));
    let h = resp.headers_mut();
    if let Some(media_type) = media_type.and_then(|m| HeaderValue::from_str(&m).ok()) {
        h.insert(header::CONTENT_TYPE, media_type);
        if rec.outcome().stream {
            h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
        }
    } else if events {
        h.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("text/event-stream; charset=utf-8"),
        );
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    } else {
        h.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        );
    }
    if let Some(v) = rec.outcome().response_cache {
        h.insert(response_cache::HEADER, v.header());
    }
    stamp(&mut resp, served);
    Ok(Done::Complete(resp, StatusCode::OK.as_u16(), None))
}

enum Consulted {
    Skip,
    Store(response_cache::Slot),
    Hit(Box<response_cache::Stored>),
    /// `only-if-cached` and no stored reply answers: the provider isn't called.
    NotCached,
}

async fn consult_cache(
    state: &AppState,
    rec: &mut Recording,
    headers: &HeaderMap,
    (request, active): (response_cache::Request<'_>, Option<response_cache::Active>),
    stream: bool,
) -> Consulted {
    let directive = response_cache::directive(headers);
    let skip = if directive.only_if_cached {
        Consulted::NotCached
    } else {
        Consulted::Skip
    };
    let Some(active) = active else {
        return skip;
    };
    let decided = |rec: &mut Recording, v: Verdict| {
        rec.outcome().response_cache = Some(v);
        response_cache::count_lookup(v);
    };
    if !response_cache::cacheable(request.kind, stream) || !directive.write && !directive.read {
        decided(rec, Verdict::Bypass);
        return skip;
    }
    let slot = in_place(request.encoded.body.len(), || {
        response_cache::slot(state, active, &request)
    });
    if directive.read
        && let Some(stored) = response_cache::get(state, &slot).await
        && directive.takes(stored.age(state.clock.now()))
    {
        decided(rec, Verdict::Hit);
        return Consulted::Hit(Box::new(stored));
    }
    // A reply older than `max-age` is a miss too, and the new one replaces it.
    decided(rec, Verdict::Miss);
    if directive.only_if_cached {
        Consulted::NotCached
    } else if directive.write {
        Consulted::Store(slot)
    } else {
        Consulted::Skip
    }
}

fn not_cached() -> KppError {
    error(
        ErrorKind::Timeout,
        504,
        "No cached reply answers this request, and `only-if-cached` keeps it from the provider.",
    )
}

async fn replay(
    state: &AppState,
    rec: &mut Recording,
    stored: response_cache::Stored,
    encode_ctx: &EncodeCtx,
    carry: Option<continuity::Carry>,
    served: &Served,
) -> Result<Done, KppError> {
    let age = stored.age(state.clock.now());
    let out = dispatch::encode_response(rec.outcome().ingress, &stored.reply, encode_ctx)?;
    let overhead = rec.own_time(Instant::now());
    let o = rec.outcome();
    o.usage = Some(stored.usage);
    o.usage_estimated = stored.usage_estimated;
    o.overhead = Some(overhead);
    o.response_model = match &stored.reply {
        Reply::Generate(r) => Some(r.model.clone()),
        Reply::Embed(e) => Some(e.model.clone()),
        Reply::Decide(d) => Some(d.model.clone()),
        Reply::Rerank(r) => Some(r.model.clone()),
        _ => None,
    };
    let mut done = answer_with(state, rec, stored.reply, out, carry, served).await?;
    if let Done::Complete(resp, ..) = &mut done {
        resp.headers_mut()
            .insert(header::AGE, HeaderValue::from(age.as_secs()));
    }
    Ok(done)
}

// The headers of a streamed reply, all known once the provider has accepted the request.
fn stream_head(rec: &mut Recording, media_type: &str, served: &Served) -> Response {
    let timing = rec.timing();
    let o = rec.outcome();
    let checked = crate::services::guardrails::header_value(&o.guardrails);
    let mut resp = Response::new(axum::body::Body::empty());
    let h = resp.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(media_type)
            .unwrap_or_else(|_| HeaderValue::from_static("text/event-stream; charset=utf-8")),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    h.insert("x-accel-buffering", HeaderValue::from_static("no"));
    h.insert(TIMING_HEADER, timing);
    if let Some(v) = o.response_cache {
        h.insert(response_cache::HEADER, v.header());
    }
    if let Some(v) = checked {
        h.insert(crate::services::guardrails::HEADER, v);
    }
    stamp(&mut resp, served);
    resp
}

fn provider_error(
    provider: &ProviderRef,
    dialect: DialectId,
    status: u16,
    headers: &HeaderList,
    body: &[u8],
    ctx: &EgressCtx,
) -> KppError {
    without_key_fragments(declared_key_refusal(
        provider,
        dispatch::decode_provider_error(dialect, status, headers, body, ctx),
    ))
}

fn decode_reply(
    dialect: DialectId,
    status: u16,
    headers: &HeaderList,
    body: &[u8],
    ctx: &EgressCtx,
) -> Result<Reply, KppError> {
    dispatch::decode_response(dialect, status, headers, body, ctx).map_err(without_key_fragments)
}

pub(crate) fn without_key_fragments(mut err: KppError) -> KppError {
    redact_key_fragments(&mut err);
    err
}

pub(crate) fn redact_key_fragments(err: &mut KppError) {
    err.message = kaeso_core::secret::redact_tokens(&err.message);
    if let Some(raw) = err.raw.as_mut() {
        kaeso_core::secret::redact_json(raw);
    }
}

pub(crate) fn declared_key_refusal(provider: &ProviderRef, mut err: KppError) -> KppError {
    if err.kind != ErrorKind::Authentication && provider.refuses_key(&err.message) {
        err.kind = ErrorKind::Authentication;
    } else if matches!(
        err.kind,
        ErrorKind::PermissionDenied | ErrorKind::Authentication
    ) && provider.withholds_model(&err.message)
    {
        err.kind = ErrorKind::NotFound;
        err.status = Some(404);
    } else if err.kind == ErrorKind::InvalidRequest && provider.exceeds_context(&err.message) {
        err.kind = ErrorKind::ContextTooLong;
    }
    err
}

async fn record_usage(rec: &mut Recording, reply: &Reply, counter: InputCounter) {
    record_reply(rec, reply, counter).await;
    rec.note_answering();
}

async fn record_reply(rec: &mut Recording, reply: &Reply, counter: InputCounter) {
    rec.outcome().answered = true;
    if let (Reply::Generate(r), Some(kept)) = (reply, rec.kept.as_mut()) {
        kept.response_id = Some(r.id.clone());
    }
    let (usage, model) = match reply {
        Reply::Generate(r) => (&r.usage, &r.model),
        Reply::Embed(e) => (&e.usage, &e.model),
        Reply::Decide(d) => (&d.usage, &d.model),
        Reply::Rerank(r) => {
            if let Some(media) = rec.outcome().media.as_mut() {
                super::media::add_rerank(media, r);
            }
            (&r.usage, &r.model)
        }
        // Speech and transcripts are billed by characters, duration or the tokens reported.
        Reply::Speech(r) => {
            let o = rec.outcome();
            o.usage = Some(r.usage.clone());
            o.response_model = Some(r.model.clone());
            if let Some(media) = o.media.as_mut() {
                super::media::add_speech(media, r);
            }
            return;
        }
        Reply::Transcription(r) => {
            let o = rec.outcome();
            o.usage = Some(r.usage.clone());
            o.response_model = Some(r.model.clone());
            if let Some(media) = o.media.as_mut() {
                super::media::add_transcript(media, r);
            }
            return;
        }
        // Providers that bill per image report no tokens, so there is nothing to estimate.
        Reply::Image(i) => {
            let o = rec.outcome();
            o.usage = Some(i.usage.clone());
            o.response_model = Some(i.model.clone());
            if let Some(media) = o.media.as_mut() {
                super::media::add_reply(media, i);
            }
            return;
        }
        _ => return,
    };
    let o = rec.outcome();
    o.usage = Some(usage.clone());
    o.response_model = Some(model.clone());
    if usage.raw.is_some() {
        return;
    }
    let mut tally = Tally::new();
    if let Reply::Generate(r) = reply {
        tally.feed_blocks(&r.blocks);
    }
    let input = if usage.total_input_tokens() == 0 {
        Some(in_box(|| counter.count()).await.tokens())
    } else {
        None
    };
    let o = rec.outcome();
    o.usage = Some(estimate::complete(usage, &tally, input));
    o.usage_estimated = true;
    count_estimate(EstimateReason::Unreported, o.provider.unwrap_or_default());
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ModelFlags {
    pub(super) adaptive_thinking: Option<bool>,
    pub(super) thinking_binding: Option<bool>,
    pub(super) reasoning: Option<bool>,
    pub(super) xhigh_effort: bool,
}

impl ModelFlags {
    pub(super) fn of(plan: &kaeso_core::catalogue::capability::Plan) -> Self {
        ModelFlags {
            adaptive_thinking: plan.adaptive_thinking,
            thinking_binding: plan.thinking_binding,
            reasoning: plan.reasoning,
            xhigh_effort: plan.xhigh_effort,
        }
    }
}

pub(super) fn egress_ctx(
    app_req: &Request,
    provider: &ProviderRef,
    dialect: DialectId,
    model: &str,
    flags: ModelFlags,
) -> EgressCtx {
    let mut ctx = EgressCtx::new(app_req)
        .with_provider(provider.id())
        .with_chat_profile(provider.chat())
        .with_responses_profile(provider.responses())
        .with_messages_profile(provider.messages())
        .with_gemini_profile(provider.gemini())
        .with_embeddings_profile(provider.embeddings_profile());
    // A key's account scope, applied later, takes the place of this root.
    if let Some(root) = provider.api_root_for(dialect) {
        ctx = ctx.with_api_root(root);
    }
    if let Some(images) = provider.images(model) {
        ctx = ctx.with_images_profile(images.profile);
    }
    if let Some(speech) = provider.speech(model) {
        ctx = ctx.with_speech_profile(speech.profile);
    }
    if let Some(transcriptions) = provider.transcriptions(model) {
        ctx = ctx.with_transcriptions_profile(transcriptions.profile);
    }
    if let Some(decisions) = provider.decisions(model) {
        ctx = ctx
            .with_system_one_profile(decisions.system_one)
            .with_decisions_profile(decisions.openai);
        if let Some(path) = provider
            .decisions_path()
            .filter(|_| app_req.kind() == RequestKind::Decide)
        {
            ctx = ctx.with_base_path(path);
        }
    }
    if let Some(a) = flags.adaptive_thinking {
        ctx = ctx.with_adaptive_thinking(a);
    }
    if let Some(b) = flags.thinking_binding {
        ctx = ctx.with_thinking_binding(b);
    }
    if let Some(r) = flags.reasoning {
        ctx = ctx.with_reasoning(r);
    }
    ctx.with_xhigh_effort(flags.xhigh_effort)
}

// An account's token is valid only at its own API host; the input count goes to the
// provider's configured base URL, so no account request may reach it.
fn counted_at_provider(
    account: Option<kaeso_core::provider::AccountSignIn>,
    provider: &ProviderRef,
    dialect: DialectId,
) -> bool {
    account.is_none() && provider.count_tokens_for(dialect) == Some(dialect)
}

fn tool_calls_in(r: &kaeso_kpp::Response) -> u32 {
    let n = r
        .blocks
        .iter()
        .filter(|b| matches!(b, kaeso_kpp::Block::ToolCall(_)))
        .count();
    u32::try_from(n).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_signed_in_accounts_plan_limit_is_no_empty_balance() {
        let refused = |account| Failure {
            account,
            ..Failure::new(KppError::new(ErrorKind::Billing, "limit"), Stage::Provider)
        };
        assert!(out_of_credit(&refused(false)));
        assert!(!out_of_credit(&refused(true)));
    }

    #[test]
    fn no_account_request_is_counted_at_the_providers_base_url() {
        let openai = ProviderRef::from(kaeso_core::provider::provider("openai").unwrap());
        let grok = kaeso_core::provider::provider("xai")
            .and_then(|p| p.account)
            .unwrap();
        let counted =
            |account| super::counted_at_provider(account, &openai, DialectId::OpenAiResponses);
        assert!(counted(None));
        assert!(!counted(Some(grok)));
        assert!(!counted(openai.account()));
    }

    use super::*;

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn large_work_in_place_runs_beside_the_other_tasks_of_its_worker() {
        let other = tokio::spawn(async { 7 });
        let done = in_place(OFF_THREAD_BYTES, || {
            std::thread::sleep(std::time::Duration::from_millis(50));
            1
        });
        assert_eq!(done + other.await.unwrap(), 8);
        assert_eq!(in_place(OFF_THREAD_BYTES - 1, || 2), 2);
    }

    #[tokio::test]
    async fn work_in_place_runs_inline_without_other_workers() {
        assert_eq!(in_place(usize::MAX, || 3), 3);
    }

    #[test]
    fn the_providers_profiles_and_plan_reach_the_egress_context() {
        let req = Request::Generate(kaeso_kpp::GenerateRequest::new("m"));
        for id in ["openai", "xai", "mistral", "minimax", "google"] {
            let p = ProviderRef::from(kaeso_core::provider::provider(id).unwrap());
            let flags = ModelFlags {
                adaptive_thinking: Some(true),
                thinking_binding: Some(false),
                reasoning: Some(false),
                xhigh_effort: true,
            };
            let ctx = egress_ctx(&req, &p, p.generation(), "m", flags);
            assert_eq!(ctx.provider.as_deref(), Some(id));
            assert_eq!(ctx.chat_profile, p.chat(), "{id}");
            assert_eq!(ctx.responses_profile, p.responses(), "{id}");
            assert_eq!(ctx.messages_profile, p.messages(), "{id}");
            assert_eq!(ctx.gemini_profile, p.gemini(), "{id}");
            assert_eq!(
                (ctx.adaptive_thinking, ctx.thinking_binding, ctx.reasoning),
                (Some(true), Some(false), Some(false))
            );
            assert!(ctx.xhigh_effort, "{id}");
        }
        let xai = ProviderRef::from(kaeso_core::provider::provider("xai").unwrap());
        assert_eq!(
            egress_ctx(&req, &xai, xai.generation(), "m", ModelFlags::default())
                .responses_profile
                .web_search,
            kaeso_codecs::openai_responses::WebSearchTool::Xai
        );
    }

    #[test]
    fn a_custom_providers_decisions_path_reaches_only_its_decision_requests() {
        use kaeso_core::providers::{
            CustomAuth, CustomProvider, DecisionsApi, DecisionsFormat, Draft, ImagePlacement,
            MediaApi,
        };
        let custom = ProviderRef::Custom(Arc::new(
            CustomProvider::new(Draft {
                uuid: uuid::Uuid::now_v7(),
                id: kaeso_core::provider::ProviderId::parse("liquid").unwrap(),
                name: "Liquid".into(),
                base_url: "https://api.liquid.example".into(),
                auth: CustomAuth::Bearer,
                generation: DialectId::OpenAiChat,
                embeddings: None,
                count_tokens: None,
                more_formats: Vec::new(),
                server: None,
                media: vec![MediaApi::Decisions],
                decisions: Some(DecisionsApi {
                    format: DecisionsFormat::SystemOne,
                    path: "/decisions/v1/systemone".into(),
                    media: Some(ImagePlacement::Root),
                }),
            })
            .unwrap(),
        ));
        let decide = Request::Decide(kaeso_kpp::DecideRequest::new(
            "d1",
            kaeso_kpp::DecisionInput::Text("a cat".into()),
        ));
        let ctx = egress_ctx(
            &decide,
            &custom,
            custom.generation(),
            "d1",
            ModelFlags::default(),
        );
        assert_eq!(ctx.base_path.as_deref(), Some("/decisions/v1/systemone"));
        assert_eq!(
            ctx.system_one_profile.media,
            kaeso_codecs::system_one::MediaPlacement::Root
        );
        let chat = Request::Generate(kaeso_kpp::GenerateRequest::new("d1"));
        assert_eq!(
            egress_ctx(
                &chat,
                &custom,
                custom.generation(),
                "d1",
                ModelFlags::default()
            )
            .base_path,
            None
        );
        let openai = ProviderRef::from(kaeso_core::provider::provider("openai").unwrap());
        assert_eq!(
            egress_ctx(
                &decide,
                &openai,
                openai.generation(),
                "gpt-6-luna",
                ModelFlags::default()
            )
            .base_path,
            None
        );
    }

    #[test]
    fn kaesos_own_limit_refusals_never_read_as_the_providers_error() {
        let refusal = |status: u16| super::super::hooks::Refusal {
            status,
            message: "m".into(),
            retry_after: Some(Duration::from_secs(5)),
            retry: None,
            param: None,
            left: None,
        };
        let down = limited(refusal(503));
        assert_eq!(
            (down.kind.clone(), down.status, down.retry_after),
            (
                ErrorKind::Overloaded,
                Some(503),
                Some(Duration::from_secs(5))
            )
        );
        assert_eq!(
            dispatch::encode_error(DialectId::OpenAiChat, &down).status,
            503
        );
        assert_eq!(limited(refusal(403)).kind, ErrorKind::PermissionDenied);
        assert_eq!(limited(refusal(429)).kind, ErrorKind::RateLimited);
        assert_eq!(limited(refusal(429)).retry, None);
        let used_up = limited(super::super::hooks::Refusal {
            retry: Some(kaeso_kpp::Retry::AfterReset),
            ..refusal(429)
        });
        assert_eq!(used_up.retry, Some(kaeso_kpp::Retry::AfterReset));
        assert_eq!(used_up.retry_after, Some(Duration::from_secs(5)));
    }

    #[test]
    fn a_provider_errors_upstream_reason_reaches_its_message_without_key_fragments() {
        let openrouter = ProviderRef::from(kaeso_core::provider::provider("openrouter").unwrap());
        let body = br#"{"error": {"message": "Provider returned error", "code": 429, "metadata": {"raw": "Rate limit reached for key sk-proj-Ab1xYz789 in organization org-AbCdEf123456."}}}"#;
        let req = Request::Generate(kaeso_kpp::GenerateRequest::new("m"));
        let ctx = EgressCtx::new(&req).with_chat_profile(openrouter.chat());
        let err = provider_error(
            &openrouter,
            DialectId::OpenAiChat,
            429,
            &HeaderList::new(),
            body,
            &ctx,
        );
        assert_eq!(err.kind, ErrorKind::RateLimited);
        assert_eq!(
            err.message,
            "Provider returned error: Rate limit reached for key sk-[redacted] in organization org-[redacted]."
        );

        let in_a_reply =
            decode_reply(DialectId::OpenAiChat, 200, &HeaderList::new(), body, &ctx).unwrap_err();
        assert_eq!(in_a_reply.message, err.message);
    }

    #[test]
    fn a_same_format_error_body_reaches_every_app_without_key_fragments_or_account_ids() {
        let cases: [(&str, DialectId, &[u8]); 3] = [
            (
                "openrouter",
                DialectId::OpenAiChat,
                br#"{"error": {"message": "Provider returned error", "code": 429, "metadata": {"raw": "Rate limit reached for key sk-proj-Ab1xYz789 in organization org-AbCdEf123456."}}, "user_id": "user_2xQ9mLp7Vt4Kd8Rf"}"#,
            ),
            (
                "openai",
                DialectId::OpenAiResponses,
                br#"{"error": {"message": "Rate limit reached in organization org-AbCdEf123456 for key sk-proj-Ab1xYz789.", "type": "requests", "param": null, "code": "rate_limit_exceeded"}}"#,
            ),
            (
                "anthropic",
                DialectId::AnthropicMessages,
                br#"{"type": "error", "error": {"type": "rate_limit_error", "message": "This request would exceed your organization's rate limit (org: 0d5b7a5e-1c2f-4a59-9a8e-3f1d2c4b5a6e, model: claude-opus-5-5)."}, "request_id": "req_011CXyZ"}"#,
            ),
        ];
        for (provider, dialect, body) in cases {
            let p = ProviderRef::from(kaeso_core::provider::provider(provider).unwrap());
            let req = Request::Generate(kaeso_kpp::GenerateRequest::new("m"));
            let ctx = EgressCtx::new(&req).with_chat_profile(p.chat());
            let err = provider_error(&p, dialect, 429, &HeaderList::new(), body, &ctx);
            for app in [
                DialectId::OpenAiChat,
                DialectId::OpenAiResponses,
                DialectId::AnthropicMessages,
            ] {
                let sent = dispatch::encode_error(app, &err).body;
                let text = String::from_utf8_lossy(&sent);
                for secret in ["Ab1xYz789", "AbCdEf123456", "2xQ9mLp7", "0d5b7a5e"] {
                    assert!(!text.contains(secret), "{provider} to {app}: {text}");
                }
                assert!(text.contains("[redacted]"), "{provider} to {app}: {text}");
            }
        }
    }

    #[test]
    fn a_custom_providers_reply_with_several_choices_keeps_its_message() {
        use kaeso_core::providers::{CustomAuth, CustomProvider, Draft};
        let custom = ProviderRef::Custom(Arc::new(
            CustomProvider::new(Draft {
                uuid: uuid::Uuid::now_v7(),
                id: kaeso_core::provider::ProviderId::parse("several").unwrap(),
                name: "Several".into(),
                base_url: "https://api.several.example".into(),
                auth: CustomAuth::Bearer,
                generation: DialectId::OpenAiChat,
                embeddings: None,
                count_tokens: None,
                more_formats: Vec::new(),
                server: None,
                media: Vec::new(),
                decisions: None,
            })
            .unwrap(),
        ));
        let read = |body: &[u8]| {
            let ctx = kaeso_codecs::EgressCtx::for_kind(
                kaeso_kpp::RequestKind::Generate,
                kaeso_kpp::StreamMode::Off,
            );
            let err = dispatch::decode_response(
                DialectId::OpenAiChat,
                200,
                &kaeso_codecs::HeaderList::new(),
                body,
                &ctx,
            )
            .unwrap_err();
            unreadable(err, &custom, DialectId::OpenAiChat)
        };
        let two = br#"{"id":"c","object":"chat.completion","created":1,"model":"m","choices":[
            {"index":0,"message":{"role":"assistant","content":"a"},"finish_reason":"stop"},
            {"index":1,"message":{"role":"assistant","content":"b"},"finish_reason":"stop"}]}"#;
        let err = read(two);
        assert_eq!(
            err.message,
            "The provider returned several choices for one request; Kaeso carries one."
        );
        assert_eq!(err.status, Some(502));
        assert!(
            read(b"not json").message.ends_with("check its API format."),
            "a body the format can't read still says so"
        );
    }

    #[test]
    fn only_a_dropped_connection_or_a_provider_that_failed_for_a_moment_is_tried_again() {
        let failure = |stage: Stage, kind: ErrorKind, status: u16, dropped: bool| Failure {
            dropped,
            ..Failure::new(error(kind, status, "failed"), stage)
        };
        let jittered = |f: &Failure| {
            let wait = retry_wait(f).expect("tried again");
            assert!(
                (RETRY_WAIT_LEAST..=RETRY_WAIT_MOST).contains(&wait),
                "{wait:?}"
            );
        };
        jittered(&failure(
            Stage::Upstream,
            ErrorKind::ProviderError,
            502,
            true,
        ));
        jittered(&failure(Stage::Provider, ErrorKind::Overloaded, 529, false));
        jittered(&failure(
            Stage::Provider,
            ErrorKind::ProviderError,
            500,
            false,
        ));
        for f in [
            // An address the install refuses, or a reply too large to take.
            failure(Stage::Upstream, ErrorKind::ProviderError, 502, false),
            // The provider may still be working on it, and bill it.
            failure(Stage::Upstream, ErrorKind::Timeout, 504, false),
            failure(Stage::Provider, ErrorKind::Timeout, 504, false),
            failure(Stage::Provider, ErrorKind::RateLimited, 429, false),
            failure(Stage::Provider, ErrorKind::InvalidRequest, 400, false),
            failure(Stage::KeyRefused, ErrorKind::Authentication, 401, false),
            failure(Stage::Limits, ErrorKind::RateLimited, 429, false),
            failure(Stage::Reply, ErrorKind::ProviderError, 502, true),
            // A reply with several choices, which a second try would only bill again.
            Failure::new(
                error(ErrorKind::ProviderError, 502, "several")
                    .with_retry(kaeso_kpp::Retry::Futile),
                Stage::Provider,
            ),
        ] {
            assert_eq!(retry_wait(&f), None, "{:?} {:?}", f.stage, f.err.kind);
        }
        let after = |secs: u64| {
            let mut f = failure(Stage::Provider, ErrorKind::Overloaded, 503, false);
            f.err.retry_after = Some(Duration::from_secs(secs));
            retry_wait(&f)
        };
        assert_eq!(after(3), Some(Duration::from_secs(3)));
        assert_eq!(after(5), Some(Duration::from_secs(5)));
        assert_eq!(after(6), None, "a longer wait ends the tries");
    }
}
