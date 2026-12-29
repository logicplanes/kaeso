use std::net::IpAddr;
use std::time::Duration;

use bytes::Bytes;
use futures::future::BoxFuture;
use kaeso_core::catalogue::Fields;
use kaeso_core::cost::Unpriced;
use kaeso_core::id::RequestId;
use kaeso_core::limits::WorstCase;
use kaeso_kpp::{DialectId, RequestKind, Response, Usage};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::state::AppState;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caller {
    pub org_id: Uuid,
    pub project_id: Uuid,
    pub key_id: Option<Uuid>,
    pub user_id: Option<Uuid>,
    pub service_account_id: Option<Uuid>,
}

/// Which step of a video job an outcome records: the request that started it, the job's end,
/// when its videos are billed, or the end Kaeso gave a job that never ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VideoCall {
    Create,
    Remix,
    Completed,
    Expired(GaveUp),
}

/// Which step of an image generation an outcome records: the request that started it, its end,
/// when its image is billed, or the end Kaeso gave a generation that never ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenerationCall {
    Create,
    Completed,
    Expired(GaveUp),
}

/// What Kaeso last heard of a job it stopped waiting for a day after it started: its provider
/// still said it was running, so it made and billed nothing; or the provider couldn't be asked,
/// so what it billed is unknown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GaveUp {
    StillRunning,
    Unasked,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Source {
    #[default]
    Api,
    Playground,
    /// A call of an eval run, made as the member who started it.
    Eval,
    /// A request a source reported; Kaeso never made it and can't refuse it.
    Observed,
    /// A decision model's call that labels a request for its alias's `classify` step.
    Route,
}

impl Source {
    pub const fn as_str(self) -> &'static str {
        match self {
            Source::Api => "api",
            Source::Playground => "playground",
            Source::Eval => "eval",
            Source::Observed => "observed",
            Source::Route => "route",
        }
    }

    /// Made by the console for a member, not by an app with a key: its replies carry their cost.
    pub const fn from_console(self) -> bool {
        matches!(self, Source::Playground | Source::Eval)
    }
}

#[derive(Clone, Debug)]
pub struct Admission {
    pub request_id: RequestId,
    pub caller: Caller,
    pub catalogue_model_id: Uuid,
    // The provider's model the entry calls, which an organization's limit names.
    pub model_id: String,
    // Further models the request names, by catalogue id and the provider's model: a limit that
    // counts one of them counts the request.
    pub further: Vec<(Uuid, String)>,
    pub provider: Serving,
    pub kind: RequestKind,
    pub at: OffsetDateTime,
    pub timeout: Duration,
    pub worst: WorstCase,
    // Whether spend budgets can bound the request apart from its tokens: audio billed by a
    // length Kaeso can't measure leaves spend unbounded, while its tokens stay bounded.
    pub spend_bounded: bool,
    pub unpriced: Option<Unpriced>,
    // A transcription, a translation or a voice change is billed by the audio it sends, so a
    // refusal asks for shorter audio rather than fewer output tokens.
    pub sends_audio: bool,
    // A web search the provider runs sets most of what a request may spend.
    pub runs_searches: bool,
    /// The agent session the request counts in for limits of each session.
    pub session: Option<kaeso_core::limits::SessionKey>,
}

/// The provider an attempt goes to: its id, which limits name, and its name, which a refusal
/// shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Serving {
    pub id: String,
    pub name: String,
}

