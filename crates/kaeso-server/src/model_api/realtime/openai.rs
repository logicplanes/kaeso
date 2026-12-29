//! OpenAI's Realtime API over WebSocket, `GET /v1/realtime?model=…`, for OpenAI's realtime
//! models. Sessions are billed by the usage of every `response.done` and of the transcripts of
//! what the app said, a response the session cut short included; events pass between the app
//! and OpenAI as they are written, except the model a `session.update` names and the provider's
//! error events, which lose key fragments.

use std::collections::BTreeSet;
use std::sync::Arc;

use axum::extract::ws::{self, WebSocketUpgrade, rejection::WebSocketUpgradeRejection};
use axum::extract::{Extension, OriginalUri, State};
use axum::http::{HeaderMap, header};
use axum::response::Response;
use bytes::Bytes;
use kaeso_codecs::openai_realtime::{self as rt, AudioFormat, ClientEvent, ServerEvent, Unserved};
use kaeso_core::catalogue::resolve::{ResolveError, Resolved};
use kaeso_core::catalogue::route::{self, Failure as RouteFailure};
use kaeso_core::catalogue::{Effective, Entry};
use kaeso_core::cost::{Further, MediaUnits};
use kaeso_core::id::{ApiKeyId, RequestId, ServiceAccountId, UserId};
use kaeso_core::limits::WorstCase;
use kaeso_kpp::{
    Block, DialectId, ErrorKind, GenerateRequest, KppError, Message, RequestKind, Role, Usage,
};
use kaeso_store::pg::catalogue::ProjectModels;
use kaeso_store::pg::keys::KeyAuth;
use kaeso_upstream::ws::Socket;
use secrecy::{ExposeSecret, SecretString};
use time::OffsetDateTime;

use super::conversation::Conversation;
use super::{MAX_SESSION, Opened, Refused, Relay, ToApp, ToProvider};
use crate::http::client_ip::ClientIp;
use crate::model_api::errors::{Served, error, respond};
use crate::model_api::hooks::{Admission, Caller, FellBack, Outcome, Realtime, Reservation};
use crate::model_api::pipeline::no_such_model;
use crate::services::further_models;
use crate::state::AppState;

// Realtime events have no dialect of their own; errors before the socket opens and the request
// log take OpenAI's format from the Responses API, which answers under the same `/v1`.
const D: DialectId = DialectId::OpenAiResponses;
const PROVIDER: &str = "openai";
const KIND: RequestKind = RequestKind::Generate;
// What a log entry keeps of a session's text, so a long session can't grow without bound.
const MAX_LOGGED_TEXT: usize = 1 << 20;
const TRANSPORT_SLACK: usize = 64 << 10;

fn refuse(err: &KppError) -> Response {
    respond(D, err, &Served::default())
}

/// The parts of the Realtime API under `/v1/realtime/` that Kaeso doesn't serve.
pub(in crate::model_api) async fn not_served(OriginalUri(uri): OriginalUri) -> Response {
    match Unserved::from_path(uri.path()) {
        Some(part) => refuse(&part.error().with_status(400)),
        None => refuse(&error(
            ErrorKind::NotFound,
            404,
            format!("Kaeso does not serve `{}`.", uri.path()),
        )),
    }
}

fn param_error(message: impl Into<String>, param: &'static str) -> KppError {
    error(ErrorKind::InvalidRequest, 400, message).with_param(param)
}

