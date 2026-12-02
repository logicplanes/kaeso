//! OpenAI's Realtime API over WebSocket, `GET /v1/realtime?model=…`, for OpenAI's realtime
//! models. A session is one request, as an ElevenLabs realtime session is: authenticated and
//! admitted when it opens, with the project's OpenAI key on the provider's socket, held to the
//! project's spend budgets while it runs, and logged with its tokens and audio length when it
//! ends. Events pass between the app and OpenAI as they are written, except the model a
//! `session.update` names and the provider's error events, which lose key fragments.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::ws::{self, WebSocket, WebSocketUpgrade, rejection::WebSocketUpgradeRejection};
use axum::extract::{Extension, OriginalUri, State};
use axum::http::{HeaderMap, header};
use axum::response::Response;
use bytes::Bytes;
use futures::{SinkExt, StreamExt};
use kaeso_codecs::openai_realtime::{self as rt, AudioFormat, ClientEvent, ServerEvent, Unserved};
use kaeso_core::catalogue::resolve::Resolved;
use kaeso_core::catalogue::route::{self, Failure as RouteFailure};
use kaeso_core::catalogue::{Effective, Entry};
use kaeso_core::cost::MediaUnits;
use kaeso_core::id::{ApiKeyId, OrgId, ProjectId, RequestId, ServiceAccountId, UserId};
use kaeso_core::limits::WorstCase;
use kaeso_kpp::{DialectId, ErrorKind, KppError, RequestKind, Usage};
use kaeso_store::pg::catalogue::ProjectModels;
use kaeso_store::pg::keys::KeyAuth;
use kaeso_upstream::ws::{CloseCode, CloseFrame, Dial, Message, Socket};
use secrecy::{ExposeSecret, SecretString};
use time::OffsetDateTime;
use url::Url;

use super::errors::{Served, error, respond};
use super::hooks::{Admission, Caller, FellBack, Reservation};
use super::realtime::{BUDGET_CHECKS, CLOSING, MAX_SESSION, Wrote, short_reason, wrote};
use crate::http::client_ip::ClientIp;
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
pub(super) async fn not_served(OriginalUri(uri): OriginalUri) -> Response {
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

fn no_such_model(model: &str) -> KppError {
    error(
        ErrorKind::NotFound,
        404,
        format!("The model `{model}` does not exist or this key may not use it."),
    )
    .with_param("model")
}

/// `GET /v1/realtime`, upgraded to a WebSocket.
pub(super) async fn socket(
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
    let secret = super::auth::presented(&headers)
        .filter(|s| !s.is_empty())
        .or(offered.key.as_deref());
    let Some(secret) = secret else {
        return refuse(&super::auth::missing_key());
    };
    if rt::is_client_secret(secret) {
        return refuse(&Unserved::ClientSecrets.error().with_status(400));
    }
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
        routing_headers: super::pipeline::header_list(&headers),
        user_agent: headers
            .get(header::USER_AGENT)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned),
        trace: crate::services::otel::TraceParent::from_headers(&headers),
        started_at: state.clock.now(),
        state,
    };
    let session = match opening.open(secret).await {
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
    upgrade.on_upgrade(move |client| session.run(client))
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
    started_at: OffsetDateTime,
}

/// Why one model of a route didn't open, and what a route may do about it.
struct Closed {
    err: KppError,
    falls: Option<RouteFailure>,
}

impl Closed {
    fn stop(err: KppError) -> Closed {
        Closed { err, falls: None }
    }

    fn fall(err: KppError, why: RouteFailure) -> Closed {
        Closed {
            err,
            falls: Some(why),
        }
    }
}

struct Opened {
    eff: Effective,
    reservation: Reservation,
    upstream: Socket,
}