impl Serving {
    pub fn of(p: &kaeso_core::providers::ProviderRef) -> Serving {
        Serving {
            id: p.id().to_owned(),
            name: p.name().to_owned(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reservation {
    pub(crate) holds: Vec<String>,
    pub(crate) ttl: i64,
    /// How much of each enforced limit was left when the request was admitted.
    pub(crate) left: Vec<Left>,
    /// The session whose limits admitted the request, which its charge counts in too.
    pub(crate) session: Option<kaeso_core::limits::SessionKey>,
    /// For a request that names several models: those of `holds` that only limits on its further
    /// ones made.
    pub(crate) beside: Option<Vec<String>>,
}

/// How much of one enforced limit an app has left, for the `kaeso-limits` reply header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Left {
    /// `<level>.<kind>.<period>`, such as `key.requests.minute`.
    pub name: String,
    /// The limit names models.
    pub model: bool,
    /// The limit names providers.
    pub provider: bool,
    /// The amounts are nano-USD, written as USD; else whole requests or tokens.
    pub spend: bool,
    pub limit: i64,
    /// Before this request, except that a request rate already counts it.
    pub remaining: i64,
    /// Seconds until the rate window or the budget's period frees it; none for a total.
    pub reset: Option<i64>,
    pub counts: Counts,
    pub budget: bool,
    /// Its window in minutes, a month as 30 days and a rolling window as its length; none for a
    /// total budget.
    pub window_minutes: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Counts {
    Requests,
    Tokens(kaeso_core::limits::Measure),
    Spend,
    ToolCalls,
    /// A session's time, which no format's header carries.
    Seconds,
}

impl Reservation {
    pub fn is_held(&self) -> bool {
        !self.holds.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub status: u16,
    pub message: String,
    pub retry_after: Option<Duration>,
    /// Whether sending the request again can pass: not before a used-up budget resets, and
    /// never for a request larger than what a limit lets through.
    pub retry: Option<kaeso_kpp::Retry>,
    pub param: Option<&'static str>,
    /// The limit that refused the request, with nothing left.
    pub left: Option<Left>,
}

pub trait Limits: Send + Sync + std::fmt::Debug {
    // Whether a request still needs admission when none of its project's limits, as loaded at its
    // start, counts it: a limiter that keeps limits of its own, as a test's may, needs it.
    fn admits_unlimited(&self) -> bool {
        true
    }

    fn admit<'a>(
        &'a self,
        state: &'a AppState,
        a: &'a Admission,
    ) -> BoxFuture<'a, Result<Reservation, Refusal>>;

    fn release<'a>(
        &'a self,
        _state: &'a AppState,
        _held: &'a Reservation,
        _request_id: &'a str,
    ) -> BoxFuture<'a, ()> {
        Box::pin(async {})
    }
}

#[derive(Debug, Default)]
pub struct NoLimits;

impl Limits for NoLimits {
    fn admits_unlimited(&self) -> bool {
        false
    }

    fn admit<'a>(
        &'a self,
        _state: &'a AppState,
        _a: &'a Admission,
    ) -> BoxFuture<'a, Result<Reservation, Refusal>> {
        Box::pin(async { Ok(Reservation::default()) })
    }
}

pub const STREAM_INTERRUPTED: &str = "stream_interrupted";

pub const STREAM_LIMIT: &str = "stream_limit";

pub const CLIENT_DISCONNECTED: &str = "client_disconnected";

pub const CLIENT_STALLED: &str = "client_stalled";

pub const SHUT_DOWN: &str = "shutdown";

/// A person stopped the request's session while it ran.
pub const SESSION_STOPPED: &str = "session_stopped";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StreamProgress {
    pub events: u32,
    pub bytes: u64,
    pub first_byte: Option<Duration>,
    pub keepalives: u32,
}