/// `GET /v1/realtime`, upgraded to a WebSocket.
pub(in crate::model_api) async fn socket(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
    ip: ClientIp,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    let offered = rt::read_subprotocols(
        headers
            .get_all(header::SEC_WEBSOCKET_PROTOCOL)
            .iter()
            .filter_map(|v| v.to_str().ok()),
    );
    let beta_header = headers
        .get_all("openai-beta")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .any(|v| v.split(',').any(|p| p.trim().starts_with("realtime=")));
    if offered.beta || beta_header {
        return refuse(&Unserved::Beta.error().with_status(400));
    }
    let query: Vec<(String, String)> =
        url::form_urlencoded::parse(uri.query().unwrap_or("").as_bytes())
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect();
    if query.iter().any(|(k, _)| k == "call_id") {
        return refuse(&Unserved::Sip.error().with_status(400));
    }
    let Ok(upgrade) = upgrade else {
        return refuse(&error(
            ErrorKind::InvalidRequest,
            400,
            "Open `/v1/realtime` as a WebSocket.",
        ));
    };
    let secret = match crate::model_api::auth::token_in(&headers) {
        crate::model_api::auth::Carried::Token(token) => Some(token),
        crate::model_api::auth::Carried::Repeated => {
            return refuse(&crate::model_api::auth::invalid_token());
        }
        crate::model_api::auth::Carried::None => crate::model_api::auth::presented(&headers)
            .filter(|s| !s.is_empty())
            .or(offered.key.as_deref()),
    };
    if headers.get_all("x-kaeso-project").iter().count() > 1 {
        return refuse(&crate::model_api::auth::invalid_token());
    }
    let Some(secret) = secret else {
        return refuse(&crate::model_api::auth::missing_key());
    };
    if rt::is_client_secret(secret) {
        return refuse(&Unserved::ClientSecrets.error().with_status(400));
    }
    let content_off = match crate::model_api::pipeline::content_off(&headers) {
        Ok(off) => off,
        Err(e) => return refuse(&e),
    };
    let Some(model) = query
        .iter()
        .find(|(k, _)| k == rt::MODEL_PARAM)
        .map(|(_, v)| v.clone())
        .filter(|m| !m.is_empty())
    else {
        return refuse(&param_error(
            "Name the model in the `model` query parameter.",
            "model",
        ));
    };
    let opening = Opening {
        request_id,
        ip,
        model,
        routing_headers: crate::model_api::pipeline::header_list(&headers),
        user_agent: headers
            .get(header::USER_AGENT)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned),
        trace: crate::services::otel::TraceParent::from_headers(&headers),
        content_off,
        started_at: state.clock.now(),
        project: headers
            .get("x-kaeso-project")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned),
        state,
    };
    let (opened, relay) = match opening.open(SecretString::from(secret)).await {
        Ok(session) => session,
        Err(e) => return refuse(&e),
    };
    // The transport takes a little more than an event may be, so that an event just over the
    // limit is answered with an error event instead of a broken connection.
    let upgrade = upgrade
        .max_message_size(rt::MAX_EVENT_BYTES + TRANSPORT_SLACK)
        .max_frame_size(rt::MAX_EVENT_BYTES + TRANSPORT_SLACK);
    // A browser fails a handshake that selects none of the subprotocols it offered; the one
    // that carries the key is never echoed.
    let upgrade = if offered.realtime {
        upgrade.protocols([rt::SUBPROTOCOL])
    } else {
        upgrade
    };
    upgrade.on_upgrade(move |client| super::run(opened, relay, client, None))
}

/// A session's request before the app's key is checked.
struct Opening {
    state: AppState,
    request_id: RequestId,
    ip: ClientIp,
    model: String,
    routing_headers: kaeso_codecs::HeaderList,
    user_agent: Option<String>,
    trace: Option<crate::services::otel::TraceParent>,
    content_off: bool,
    started_at: OffsetDateTime,
    project: Option<String>,
}

/// One model a session may open with, and where an alias's route goes on to after it fails.
struct Step<'a> {
    /// None for a model the key may not use, which the route passes over.
    entry: Option<&'a Entry>,
    planned: Option<route::Planned<'a>>,
}

impl Step<'_> {
    fn path(&self) -> String {
        self.planned
            .as_ref()
            .map(|p| p.path.clone())
            .unwrap_or_default()
    }

    /// The index of the step a failure for `why` moves on to; none when it ends the route.
    fn next(&self, why: Option<RouteFailure>) -> Option<usize> {
        self.planned.as_ref()?.next(why?)
    }
}

/// Why one step didn't open, and whether its route may fall back.
struct Closed {
    err: KppError,
    falls: Option<RouteFailure>,
}

impl Closed {
    fn fall(err: KppError, why: RouteFailure) -> Closed {
        Closed {
            err,
            falls: Some(why),
        }
    }
}

