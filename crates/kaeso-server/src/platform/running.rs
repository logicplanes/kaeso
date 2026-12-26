use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderValue, header};
use axum::response::Response;
use bytes::Bytes;
use kaeso_core::id::{ApiKeyId, OrgId, ProjectId, RequestId, ServiceAccountId, UserId};
use kaeso_store::clickhouse::clients::client_label;
use kaeso_store::clickhouse::logs::Filter;
use serde::Serialize;
use time::OffsetDateTime;
use tokio_util::sync::CancellationToken;
use utoipa::ToSchema;
use uuid::Uuid;

use super::access::Ctx;
use super::error::{ApiError, ApiResult};
use super::logs::LogFilter;
use crate::model_api::client_session::{ClientSession, Workspace};
use crate::platform::params::{Path, Query};
use crate::services::exchange_rates::Money;
use crate::services::running::{Phase, Snap, Watcher, publish};
use crate::state::AppState;

// At most four events a second, and none while nothing changes.
const TICK: Duration = Duration::from_millis(250);
const MARK_EVERY: Duration = Duration::from_secs(2);
const OTHERS_EVERY: Duration = publish::EVERY;
// A read of the other gateways that failed keeps the last good one this long, so a moment without
// Valkey doesn't end their requests in the console.
const OTHERS_KEPT: Duration = Duration::from_secs(2);
// The stream ends after this and the console opens it again, so the session and its rights are
// checked again at least this often.
const LASTS: Duration = Duration::from_secs(120);
/// Requests an event names at most, the newest; `total` counts them all.
pub const MOST: usize = 100;

pub(crate) const TOO_MANY: &str =
    "Too many consoles are watching running requests on this gateway; try again in a minute.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RunningEventKind {
    /// The first event: every running request that matches.
    Snapshot,
    /// What changed since the event before.
    Update,
}

#[derive(Clone, Debug, PartialEq, Serialize, ToSchema)]
#[schema(
    description = "A request the gateway is serving now. Its log entry has the same id once it ends."
)]
pub struct RunningView {
    #[doc = "The request id (also in `kaeso-request-id`)."]
    #[schema(example = "req_01m7h88803ep3sk3rt84ynzy2c")]
    pub id: String,
    #[doc = "Arrival."]
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String)]
    pub started_at: OffsetDateTime,
    #[doc = "How long the request has run, in milliseconds, when the event was written."]
    pub elapsed_ms: u64,
    #[doc = "What it does now: `starting` while Kaeso reads it and picks its model, `waiting`\n\
        for the provider's first output, `retrying` the same model after a failed try,\n\
        `falling_back` to a later step of its alias's route, and while the reply streams\n\
        `streaming`, `thinking` (reasoning) or `tool_call` (a tool call's arguments)."]
    pub phase: Phase,
    #[doc = "Tries sent to a provider so far; more than 1 after a retry or a fallback."]
    pub tries: u8,
    #[doc = "The key; `null` for requests without one, such as the Playground's."]
    pub key_id: Option<ApiKeyId>,
    #[doc = "Where the request came from: `api` or `playground`."]
    #[schema(example = "api")]
    pub source: String,
    #[doc = "`user` or `service_account`."]
    pub principal_kind: String,
    #[doc = "The user or service account."]
    pub principal_id: String,
    #[doc = "The client app, as in the request log; `null` when an app sent no user agent."]
    #[schema(value_type = Option<super::ClientApp>)]
    pub client: Option<String>,
    #[doc = "The client's name for people, as in the request log."]
    #[schema(example = "Claude Code")]
    pub client_name: Option<String>,
    #[doc = "The client's version, as in the request log."]
    #[schema(example = "2.1.30")]
    pub client_version: Option<String>,
    #[doc = "The session the client app named, such as Claude Code's; `null` without one."]
    pub client_session_id: Option<String>,
    #[doc = "The endpoint, as the request log names it."]
    #[schema(value_type = super::LoggedEndpoint)]
    pub endpoint: String,
    #[doc = "The format the app sent."]
    pub ingress_dialect: String,
    #[doc = "The format Kaeso sends to the provider; empty until a model is chosen."]
    pub egress_dialect: String,
    #[doc = "The provider; empty until a model is chosen."]
    pub provider: String,
    #[doc = "The model the app named; empty until the request is read."]
    pub requested_model: String,
    #[doc = "The provider model the current try calls; empty until a model is chosen."]
    pub model: String,
    #[doc = "The alias the app named, whose route chooses the model."]
    pub alias: Option<String>,
    #[doc = "Streamed."]
    pub stream: bool,
    #[doc = "The app's own tags from the `kaeso-tags` header."]
    pub tags: Vec<String>,
    #[doc = "Time from arrival to the first output of the current try, in milliseconds;\n\
        `null` before it."]
    pub first_output_ms: Option<u64>,
    #[doc = "Input tokens of the current try, estimated from what Kaeso sent; `null` before\n\
        it sends."]
    pub input_tokens: Option<u64>,
    #[doc = "Output tokens streamed so far, estimated from the text; 0 for a reply that\n\
        isn't streamed until it ends."]
    pub output_tokens: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, ToSchema)]