#[derive(Clone, Debug)]
pub struct Outcome {
    pub request_id: RequestId,
    pub caller: Option<Caller>,
    /// Whether the key's owner may see the project's costs (`costs.view`), so a reply may say
    /// what it cost.
    pub sees_cost: bool,
    /// Whether the key's owner may see the project's limits (`limits.view`), so a reply may say
    /// how much of them is left.
    pub sees_limits: bool,
    pub source: Source,
    /// The source that reported an observed request.
    pub source_id: Option<Uuid>,
    pub ingress: DialectId,
    pub kind: RequestKind,
    pub egress: Option<DialectId>,
    pub provider: Option<&'static str>,
    pub custom_provider: Option<String>,
    /// The provider key that paid for the request: the last one it was sent with.
    pub credential_id: Option<Uuid>,
    pub requested_model: Option<String>,
    pub catalogue_model_id: Option<Uuid>,
    pub model_id: Option<String>,
    pub response_model: Option<String>,
    /// Whether the model called is a router of its provider's, such as `openrouter/auto`, which
    /// chooses a model for each request.
    pub router: bool,
    /// The model such a router says it chose, by the provider's id.
    pub chosen_model: Option<String>,
    /// Whether the provider, a gateway, answered with the account's own key at another provider,
    /// which bills that key itself: what the gateway says it charged is then only its fee.
    pub on_own_key: bool,
    pub prices: Option<Fields>,
    /// Where `prices` come from: the project's own price or the catalogue's.
    pub price_origin: Option<kaeso_core::catalogue::prices::PriceOrigin>,
    /// The models of which one may answer, the request's own first; empty for a request that names
    /// no further one.
    pub may_answer: Vec<crate::services::further_models::MayAnswer>,
    /// What a source said an observed request cost, used when Kaeso has no prices for its model.
    pub observed_cost: Option<rust_decimal::Decimal>,
    pub stream: bool,
    pub status: u16,
    pub error_kind: Option<String>,
    pub error_message: Option<String>,
    pub usage: Option<Usage>,
    pub started_at: OffsetDateTime,
    pub duration: Duration,
    pub ttfb: Option<Duration>,
    pub upload: Option<Duration>,
    pub overhead: Option<Duration>,
    pub stream_processing: Option<Duration>,
    pub user_agent: Option<String>,
    /// The app's tags from `kaeso-tags`.
    pub tags: Vec<String>,
    /// The app's span the request continues, from `traceparent`; never sent to the provider.
    pub trace: Option<crate::services::otel::TraceParent>,
    pub client_ip: Option<IpAddr>,
    pub upstream_request_id: Option<String>,
    pub request_body: Option<Bytes>,
    /// The allowance `request_body` left when it was written as the log keeps it while the
    /// request was decoded; `None` when the record still writes it.
    pub request_logged: Option<crate::services::log_media::Keep>,
    /// The parts `request_body` was cut into at the same time.
    pub request_cuts: crate::services::log_parts::Cuts,
    pub reply: Option<Response>,
    pub cancelled: bool,
    pub stream_progress: Option<StreamProgress>,
    pub usage_estimated: bool,
    /// The provider answered with a reply it bills, whatever then became of the request, such as
    /// a stream that broke off or a reply a guardrail blocked.
    pub answered: bool,
    /// The web searches the request's reservation held, which it is charged when the provider's
    /// own count never came.
    pub searches_held: u64,
    /// The searches Kaeso capped a web search the app left uncapped at, because a spend budget
    /// applied; 0 when it set no cap.
    pub search_cap: u64,
    pub content_kept: bool,
    pub media_kept: bool,
    /// A whole reply that isn't a chat reply, such as images or speech, for the request log.
    pub media_reply: Option<kaeso_kpp::Reply>,
    /// A streamed reply of that kind, already written as the log keeps it.
    pub media_reply_logged: Option<String>,
    pub cache_breakpoints: Option<usize>,
    pub response_cache: Option<crate::services::response_cache::Verdict>,
    pub alias: Option<String>,
    /// The model line the request reached its model through, such as `claude-opus-latest`.
    pub line: Option<String>,
    pub fallbacks: Vec<FellBack>,
    /// What each `best` step of the alias's route chose, in the order the request passed them.
    pub chose: Vec<Chose>,
    /// The label each `classify` step of the alias's route gave the request, in the order asked.
    pub classified: Vec<Classified>,
    /// For a decision request a `classify` step sent: the request it labelled.
    pub routed_for: Option<RequestId>,
    pub gemini: Option<kaeso_codecs::gemini::GeminiAction>,
    pub image: Option<kaeso_kpp::ImageOperation>,
    pub transcription: Option<kaeso_kpp::TranscriptionOperation>,
    pub elevenlabs: Option<kaeso_codecs::elevenlabs::ElevenLabsOperation>,
    /// The socket a realtime session ran on.
    pub realtime: Option<Realtime>,
    /// What a realtime session added to usage and its limits' counters while it ran.
    pub settled: Option<Settled>,
    pub media: Option<kaeso_core::cost::MediaUnits>,
    pub video: Option<VideoCall>,
    pub generation: Option<GenerationCall>,
    /// The time whose budget periods a finished job is charged to: those of the request that
    /// started it, which held its dearest case there.
    pub budget_at: Option<OffsetDateTime>,
    /// The job this request started had ended, and was billed, before the request did.
    pub job_billed: bool,
    /// The media type of a whole reply that isn't JSON, such as speech's audio.
    pub content_type: Option<String>,
    /// The guardrails that checked the request and its reply, in the order they ran.
    pub guardrails: Vec<crate::services::guardrails::Run>,
    /// Values built-in rules found that the log keeps only as their placeholders.
    pub log_masks: crate::services::guardrails::rules::LogMasks,
    /// The reasoning effort the request asked its model for, as sent to the provider or as a
    /// source reported it, such as `high`.
    pub reasoning_effort: Option<String>,
    /// The request is already noted for sources that report it too, so it isn't noted again.
    pub sources_noted: bool,
    /// The library prompt the request was filled in from.
    pub prompt: Option<crate::services::prompts::Applied>,
    /// The eval run the request is part of.
    pub eval_run_id: Option<Uuid>,
    /// The session of the client app that sent the request, such as Claude Code's.
    pub client_session: Option<Box<super::client_session::ClientSession>>,
    /// The tool calls the reply made, when they were counted for a session's tool call budget.
    pub tool_calls: u32,
    /// The session whose limits admitted the request; its charge counts there.
    pub limit_session: Option<kaeso_core::limits::SessionKey>,
    /// The limits as they stood when the request began, which it is charged under when they
    /// can't be read at its end.
    pub limits: Option<std::sync::Arc<crate::services::limits::Applying>>,
    /// The repository and branch the client app works in.
    pub workspace: Option<Box<super::client_session::Workspace>>,
    /// The request's session is watched by its project's agent protection.
    pub watch_session: bool,
    /// What the request told of its session, for agent protection.
    pub agent_signals: crate::services::agent_protection::Signals,
    /// The rules of agent protection the request tripped.
    pub agent_tripped: Vec<crate::services::agent_protection::Tripped>,
}