impl Opening {
    async fn open(self, secret: SecretString) -> Result<(Opened, Talking), KppError> {
        let state = &self.state;
        let key = crate::model_api::auth::authenticate_socket(
            state,
            secret.expose_secret(),
            self.project.as_deref(),
            self.ip.0,
        )
        .await?;
        let models = crate::model_api::listing::project_models(
            state,
            key.project_id,
            Some(key.id),
            key.service_account_id,
        )
        .await?;
        let caller = Caller {
            org_id: key.org_id,
            project_id: key.project_id,
            key_id: Some(key.id),
            user_id: key.user_id,
            service_account_id: key.service_account_id,
        };
        let access = models.access(Some(key.id), key.user_id, key.service_account_id);
        let mut alias_name = None;
        let steps: Vec<Step<'_>> = match models.catalogue.resolve(&self.model) {
            Ok(Resolved::Model(entry, _)) if access.allows(entry.id) => vec![Step {
                entry: Some(entry),
                planned: None,
            }],
            // A route chooses its model here, once: every step that fails before OpenAI's socket
            // is open may fall back, and the model that opens serves the whole session.
            Ok(Resolved::Alias(alias)) => {
                alias_name = Some(alias.name.clone());
                let uses = BTreeSet::new();
                // Measurements describe requests, not sessions: a `best` step takes its
                // branches in the route's order, as when they can't be read, with those the key
                // may not use last.
                let unmeasured = route::Scores {
                    unusable: alias
                        .route
                        .models()
                        .into_iter()
                        .filter(|m| !access.allows(m.uuid()))
                        .collect(),
                    ..route::Scores::default()
                };
                let facts = route::Facts {
                    alias: alias.id,
                    request: self.request_id.uuid(),
                    caller: caller
                        .key_id
                        .or(caller.user_id)
                        .or(caller.service_account_id),
                    format: route::AppFormat::of(D),
                    headers: &self.routing_headers,
                    uses: &uses,
                    input_tokens: 0,
                    scores: &unmeasured,
                    // A session has no text when it opens, so each `classify` step takes `else`.
                    labels: &route::Labels::new(),
                    key: caller.key_id.map(ApiKeyId::from_uuid),
                    member: caller.user_id.map(UserId::from_uuid),
                    service_account: caller.service_account_id.map(ServiceAccountId::from_uuid),
                };
                alias
                    .route
                    .plan(&facts)
                    .into_iter()
                    .map(|planned| Step {
                        entry: models
                            .catalogue
                            .model(planned.step.model)
                            .filter(|e| access.allows(e.id)),
                        planned: Some(planned),
                    })
                    .collect()
            }
            // As for any request, a name that spells several aliases names those the key may use.
            Err(ResolveError::SpelledLikeSeveral { name, aliases }) => {
                return Err(crate::model_api::pipeline::spelled_like(
                    &name,
                    &aliases,
                    &models.catalogue,
                    &access,
                ));
            }
            Err(ref e @ ResolveError::Unreadable { ref models, .. }) => {
                return Err(crate::model_api::pipeline::unreadable_alias(
                    &self.model,
                    e,
                    models,
                    &access,
                ));
            }
            _ => Vec::new(),
        };
        if steps.iter().all(|s| s.entry.is_none()) {
            return Err(no_such_model(&self.model));
        }
        // Like any request, a session is admitted once, by the first step that gets as far,
        // and its later steps go on under that reservation.
        let mut reservation: Option<Reservation> = None;
        let mut fallbacks = Vec::new();
        let mut opened = None;
        let mut last = None;
        let mut chose = Vec::new();
        // As the pipeline walks a route: a model the key may not use is passed over, and a
        // failure moves on to the step its route names for it, such as a `best` step's next
        // branch.
        let mut i = 0;
        while let Some(step) = steps.get(i) {
            for ranked in step.planned.iter().flat_map(|p| &p.passed) {
                chose.push(crate::model_api::pipeline::chose(ranked, &models.catalogue));
            }
            let Some(entry) = step.entry else {
                i += 1;
                continue;
            };
            let began = tokio::time::Instant::now();
            match self
                .open_step(&key, &caller, &models, entry, &mut reservation)
                .await
            {
                Ok(found) => {
                    opened = Some((entry, found));
                    break;
                }
                Err(closed) => {
                    let Some(to) = step.next(closed.falls).filter(|to| *to < steps.len()) else {
                        last = Some(closed.err);
                        break;
                    };
                    let said =
                        crate::model_api::pipeline::without_key_fragments(closed.err.clone());
                    fallbacks.push(FellBack {
                        catalogue_model_id: entry.id,
                        path: step.path(),
                        model: format!("{}/{}", entry.provider, entry.model_id),
                        status: said.status.unwrap_or(500),
                        error_kind: said.kind.as_str().to_owned(),
                        error_message: said.message,
                        duration_ms: u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX),
                        skipped: false,
                        retried: false,
                    });
                    last = Some(closed.err);
                    i = to;
                }
            }
        }
        let Some((entry, (eff, credential_id, upstream))) = opened else {
            if let Some(held) = &reservation {
                state
                    .limits
                    .release(state, held, &self.request_id.to_string())
                    .await;
            }
            return Err(last.unwrap_or_else(|| no_such_model(&self.model)));
        };
        let keeps_content = !self.content_off
            && crate::services::logs::keeps_content(state, caller.project_id).await;
        let mut outcome = self.entry(&caller, entry.id, &eff);
        outcome.alias = alias_name;
        outcome.credential_id = Some(credential_id);
        outcome.fallbacks = fallbacks;
        outcome.limits = crate::services::limits::known_to(state, &caller).await;
        outcome.chose = chose;
        let relay = Talking {
            opened_as: self.model.clone(),
            catalogue_model_id: entry.id,
            sent_model: eff.sent_model().to_owned(),
            key: key.clone(),
            models: models.clone(),
            keeps_content,
            event_ids: format!("event_kaeso_{}", self.request_id),
            refusals: 0,
            measured: Measured::default(),
            conversation: Conversation::default(),
            transcriber: Transcriber {
                kpmr: self.state.kpmr.current(),
                origin: eff.price.clone(),
                model: None,
            },
            estimated: false,
            app_left: false,
        };
        let opened = Opened {
            state: self.state,
            request_id: self.request_id,
            ip: self.ip,
            secret,
            // Pinned to the project the session opened in, so a token checked again can't settle
            // on another project's entry.
            project: Some(kaeso_core::id::ProjectId::from_uuid(key.project_id).to_string()),
            caller,
            catalogue_model_id: entry.id,
            eff,
            reservation: reservation.unwrap_or_default(),
            upstream,
            entry: outcome,
        };
        Ok((opened, relay))
    }

    // KPMR's realtime models of OpenAI, or a model KPMR doesn't list yet whose project says it
    // hears and speaks.
    fn realtime_model(
        &self,
        entry: &Entry,
        models: &ProjectModels,
    ) -> Option<(Effective, Option<u64>)> {
        let eff = crate::services::catalogue::effective(&self.state, entry, &models.providers)
            .filter(|e| e.provider.custom().is_none() && e.provider.id() == PROVIDER)?;
        let loaded = self.state.kpmr.current();
        match loaded.snapshot.model(PROVIDER, &eff.model_id) {
            Some(listed) if listed.kind.as_deref() == Some("realtime") => {
                let limits = listed.limits.clone().unwrap_or_default();
                Some((
                    with_listed_limits(eff, limits.context, limits.output),
                    limits.input,
                ))
            }
            Some(_) => None,
            None => {
                let has = |list: &Option<Vec<String>>| {
                    list.as_ref()
                        .is_some_and(|l| l.iter().any(|m| m == "audio"))
                };
                (has(&eff.fields.input_modalities) && has(&eff.fields.output_modalities))
                    .then_some((eff, None))
            }
        }
    }

    async fn open_step(
        &self,
        key: &KeyAuth,
        caller: &Caller,
        models: &ProjectModels,
        entry: &Entry,
        reservation: &mut Option<Reservation>,
    ) -> Result<(Effective, uuid::Uuid, Socket), Closed> {
        let state = &self.state;
        let Some((eff, input_limit)) = self.realtime_model(entry, models) else {
            return Err(Closed::fall(
                param_error(
                    format!(
                        "`{}` is not an OpenAI realtime model; `/v1/realtime` reaches those only.",
                        entry.model_id
                    ),
                    "model",
                ),
                RouteFailure::Unsupported,
            ));
        };
        let worst = WorstCase::of_realtime_response(&eff.fields, input_limit);
        let serving = crate::model_api::hooks::Serving::of(&eff.provider);
        if reservation.is_some() {
            // A later step goes on under the first step's reservation, as any request that falls
            // back does, but a budget of its own model must still have room for it.
            crate::services::limits::spend_fits(
                state,
                caller,
                (entry.id, &eff.model_id, &serving),
                self.started_at,
                if worst.bounded { worst.nano_usd } else { 0 },
            )
            .await
            .map_err(|r| {
                Closed::fall(
                    crate::model_api::pipeline::limited(r),
                    RouteFailure::Limited,
                )
            })?;
        } else {
            let admission = Admission {
                request_id: self.request_id,
                caller: caller.clone(),
                catalogue_model_id: entry.id,
                model_id: eff.model_id.clone(),
                further: Vec::new(),
                provider: serving.clone(),
                kind: KIND,
                at: self.started_at,
                timeout: MAX_SESSION,
                worst,
                spend_bounded: worst.bounded,
                unpriced: kaeso_core::cost::unpriced_model(
                    &eff.fields,
                    &eff.by_hand,
                    KIND,
                    &eff.model_id,
                ),
                sends_audio: false,
                runs_searches: false,
                session: None,
            };
            let held = state.limits.admit(state, &admission).await.map_err(|r| {
                let err = crate::model_api::pipeline::limited(r);
                // Kaeso can't read the counters: every other step would be refused the same way.
                if err.status == Some(503) {
                    Closed { err, falls: None }
                } else {
                    Closed::fall(err, RouteFailure::Limited)
                }
            })?;
            *reservation = Some(held);
        }
        let (credential_id, credential) =
            super::credential(state, key, &eff).await.map_err(|err| {
                let why = if err.status == Some(400) {
                    RouteFailure::Unsupported
                } else {
                    RouteFailure::Unavailable
                };
                Closed::fall(err, why)
            })?;
        let mut url = super::socket_url(state, &eff)
            .map_err(|err| Closed::fall(err, RouteFailure::Unavailable))?;
        // The base URL may or may not end in `/v1`.
        let base = url.path().trim_end_matches('/');
        let base = base.strip_suffix("/v1").unwrap_or(base).to_owned();
        url.set_path(&format!("{base}/v1/realtime"));
        url.query_pairs_mut()
            .clear()
            .append_pair(rt::MODEL_PARAM, eff.sent_model());
        let bearer = SecretString::from(format!("Bearer {}", credential.expose_secret()));
        let model = &eff.model_id;
        let upstream = super::dial(
            state,
            &eff,
            &url,
            ("authorization", &bearer),
            rt::MAX_EVENT_BYTES,
            || {
                param_error(
                    format!("OpenAI refused to open a session with `{model}`; check the model."),
                    "model",
                )
            },
        )
        .await
        .map_err(|Refused { err, falls }| Closed::fall(err, falls))?;
        Ok((eff, credential_id, upstream))
    }

    fn entry(&self, caller: &Caller, catalogue_model_id: uuid::Uuid, eff: &Effective) -> Outcome {
        let mut out = crate::model_api::pipeline::blank_outcome(self.request_id);
        out.caller = Some(caller.clone());
        out.ingress = D;
        out.kind = KIND;
        out.egress = Some(D);
        out.provider = Some(eff.provider.metric_label());
        out.requested_model = Some(self.model.clone());
        out.catalogue_model_id = Some(catalogue_model_id);
        out.model_id = Some(eff.model_id.clone());
        out.response_model = Some(eff.model_id.clone());
        out.prices = Some(eff.fields.clone());
        out.price_origin = Some(eff.price.clone());
        out.stream = true;
        out.status = 101;
        out.started_at = self.started_at;
        out.user_agent.clone_from(&self.user_agent);
        out.trace.clone_from(&self.trace);
        out.client_ip = self.ip.0;
        out.realtime = Some(Realtime::OpenAi);
        out
    }
}