impl Opening {
    async fn open(self, secret: &str) -> Result<Session, KppError> {
        let state = &self.state;
        let key = super::auth::authenticate_secret(state, secret, self.ip.0).await?;
        let models = super::listing::project_models(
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
        let mut fallbacks = Vec::new();
        let (entry, opened) = match models.catalogue.resolve(&self.model) {
            Ok(Resolved::Model(entry, _)) => {
                if !access.allows(entry.id) {
                    return Err(no_such_model(&self.model));
                }
                let opened = self
                    .open_model(&key, &caller, &models, entry)
                    .await
                    .map_err(|c| c.err)?;
                (entry, opened)
            }
            // A route chooses its model here, once: every step that fails before OpenAI's socket
            // is open may fall back, and the model that opens serves the whole session.
            Ok(Resolved::Alias(alias)) => {
                let uses = BTreeSet::new();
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
                    key: caller.key_id.map(ApiKeyId::from_uuid),
                    member: caller.user_id.map(UserId::from_uuid),
                    service_account: caller.service_account_id.map(ServiceAccountId::from_uuid),
                };
                let plan = alias.route.plan(&facts);
                let mut found = None;
                let mut last = None;
                for (i, planned) in plan.iter().enumerate() {
                    let Some(entry) = models
                        .catalogue
                        .model(planned.step.model)
                        .filter(|e| access.allows(e.id))
                    else {
                        continue;
                    };
                    let began = tokio::time::Instant::now();
                    match self.open_model(&key, &caller, &models, entry).await {
                        Ok(opened) => {
                            found = Some((entry, opened));
                            break;
                        }
                        Err(closed) => {
                            let falls = i + 1 < plan.len()
                                && closed
                                    .falls
                                    .is_some_and(|why| planned.step.fall_back_on.contains(&why));
                            if !falls {
                                return Err(closed.err);
                            }
                            let said = super::pipeline::without_key_fragments(closed.err.clone());
                            fallbacks.push(FellBack {
                                catalogue_model_id: entry.id,
                                path: planned.path.clone(),
                                model: format!("{}/{}", entry.provider, entry.model_id),
                                status: said.status.unwrap_or(500),
                                error_kind: said.kind.as_str().to_owned(),
                                error_message: said.message,
                                duration_ms: u64::try_from(began.elapsed().as_millis())
                                    .unwrap_or(u64::MAX),
                                skipped: false,
                                retried: false,
                            });
                            last = Some(closed.err);
                        }
                    }
                }
                match (found, last) {
                    (Some(found), _) => found,
                    (None, Some(err)) => return Err(err),
                    (None, None) => return Err(no_such_model(&self.model)),
                }
            }
            Err(_) => return Err(no_such_model(&self.model)),
        };
        let keeps_content = crate::services::logs::keeps_content(state, caller.project_id).await;
        Ok(Session {
            catalogue_model_id: entry.id,
            eff: opened.eff,
            reservation: opened.reservation,
            upstream: opened.upstream,
            opening: self,
            caller,
            models,
            key,
            fallbacks,
            keeps_content,
        })
    }

    fn realtime_model(&self, entry: &Entry, models: &ProjectModels) -> Option<Effective> {
        let eff = crate::services::catalogue::effective(&self.state, entry, &models.providers)
            .filter(|e| e.provider.custom().is_none() && e.provider.id() == PROVIDER)?;
        let loaded = self.state.kpmr.current();
        let realtime = match loaded.snapshot.model(PROVIDER, &eff.model_id) {
            Some(listed) => listed.kind.as_deref() == Some("realtime"),
            // A model KPMR doesn't list yet is taken by what the project says it hears and
            // speaks.
            None => {
                let has = |list: &Option<Vec<String>>| {
                    list.as_ref()
                        .is_some_and(|l| l.iter().any(|m| m == "audio"))
                };
                has(&eff.fields.input_modalities) && has(&eff.fields.output_modalities)
            }
        };
        realtime.then_some(eff)
    }