/// The socket a realtime session ran on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Realtime {
    ElevenLabs(kaeso_codecs::elevenlabs::realtime::RealtimeApi),
    OpenAi,
}

/// Usage a realtime session already added to its day's usage and to its limits' counters while
/// it ran, so that other requests under the same budgets saw it; the session's own entry adds
/// only the rest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settled {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
    pub reasoning_tokens: u64,
    pub cost: rust_decimal::Decimal,
    /// Characters spoken and milliseconds of audio heard or spoken, for usage by day.
    pub characters: u64,
    pub audio_ms: u64,
}

impl Settled {
    pub fn of(usage: &Usage, cost: rust_decimal::Decimal) -> Settled {
        Settled {
            input_tokens: usage.input_tokens,
            output_tokens: usage.output_tokens,
            cache_read_tokens: usage.cache_read_tokens,
            cache_write_tokens: usage.cache_write_tokens,
            reasoning_tokens: usage.reasoning_tokens.unwrap_or(0),
            cost,
            characters: 0,
            audio_ms: 0,
        }
    }

    /// A session's usage so far, with the characters and audio it measured.
    pub fn of_session(
        usage: &Usage,
        media: Option<&kaeso_core::cost::MediaUnits>,
        cost: rust_decimal::Decimal,
    ) -> Settled {
        Settled {
            characters: media.map_or(0, |m| m.characters),
            audio_ms: media.map_or(0, |m| m.input_ms.saturating_add(m.output_ms)),
            ..Settled::of(usage, cost)
        }
    }