// A project may lower a model's limits for its own requests, but a session doesn't hold OpenAI
// to them, so its reservation counts with KPMR's limits where they are larger.
fn with_listed_limits(mut eff: Effective, context: Option<u64>, output: Option<u64>) -> Effective {
    eff.fields.context_limit = eff.fields.context_limit.max(context);
    eff.fields.output_limit = eff.fields.output_limit.max(output);
    eff
}

fn add(total: &mut Usage, more: &Usage) {
    let sum = |a: Option<u64>, b: Option<u64>| match (a, b) {
        (None, None) => None,
        (a, b) => Some(a.unwrap_or(0).saturating_add(b.unwrap_or(0))),
    };
    total.input_tokens = total.input_tokens.saturating_add(more.input_tokens);
    total.cache_read_tokens = total
        .cache_read_tokens
        .saturating_add(more.cache_read_tokens);
    total.output_tokens = total.output_tokens.saturating_add(more.output_tokens);
    total.input_audio_tokens = sum(total.input_audio_tokens, more.input_audio_tokens);
    total.output_audio_tokens = sum(total.output_audio_tokens, more.output_audio_tokens);
    total.cache_read_audio_tokens =
        sum(total.cache_read_audio_tokens, more.cache_read_audio_tokens);
    total.input_image_tokens = sum(total.input_image_tokens, more.input_image_tokens);
    total.cache_read_image_tokens =
        sum(total.cache_read_image_tokens, more.cache_read_image_tokens);
}

