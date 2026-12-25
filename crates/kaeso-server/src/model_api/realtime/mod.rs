//! Realtime sessions over WebSocket: ElevenLabs' sockets and OpenAI's Realtime API. A session is
//! one request: authenticated and admitted before the upgrade, served by the provider's own
//! socket with the project's key, settled into usage and its limits after every response and
//! every 30 seconds, and logged once when it ends. Messages pass between the app and the
//! provider as each API's module lets them; what this module does is the same for both.

use std::time::Duration;

use axum::extract::ws::{self, WebSocket};
use bytes::Bytes;
use futures::{SinkExt, StreamExt};
use kaeso_core::catalogue::Effective;
use kaeso_core::catalogue::route::Failure as RouteFailure;
use kaeso_core::cost::MediaUnits;
use kaeso_core::id::{OrgId, ProjectId, RequestId};
use kaeso_kpp::{ErrorKind, KppError, Usage};
use kaeso_store::pg::keys::KeyAuth;
use kaeso_upstream::ws::{CloseCode, CloseFrame, Dial, Message, Socket, WsError};
use secrecy::{ExposeSecret, SecretString};
use url::Url;

use super::errors::error;
use super::hooks::{Caller, Outcome, Reservation, Serving, Settled};
use crate::http::client_ip::ClientIp;
use crate::state::AppState;

mod conversation;
pub(super) mod elevenlabs;
pub(super) mod openai;

// The reservation a session holds lives this long, and so may the session.
const MAX_SESSION: Duration = Duration::from_secs(60 * 60);
const CHECKS: Duration = Duration::from_secs(30);
const CLOSING: Duration = Duration::from_secs(5);
// How long a session that ended waits for the provider's count of a response it cut short.
const LAST_COUNT: Duration = Duration::from_secs(3);

/// What becomes of a message from the app.
enum ToProvider {
    Send(Message),
    /// Answered to the app and sent nowhere; the session goes on.
    Answer(String),
    End(KppError),
}

/// What becomes of a message from the provider.
enum ToApp {
    /// Sent to the app; `settle` when it ends a billed response, so usage and budgets are
    /// settled at once rather than at the next check.
    Send {
        message: ws::Message,
        settle: bool,
    },
    End(KppError),
}

/// What one realtime API does with the messages of a session.
trait Relay: Send + 'static {
    fn on_app(&mut self, text: ws::Utf8Bytes) -> ToProvider;
    fn on_app_binary(&mut self, bytes: Bytes) -> ToProvider;
    fn on_provider(&mut self, text: kaeso_upstream::ws::Utf8Bytes) -> ToApp;
    fn on_provider_binary(&mut self, bytes: Bytes) -> ToApp;
    /// What the session has used so far.
    fn used(&self) -> (Usage, Option<MediaUnits>);
    /// The refusal for a message larger than the session takes.
    fn too_large(&self) -> KppError;
    /// The message the app gets before the socket closes on `err`, and the close code.
    fn closing(&mut self, err: &KppError) -> (String, u16);
    /// The messages that end what the provider is still making, so that it says what it counted;
    /// none when it is making nothing.
    fn cancels(&self) -> Vec<String> {
        Vec::new()
    }
    /// The app is gone: what still comes from the provider reaches nobody.
    fn app_left(&mut self) {}
    /// Counts what the provider was still making when the session ended and didn't say itself.
    fn count_unfinished(&mut self) {}
    /// Adds what the session said and measured to its log entry.
    fn finish(self, out: &mut Outcome);
}

/// An admitted session whose provider socket is open.
struct Opened {
    state: AppState,
    request_id: RequestId,
    ip: ClientIp,
    secret: SecretString,
    project: Option<String>,
    caller: Caller,
    catalogue_model_id: uuid::Uuid,
    eff: Effective,
    reservation: Reservation,
    upstream: Socket,
    /// The session's log entry before it runs: who asked for which model, and how.
    entry: Outcome,
}

enum Wrote {
    Done,
    Broke,
    Stalled,
}

// A peer that stops reading leaves a write pending for good, and the session's limits, its
// end and its log entry all wait behind that write.
async fn wrote<E>(patience: Duration, write: impl Future<Output = Result<(), E>>) -> Wrote {
    match tokio::time::timeout(patience, write).await {
        Ok(Ok(())) => Wrote::Done,
        Ok(Err(_)) => Wrote::Broke,
        Err(_) => Wrote::Stalled,
    }
}