    /// What is left of `self` once `part` is taken out.
    #[must_use]
    pub fn less(self, part: Settled) -> Settled {
        Settled {
            input_tokens: self.input_tokens.saturating_sub(part.input_tokens),
            output_tokens: self.output_tokens.saturating_sub(part.output_tokens),
            cache_read_tokens: self
                .cache_read_tokens
                .saturating_sub(part.cache_read_tokens),
            cache_write_tokens: self
                .cache_write_tokens
                .saturating_sub(part.cache_write_tokens),
            reasoning_tokens: self.reasoning_tokens.saturating_sub(part.reasoning_tokens),
            cost: (self.cost - part.cost).max(rust_decimal::Decimal::ZERO),
            characters: self.characters.saturating_sub(part.characters),
            audio_ms: self.audio_ms.saturating_sub(part.audio_ms),
        }
    }

    pub fn tokens(&self) -> u64 {
        self.input_tokens
            .saturating_add(self.output_tokens)
            .saturating_add(self.cache_read_tokens)
            .saturating_add(self.cache_write_tokens)
    }

    pub fn is_empty(&self) -> bool {
        self.tokens() == 0
            && self.reasoning_tokens == 0
            && self.cost.is_zero()
            && self.characters == 0
            && self.audio_ms == 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FellBack {
    pub catalogue_model_id: Uuid,
    #[serde(default)]
    pub path: String,
    pub model: String,
    pub status: u16,
    pub error_kind: String,
    pub error_message: String,
    pub duration_ms: u64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub skipped: bool,
    /// The step tried the same model again after this try.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub retried: bool,
}

/// The label a `classify` step gave a request, or why it gave none and took `else`.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Classified {
    pub path: String,
    /// The decision model that was asked, as `provider/model`; none once it left the catalogue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The label, or `else`.
    pub label: String,
    /// Why the request took `else`, such as `timeout`; none when a label chose the branch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unclassified: Option<kaeso_core::catalogue::route::Unclassified>,
    /// The probability the model gave the label it chose, in basis points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basis_points: Option<u16>,
    /// The label came from an earlier request with the same text.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cached: bool,
    pub duration_ms: u64,
    /// The decision request that asked for the label, logged as a request of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_id: Option<Uuid>,
}

/// What a `best` step chose for a request, and the numbers it chose by.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Chose {
    pub path: String,
    pub by: kaeso_core::catalogue::route::BestBy,
    /// The branch the request tried first, from 0.
    pub branch: u32,
    /// The branch went first to be measured, not for its numbers.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub explored: bool,
    /// Every branch in the route's order.
    pub branches: Vec<ChoseBranch>,
}

impl Chose {
    /// For a caller who may not see the project's costs: a `cost` step's numbers are prices.
    pub fn without_costs(mut self) -> Chose {
        if self.by == kaeso_core::catalogue::route::BestBy::Cost {
            for b in &mut self.branches {
                b.value = None;
            }
        }
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ChoseBranch {
    /// The first model the request reaches in the branch, as `provider/model`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// In the unit of `by`: milliseconds, output tokens per 1000 seconds, nano-dollars or
    /// requests in flight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub samples: Option<u32>,
}

impl Outcome {
    pub fn is_error(&self) -> bool {
        self.status >= 400
    }

    /// The provider as usage and limits name it: a custom provider's own id, not its label.
    pub fn provider_id(&self) -> &str {
        self.custom_provider
            .as_deref()
            .or(self.provider)
            .unwrap_or_default()
    }
}

pub trait Sink: Send + Sync + std::fmt::Debug {
    fn finish<'a>(&'a self, state: &'a AppState, outcome: Outcome) -> BoxFuture<'a, ()>;

    // A reply under a limit ends only once it is charged, so the app's next request sees the
    // charge; a sink that charges first can let the reply end before the rest of its work.
    fn finish_charged<'a>(
        &'a self,
        state: &'a AppState,
        outcome: Outcome,
        charged: tokio::sync::oneshot::Sender<()>,
    ) -> BoxFuture<'a, ()> {
        Box::pin(async move {
            self.finish(state, outcome).await;
            let _ = charged.send(());
        })
    }
}

#[derive(Debug, Default)]
pub struct Discard;

impl Sink for Discard {
    fn finish<'a>(&'a self, _state: &'a AppState, _outcome: Outcome) -> BoxFuture<'a, ()> {
        Box::pin(async {})
    }
}