// An event that reports a failure may quote the key OpenAI was sent.
fn scrubbed(text: &str) -> Option<String> {
    let mut v: serde_json::Value = serde_json::from_str(text).ok()?;
    kaeso_core::secret::redact_json(&mut v);
    Some(v.to_string())
}

/// What a session used and said so far.
#[derive(Default)]
struct Measured {
    usage: Usage,
    input_format: AudioFormat,
    output_format: AudioFormat,
    input_ms: u64,
    output_ms: u64,
    instructions: Option<String>,
    /// What was said, in order, for a log that keeps content.
    said: Vec<rt::Said>,
    /// Where the last response's words lie in `said`, and the response's id.
    last_response: Option<(std::ops::Range<usize>, String)>,
    logged_bytes: usize,
    /// What the transcripts of the app's audio cost, and whether some have no price.
    transcripts: rust_decimal::Decimal,
    transcripts_unpriced: bool,
}

impl Measured {
    fn session(&mut self, session: &rt::Session) {
        if let Some(f) = session.input_format {
            self.input_format = f;
        }
        if let Some(f) = session.output_format {
            self.output_format = f;
        }
    }

    fn fits(&mut self, text: &str) -> bool {
        let fits = self.logged_bytes.saturating_add(text.len()) <= MAX_LOGGED_TEXT;
        if fits {
            self.logged_bytes += text.len();
        }
        fits
    }

    fn heard(&mut self, said: Vec<rt::Said>) {
        for s in said {
            if self.fits(&s.text) {
                self.said.push(s);
            }
        }
    }

    fn instructions(&mut self, text: String) {
        let kept = self.instructions.as_ref().map_or(0, String::len);
        if self
            .logged_bytes
            .saturating_sub(kept)
            .saturating_add(text.len())
            <= MAX_LOGGED_TEXT
        {
            self.logged_bytes = self.logged_bytes.saturating_sub(kept) + text.len();
            self.instructions = Some(text);
        }
    }

    fn responded(&mut self, id: Option<String>, said: Vec<rt::Said>) {
        let start = self.said.len();
        self.heard(said);
        self.last_response = Some((start..self.said.len(), id.unwrap_or_default()));
    }

    fn units(&self) -> MediaUnits {
        MediaUnits {
            input_ms: self.input_ms,
            output_ms: self.output_ms,
            beside: self.transcripts,
            beside_unpriced: self.transcripts_unpriced,
            ..MediaUnits::default()
        }
    }
}