#[schema(description = "A running request whose output grew, and nothing else about it changed.")]
pub struct RunningProgressView {
    #[doc = "The request id."]
    pub id: String,
    #[doc = "Output tokens streamed so far, estimated."]
    pub output_tokens: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, ToSchema)]
#[schema(description = "A request that left the running requests.")]
pub struct RunningEndView {
    #[doc = "The request id."]
    pub id: String,
    #[doc = "The status it ended with, as its log entry will say; `null` when it only left\n\
        the list: it is no longer among the newest, or its gateway stopped saying."]
    pub status: Option<u16>,
    #[doc = "How long it ran, in milliseconds; `null` with `status`."]
    pub duration_ms: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, ToSchema)]
#[schema(description = "One event of the running requests' stream.")]
pub struct RunningEvent {
    #[doc = "`snapshot` for the first event, which names every running request that\n\
        matches; `update` for what changed since the event before."]
    pub kind: RunningEventKind,
    #[doc = "Requests that started, or changed more than their output, newest first."]
    pub running: Vec<RunningView>,
    #[doc = "Requests whose output alone grew."]
    pub progress: Vec<RunningProgressView>,
    #[doc = "Requests that ended or left the list."]
    pub ended: Vec<RunningEndView>,
    #[doc = "How many matching requests run now on every gateway of the install; the\n\
        events name the 100 newest."]
    pub total: u32,
}

impl RunningEvent {
    fn is_empty(&self) -> bool {
        self.running.is_empty() && self.progress.is_empty() && self.ended.is_empty()
    }
}

fn view(s: &Snap) -> RunningView {
    let (principal_kind, principal_id) = match (s.user, s.service_account) {
        (Some(u), _) => ("user", UserId::from_uuid(u).to_string()),
        (None, Some(a)) => (
            "service_account",
            ServiceAccountId::from_uuid(a).to_string(),
        ),
        (None, None) => ("user", String::new()),
    };
    RunningView {
        id: RequestId::from_uuid(s.id).to_string(),
        client_session_id: s.client_session.as_ref().map(|c| c.session.clone()),
        started_at: s.started_at,
        elapsed_ms: s.elapsed_ms,
        phase: s.phase,
        tries: s.tries,
        key_id: s.key.map(ApiKeyId::from_uuid),
        source: s.source.clone(),
        principal_kind: principal_kind.to_owned(),
        principal_id,
        client: (!s.client.is_empty()).then(|| s.client.clone()),
        client_name: s
            .client_name
            .clone()
            .or_else(|| client_label(&s.client).map(str::to_owned)),
        client_version: s.client_version.clone(),
        endpoint: s.endpoint.clone(),
        ingress_dialect: s.ingress.clone(),
        egress_dialect: s.egress.clone().unwrap_or_default(),
        provider: s.provider.clone().unwrap_or_default(),
        requested_model: s.requested_model.clone().unwrap_or_default(),
        model: s.model.clone().unwrap_or_default(),
        alias: s.alias.clone(),
        stream: s.stream,
        tags: s.tags.clone(),
        first_output_ms: s.first_output_ms,
        input_tokens: s.input_tokens,
        output_tokens: s.output_tokens,
    }
}

