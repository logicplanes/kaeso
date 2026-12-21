use axum::Json;
use axum::extract::State;
use kaeso_core::agent_protection::Action;
use kaeso_core::id::{OrgId, ProjectId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::platform::access::Ctx;
use crate::platform::audit::Action as Audit;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::json::Body;
use crate::platform::pagination::List;
use crate::platform::params::Path;
use crate::services::agent_protection::{self as protection, Hold, MAX_STOP_MINUTES, Why};
use crate::services::running::{Snap, publish};
use crate::state::AppState;

// How far back a stop looks for a request of the session through Kaeso; the console's session
// view asks the request log for the same days.
const LOOKED_BACK_DAYS: i64 = 30;
const WRITE_WAIT: std::time::Duration = std::time::Duration::from_secs(2);
const SETTLE_WAIT: std::time::Duration = std::time::Duration::from_millis(500);
const ARCHIVED: &str = "The project is archived; its sessions cannot be stopped.";
// The longest id a client may name its session with, as the request log keeps it.
const MAX_SESSION: usize = 128;

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "An agent session Kaeso stops or slows down now.")]
pub struct HeldSessionView {
    #[doc = "The session's id, as its client named it, such as Claude Code's\n\
        `x-claude-code-session-id`."]
    pub session_id: String,
    #[doc = "`stop`: its requests are refused; `slow`: they wait `delay_seconds` first."]
    #[schema(example = "stop")]
    pub action: String,
    #[doc = "`person` when someone stopped it, `rule` when a rule of the project's agent\n\
        protection tripped."]
    #[schema(example = "person")]
    pub by: String,
    #[doc = "For `by=person`, who stopped it; `null` otherwise."]
    pub stopped_by: Option<String>,
    #[doc = "For `by=rule`, the rule: `repeats`, `errors`, `stalls` or `bursts`; `null`\n\
        otherwise."]
    pub rule: Option<String>,
    #[doc = "For `by=rule`, the requests in a row, or in a minute, that tripped it."]
    pub count: Option<u32>,
    #[doc = "For `slow`, how many seconds each request waits."]
    pub delay_seconds: Option<u16>,
    #[doc = "When it was stopped or slowed down."]
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String)]
    pub at: OffsetDateTime,
    #[doc = "When it goes on by itself, unless someone resumes it first."]
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>)]
    pub until: Option<OffsetDateTime>,
    #[doc = "Whether `until` is a time someone chose or a slow-down's end; `false` for a stop\n\
        that lasts until someone resumes it, whose `until` is only the latest it lasts."]
    pub timed: bool,
}

fn view(h: &Hold) -> HeldSessionView {
    let time =
        |t: i64| OffsetDateTime::from_unix_timestamp(t).unwrap_or(OffsetDateTime::UNIX_EPOCH);
    let (by, stopped_by, rule, count) = match &h.why {
        Why::Person { name, .. } => ("person", Some(name.clone()), None, None),
        Why::Rule { rule, count } => ("rule", None, Some(rule.as_str().to_owned()), Some(*count)),
    };
    HeldSessionView {
        session_id: h.session.clone(),
        action: h.action.as_str().to_owned(),
        by: by.to_owned(),
        stopped_by,
        rule,
        count,
        delay_seconds: (h.action == Action::Slow).then_some(h.delay),
        at: time(h.at),
        until: h.until.map(time),
        timed: h.says_until || h.action == Action::Slow,
    }
}

fn session_id(s: &str) -> ApiResult<&str> {
    if (1..=MAX_SESSION).contains(&s.len())
        && s.bytes().all(|b| (0x20..=0x7e).contains(&b))
        && s.trim() == s
    {
        Ok(s)
    } else {
        Err(ApiError::invalid(
            "session",
            "A session id is 1 to 128 printable ASCII characters, as its client sends it.",
        ))
    }
}