// The last response is the reply; everything else said, also after it, such as words the app
// sent before it closed, is the request.
type Reply = Option<(String, Vec<rt::Said>)>;

fn split_reply(
    mut said: Vec<rt::Said>,
    last: Option<(std::ops::Range<usize>, String)>,
) -> (Vec<rt::Said>, Reply) {
    let Some((words, id)) = last else {
        return (said, None);
    };
    let end = words.end.min(said.len());
    let reply: Vec<rt::Said> = said.drain(words.start.min(end)..end).collect();
    (said, Some((id, reply)))
}

fn spoken(s: &rt::Said) -> Message {
    let role = match s.role.as_str() {
        "assistant" => Role::Assistant,
        "system" => Role::System,
        _ => Role::User,
    };
    Message::new(role, vec![Block::text(s.text.clone())])
}

/// The model that transcribes what the app says. OpenAI bills it apart from the session's model,
/// by its tokens or by the length of the audio, and says how much with each transcript.
struct Transcriber {
    kpmr: Arc<crate::services::kpmr::Loaded>,
    origin: kaeso_core::catalogue::prices::PriceOrigin,
    model: Option<String>,
}

impl Transcriber {
    /// What a transcript cost at KPMR's price and the project's share of it; `None` without one.
    fn cost(&self, took: &rt::Transcribed) -> Option<rust_decimal::Decimal> {
        let units = MediaUnits {
            input_ms: took.audio_ms,
            ..MediaUnits::default()
        };
        let model = self
            .kpmr
            .snapshot
            .model(PROVIDER, self.model.as_deref().unwrap_or_default());
        let prices = model.map(kaeso_core::catalogue::Fields::from_kpmr);
        if !kaeso_core::cost::is_priced(&took.usage, prices.as_ref(), Some(&units)) {
            return None;
        }
        let cost = prices.map_or(rust_decimal::Decimal::ZERO, |p| {
            kaeso_core::cost::cost_with_media(&took.usage, &p, Some(&units))
        });
        Some(crate::services::usage::at_share(cost, Some(&self.origin)))
    }
}

/// What an OpenAI session does with its events: it keeps the session on its model, measures
/// audio and usage, and keeps what was said for a log that keeps content.
struct Talking {
    opened_as: String,
    catalogue_model_id: uuid::Uuid,
    sent_model: String,
    key: Arc<KeyAuth>,
    models: Arc<ProjectModels>,
    keeps_content: bool,
    event_ids: String,
    refusals: u64,
    measured: Measured,
    conversation: Conversation,
    transcriber: Transcriber,
    /// Whether some of the session's tokens are Kaeso's count.
    estimated: bool,
    app_left: bool,
}

/// What becomes of an app's event.
enum Passed {
    /// It goes to OpenAI, as written or with its model renamed.
    On(Option<String>),
    /// It is answered with an error event and goes nowhere; the session stays open.
    Refused(KppError),
}

impl Talking {
    // A session keeps the model it opened with: OpenAI takes no other one in `session.update`,
    // and another model would have another price and other limits.
    fn same_model(&self, named: &str) -> Result<(), KppError> {
        if named == self.opened_as {
            return Ok(());
        }
        let access = self.models.access(
            Some(self.key.id),
            self.key.user_id,
            self.key.service_account_id,
        );
        match self.models.catalogue.resolve(named) {
            Ok(Resolved::Model(entry, _)) if !access.allows(entry.id) => {
                Err(no_such_model(named).with_param("session.model"))
            }
            Ok(Resolved::Model(entry, _)) if entry.id == self.catalogue_model_id => Ok(()),
            Ok(_) => Err(param_error(
                format!("A session keeps the model it opened with; open a new one for `{named}`."),
                "session.model",
            )),
            Err(ref e @ ResolveError::Unreadable { ref models, .. }) => Err(
                crate::model_api::pipeline::unreadable_alias(named, e, models, &access)
                    .with_param("session.model"),
            ),
            Err(_) => Err(no_such_model(named).with_param("session.model")),
        }
    }

    // The model that transcribes what the app says is one more that a list of models must hold.
    // Apps set it by habit, so without a list it needn't be in the project.
    fn may_transcribe(&self, named: &str) -> Result<(), KppError> {
        let access = self.models.access(
            Some(self.key.id),
            self.key.user_id,
            self.key.service_account_id,
        );
        let further = Further {
            field: "session.audio.input.transcription.model".to_owned(),
            model: named.to_owned(),
            narrows: true,
        };
        further_models::usable(
            &self.transcriber.kpmr.snapshot,
            &self.models,
            &access,
            PROVIDER,
            vec![further],
        )
        .map(|_| ())
        .map_err(|f| further_models::refusal(&f))
    }