    async fn open_model(
        &self,
        key: &KeyAuth,
        caller: &Caller,
        models: &ProjectModels,
        entry: &Entry,
    ) -> Result<Opened, Closed> {
        let state = &self.state;
        let Some(eff) = self.realtime_model(entry, models) else {
            return Err(Closed::fall(
                param_error(
                    format!(
                        "`{}` is not an OpenAI realtime model; `/v1/realtime` reaches those only.",
                        self.model
                    ),
                    "model",
                ),
                RouteFailure::Unsupported,
            ));
        };
        let worst = WorstCase::of_realtime_response(&eff.fields);
        let admission = Admission {
            request_id: self.request_id,
            caller: caller.clone(),
            catalogue_model_id: entry.id,
            model_id: eff.model_id.clone(),
            provider: super::hooks::Serving::of(&eff.provider),
            kind: KIND,
            at: self.started_at,
            timeout: MAX_SESSION,
            worst,
            spend_bounded: worst.bounded,
            unpriced: kaeso_core::cost::unpriced_model(
                &eff.fields,
                &entry.overrides,
                KIND,
                &eff.model_id,
            ),
            sends_audio: false,
        };
        let reservation = state.limits.admit(state, &admission).await.map_err(|r| {
            let err = super::pipeline::limited(r);
            // Kaeso can't read the counters: every other step would be refused the same way.
            if err.status == Some(503) {
                Closed::stop(err)
            } else {
                Closed::fall(err, RouteFailure::Limited)
            }
        })?;
        match self.dial(key, &eff).await {
            Ok(upstream) => Ok(Opened {
                eff,
                reservation,
                upstream,
            }),
            Err(closed) => {
                state
                    .limits
                    .release(state, &reservation, &self.request_id.to_string())
                    .await;
                Err(closed)
            }
        }
    }

    async fn dial(&self, key: &KeyAuth, eff: &Effective) -> Result<Socket, Closed> {
        let state = &self.state;
        let unavailable = |err| Closed::fall(err, RouteFailure::Unavailable);
        let credential = crate::services::credentials::for_provider(
            state,
            OrgId::from_uuid(key.org_id),
            ProjectId::from_uuid(key.project_id),
            &eff.provider,
        )
        .await
        .map_err(|e| match e {
            crate::services::credentials::ResolveError::Missing { .. } => unavailable(
                error(ErrorKind::ProviderError, 502, e.to_string())
                    .with_retry(kaeso_kpp::Retry::Futile),
            ),
            other => {
                tracing::error!(error = %other, "cannot load the OpenAI credential");
                unavailable(error(
                    ErrorKind::ProviderError,
                    503,
                    "Kaeso cannot load the provider credential right now. Try again shortly.",
                ))
            }
        })?;
        let url = self.upstream_url(eff).map_err(unavailable)?;
        let bearer = SecretString::from(format!("Bearer {}", credential.secret.expose_secret()));
        kaeso_upstream::ws::dial(Dial {
            url: &url,
            auth: Some(("authorization", &bearer)),
            user_agent: concat!("kaeso-gateway/", env!("CARGO_PKG_VERSION")),
            connect_timeout: state.config.upstream.connect_timeout,
            max_message: rt::MAX_EVENT_BYTES,
        })
        .await
        .map_err(|e| {
            tracing::warn!(error = %e, "OpenAI did not open a realtime socket");
            match e {
                kaeso_upstream::ws::WsError::Refused {
                    status: 401 | 403, ..
                } => unavailable(
                    error(ErrorKind::ProviderError, 502, super::pipeline::KEY_REFUSED)
                        .with_retry(kaeso_kpp::Retry::Futile),
                ),
                kaeso_upstream::ws::WsError::Refused { status: 429, .. } => Closed::fall(
                    error(
                        ErrorKind::RateLimited,
                        429,
                        "OpenAI is limiting this project's realtime sessions; try again shortly.",
                    ),
                    RouteFailure::Limited,
                ),
                kaeso_upstream::ws::WsError::Refused { status, .. }
                    if (400..500).contains(&status) =>
                {
                    Closed::fall(
                        param_error(
                            format!(
                                "OpenAI refused to open a session with `{}`; check the model.",
                                self.model
                            ),
                            "model",
                        ),
                        RouteFailure::Rejected,
                    )
                }
                _ => unavailable(error(
                    ErrorKind::ProviderError,
                    502,
                    "Kaeso cannot reach OpenAI right now; try again shortly.",
                )),
            }
        })
    }