// A filter on how a request ended (its status, cost, duration, cache or feedback) keeps no
// request that is still running; the others apply as the request log applies them.
pub(crate) fn matches(f: &Filter, s: &Snap) -> bool {
    let on_outcome = f.status.is_some()
        || f.failed.is_some()
        || f.error_kind.is_some()
        || f.response_cache.is_some()
        || f.min_duration_ms.is_some()
        || f.fell_back.is_some()
        || f.min_cost.is_some()
        || f.error_message.is_some()
        || f.guardrail_action.is_some()
        || f.score.is_some()
        // A request's groups are read once it is logged.
        || f.group.is_some();
    let same = |want: &Option<String>, have: &Option<String>| {
        want.as_ref().is_none_or(|w| have.as_ref() == Some(w))
    };
    !on_outcome
        && f.from.is_none_or(|from| s.started_at >= from)
        && f.to.is_none_or(|to| s.started_at < to)
        && f.key.is_none_or(|k| s.key == Some(k))
        && f.token_keys.as_ref().is_none_or(|ids| s.key.is_some_and(|id| ids.contains(&id)))
        && f
            .principal
            .is_none_or(|p| s.user == Some(p) || s.service_account == Some(p))
        && same(&f.model, &s.model)
        && same(&f.provider, &s.provider)
        && same(&f.alias, &s.alias)
        && same(&f.requested_model, &s.requested_model)
        && same(&f.egress_dialect, &s.egress)
        && f.stream.is_none_or(|x| s.stream == x)
        && f.source.as_ref().is_none_or(|x| *x == s.source)
        && f.ingress_dialect.as_ref().is_none_or(|d| *d == s.ingress)
        && f.endpoint.as_ref().is_none_or(|e| *e == s.endpoint)
        && f.tag.as_ref().is_none_or(|t| s.tags.contains(t))
        && f.client.as_ref().is_none_or(|c| *c == s.client)
        && client_session_matches(f, s.client_session.as_ref())
        && workspace_matches(f, s.workspace.as_ref())
        // Requests a source reported are logged after they ran; the gateway's own have no source.
        && f.source_id.is_none_or(|id| id.is_nil())
}

fn workspace_matches(f: &Filter, w: Option<&Workspace>) -> bool {
    let named = |want: &Option<String>, have: Option<&String>| {
        want.as_ref().is_none_or(|w| have == Some(w))
    };
    named(&f.repository, w.and_then(|w| w.repository.as_ref()))
        && named(&f.branch, w.and_then(|w| w.branch.as_ref()))
}