    fn pass(&mut self, event: ClientEvent, text: &str) -> Passed {
        match event {
            ClientEvent::SessionUpdate(update) => {
                match update.session.session_type {
                    None | Some(rt::SessionType::Realtime) => {}
                    Some(rt::SessionType::Transcription) => {
                        return Passed::Refused(Unserved::Transcription.error());
                    }
                    Some(_) => {
                        return Passed::Refused(param_error(
                            "Kaeso serves sessions of type `realtime` only.",
                            "session.type",
                        ));
                    }
                }
                if let Some(named) = update.session.model.as_deref()
                    && let Err(e) = self.same_model(named)
                {
                    return Passed::Refused(e);
                }
                if let Some(named) = update.session.transcription_model.as_deref()
                    && let Err(e) = self.may_transcribe(named)
                {
                    return Passed::Refused(e);
                }
                if self.keeps_content
                    && let Some(instructions) = update.session.instructions.clone()
                {
                    self.measured.instructions(instructions);
                }
                match update.session.model {
                    Some(_) => Passed::On(Some(update.with_model(&self.sent_model).encode())),
                    None => Passed::On(None),
                }
            }
            ClientEvent::AudioAppend(audio) => {
                let ms = self.measured.input_format.milliseconds(audio.bytes);
                self.measured.input_ms = self.measured.input_ms.saturating_add(ms);
                self.conversation.heard(ms);
                Passed::On(None)
            }
            ClientEvent::ItemCreate(said) => {
                self.conversation
                    .added(&rt::added(text), self.measured.input_format);
                if self.keeps_content {
                    self.measured.heard(said);
                }
                Passed::On(None)
            }
            ClientEvent::ResponseCreate(create) => {
                self.conversation
                    .added(&create.input, self.measured.input_format);
                self.conversation.asked();
                Passed::On(None)
            }
            ClientEvent::Other(ty) if ty == "input_audio_buffer.clear" => {
                self.conversation.cleared();
                Passed::On(None)
            }
            _ => Passed::On(None),
        }
    }

    fn error_event(&mut self, err: &KppError, caused_by: Option<&str>) -> String {
        self.refusals += 1;
        let clean = crate::model_api::pipeline::without_key_fragments(err.clone());
        let id = format!("{}_{}", self.event_ids, self.refusals);
        rt::error_event(&clean, &id, caused_by).0
    }
}

impl Relay for Talking {
    fn on_app(&mut self, text: ws::Utf8Bytes) -> ToProvider {
        match rt::read_client_event(text.as_str()) {
            Ok(event) => match self.pass(event, text.as_str()) {
                Passed::On(None) => ToProvider::Send(super::passed(text)),
                Passed::On(Some(renamed)) => {
                    ToProvider::Send(kaeso_upstream::ws::Message::text(renamed))
                }
                Passed::Refused(e) => {
                    let caused_by = rt::event_id(text.as_str());
                    ToProvider::Answer(self.error_event(&e, caused_by.as_deref()))
                }
            },
            Err(e) => ToProvider::End(e),
        }
    }

    fn on_app_binary(&mut self, _: Bytes) -> ToProvider {
        ToProvider::End(error(
            ErrorKind::InvalidRequest,
            400,
            "Send events as JSON text; the Realtime API takes no binary messages.",
        ))
    }

    fn on_provider(&mut self, text: kaeso_upstream::ws::Utf8Bytes) -> ToApp {
        let mut cleaned = None;
        let mut settle = false;
        match rt::read_server_event(text.as_str()) {
            Ok(ServerEvent::Session(session)) => {
                self.measured.session(&session);
                self.conversation.stands(&session);
                if session.transcription_model.is_some() {
                    self.transcriber.model = session.transcription_model;
                }
            }
            Ok(ServerEvent::ResponseCreated(id)) => self.conversation.began(id),
            Ok(ServerEvent::SpeechStarted(ms)) => self.conversation.speech_started(ms),
            Ok(ServerEvent::SpeechStopped(ms)) => self.conversation.speech_stopped(ms),
            Ok(ServerEvent::InputCommitted) => self.conversation.committed(),
            Ok(ServerEvent::ResponseDone(done)) => {
                settle = true;
                self.conversation
                    .ended(done.id.as_deref().unwrap_or_default(), done.usage.as_ref());
                if let Some(usage) = &done.usage {
                    add(&mut self.measured.usage, usage);
                }
                if done.status.as_deref() == Some("failed") {
                    cleaned = scrubbed(text.as_str());
                }
                if self.keeps_content {
                    self.measured.responded(done.id, done.said);
                }
            }
            Ok(ServerEvent::Error(_)) => {
                self.conversation.refused();
                cleaned = scrubbed(text.as_str());
            }
            // Only what Kaeso passed on is measured.
            Ok(ServerEvent::AudioDelta(_) | ServerEvent::TextDelta(_)) if self.app_left => {}
            Ok(ServerEvent::AudioDelta(audio)) => {
                let ms = self.measured.output_format.milliseconds(audio.bytes);
                self.conversation.spoke(&rt::response_id(text.as_str()), ms);
                self.measured.output_ms = self.measured.output_ms.saturating_add(ms);
            }
            Ok(ServerEvent::TextDelta(delta)) => self.conversation.wrote(&delta),
            Ok(ServerEvent::InputTranscript(said)) => {
                match self.transcriber.cost(&rt::transcribed(text.as_str())) {
                    Some(cost) => self.measured.transcripts += cost,
                    None => self.measured.transcripts_unpriced = true,
                }
                if self.keeps_content {
                    self.measured.heard(vec![said]);
                }
            }
            Ok(_) => {}
            Err(e) => {
                tracing::warn!(error = %e, "OpenAI sent a realtime event Kaeso can't read");
                return ToApp::End(KppError::provider(
                    "OpenAI sent an event Kaeso can't read; open a new session.",
                ));
            }
        }
        let message = match cleaned {
            Some(cleaned) => ws::Message::Text(cleaned.into()),
            None => super::returned(text),
        };
        ToApp::Send { message, settle }
    }