/// Whether an app sends the session's requests through Kaeso, so a stop reaches them: one runs on
/// this gateway, or this gateway's log holds one still waiting to be written, or the request log
/// holds one from the last 30 days, or another gateway runs one that a console watches. A session
/// whose requests a source only reports never does. Asked again at every stop, so a session that
/// starts going through Kaeso later can be stopped then. What can't answer takes the stop.
async fn through_kaeso(state: &AppState, org: Uuid, project: Uuid, session: &str) -> bool {
    let running = |s: &Snap| {
        s.source == "api"
            && s.client_session
                .as_ref()
                .is_some_and(|c| c.session == session)
    };
    if state
        .running
        .project(org, project, std::time::Instant::now())
        .iter()
        .any(running)
    {
        return true;
    }
    let Some(ch) = state.clickhouse.as_ref() else {
        // Without a request log Kaeso can't tell; the stop is kept as before and reaches the
        // requests that do go through it.
        return true;
    };
    // A request leaves the running requests as it ends, and its log entry is queued only once its
    // finishing work, such as counting its usage, is done.
    let _ = tokio::time::timeout(SETTLE_WAIT, state.in_flight.settled()).await;
    if state.logs.queued(|r| {
        r.org_id == org
            && r.project_id == project
            && r.source == "api"
            && r.client_session_id == session
    }) {
        return true;
    }
    // Entries the writer has taken from the queues are in ClickHouse once its write ends.
    if !state.logs.write_ended(WRITE_WAIT).await {
        tracing::warn!("the request log's writer is slow; a session's stop is taken unchecked");
        return true;
    }
    let since = state.clock.now() - time::Duration::days(LOOKED_BACK_DAYS);
    match kaeso_store::clickhouse::logs::session_through_api(ch, org, project, session, since).await
    {
        Ok(true) => return true,
        Ok(false) => {}
        Err(e) => {
            // A brake that can't be set when it's needed costs more than a hold that never
            // applies, so a log that can't answer doesn't refuse the stop.
            tracing::warn!(error = %e, "cannot read whether a session goes through Kaeso");
            return true;
        }
    }
    // Another gateway's first request of the session may still run, unlogged.
    match publish::others(
        &state.valkey,
        &state.running,
        org,
        project,
        state.clock.now(),
    )
    .await
    {
        Ok(others) => others.iter().any(running),
        Err(e) => {
            tracing::warn!(error = %e, "cannot read the other gateways' running requests");
            true
        }
    }
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/sessions/held",
    summary = "The project's agent sessions that are stopped or slowed down now.",
    description = "Sessions someone stopped, and sessions a rule of the project's agent protection\n\
    stopped or slowed down, newest first.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    responses((status = 200, body = List<HeldSessionView>))
)]
pub async fn held(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
) -> ApiResult<Json<List<HeldSessionView>>> {
    let project = ctx.project()?.project.id;
    // From this gateway's memory, which every stop reaches within seconds.
    let data = state
        .caches
        .stops
        .of_project(project, state.clock.now().unix_timestamp())
        .iter()
        .map(view)
        .collect();
    Ok(Json(List {
        data,
        has_more: false,
        next_cursor: None,
    }))
}