fn client_session_matches(f: &Filter, c: Option<&ClientSession>) -> bool {
    let named = |want: &Option<String>, have: Option<&String>| {
        want.as_ref().is_none_or(|w| have == Some(w))
    };
    named(&f.client_session, c.map(|c| &c.session))
        && named(&f.client_prompt, c.and_then(|c| c.prompt.as_ref()))
        && named(&f.client_agent, c.and_then(|c| c.agent.as_ref()))
        && named(
            &f.client_request_class,
            c.and_then(|c| c.request_class.as_ref()),
        )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shown {
    look: u64,
    tokens: u64,
}

/// What one console has been told, so each event carries only what changed.
#[derive(Debug, Default)]
pub(crate) struct Told {
    shown: HashMap<Uuid, Shown>,
    ended: HashSet<Uuid>,
    total: Option<u32>,
}

impl Told {
    /// The event that brings the console from what it was told to `snaps`, the running and
    /// recently ended requests of its project, newest first; `None` when nothing changed. A
    /// request that ran between two events is still told as ended, so the console can fetch
    /// its log entry at once.
    pub(crate) fn event(&mut self, f: &Filter, snaps: &[Snap]) -> Option<RunningEvent> {
        let first = self.total.is_none();
        let mut running = Vec::new();
        let mut progress = Vec::new();
        let mut now = HashMap::new();
        let mut ended: HashMap<Uuid, &Snap> = HashMap::new();
        let mut total = 0u32;
        for s in snaps {
            if s.ended() {
                ended.insert(s.id, s);
                continue;
            }
            if !matches(f, s) || now.contains_key(&s.id) {
                continue;
            }
            total = total.saturating_add(1);
            if now.len() >= MOST {
                continue;
            }
            let shown = Shown {
                look: s.look(),
                tokens: s.output_tokens,
            };
            match self.shown.get(&s.id) {
                Some(was) if was.look == shown.look => {
                    if was.tokens != shown.tokens {
                        progress.push(RunningProgressView {
                            id: RequestId::from_uuid(s.id).to_string(),
                            output_tokens: s.output_tokens,
                        });
                    }
                }
                _ => running.push(view(s)),
            }
            now.insert(s.id, shown);
        }
        let end = |id: Uuid, s: Option<&&Snap>| RunningEndView {
            id: RequestId::from_uuid(id).to_string(),
            status: s.and_then(|s| s.status),
            duration_ms: s.and_then(|s| s.duration_ms),
        };
        let mut gone: Vec<RunningEndView> = self
            .shown
            .keys()
            .filter(|id| !now.contains_key(id))
            .map(|id| end(*id, ended.get(id)))
            .collect();
        let told_before: HashSet<Uuid> = self.shown.keys().copied().collect();
        for (id, s) in &ended {
            let new = !self.ended.contains(id) && !told_before.contains(id);
            if new && !first && matches(f, s) {
                gone.push(end(*id, Some(s)));
            }
        }
        gone.sort_by(|a, b| b.id.cmp(&a.id));
        self.ended = ended.keys().copied().collect();
        let changed_total = self.total != Some(total);
        self.shown = now;
        self.total = Some(total);
        let event = RunningEvent {
            kind: if first {
                RunningEventKind::Snapshot
            } else {
                RunningEventKind::Update
            },
            running,
            progress,
            ended: gone,
            total,
        };
        (first || changed_total || !event.is_empty()).then_some(event)
    }
}

fn sse(event: &RunningEvent) -> Bytes {
    let json = serde_json::to_string(event).unwrap_or_else(|_| "{}".to_owned());
    let kind = match event.kind {
        RunningEventKind::Snapshot => "snapshot",
        RunningEventKind::Update => "update",
    };
    Bytes::from(format!("event: {kind}\ndata: {json}\n\n"))
}

struct Watching {
    state: AppState,
    _watcher: Watcher,
    org: Uuid,
    project: Uuid,
    filter: Filter,
    told: Told,
    closing: CancellationToken,
    ends: tokio::time::Instant,
    every: tokio::time::Interval,
    marked: Option<Instant>,
    read: Option<Instant>,
    others: Vec<Snap>,
    others_at: Option<Instant>,
    started: bool,
}

impl Watching {
    async fn shared(&mut self, now: Instant) {
        let wall = self.state.clock.now();
        let valkey = &self.state.valkey;
        let running = &self.state.running;
        if self
            .marked
            .is_none_or(|at| now.saturating_duration_since(at) >= MARK_EVERY)
        {
            self.marked = Some(now);
            if let Err(e) = publish::mark_watched(valkey, running, self.project, wall).await {
                tracing::debug!(error = %e, "cannot ask the other gateways for their running requests");
            }
        }
        if self
            .read
            .is_some_and(|at| now.saturating_duration_since(at) < OTHERS_EVERY)
        {
            return;
        }
        self.read = Some(now);
        match publish::others(valkey, running, self.org, self.project, wall).await {
            Ok(others) => {
                self.others = others;
                self.others_at = Some(now);
            }
            Err(e) => {
                if self
                    .others_at
                    .is_none_or(|at| now.saturating_duration_since(at) > OTHERS_KEPT)
                {
                    self.others.clear();
                }
                tracing::debug!(error = %e, "cannot read the other gateways' running requests");
            }
        }
    }

    async fn next(&mut self) -> Option<Bytes> {
        if !self.started {
            self.started = true;
            self.shared(Instant::now()).await;
            let mut out = b"retry: 1000\n\n".to_vec();
            if let Some(event) = self.event() {
                out.extend_from_slice(&sse(&event));
            }
            return Some(Bytes::from(out));
        }
        loop {
            tokio::select! {
                () = self.closing.cancelled() => return None,
                () = tokio::time::sleep_until(self.ends) => return None,
                _ = self.every.tick() => {}
            }
            self.shared(Instant::now()).await;
            if let Some(event) = self.event() {
                return Some(sse(&event));
            }
        }
    }

    fn event(&mut self) -> Option<RunningEvent> {
        let mut snaps = self
            .state
            .running
            .project(self.org, self.project, Instant::now());
        snaps.extend(self.others.iter().cloned());
        snaps.sort_by(|a, b| b.started_at.cmp(&a.started_at).then(b.id.cmp(&a.id)));
        self.told.event(&self.filter, &snaps)
    }
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/logs/running",
    summary = "The project's requests that are running now, as a stream of server-sent events.",
    description = "The live view of the requests in flight: those the gateways of the install serve\n\
    now, with the request log's filters; filters on how a request ended (`status`, `failed`, cost, duration, cache,\n\
    feedback, guardrails, `fell_back`) and `group` keep none. The first event, `snapshot`, names\n\
    them all; then an `update` event comes at most four times a second, and only when\n\
    something changed: requests that started or changed, the output of streams, and\n\
    requests that ended with their status. Events name the 100 newest requests. No\n\
    content is sent. The stream ends after two minutes; open it again to go on.",
    tag = "logs",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), LogFilter),
    responses(
        (status = 200, description = "`snapshot` and `update` events, each a `RunningEvent`.", content_type = "text/event-stream", body = RunningEvent),
        (status = 404, description = "Request logs are off on this install (`not_found`).", body = crate::platform::error::ErrorEnvelope),
        (status = 429, description = "Too many consoles watch this gateway's running requests (`rate_limited`).", body = crate::platform::error::ErrorEnvelope),
    )
)]
pub async fn running(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Query(f): Query<LogFilter>,
) -> ApiResult<Response> {
    super::logs::log_store(&state)?;
    let money = Money::of(&state, &ctx.org()?.org.currency);
    let p = &ctx.project()?.project;
    let filter = f.filter(&state, p.id, &money).await?;
    let Some(watcher) = state.running.watch() else {
        return Err(ApiError::RateLimited {
            message: TOO_MANY.into(),
            retry_after: Some(60),
        });
    };
    let mut every = tokio::time::interval(TICK);
    every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    every.reset();
    let watching = Watching {
        closing: state.running.closing(),
        ends: tokio::time::Instant::now() + LASTS,
        state,
        _watcher: watcher,
        org: p.org_id,
        project: p.id,
        filter,
        told: Told::default(),
        every,
        marked: None,
        read: None,
        others: Vec::new(),
        others_at: None,
        started: false,
    };
    let events = futures::stream::unfold(watching, |mut w| async move {
        let bytes = w.next().await?;
        Some((Ok::<Bytes, Infallible>(bytes), w))
    });
    let mut resp = Response::new(Body::from_stream(events));
    let h = resp.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/event-stream; charset=utf-8"),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    h.insert("x-accel-buffering", HeaderValue::from_static("no"));
    Ok(resp)
}

#[cfg(test)]
mod tests;