    fn on_provider_binary(&mut self, _: Bytes) -> ToApp {
        ToApp::End(KppError::provider(
            "OpenAI sent an event Kaeso can't read; open a new session.",
        ))
    }

    fn used(&self) -> (Usage, Option<MediaUnits>) {
        (self.measured.usage.clone(), Some(self.measured.units()))
    }

    fn too_large(&self) -> KppError {
        error(
            ErrorKind::RequestTooLarge,
            413,
            format!(
                "An event may be at most {} MiB; send audio in smaller pieces.",
                rt::MAX_EVENT_BYTES >> 20
            ),
        )
    }

    fn closing(&mut self, err: &KppError) -> (String, u16) {
        rt::error_event(err, &format!("{}_closing", self.event_ids), None)
    }

    fn cancels(&self) -> Vec<String> {
        self.conversation
            .unfinished()
            .into_iter()
            .map(rt::cancel_event)
            .collect()
    }

    fn app_left(&mut self) {
        self.app_left = true;
    }

    fn count_unfinished(&mut self) {
        for usage in self.conversation.estimated() {
            add(&mut self.measured.usage, &usage);
            self.estimated = true;
        }
    }

    // The log keeps what was typed and the transcripts OpenAI made, never audio: the session's
    // last response as the reply, and what was said before it as the request.
    fn finish(self, out: &mut Outcome) {
        out.usage_estimated = self.estimated;
        if !self.keeps_content {
            return;
        }
        out.content_kept = true;
        let Measured {
            said,
            last_response,
            instructions,
            ..
        } = self.measured;
        let (before, reply) = split_reply(said, last_response);
        let model = out.requested_model.clone().unwrap_or_default();
        let mut request = GenerateRequest::new(model);
        if let Some(instructions) = instructions {
            request = request.with_system(instructions);
        }
        request.messages = before.iter().map(spoken).collect();
        if !request.messages.is_empty() || !request.system.is_empty() {
            let request = kaeso_kpp::Request::Generate(request);
            let mut ctx = kaeso_codecs::EgressCtx::new(&request);
            match kaeso_codecs::dispatch::encode_request(D, &request, &mut ctx) {
                Ok(encoded) => out.request_body = Some(Bytes::from(encoded.body)),
                Err(e) => {
                    tracing::warn!(error = %e, "cannot write a realtime session's words for the log")
                }
            }
        }
        if let Some((id, reply)) = reply.filter(|(_, r)| !r.is_empty()) {
            out.reply = Some(kaeso_kpp::Response::new(
                id,
                out.model_id.clone().unwrap_or_default(),
                reply.iter().map(|s| Block::text(s.text.clone())).collect(),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(role: &str, text: &str) -> rt::Said {
        let mut s = rt::read_server_event(&format!(
            r#"{{"type":"conversation.item.input_audio_transcription.completed","transcript":"{text}"}}"#
        ));
        match s.as_mut() {
            Ok(ServerEvent::InputTranscript(heard)) => {
                heard.role = role.to_owned();
                heard.clone()
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_last_response_is_the_reply_and_words_after_it_stay_in_the_request() {
        let words = vec![
            said("user", "A"),
            said("assistant", "R1"),
            said("user", "B"),
            said("assistant", "R2"),
            said("user", "C"),
        ];
        let (request, reply) = split_reply(words.clone(), Some((3..4, "resp_2".into())));
        let texts = |w: &[rt::Said]| w.iter().map(|s| s.text.clone()).collect::<Vec<_>>();
        assert_eq!(texts(&request), ["A", "R1", "B", "C"]);
        let (id, reply) = reply.unwrap();
        assert_eq!(
            (id.as_str(), texts(&reply)),
            ("resp_2", vec!["R2".to_owned()])
        );
        let (request, reply) = split_reply(words.clone(), None);
        assert_eq!((request.len(), reply), (5, None));
        let (request, reply) = split_reply(words, Some((9..12, "gone".into())));
        assert_eq!(request.len(), 5, "a range past the end takes nothing");
        assert!(reply.unwrap().1.is_empty());
    }
}