    // OpenAI's socket answers under the same host as its HTTP API, `wss` for `https`; the base
    // URL may or may not end in `/v1`.
    fn upstream_url(&self, eff: &Effective) -> Result<Url, KppError> {
        let setup = || {
            error(
                ErrorKind::ProviderError,
                500,
                "No base URL is configured for this provider.",
            )
        };
        let mut url = super::pipeline::base_url(&self.state, &eff.provider)
            .cloned()
            .ok_or_else(setup)?;
        let scheme = match url.scheme() {
            "https" => "wss",
            "http" => "ws",
            _ => return Err(setup()),
        };
        url.set_scheme(scheme).map_err(|()| setup())?;
        let base = url.path().trim_end_matches('/');
        let base = base.strip_suffix("/v1").unwrap_or(base);
        url.set_path(&format!("{base}/v1/realtime"));
        url.query_pairs_mut()
            .clear()
            .append_pair(rt::MODEL_PARAM, eff.sent_model());
        Ok(url)
    }
}

async fn close_with(client: &mut WebSocket, event_id: &str, err: &KppError, patience: Duration) {
    let clean = super::pipeline::without_key_fragments(err.clone());
    let (body, code) = rt::error_event(&clean, event_id);
    let _ = tokio::time::timeout(patience, async {
        let _ = client.send(ws::Message::Text(body.into())).await;
        let _ = client
            .send(ws::Message::Close(Some(ws::CloseFrame {
                code,
                reason: short_reason(&clean.message).into(),
            })))
            .await;
    })
    .await;
}

fn stalled() -> End {
    End::Failed(error(
        ErrorKind::Timeout,
        408,
        "The session was idle too long; open a new one when you need it.",
    ))
}

// An event that reports a failure may quote the key OpenAI was sent.
fn scrubbed(text: &str) -> Option<String> {
    let mut v: serde_json::Value = serde_json::from_str(text).ok()?;
    kaeso_core::secret::redact_json(&mut v);
    Some(v.to_string())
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
    total.input_image_tokens = sum(total.input_image_tokens, more.input_image_tokens);
    total.cache_read_image_tokens =
        sum(total.cache_read_image_tokens, more.cache_read_image_tokens);
}

/// What a session used and said so far.
#[derive(Default)]
struct Measured {
    usage: Usage,
    responses: u64,
    input_format: AudioFormat,
    output_format: AudioFormat,
    input_ms: u64,
    output_ms: u64,
    last_response: Option<String>,
    heard: Vec<rt::Said>,
    spoken: Vec<String>,
    logged_bytes: usize,
}

impl Measured {
    fn formats(&mut self, session: &rt::Session) {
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
                self.heard.push(s);
            }
        }
    }

    fn spoken(&mut self, said: Vec<rt::Said>) {
        for s in said {
            if self.fits(&s.text) {
                self.spoken.push(s.text);
            }
        }
    }

    fn units(&self) -> MediaUnits {
        MediaUnits {
            input_ms: self.input_ms,
            output_ms: self.output_ms,
            ..MediaUnits::default()
        }
    }
}

enum End {
    Done,
    Failed(KppError),
}

/// An open session: the app's socket is about to be served by OpenAI's.
struct Session {
    opening: Opening,
    caller: Caller,
    key: Arc<KeyAuth>,
    models: Arc<ProjectModels>,
    catalogue_model_id: uuid::Uuid,
    eff: Effective,
    reservation: Reservation,
    upstream: Socket,
    fallbacks: Vec<FellBack>,
    keeps_content: bool,
}

/// What becomes of an app's event.
enum Passed {
    /// It goes to OpenAI, as written or with its model renamed.
    On(Option<String>),
    /// It is answered with an error event and goes nowhere; the session stays open.
    Refused(KppError),
}

impl Session {
    // A session keeps the model it opened with: OpenAI takes no other one in `session.update`,
    // and another model would have another price and other limits.
    fn same_model(&self, named: &str) -> Result<(), KppError> {
        if named == self.opening.model {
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
            Err(_) => Err(no_such_model(named).with_param("session.model")),
        }
    }