#[derive(Clone, Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "How long to stop a session.")]
pub struct StopSession {
    #[doc = "Minutes until the session may go on by itself, 1 to 10080 (7 days); left out,\n\
        until someone resumes it, at most 7 days."]
    #[schema(example = 60)]
    pub minutes: Option<u32>,
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/sessions/{session}/stop",
    summary = "Stops an agent session of the project.",
    description = "Its running requests end at once: a waiting reply with status 429, a stream\n\
    with the format's error event. Later requests of the session are refused with 429 and a\n\
    message that says who stopped it and how to go on, on every key and member that sends\n\
    the id in this project, until `minutes` pass or someone resumes it. Other sessions and\n\
    projects go on. A stop reaches only the session's chat requests through the model API;\n\
    the requests a source reports never pass through Kaeso and go on. A session with no\n\
    request through Kaeso, running or in the last 30 days of the request log, is refused with\n\
    409 `session_not_carried`.",
    tag = "projects",
    params(
        ("org" = OrgId, Path),
        ("project" = ProjectId, Path),
        ("session" = String, Path, description = "The session's id, as its client named it.")
    ),
    request_body = StopSession,
    responses((status = 200, body = HeldSessionView))
)]
pub async fn stop(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, session)): Path<(String, String, String)>,
    Body(req): Body<StopSession>,
) -> ApiResult<Json<HeldSessionView>> {
    let project = crate::platform::projects::ensure_active(&ctx, ARCHIVED)?;
    let org = ctx.org()?.org.id;
    let session = session_id(&session)?;
    if let Some(m) = req.minutes
        && !(1..=MAX_STOP_MINUTES).contains(&m)
    {
        return Err(ApiError::invalid(
            "minutes",
            "`minutes` is 1 to 10080 (7 days).",
        ));
    }
    if !through_kaeso(&state, org, project, session).await {
        return Err(ApiError::SessionNotCarried);
    }
    if protection::stops_in(&state, project) >= protection::MOST_STOPS
        && !protection::is_held(&state, project, session)
    {
        return Err(ApiError::Conflict(format!(
            "This project already holds {} sessions stopped; resume some first.",
            protection::MOST_STOPS
        )));
    }
    let user = ctx.acting_user();
    let name = match user {
        Some(u) => kaeso_store::pg::users::get(&state.pg, u.uuid())
            .await?
            .and_then(|u| u.name)
            .unwrap_or_else(|| "someone in the project".to_owned()),
        None => "an API key of the organization".to_owned(),
    };
    // Without minutes, until someone resumes it, but no longer than a session's counters last, so
    // the stops of sessions their agents left for new ones don't pile up.
    let minutes = req.minutes.unwrap_or(MAX_STOP_MINUTES);
    let until = state.clock.now().unix_timestamp() + i64::from(minutes) * 60;
    let mut tx = state.pg.begin().await?;
    ctx.audit(Some(OrgId::from_uuid(org)), Audit::SessionStop)
        .target("project", ProjectId::from_uuid(project))
        .after(serde_json::json!({ "session_id": session, "minutes": req.minutes }))
        .write(&mut tx)
        .await?;
    let hold = protection::stop(
        &state,
        (org, project),
        session,
        (user.map_or(uuid::Uuid::nil(), |u| u.uuid()), name),
        (until, req.minutes.is_some()),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(view(&hold)))
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "A session that goes on again.")]
pub struct ResumedSession {
    #[doc = "The session's id."]
    pub session_id: String,
    #[doc = "Always `true`."]
    pub resumed: bool,
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/sessions/{session}/resume",
    summary = "Lets a stopped or slowed agent session of the project go on.",
    description = "Lifts a person's stop and every hold a rule of the project's agent protection\n\
    put on the session. 404 when the session isn't held.",
    tag = "projects",
    params(
        ("org" = OrgId, Path),
        ("project" = ProjectId, Path),
        ("session" = String, Path, description = "The session's id, as its client named it.")
    ),
    responses((status = 200, body = ResumedSession))
)]
pub async fn resume(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, session)): Path<(String, String, String)>,
) -> ApiResult<Json<ResumedSession>> {
    let project = ctx.project()?.project.id;
    let org = ctx.org()?.org.id;
    let session = session_id(&session)?;
    // The audit entry first, so a session never goes on without one; it is dropped with the
    // transaction when there was nothing to lift.
    let mut tx = state.pg.begin().await?;
    ctx.audit(Some(OrgId::from_uuid(org)), Audit::SessionResume)
        .target("project", ProjectId::from_uuid(project))
        .after(serde_json::json!({ "session_id": session }))
        .write(&mut tx)
        .await?;
    if !protection::resume(&state, project, session).await? {
        return Err(ApiError::NotFound(
            "This session isn't stopped or slowed down.".to_owned(),
        ));
    }
    tx.commit().await?;
    Ok(Json(ResumedSession {
        session_id: session.to_owned(),
        resumed: true,
    }))
}