enum End {
    Done,
    Failed(KppError),
}

fn stalled() -> End {
    End::Failed(error(
        ErrorKind::Timeout,
        408,
        "The session was idle too long; open a new one when you need it.",
    ))
}

// A close frame's reason is at most 123 bytes (RFC 6455, section 5.5).
fn short_reason(message: &str) -> String {
    let mut out = String::new();
    for c in message.chars() {
        if out.len() + c.len_utf8() > 123 {
            break;
        }
        out.push(c);
    }
    out
}

/// The app's text as the provider's socket sends it, without copying it.
fn passed(text: ws::Utf8Bytes) -> Message {
    let bytes = Bytes::from(text);
    kaeso_upstream::ws::Utf8Bytes::try_from(bytes.clone())
        .map_or(Message::Binary(bytes), Message::Text)
}

/// The provider's text as the app's socket sends it, without copying it.
fn returned(text: kaeso_upstream::ws::Utf8Bytes) -> ws::Message {
    let bytes = Bytes::from(text);
    ws::Utf8Bytes::try_from(bytes.clone()).map_or(ws::Message::Binary(bytes), ws::Message::Text)
}

// Whoever ends a session while the provider is still answering, the provider bills what it made.
// It says how much once the response is cancelled.
async fn last_count<R: Relay>(relay: &mut R, upstream: &mut Socket) {
    let counted = async {
        for cancel in relay.cancels() {
            if upstream.send(Message::text(cancel)).await.is_err() {
                return;
            }
        }
        while !relay.cancels().is_empty() {
            match upstream.next().await {
                Some(Ok(Message::Text(text))) => {
                    if let ToApp::End(_) = relay.on_provider(text) {
                        return;
                    }
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => return,
                Some(Ok(_)) => {}
            }
        }
    };
    let _ = tokio::time::timeout(LAST_COUNT, counted).await;
}

async fn close_with(client: &mut WebSocket, (body, code): (String, u16), message: &str) {
    let _ = tokio::time::timeout(CLOSING, async {
        let _ = client.send(ws::Message::Text(body.into())).await;
        let _ = client
            .send(ws::Message::Close(Some(ws::CloseFrame {
                code,
                reason: short_reason(message).into(),
            })))
            .await;
    })
    .await;
}

/// The project's key for the provider, and the key's id for the log; a ChatGPT or Grok account
/// can't open a socket.
async fn credential(
    state: &AppState,
    key: &KeyAuth,
    eff: &Effective,
) -> Result<(uuid::Uuid, SecretString), KppError> {
    let resolved = crate::services::credentials::for_provider(
        state,
        OrgId::from_uuid(key.org_id),
        ProjectId::from_uuid(key.project_id),
        &eff.provider,
    )
    .await
    .map_err(|e| match e {
        crate::services::credentials::ResolveError::Missing { .. } => {
            error(ErrorKind::ProviderError, 502, e.to_string()).with_retry(kaeso_kpp::Retry::Futile)
        }
        other => {
            tracing::error!(error = %other, "cannot load a realtime provider's credential");
            error(
                ErrorKind::ProviderError,
                503,
                "Kaeso cannot load the provider credential right now. Try again shortly.",
            )
        }
    })?;
    if resolved.account.is_some() {
        let product = kaeso_core::provider::provider(eff.provider.id())
            .and_then(|p| p.account)
            .map_or("provider", |a| a.product);
        return Err(KppError::unsupported(
            "realtime",
            format!(
                "A {product} account can't open realtime sessions. Use an API key for {} in this project instead.",
                eff.provider.name()
            ),
        )
        .with_status(400));
    }
    Ok((resolved.id.uuid(), resolved.secret.clone()))
}

// A provider's sockets answer under the same host as its HTTP API, `wss` for `https`.
fn socket_url(state: &AppState, eff: &Effective) -> Result<Url, KppError> {
    let setup = || {
        error(
            ErrorKind::ProviderError,
            500,
            "No base URL is configured for this provider.",
        )
    };
    let mut url = super::pipeline::base_url(state, &eff.provider)
        .cloned()
        .ok_or_else(setup)?;
    let scheme = match url.scheme() {
        "https" => "wss",
        "http" => "ws",
        _ => return Err(setup()),
    };
    url.set_scheme(scheme).map_err(|()| setup())?;
    Ok(url)
}

/// How a provider refused a socket, and what an alias's route may do about it.
struct Refused {
    err: KppError,
    falls: RouteFailure,
}

/// Opens the provider's socket at `url` with the project's key in `header`; `rejected` words a
/// refusal of what the app asked for.
async fn dial(
    state: &AppState,
    eff: &Effective,
    url: &Url,
    header: (&'static str, &SecretString),
    max_message: usize,
    rejected: impl FnOnce() -> KppError,
) -> Result<Socket, Refused> {
    let provider = eff.provider.name();
    kaeso_upstream::ws::dial(Dial {
        url,
        auth: Some(header),
        user_agent: concat!("kaeso-gateway/", env!("CARGO_PKG_VERSION")),
        connect_timeout: state.config.upstream.connect_timeout,
        max_message,
    })
    .await
    .map_err(|e| {
        tracing::warn!(error = %e, provider = eff.provider.id(), "a provider did not open a realtime socket");
        match e {
            WsError::Refused {
                status: 401 | 403, ..
            } => Refused {
                err: error(ErrorKind::ProviderError, 502, super::pipeline::KEY_REFUSED)
                    .with_retry(kaeso_kpp::Retry::Futile),
                falls: RouteFailure::Unavailable,
            },
            WsError::Refused { status: 429, .. } => Refused {
                err: error(
                    ErrorKind::RateLimited,
                    429,
                    format!(
                        "{provider} is limiting this project's realtime sessions; try again shortly."
                    ),
                ),
                falls: RouteFailure::Limited,
            },
            WsError::Refused { status, .. } if (400..500).contains(&status) => Refused {
                err: rejected(),
                falls: RouteFailure::Rejected,
            },
            _ => Refused {
                err: error(
                    ErrorKind::ProviderError,
                    502,
                    format!("Kaeso cannot reach {provider} right now; try again shortly."),
                ),
                falls: RouteFailure::Unavailable,
            },
        }
    })
}

/// A session while it runs: what it settled so far, for its budgets and its log entry.
struct Running {
    opened: Opened,
    settled: Settled,
}

impl Running {
    // What the session used since it was last settled goes into the usage and the limits'
    // counters of the budget periods it was used in, so requests and other sessions under the
    // same budgets see it; then every hard spend budget is read again as it now stands.
    async fn settle(&mut self, used: &(Usage, Option<MediaUnits>)) -> Result<(), KppError> {
        let now = self.add_usage(used).await;
        let o = &self.opened;
        crate::services::limits::session_within_budgets(
            &o.state,
            &o.caller,
            (
                o.catalogue_model_id,
                &o.eff.model_id,
                &Serving::of(&o.eff.provider),
            ),
            now,
            0,
        )
        .await
        .map_err(super::pipeline::limited)
    }

    async fn add_usage(&mut self, used: &(Usage, Option<MediaUnits>)) -> time::OffsetDateTime {
        let o = &self.opened;
        let now = o.state.clock.now();
        let cost = kaeso_core::cost::cost_with_media(&used.0, &o.eff.fields, used.1.as_ref());
        let total = Settled::of_session(&used.0, used.1.as_ref(), cost);
        let part = total.less(self.settled);
        if !part.is_empty() {
            crate::services::usage::settle(&o.state, &o.entry, part, now).await;
            self.settled = total;
        }
        now
    }

    // A key disabled, deleted or expired while its session runs ends the session.
    async fn key_still_works(&self) -> Result<(), KppError> {
        let o = &self.opened;
        match super::auth::authenticate_socket(
            &o.state,
            o.secret.expose_secret(),
            o.project.as_deref(),
            o.ip.0,
        )
        .await
        {
            Err(e)
                if matches!(
                    e.kind,
                    ErrorKind::Authentication | ErrorKind::PermissionDenied
                ) =>
            {
                Err(e)
            }
            // The token now reaches another entry than the one the session opened with.
            Ok(key) if Some(key.id) != o.caller.key_id => Err(super::auth::invalid_token()),
            _ => Ok(()),
        }
    }
}

/// What the session has used, with how long it has lasted, which some models are priced by.
fn used_so_far<R: Relay>(
    relay: &R,
    state: &AppState,
    opened_at: time::OffsetDateTime,
) -> (Usage, Option<MediaUnits>) {
    let (usage, media) = relay.used();
    let mut units = media.unwrap_or_default();
    units.session_ms =
        u64::try_from((state.clock.now() - opened_at).whole_milliseconds()).unwrap_or(0);
    (usage, Some(units))
}

/// Serves a session until either side ends it, the app is idle too long, it reaches an hour,
/// its key stops working, a budget runs out or Kaeso shuts down; then logs it once.
async fn run<R: Relay>(
    opened: Opened,
    mut relay: R,
    mut client: WebSocket,
    first: Option<Message>,
) {
    let state = opened.state.clone();
    let provider = opened.eff.provider.name().to_owned();
    let mut session = Running {
        opened,
        settled: Settled::default(),
    };
    let started = tokio::time::Instant::now();
    let opened_at = state.clock.now();
    // A session runs as long as its socket is open, which the consoles watching running requests see.
    let live = state
        .running
        .start(&session.opened.entry, started.into_std());
    if let Some(live) = &live {
        live.sending(
            &session.opened.entry,
            crate::services::running::Phase::Streaming,
            0,
        );
    }
    let idle = state.config.upstream.stream_idle_timeout;
    let deadline = started + MAX_SESSION;
    let mut last = started;
    let mut checks = tokio::time::interval_at(started + CHECKS, CHECKS);
    let _held = state.in_flight.token();
    let _serving = crate::metrics::Serving::start();
    let cut = state.in_flight.cut();
    let mut end = End::Done;
    let mut client_closed = false;
    let mut provider_closed = None;
    // Whether the provider's socket is gone, and the frame the app closed with.
    let mut gone = false;
    let mut app_frame = None;
    if let Some(first) = first {
        match wrote(idle, session.opened.upstream.send(first)).await {
            Wrote::Done => {}
            Wrote::Broke => {
                gone = true;
                end = End::Failed(KppError::provider(format!(
                    "{provider} closed the session."
                )));
            }
            Wrote::Stalled => end = stalled(),
        }
    }
    while matches!(end, End::Done) {
        let mut settle = false;
        tokio::select! {
            from_app = client.recv(), if !client_closed => {
                last = tokio::time::Instant::now();
                let step = match from_app {
                    Some(Ok(ws::Message::Text(text))) => relay.on_app(text),
                    Some(Ok(ws::Message::Binary(bytes))) => relay.on_app_binary(bytes),
                    Some(Ok(ws::Message::Close(frame))) => {
                        client_closed = true;
                        let frame = frame.map(|f| CloseFrame {
                            code: CloseCode::from(f.code),
                            reason: f.reason.as_str().to_owned().into(),
                        });
                        if !relay.cancels().is_empty() {
                            app_frame = frame;
                            break;
                        }
                        if let Wrote::Stalled = wrote(idle, session.opened.upstream.send(Message::Close(frame))).await {
                            end = stalled();
                        }
                        continue;
                    }
                    Some(Ok(_)) => continue,
                    Some(Err(e)) => {
                        // axum ends the socket on a message over its limit and reports it only
                        // as an error whose text says the message is too long.
                        if e.to_string().to_lowercase().contains("too long") {
                            end = End::Failed(relay.too_large());
                        }
                        break;
                    }
                    None => break,
                };
                match step {
                    ToProvider::Send(message) => match wrote(idle, session.opened.upstream.send(message)).await {
                        Wrote::Done => {}
                        Wrote::Broke => {
                            gone = true;
                            break;
                        }
                        Wrote::Stalled => end = stalled(),
                    },
                    ToProvider::Answer(text) => {
                        match wrote(idle, client.send(ws::Message::Text(text.into()))).await {
                            Wrote::Done => {}
                            Wrote::Broke => break,
                            Wrote::Stalled => end = stalled(),
                        }
                    }
                    ToProvider::End(e) => end = End::Failed(e),
                }
            }
            from_provider = session.opened.upstream.next() => {
                last = tokio::time::Instant::now();
                let step = match from_provider {
                    Some(Ok(Message::Text(text))) => relay.on_provider(text),
                    Some(Ok(Message::Binary(bytes))) => relay.on_provider_binary(bytes),
                    Some(Ok(Message::Close(frame))) => {
                        gone = true;
                        let cleaned = frame.map(|f| {
                            let reason = kaeso_core::secret::redact_tokens(f.reason.as_str());
                            (u16::from(f.code), f.code, reason)
                        });
                        if let Some((code, _, reason)) = cleaned
                            .as_ref()
                            .filter(|(_, k, _)| !matches!(k, CloseCode::Normal | CloseCode::Away))
                        {
                            provider_closed =
                                Some(format!("{provider} closed the session ({code}): {reason}"));
                        }
                        let frame = cleaned.map(|(code, _, reason)| ws::CloseFrame {
                            code,
                            reason: short_reason(&reason).into(),
                        });
                        wrote(idle, client.send(ws::Message::Close(frame))).await;
                        break;
                    }
                    Some(Ok(_)) => continue,
                    // The app closed the session; how the provider's side ends no longer matters.
                    Some(Err(_)) | None if client_closed => {
                        gone = true;
                        break;
                    }
                    Some(Err(e)) => {
                        gone = true;
                        tracing::warn!(error = %e, provider = %provider, "a realtime session broke");
                        ToApp::End(KppError::provider(format!(
                            "The connection to {provider} broke; open a new session."
                        )))
                    }
                    None => {
                        gone = true;
                        ToApp::End(KppError::provider(format!(
                            "{provider} ended the session without closing it."
                        )))
                    }
                };
                match step {
                    ToApp::Send { message, settle: billed } => {
                        match wrote(idle, client.send(message)).await {
                            Wrote::Done => settle = billed,
                            Wrote::Broke => break,
                            Wrote::Stalled => end = stalled(),
                        }
                    }
                    ToApp::End(e) => end = End::Failed(e),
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
            _ = checks.tick() => settle = true,
        }
        if settle && matches!(end, End::Done) {
            let checked = match session.key_still_works().await {
                Ok(()) => {
                    session
                        .settle(&used_so_far(&relay, &state, opened_at))
                        .await
                }
                Err(e) => Err(e),
            };
            if let Err(e) = checked {
                end = End::Failed(e);
            }
        }
    }
    let duration = started.elapsed();
    if let End::Failed(e) = &end {
        let clean = super::pipeline::without_key_fragments(e.clone());
        close_with(&mut client, relay.closing(&clean), &clean.message).await;
    }
    if client_closed {
        wrote(CLOSING, client.send(ws::Message::Close(None))).await;
    }
    drop(client);
    relay.app_left();
    if !gone {
        last_count(&mut relay, &mut session.opened.upstream).await;
    }
    relay.count_unfinished();
    // The rest of the session's usage counts in the periods it ended in; its log entry then
    // counts the request in the period its admission reserved it in.
    let used = used_so_far(&relay, &state, opened_at);
    session.add_usage(&used).await;
    if !gone {
        wrote(CLOSING, session.opened.upstream.close(app_frame)).await;
    }
    let Running { opened, settled } = session;
    let Opened {
        state,
        request_id,
        reservation,
        entry,
        ..
    } = opened;
    state
        .limits
        .release(&state, &reservation, &request_id.to_string())
        .await;
    if let (End::Done, Some(said)) = (&end, provider_closed) {
        end = End::Failed(KppError::provider(said));
    }
    let mut out = entry;
    out.duration = duration;
    if let End::Failed(e) = end {
        let clean = super::pipeline::without_key_fragments(e);
        out.error_kind = Some(clean.kind.as_str().to_owned());
        out.error_message = Some(clean.message);
    }
    let (usage, media) = used;
    out.usage = Some(usage);
    out.media = media;
    out.settled = (!settled.is_empty()).then_some(settled);
    relay.finish(&mut out);
    if let Some(live) = live {
        live.end(out.status);
    }
    state.sink.finish(&state, out).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_reasons_fit_a_frame() {
        let long = "é".repeat(100);
        assert!(short_reason(&long).len() <= 123);
        assert_eq!(short_reason("Idle."), "Idle.");
    }

    #[test]
    fn text_passes_between_the_sockets_as_text() {
        assert_eq!(passed(ws::Utf8Bytes::from("{}")), Message::text("{}"));
        assert_eq!(
            returned(kaeso_upstream::ws::Utf8Bytes::from("{}")),
            ws::Message::Text("{}".into())
        );
    }
}