    fn pass(&self, event: ClientEvent, measured: &mut Measured) -> Passed {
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
                match update.session.model.clone() {
                    Some(named) => match self.same_model(&named) {
                        Ok(()) => {
                            Passed::On(Some(update.with_model(self.eff.sent_model()).encode()))
                        }
                        Err(e) => Passed::Refused(e),
                    },
                    None => Passed::On(None),
                }
            }
            ClientEvent::AudioAppend(audio) => {
                measured.input_ms = measured
                    .input_ms
                    .saturating_add(measured.input_format.milliseconds(audio.bytes));
                Passed::On(None)
            }
            ClientEvent::ItemCreate(said) => {
                if self.keeps_content {
                    measured.heard(said);
                }
                Passed::On(None)
            }
            _ => Passed::On(None),
        }
    }

    async fn within_budgets(&self, state: &AppState, measured: &Measured) -> Result<(), KppError> {
        let spent =
            kaeso_core::cost::nano_usd(kaeso_core::cost::cost(&measured.usage, &self.eff.fields));
        crate::services::limits::session_within_budgets(
            state,
            &self.caller,
            (
                self.catalogue_model_id,
                &self.eff.model_id,
                &super::hooks::Serving::of(&self.eff.provider),
            ),
            state.clock.now(),
            spent,
        )
        .await
        .map_err(super::pipeline::limited)
    }

    async fn run(mut self, mut client: WebSocket) {
        let state = self.opening.state.clone();
        let mut measured = Measured::default();
        let started = tokio::time::Instant::now();
        let mut end = End::Done;
        let idle = state.config.upstream.stream_idle_timeout;
        let deadline = started + MAX_SESSION;
        let mut last = started;
        let mut checks = tokio::time::interval_at(started + BUDGET_CHECKS, BUDGET_CHECKS);
        let _held = state.in_flight.token();
        let _serving = crate::metrics::Serving::start();
        let cut = state.in_flight.cut();
        let mut client_closed = false;
        let mut provider_closed = None;
        let mut refusals = 0u64;
        let request_id = self.opening.request_id.to_string();
        while matches!(end, End::Done) {
            tokio::select! {
                from_app = client.recv(), if !client_closed => {
                    last = tokio::time::Instant::now();
                    match from_app {
                        Some(Ok(ws::Message::Text(text))) => {
                            let passed = match rt::read_client_event(text.as_str()) {
                                Ok(event) => self.pass(event, &mut measured),
                                Err(e) => {
                                    end = End::Failed(e);
                                    continue;
                                }
                            };
                            match passed {
                                Passed::On(renamed) => {
                                    let out = match renamed {
                                        Some(renamed) => Message::text(renamed),
                                        None => Message::text(text.as_str().to_owned()),
                                    };
                                    match wrote(idle, self.upstream.send(out)).await {
                                        Wrote::Done => {}
                                        Wrote::Broke => break,
                                        Wrote::Stalled => end = stalled(),
                                    }
                                }
                                Passed::Refused(e) => {
                                    refusals += 1;
                                    let clean = super::pipeline::without_key_fragments(e);
                                    let (body, _) = rt::error_event(
                                        &clean,
                                        &format!("event_kaeso_{request_id}_{refusals}"),
                                    );
                                    match wrote(idle, client.send(ws::Message::Text(body.into()))).await {
                                        Wrote::Done => {}
                                        Wrote::Broke => {
                                            wrote(idle, self.upstream.close(None)).await;
                                            break;
                                        }
                                        Wrote::Stalled => end = stalled(),
                                    }
                                }
                            }
                        }
                        Some(Ok(ws::Message::Binary(_))) => {
                            end = End::Failed(error(
                                ErrorKind::InvalidRequest,
                                400,
                                "Send events as JSON text; the Realtime API takes no binary messages.",
                            ));
                        }
                        Some(Ok(ws::Message::Close(frame))) => {
                            client_closed = true;
                            let frame = frame.map(|f| CloseFrame {
                                code: CloseCode::from(f.code),
                                reason: f.reason.as_str().to_owned().into(),
                            });
                            if let Wrote::Stalled = wrote(idle, self.upstream.send(Message::Close(frame))).await {
                                end = stalled();
                            }
                        }
                        Some(Ok(_)) => {}
                        Some(Err(e)) => {
                            wrote(idle, self.upstream.close(None)).await;
                            // axum reports a message over the limit as an error and ends the
                            // socket; the log entry says why.
                            if e.to_string().to_lowercase().contains("too long") {
                                end = End::Failed(too_large());
                            }
                            break;
                        }
                        None => {
                            wrote(idle, self.upstream.close(None)).await;
                            break;
                        }
                    }
                }
                from_provider = self.upstream.next() => {
                    last = tokio::time::Instant::now();
                    match from_provider {
                        Some(Ok(Message::Text(text))) => {
                            let mut cleaned = None;
                            let mut responded = false;
                            match rt::read_server_event(text.as_str()) {
                                Ok(ServerEvent::Session(session)) => measured.formats(&session),
                                Ok(ServerEvent::ResponseDone(done)) => {
                                    responded = true;
                                    measured.responses += 1;
                                    if let Some(usage) = &done.usage {
                                        add(&mut measured.usage, usage);
                                    }
                                    if done.status.as_deref() == Some("failed") {
                                        cleaned = scrubbed(text.as_str());
                                    }
                                    if done.id.is_some() {
                                        measured.last_response = done.id;
                                    }
                                    if self.keeps_content {
                                        measured.spoken(done.said);
                                    }
                                }
                                Ok(ServerEvent::Error(_)) => cleaned = scrubbed(text.as_str()),
                                Ok(ServerEvent::AudioDelta(audio)) => {
                                    measured.output_ms = measured
                                        .output_ms
                                        .saturating_add(measured.output_format.milliseconds(audio.bytes));
                                }
                                Ok(ServerEvent::InputTranscript(said)) => {
                                    if self.keeps_content {
                                        measured.heard(vec![said]);
                                    }
                                }
                                Ok(_) => {}
                                Err(e) => {
                                    tracing::warn!(error = %e, "OpenAI sent a realtime event Kaeso can't read");
                                    end = End::Failed(KppError::provider(
                                        "OpenAI sent an event Kaeso can't read; open a new session.",
                                    ));
                                    continue;
                                }
                            }
                            let out = cleaned.as_deref().unwrap_or(text.as_str());
                            match wrote(idle, client.send(ws::Message::Text(out.into()))).await {
                                Wrote::Done => {}
                                Wrote::Broke => {
                                    wrote(idle, self.upstream.close(None)).await;
                                    break;
                                }
                                Wrote::Stalled => end = stalled(),
                            }
                            // A response is what costs: the budgets are read again as soon as
                            // one is billed, not only at the next tick.
                            if responded
                                && matches!(end, End::Done)
                                && let Err(e) = self.within_budgets(&state, &measured).await
                            {
                                end = End::Failed(e);
                            }
                        }
                        Some(Ok(Message::Binary(_))) => {
                            end = End::Failed(KppError::provider(
                                "OpenAI sent an event Kaeso can't read; open a new session.",
                            ));
                        }
                        Some(Ok(Message::Close(frame))) => {
                            let cleaned = frame.map(|f| {
                                let reason = kaeso_core::secret::redact_tokens(f.reason.as_str());
                                (u16::from(f.code), f.code, reason)
                            });
                            if let Some((code, _, reason)) = cleaned
                                .as_ref()
                                .filter(|(_, k, _)| !matches!(k, CloseCode::Normal | CloseCode::Away))
                            {
                                provider_closed =
                                    Some(format!("OpenAI closed the session ({code}): {reason}"));
                            }
                            let frame = cleaned.map(|(code, _, reason)| ws::CloseFrame {
                                code,
                                reason: short_reason(&reason).into(),
                            });
                            wrote(idle, client.send(ws::Message::Close(frame))).await;
                            break;
                        }
                        Some(Ok(_)) => {}
                        // The app closed the session; how OpenAI's side ends no longer matters.
                        Some(Err(_)) | None if client_closed => break,
                        Some(Err(e)) => {
                            tracing::warn!(error = %e, "an OpenAI realtime session broke");
                            end = End::Failed(KppError::provider(
                                "The connection to OpenAI broke; open a new session.",
                            ));
                        }
                        None => {
                            end = End::Failed(KppError::provider(
                                "OpenAI ended the session without closing it.",
                            ));
                        }
                    }
                }
                () = tokio::time::sleep_until(last + idle) => end = stalled(),
                () = cut.cancelled() => {
                    end = End::Failed(super::pipeline::shutting_down());
                }
                () = tokio::time::sleep_until(deadline) => {
                    end = End::Failed(error(
                        ErrorKind::InvalidRequest,
                        400,
                        "The session reached Kaeso's limit of one hour; open a new one.",
                    ));
                }
                _ = checks.tick() => {
                    if let Err(e) = self.within_budgets(&state, &measured).await {
                        end = End::Failed(e);
                    }
                }
            }
        }
        if let End::Failed(e) = &end {
            close_with(
                &mut client,
                &format!("event_kaeso_{request_id}_closing"),
                e,
                CLOSING,
            )
            .await;
            wrote(CLOSING, self.upstream.close(None)).await;
        }
        state
            .limits
            .release(&state, &self.reservation, &request_id)
            .await;
        if let (End::Done, Some(said)) = (&end, provider_closed) {
            end = End::Failed(KppError::provider(said));
        }
        self.record(&state, measured, started.elapsed(), &end).await;
    }

    async fn record(&self, state: &AppState, measured: Measured, duration: Duration, end: &End) {
        let o = &self.opening;
        let mut out = super::pipeline::blank_outcome(o.request_id);
        out.caller = Some(self.caller.clone());
        out.ingress = D;
        out.kind = KIND;
        out.egress = Some(D);
        out.provider = Some(self.eff.provider.metric_label());
        out.requested_model = Some(o.model.clone());
        out.catalogue_model_id = Some(self.catalogue_model_id);
        out.model_id = Some(self.eff.model_id.clone());
        out.response_model = Some(self.eff.model_id.clone());
        out.prices = Some(self.eff.fields.clone());
        out.stream = true;
        out.status = 101;
        if let End::Failed(e) = end {
            let clean = super::pipeline::without_key_fragments(e.clone());
            out.error_kind = Some(clean.kind.as_str().to_owned());
            out.error_message = Some(clean.message);
        }
        out.started_at = o.started_at;
        out.duration = duration;
        out.user_agent.clone_from(&o.user_agent);
        out.trace.clone_from(&o.trace);
        out.client_ip = o.ip.0;
        out.openai_realtime = true;
        out.fallbacks.clone_from(&self.fallbacks);
        out.media = Some(measured.units());
        // Audio is never kept: only what was typed, and the transcripts OpenAI made.
        if self.keeps_content {
            out.content_kept = true;
            let heard: Vec<serde_json::Value> = measured
                .heard
                .iter()
                .map(|s| serde_json::json!({"role": s.role, "text": s.text}))
                .collect();
            let body = serde_json::json!({"model": o.model, "transcript": heard});
            out.request_body = Some(Bytes::from(body.to_string()));
            if !measured.spoken.is_empty() {
                out.reply = Some(kaeso_kpp::Response::new(
                    measured.last_response.clone().unwrap_or_default(),
                    self.eff.model_id.clone(),
                    measured
                        .spoken
                        .iter()
                        .map(|t| kaeso_kpp::Block::text(t.clone()))
                        .collect(),
                ));
            }
        }
        out.usage = Some(measured.usage);
        state.sink.finish(state, out).await;
    }
}

fn too_large() -> KppError {
    error(
        ErrorKind::RequestTooLarge,
        413,
        format!(
            "An event may be at most {} MiB; send audio in smaller pieces.",
            rt::MAX_EVENT_BYTES >> 20
        ),
    )
}
