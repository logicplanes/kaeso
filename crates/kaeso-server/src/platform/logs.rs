use axum::Json;
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::Response;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use bytes::Bytes;
use kaeso_core::catalogue::route;
use kaeso_core::cost::cost_from_raw;
use kaeso_core::id::{
    ApiKeyId, CatalogueModelId, EvalRunId, GuardrailId, OrgId, ProjectId, PromptId, RequestId,
    ServiceAccountId, SourceId, UserId,
};
use kaeso_core::rights::ProjectRight;
use kaeso_kpp::DialectId;
use kaeso_store::clickhouse::ClickHouse;
use kaeso_store::clickhouse::clients::{client_names, client_seen};
use kaeso_store::clickhouse::feedback::{self as feedback_store, FeedbackRow};
use kaeso_store::clickhouse::logs::{self as ch, Filter, LogRow};
use kaeso_store::pg::{instance, log_jobs, orgs, projects};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::access::Ctx;
use super::error::{ApiError, ApiResult};
use super::json::Body as JsonBody;
use super::keys::creator_of;
use super::pagination::{List, PageParams};
use crate::model_api::client_session;
use crate::platform::audit::Action;
use crate::platform::params::{Path, Query};
use crate::services::exchange_rates::Money;
use crate::services::feedback;
use crate::services::logs::forget;
use crate::state::AppState;

const LOGS_UNAVAILABLE: &str = "Request logs are unavailable right now; try again shortly.";

pub(crate) const LOGS_OFF: &str = "Request logs are off on this install.";

pub(crate) fn unavailable(e: impl std::fmt::Display) -> ApiError {
    ApiError::unavailable(LOGS_UNAVAILABLE, e)
}

pub(crate) fn log_store(state: &AppState) -> ApiResult<&ClickHouse> {
    state
        .clickhouse
        .as_ref()
        .ok_or_else(|| ApiError::NotFound(LOGS_OFF.to_owned()))
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[schema(description = "An org's log settings.")]
pub struct OrgLogSettings {
    #[doc = "Whether request and reply bodies are logged."]
    pub content_logging: bool,
    #[doc = "Whether logged content keeps its images, audio, video and files, up to\n\
        `media_bytes_per_request` a request. Off, each is logged as its media type and size."]
    pub keep_media: bool,
    #[doc = "The most media one request's log keeps, in bytes."]
    pub media_bytes_per_request: u64,
    #[doc = "Days metadata is kept."]
    pub metadata_retention_days: i32,
    #[doc = "Days content is kept (never longer than metadata)."]
    pub content_retention_days: i32,
    #[doc = "The install's maximum for metadata."]
    pub max_metadata_retention_days: i32,
    #[doc = "The install's maximum for content."]
    pub max_content_retention_days: i32,
}

async fn org_settings(state: &AppState, org: &orgs::Org) -> ApiResult<OrgLogSettings> {
    let i = instance::get(&state.pg).await?;
    Ok(OrgLogSettings {
        content_logging: org.content_logging,
        keep_media: org.keep_media,
        media_bytes_per_request: crate::services::log_media::KEPT_PER_REQUEST,
        metadata_retention_days: org.metadata_retention_days,
        content_retention_days: org.content_retention_days,
        max_metadata_retention_days: i.max_metadata_retention_days,
        max_content_retention_days: i.max_content_retention_days,
    })
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/logs/settings",
    summary = "The org's log retention and content logging.",
    tag = "logs",
    params(("org" = OrgId, Path)),
    responses((status = 200, body = OrgLogSettings))
)]
pub async fn get_org_settings(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_o): Path<String>,
) -> ApiResult<Json<OrgLogSettings>> {
    Ok(Json(org_settings(&state, &ctx.org()?.org).await?))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "Log settings changes.")]
pub struct OrgLogSettingsUpdate {
    #[doc = "Log request and reply bodies."]
    pub content_logging: Option<bool>,
    #[doc = "Keep the media of logged content."]
    pub keep_media: Option<bool>,
    #[doc = "Days to keep metadata."]
    pub metadata_retention_days: Option<i32>,
    #[doc = "Days to keep content."]
    pub content_retention_days: Option<i32>,
}

pub(crate) struct Shrunk {
    pub org: Uuid,
    pub metadata: (i32, i32),
    pub content: (i32, i32),
}

// A shorter retention deletes what it no longer keeps at once, through a log job.
pub(crate) async fn shrink(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    s: &Shrunk,
    now: OffsetDateTime,
    (kind, by): (&str, Option<Uuid>),
) -> ApiResult<()> {
    for (job, (before, after)) in [
        ("shrink_metadata", s.metadata),
        ("shrink_content", s.content),
    ] {
        if after >= before {
            continue;
        }
        log_jobs::enqueue(
            &mut **tx,
            &log_jobs::NewLogJob {
                id: Uuid::now_v7(),
                org_id: s.org,
                project_id: None,
                kind: job,
                from_at: OffsetDateTime::UNIX_EPOCH,
                to_at: now - time::Duration::days(i64::from(after)),
                requested_by_kind: kind,
                requested_by_id: by,
            },
        )
        .await?;
    }
    Ok(())
}

pub(crate) async fn forget_org(state: &AppState, org: Uuid) -> ApiResult<()> {
    let mut after = None;
    loop {
        let page = projects::list(&state.pg, org, None, None, true, after, 500).await?;
        for p in &page {
            forget(state, p.id).await;
        }
        match page.last() {
            Some(p) if page.len() == 500 => after = Some(p.id),
            _ => return Ok(()),
        }
    }
}

#[utoipa::path(
    patch,
    path = "/orgs/{org}/logs/settings",
    summary = "Changes retention, content logging or whether media is kept. A shorter\n\
    retention removes older rows in the background; a longer one applies to new rows.",
    tag = "logs",
    params(("org" = OrgId, Path)),
    request_body = OrgLogSettingsUpdate,
    responses((status = 200, body = OrgLogSettings))
)]
pub async fn update_org_settings(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_o): Path<String>,
    JsonBody(req): JsonBody<OrgLogSettingsUpdate>,
) -> ApiResult<Json<OrgLogSettings>> {
    let limits = instance::get(&state.pg).await?;
    let mut tx = state.pg.begin().await?;
    let before = crate::platform::orgs::org::lock_changeable(&mut tx, &ctx).await?;
    let mut org = before.clone();
    if let Some(c) = req.content_logging {
        org.content_logging = c;
    }
    if let Some(k) = req.keep_media {
        org.keep_media = k;
    }
    if let Some(d) = req.metadata_retention_days {
        org.metadata_retention_days = d;
    }
    if let Some(d) = req.content_retention_days {
        org.content_retention_days = d;
    }
    if req.metadata_retention_days.is_some()
        && !(1..=limits.max_metadata_retention_days).contains(&org.metadata_retention_days)
    {
        return Err(ApiError::invalid(
            "metadata_retention_days",
            format!(
                "Must be 1 to {} days on this install.",
                limits.max_metadata_retention_days
            ),
        ));
    }
    if req.content_retention_days.is_some()
        && !(1..=limits.max_content_retention_days).contains(&org.content_retention_days)
    {
        return Err(ApiError::invalid(
            "content_retention_days",
            format!(
                "Must be 1 to {} days on this install.",
                limits.max_content_retention_days
            ),
        ));
    }
    if org.content_retention_days > org.metadata_retention_days {
        return Err(ApiError::invalid(
            "content_retention_days",
            "Content is never kept longer than metadata.",
        ));
    }
    let now = ctx.now;
    let (kind, by) = creator_of(&ctx);
    orgs::update(&mut *tx, &org).await?;
    if org.keep_media != before.keep_media {
        orgs::set_keep_media(&mut *tx, org.id, org.keep_media).await?;
    }
    let shrunk = Shrunk {
        org: org.id,
        metadata: (before.metadata_retention_days, org.metadata_retention_days),
        content: (before.content_retention_days, org.content_retention_days),
    };
    shrink(&mut tx, &shrunk, now, (kind, by)).await?;
    ctx.audit(Some(ctx.org()?.id()), Action::LogsSettingsUpdate)
        .before(serde_json::json!({ "content_logging": before.content_logging, "keep_media": before.keep_media, "metadata_retention_days": before.metadata_retention_days, "content_retention_days": before.content_retention_days }))
        .after(serde_json::json!({ "content_logging": org.content_logging, "keep_media": org.keep_media, "metadata_retention_days": org.metadata_retention_days, "content_retention_days": org.content_retention_days }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    forget_org(&state, org.id).await?;
    Ok(Json(org_settings(&state, &org).await?))
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[schema(description = "A project's content logging.")]
pub struct ProjectLogSettings {
    #[doc = "The project's own switch."]
    pub content_logging: bool,
    #[doc = "Whether content is logged: the org's and the project's switch are both on."]
    pub effective_content_logging: bool,
    #[doc = "The project's own switch for keeping the media of logged content."]
    pub keep_media: bool,
    #[doc = "Whether media is kept: content is logged, and the org and the project both keep media."]
    pub effective_keep_media: bool,
}

fn project_settings(p: &projects::Project, org: &orgs::Org) -> ProjectLogSettings {
    let content = p.content_logging && org.content_logging;
    ProjectLogSettings {
        content_logging: p.content_logging,
        effective_content_logging: content,
        keep_media: p.keep_media,
        effective_keep_media: content && p.keep_media && org.keep_media,
    }
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/logs/settings",
    summary = "The project's content logging.",
    tag = "logs",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    responses((status = 200, body = ProjectLogSettings))
)]
pub async fn get_project_settings(
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
) -> ApiResult<Json<ProjectLogSettings>> {
    Ok(Json(project_settings(
        &ctx.project()?.project,
        &ctx.org()?.org,
    )))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A project's content switches; one left out stays as it is.")]
pub struct ProjectLogSettingsUpdate {
    #[doc = "Log request and reply bodies in this project (only when the org does)."]
    pub content_logging: Option<bool>,
    #[doc = "Keep the media of this project's logged content (only when the org does)."]
    pub keep_media: Option<bool>,
}

#[utoipa::path(
    patch,
    path = "/orgs/{org}/projects/{project}/logs/settings",
    summary = "Switches content logging, or keeping media, for the project. Neither can be\n\
    switched on while the org has it off.",
    tag = "logs",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    request_body = ProjectLogSettingsUpdate,
    responses((status = 200, body = ProjectLogSettings))
)]
pub async fn update_project_settings(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    JsonBody(req): JsonBody<ProjectLogSettingsUpdate>,
) -> ApiResult<Json<ProjectLogSettings>> {
    let switching_on = req.content_logging == Some(true) || req.keep_media == Some(true);
    let mut tx = state.pg.begin().await?;
    let org = if switching_on {
        crate::platform::orgs::org::lock_changeable(&mut tx, &ctx).await?
    } else {
        ctx.org()?.org.clone()
    };
    if req.content_logging == Some(true) && !org.content_logging {
        return Err(ApiError::Conflict(
            "The org has content logging off; a project cannot switch it on.".into(),
        ));
    }
    if req.keep_media == Some(true) && !org.keep_media {
        return Err(ApiError::Conflict(
            "The org doesn't keep media; a project cannot switch it on.".into(),
        ));
    }
    let scope = &ctx.project()?.project;
    let mut p = projects::get_for_update(&mut *tx, scope.org_id, scope.id)
        .await?
        .ok_or_else(|| ApiError::not_found("project"))?;
    if p.archived_at.is_some() {
        return Err(ApiError::Conflict(
            crate::platform::projects::ARCHIVED.to_owned(),
        ));
    }
    let before = p.clone();
    if let Some(c) = req.content_logging.filter(|c| *c != before.content_logging) {
        p.content_logging = c;
        projects::update(&mut *tx, &p).await?;
        ctx.audit(Some(ctx.org()?.id()), Action::LogsProjectContentLogging)
            .target("project", ProjectId::from_uuid(p.id))
            .before(serde_json::json!({ "content_logging": before.content_logging }))
            .after(serde_json::json!({ "content_logging": p.content_logging }))
            .write(&mut tx)
            .await?;
    }
    if let Some(k) = req.keep_media.filter(|k| *k != before.keep_media) {
        p.keep_media = k;
        projects::set_keep_media(&mut *tx, p.org_id, p.id, k).await?;
        ctx.audit(Some(ctx.org()?.id()), Action::LogsProjectKeepMedia)
            .target("project", ProjectId::from_uuid(p.id))
            .before(serde_json::json!({ "keep_media": before.keep_media }))
            .after(serde_json::json!({ "keep_media": p.keep_media }))
            .write(&mut tx)
            .await?;
    }
    tx.commit().await?;
    forget(&state, p.id).await;
    Ok(Json(project_settings(&p, &org)))
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[schema(description = "A tripped rule.")]
pub struct AgentTrippedView {
    #[doc = "Which rule."]
    #[schema(example = "repeats")]
    pub rule: String,
    #[doc = "How many in a row, or in the minute."]
    #[schema(example = 8)]
    pub count: u32,
    #[doc = "What Kaeso did."]
    #[schema(example = "stop")]
    pub action: String,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "Log storage of one project.")]
pub struct ProjectStorageView {
    #[doc = "The project."]
    pub project_id: ProjectId,
    #[doc = "Log entries."]
    pub entries: u64,
    #[doc = "Entries with content."]
    pub entries_with_content: u64,
    #[doc = "Content as received, in bytes."]
    pub logical_bytes: u64,
    #[doc = "Estimated size on disk, in bytes."]
    pub estimated_disk_bytes: u64,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "An org's log storage.")]
pub struct StorageView {
    #[doc = "Log entries."]
    pub entries: u64,
    #[doc = "Content as received, in bytes."]
    pub logical_bytes: u64,
    #[doc = "Estimated size on disk: metadata rows at the table's average row size,\n\
        plus content at the ratio of what the content tables hold on disk, messages a\n\
        conversation repeats stored once, to the content as received."]
    pub estimated_disk_bytes: u64,
    #[doc = "Per project."]
    pub projects: Vec<ProjectStorageView>,
}

pub(crate) async fn disk_factors(state: &AppState) -> ApiResult<(f64, f64)> {
    let clickhouse = log_store(state)?;
    let log = ch::table_size(clickhouse, "request_log")
        .await
        .map_err(unavailable)?;
    let content = ch::table_size(clickhouse, "request_content")
        .await
        .map_err(unavailable)?;
    let parts = ch::table_size(clickhouse, "request_content_part")
        .await
        .map_err(unavailable)?;
    let logical = ch::logical_total(clickhouse).await.map_err(unavailable)?;
    let per_row = if log.rows == 0 {
        0.0
    } else {
        log.bytes_on_disk as f64 / log.rows as f64
    };
    // Content as received against what both content tables hold on disk, so the parts that
    // repeated messages share count once, as they are stored.
    let ratio = if logical == 0 {
        1.0
    } else {
        (content.compressed + parts.compressed) as f64 / logical as f64
    };
    Ok((per_row, ratio))
}

fn estimate(entries: u64, logical: u64, (per_row, ratio): (f64, f64)) -> u64 {
    (entries as f64 * per_row + logical as f64 * ratio).round() as u64
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/logs/storage",
    summary = "How many log entries the org has and how much space they take.",
    tag = "logs",
    params(("org" = OrgId, Path)),
    responses((status = 200, body = StorageView))
)]
pub async fn storage(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_o): Path<String>,
) -> ApiResult<Json<StorageView>> {
    let org = ctx.org()?.org.id;
    let rows = ch::storage(log_store(&state)?, org)
        .await
        .map_err(unavailable)?;
    let factors = disk_factors(&state).await?;
    let projects: Vec<ProjectStorageView> = rows
        .iter()
        .map(|r| ProjectStorageView {
            project_id: ProjectId::from_uuid(r.project_id),
            entries: r.entries,
            entries_with_content: r.with_content,
            logical_bytes: r.logical_bytes,
            estimated_disk_bytes: estimate(r.entries, r.logical_bytes, factors),
        })
        .collect();
    let entries = projects.iter().map(|p| p.entries).sum();
    let logical_bytes = projects.iter().map(|p| p.logical_bytes).sum();
    Ok(Json(StorageView {
        entries,
        logical_bytes,
        estimated_disk_bytes: projects.iter().map(|p| p.estimated_disk_bytes).sum(),
        projects,
    }))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A deletion of logs in a time range.")]
pub struct DeletionRequest {
    #[doc = "From (inclusive), RFC 3339."]
    #[schema(example = "2026-10-01T00:00:00Z")]
    pub from: String,
    #[doc = "To (exclusive), RFC 3339."]
    #[schema(example = "2026-10-08T00:00:00Z")]
    pub to: String,
    #[doc = "Only this project."]
    pub project: Option<ProjectId>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "A queued deletion or retention shrink.")]
pub struct LogJobView {
    #[doc = "Id."]
    pub id: String,
    #[doc = "`deletion`, `shrink_metadata` or `shrink_content`."]
    pub kind: String,
    #[doc = "One project, or the whole org."]
    pub project_id: Option<ProjectId>,
    #[doc = "From."]
    #[serde(with = "time::serde::rfc3339")]
    pub from: OffsetDateTime,
    #[doc = "To."]
    #[serde(with = "time::serde::rfc3339")]
    pub to: OffsetDateTime,
    #[doc = "`pending` or `done`."]
    pub state: &'static str,
    #[doc = "The last failure, while pending."]
    pub last_error: Option<String>,
    #[doc = "Queued."]
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[doc = "Done."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub done_at: Option<OffsetDateTime>,
}

fn job_view(j: &log_jobs::LogJob) -> LogJobView {
    LogJobView {
        id: j.id.to_string(),
        kind: j.kind.clone(),
        project_id: j.project_id.map(ProjectId::from_uuid),
        from: j.from_at,
        to: j.to_at,
        state: if j.done_at.is_some() {
            "done"
        } else {
            "pending"
        },
        last_error: if j.done_at.is_none() {
            j.last_error.clone()
        } else {
            None
        },
        created_at: j.created_at,
        done_at: j.done_at,
    }
}

pub(crate) fn provider_filter(id: &str) -> ApiResult<String> {
    kaeso_core::provider::ProviderId::parse(id)
        .map(|p| p.as_str().to_owned())
        .map_err(|_| {
            ApiError::invalid(
                "provider",
                "`provider` must be a provider id, such as `openai`.",
            )
        })
}

pub(crate) fn parse_time(field: &str, s: &str) -> ApiResult<OffsetDateTime> {
    OffsetDateTime::parse(s, &Rfc3339).map_err(|_| {
        ApiError::invalid(
            field,
            format!("`{field}` must be a time such as 2026-10-01T00:00:00Z."),
        )
    })
}

const MAX_PENDING_DELETIONS: i64 = 10;

#[utoipa::path(
    post,
    path = "/orgs/{org}/logs/deletions",
    summary = "Deletes the org's logs in a time range, optionally of one project. Runs\n\
    in the background; audited.",
    tag = "logs",
    params(("org" = OrgId, Path)),
    request_body = DeletionRequest,
    responses((status = 202, body = LogJobView))
)]
pub async fn delete(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_o): Path<String>,
    JsonBody(req): JsonBody<DeletionRequest>,
) -> ApiResult<(StatusCode, Json<LogJobView>)> {
    let org = ctx.org()?.org.id;
    log_store(&state)?;
    let (from, to) = (parse_time("from", &req.from)?, parse_time("to", &req.to)?);
    if from >= to {
        return Err(ApiError::invalid("to", "`to` must be after `from`."));
    }
    if let Some(p) = req.project {
        projects::get(&state.pg, org, p.uuid())
            .await?
            .ok_or_else(|| ApiError::invalid("project", "No such project in this org."))?;
    }
    let id = Uuid::now_v7();
    let (kind, by) = creator_of(&ctx);
    let mut tx = state.pg.begin().await?;
    crate::platform::orgs::org::lock_changeable(&mut tx, &ctx).await?;
    if log_jobs::pending_deletions(&mut *tx, org).await? >= MAX_PENDING_DELETIONS {
        return Err(ApiError::Conflict(format!(
            "{MAX_PENDING_DELETIONS} log deletions are still waiting; try again once they have run."
        )));
    }
    log_jobs::enqueue(
        &mut *tx,
        &log_jobs::NewLogJob {
            id,
            org_id: org,
            project_id: req.project.map(|p| p.uuid()),
            kind: "deletion",
            from_at: from,
            to_at: to,
            requested_by_kind: kind,
            requested_by_id: by,
        },
    )
    .await?;
    ctx.audit(Some(ctx.org()?.id()), Action::LogsDelete)
        .after(serde_json::json!({ "from": req.from, "to": req.to, "project": req.project }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    let st = state.clone();
    tokio::spawn(async move {
        if let Err(e) = crate::services::logs::run_jobs(&st).await {
            tracing::warn!(error = %e, "log deletion will be retried");
        }
    });
    let job = log_jobs::list(&state.pg, org, 50)
        .await?
        .into_iter()
        .find(|j| j.id == id)
        .ok_or_else(|| ApiError::internal("queued deletion vanished"))?;
    Ok((StatusCode::ACCEPTED, Json(job_view(&job))))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/logs/deletions",
    summary = "The org's recent log deletions and retention shrinks.",
    tag = "logs",
    params(("org" = OrgId, Path)),
    responses((status = 200, body = List<LogJobView>))
)]
pub async fn deletions(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_o): Path<String>,
) -> ApiResult<Json<List<LogJobView>>> {
    let jobs = log_jobs::list(&state.pg, ctx.org()?.org.id, 100).await?;
    Ok(Json(List::complete(jobs.iter().map(job_view).collect())))
}

#[derive(Clone, Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LogFilter {
    #[doc = "From (inclusive), RFC 3339."]
    pub from: Option<String>,
    #[doc = "To (exclusive), RFC 3339."]
    pub to: Option<String>,
    #[doc = "Only this key's requests, or `source:<id>` for a source's, as usage grouped by `key` names them."]
    pub key: Option<String>,
    #[doc = "Only requests made with an identity provider token when true."]
    pub identity_provider_tokens: Option<bool>,
    #[doc = "Only this user's requests."]
    pub user: Option<UserId>,
    #[doc = "Only this service account's requests."]
    pub service_account: Option<ServiceAccountId>,
    #[doc = "Only this provider model id, such as `gpt-5`, without its provider\n\
        (filter that with `provider`)."]
    pub model: Option<String>,
    #[doc = "Only this provider."]
    #[param(value_type = Option<kaeso_core::provider::ProviderId>)]
    pub provider: Option<String>,
    #[doc = "Only this HTTP status."]
    pub status: Option<u16>,
    #[doc = "Only failed (`true`) or successful (`false`) requests."]
    pub failed: Option<bool>,
    #[doc = "Only this error kind, e.g. `rate_limited`, `stream_interrupted` or\n\
        `client_disconnected`."]
    pub error_kind: Option<String>,
    #[doc = "Only streamed (`true`) or complete (`false`) requests."]
    pub stream: Option<bool>,
    #[doc = "Only requests from the model API (`api`), the console's\n\
        Playground (`playground`), an eval run (`eval`), reported by a source\n\
        (`observed`) or a route's `classify` step (`route`)."]
    pub source: Option<String>,
    #[doc = "Only requests this source reported."]
    pub source_id: Option<SourceId>,
    #[doc = "Only requests the app sent in this format."]
    #[param(value_type = Option<super::RequestFormat>)]
    pub ingress_dialect: Option<String>,
    #[doc = "Only requests Kaeso sent to the provider in this format."]
    #[param(value_type = Option<super::RequestFormat>)]
    pub egress_dialect: Option<String>,
    #[doc = "Only requests the response cache answered (`hit`), sent on (`miss`)\n\
        or passed by (`bypass`)."]
    pub response_cache: Option<ResponseCacheResult>,
    #[doc = "Only requests that took at least this many milliseconds in total\n\
        (`duration_ms`), such as the `duration_p95_ms` of a timeline bucket."]
    pub min_duration_ms: Option<u32>,
    #[doc = "Only requests to this alias, by its exact name."]
    pub alias: Option<String>,
    #[doc = "Only requests where an alias route fell back to a later step (`true`), or\n\
        where none did (`false`). A step that only tried its model again doesn't count."]
    pub fell_back: Option<bool>,
    #[doc = "Only requests to this endpoint, as the log names it."]
    #[param(value_type = Option<super::LoggedEndpoint>)]
    pub endpoint: Option<String>,
    #[doc = "Only requests that cost at least this much in the organization's\n\
        `currency`, as a decimal string such as `0.5`; turned into USD at the\n\
        latest ECB rate."]
    pub min_cost: Option<String>,
    #[doc = "Only requests that named this model or alias, exactly as the app sent it,\n\
        `provider/model` included. Unlike `alias`, it also finds requests whose name\n\
        didn't resolve, such as an alias that was deleted."]
    pub requested_model: Option<String>,
    #[doc = "Only requests the app tagged with this tag in the `kaeso-tags` header."]
    pub tag: Option<String>,
    #[doc = "Only requests whose error message contains this text, in any case: 1 to\n\
        200 characters, such as `quota`."]
    pub error_message: Option<String>,
    #[doc = "Only requests from this client app, as Kaeso names it from the user agent."]
    #[param(value_type = Option<super::ClientApp>)]
    pub client: Option<String>,
    #[doc = "Only requests a guardrail allowed, blocked or rewrote."]
    pub guardrail_action: Option<crate::services::guardrails::Action>,
    #[doc = "Only requests with a feedback score of this name; with `min_score` or\n\
        `max_score`, only when that score lies in the range."]
    #[param(example = "helpful")]
    pub feedback: Option<String>,
    #[doc = "Only requests with a feedback score of at least this value, from 0 to 1."]
    pub min_score: Option<f64>,
    #[doc = "Only requests with a feedback score of at most this value, from 0 to 1."]
    pub max_score: Option<f64>,
    #[doc = "Only requests filled in from this prompt of the library, by its id or by the\n\
        name it had when the request was made."]
    #[param(example = "support-reply")]
    pub prompt: Option<String>,
    #[doc = "With `prompt`, only requests filled in from this version of it."]
    pub prompt_version: Option<u32>,
    #[doc = "Only the requests of this eval run, its judge's included."]
    pub eval: Option<EvalRunId>,
    #[doc = "Only the requests of this session of a client app, such as the\n\
        `x-claude-code-session-id` Claude Code sends."]
    #[param(example = "1f0c6a44-8c1e-4f43-b3f4-2a8f6bd0a0e1")]
    pub client_session: Option<String>,
    #[doc = "Only the requests that serve this user prompt of a client session, such as\n\
        the `x-claude-code-prompt-id` Claude Code sends."]
    pub client_prompt: Option<String>,
    #[doc = "Only the requests this agent of a client session sent, such as the\n\
        `x-claude-code-agent-id` Claude Code sends for a subagent."]
    pub client_agent: Option<String>,
    #[doc = "Only requests of this kind, as the client app names it: Claude Code sends\n\
        `main`, `subagent`, `workflow`, `compaction` or `auxiliary`."]
    #[param(example = "compaction")]
    pub client_request_class: Option<String>,
    #[doc = "Only requests from this repository, as the log names it."]
    #[param(example = "git.example.com/acme/shop")]
    pub repository: Option<String>,
    #[doc = "Only requests from this branch."]
    #[param(example = "main")]
    pub branch: Option<String>,
    #[doc = "Only requests a `classify` step gave this label, or `else`."]
    #[param(example = "complex")]
    pub route_label: Option<String>,
    #[doc = "Only requests that tripped this rule."]
    pub agent_rule: Option<String>,
    #[doc = "Only requests from people who were in this group when they sent them."]
    #[param(value_type = Option<String>, example = "grp_01jz8k2m4n6p8q0r2s4t6v8w0y")]
    pub group: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(description = "What a request's cost is based on.")]
pub enum CostBasis {
    #[doc = "The provider's own usage, or units Kaeso counted from the request, such as images\n\
        or characters."]
    Reported,
    #[doc = "The length of the audio the request sent, read by Kaeso from the file's header\n\
        because the provider reported none."]
    Measured,
    #[doc = "Tokens Kaeso estimated, because the app went away or the provider reported no\n\
        usage."]
    Estimated,
    #[doc = "Nothing was billed: Kaeso or the provider refused or failed the request, the\n\
        response cache answered it, or it started a job that is billed when it ends."]
    #[serde(rename = "none")]
    NotBilled,
    #[doc = "What the source that reported an observed request, or the provider of a video\n\
        job, said it cost, because Kaeso has no price for what it made."]
    Source,
}

// Whose prices costed a request; the API document types it as a string, so the MCP tools that
// answer with log entries stay small.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoggedPriceSource {
    Kpmr,
    Project,
    Provider,
    Source,
}

impl LoggedPriceSource {
    fn of(stored: &str) -> Option<LoggedPriceSource> {
        match stored {
            "kpmr" => Some(LoggedPriceSource::Kpmr),
            "project" => Some(LoggedPriceSource::Project),
            "provider" => Some(LoggedPriceSource::Provider),
            "source" => Some(LoggedPriceSource::Source),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            LoggedPriceSource::Kpmr => "kpmr",
            LoggedPriceSource::Project => "project",
            LoggedPriceSource::Provider => "provider",
            LoggedPriceSource::Source => "source",
        }
    }
}

impl CostBasis {
    // Entries logged before `none` and `estimated` existed read as `reported`.
    fn of(stored: &str) -> CostBasis {
        match stored {
            "measured" => CostBasis::Measured,
            "estimated" => CostBasis::Estimated,
            "none" => CostBasis::NotBilled,
            "source" => CostBasis::Source,
            _ => CostBasis::Reported,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            CostBasis::Reported => "reported",
            CostBasis::Measured => "measured",
            CostBasis::Estimated => "estimated",
            CostBasis::NotBilled => "none",
            CostBasis::Source => "source",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(description = "What the response cache did with a request.")]
pub enum ResponseCacheResult {
    #[doc = "Answered from the cache."]
    Hit,
    #[doc = "Not in the cache; sent to the provider."]
    Miss,
    #[doc = "Not cacheable, or skipped by `Cache-Control`."]
    Bypass,
}

impl ResponseCacheResult {
    fn as_str(self) -> &'static str {
        match self {
            ResponseCacheResult::Hit => "hit",
            ResponseCacheResult::Miss => "miss",
            ResponseCacheResult::Bypass => "bypass",
        }
    }

    fn parse(s: &str) -> Option<ResponseCacheResult> {
        match s {
            "hit" => Some(ResponseCacheResult::Hit),
            "miss" => Some(ResponseCacheResult::Miss),
            "bypass" => Some(ResponseCacheResult::Bypass),
            _ => None,
        }
    }
}

fn bad_key() -> ApiError {
    ApiError::invalid(
        "key",
        "`key` must be an API key's id or `source:` and a source's id.",
    )
}

impl LogFilter {
    pub(crate) async fn filter(
        &self,
        state: &AppState,
        project: Uuid,
        money: &Money,
    ) -> ApiResult<Filter> {
        if let Some(s) = &self.source
            && !SOURCES.contains(&s.as_str())
        {
            return Err(ApiError::invalid(
                "source",
                "`source` must be `api`, `playground`, `eval`, `observed` or `route`.",
            ));
        }
        let (key, key_source) = match self.key.as_deref().map(str::trim) {
            None => (None, None),
            Some(k) => match k.strip_prefix("source:") {
                Some(s) => (
                    None,
                    Some(s.parse::<SourceId>().map_err(|_| bad_key())?.uuid()),
                ),
                None => (
                    Some(k.parse::<ApiKeyId>().map_err(|_| bad_key())?.uuid()),
                    None,
                ),
            },
        };
        if key_source.is_some() && self.source_id.is_some_and(|s| Some(s.uuid()) != key_source) {
            return Err(bad_key());
        }
        Ok(Filter {
            from: self
                .from
                .as_deref()
                .map(|s| parse_time("from", s))
                .transpose()?,
            to: self
                .to
                .as_deref()
                .map(|s| parse_time("to", s))
                .transpose()?,
            key,
            token_keys: if self.identity_provider_tokens == Some(true) {
                Some(kaeso_store::pg::model_tokens::ids(&state.pg, project).await?)
            } else {
                None
            },
            principal: self
                .user
                .map(|u| u.uuid())
                .or(self.service_account.map(|s| s.uuid())),
            model: self.model.clone(),
            provider: self.provider.as_deref().map(provider_filter).transpose()?,
            status: self.status,
            failed: self.failed,
            error_kind: self.error_kind.clone(),
            stream: self.stream,
            source: self.source.clone(),
            ingress_dialect: self
                .ingress_dialect
                .as_deref()
                .map(|d| dialect_filter("ingress_dialect", d))
                .transpose()?,
            egress_dialect: self
                .egress_dialect
                .as_deref()
                .map(|d| dialect_filter("egress_dialect", d))
                .transpose()?,
            response_cache: self.response_cache.map(|c| c.as_str().to_owned()),
            min_duration_ms: self.min_duration_ms,
            alias: self.alias.clone(),
            fell_back: self.fell_back,
            endpoint: self.endpoint.as_deref().map(endpoint_filter).transpose()?,
            min_cost: self
                .min_cost
                .as_deref()
                .map(|c| cost_filter(c, money))
                .transpose()?,
            requested_model: self.requested_model.clone(),
            tag: self.tag.as_deref().map(tag_filter).transpose()?,
            error_message: self
                .error_message
                .as_deref()
                .map(message_filter)
                .transpose()?,
            client: self.client.as_deref().map(client_filter).transpose()?,
            guardrail_action: self.guardrail_action.map(|a| a.as_str().to_owned()),
            source_id: self.source_id.map(|s| s.uuid()).or(key_source),
            score: self.score_filter()?,
            prompt_id: self.prompt_id(),
            prompt_name: self.prompt.clone().filter(|_| self.prompt_id().is_none()),
            prompt_version: self.prompt_version()?,
            eval_run_id: self.eval.map(|e| e.uuid()),
            client_session: client_id_filter("client_session", self.client_session.as_deref())?,
            client_prompt: client_id_filter("client_prompt", self.client_prompt.as_deref())?,
            client_agent: client_id_filter("client_agent", self.client_agent.as_deref())?,
            client_request_class: self
                .client_request_class
                .as_deref()
                .map(class_filter)
                .transpose()?,
            repository: self
                .repository
                .as_deref()
                .map(repository_filter)
                .transpose()?,
            branch: self.branch.as_deref().map(branch_filter).transpose()?,
            route_label: self.route_label.as_deref().map(label_filter).transpose()?,
            agent_rule: self
                .agent_rule
                .as_deref()
                .map(|r| {
                    kaeso_core::agent_protection::Rule::parse(r)
                        .map(|r| r.as_str().to_owned())
                        .ok_or_else(|| {
                            ApiError::invalid(
                                "agent_rule",
                                "Use `repeats`, `errors`, `stalls` or `bursts`.",
                            )
                        })
                })
                .transpose()?,
            group: self
                .group
                .as_deref()
                .map(|g| {
                    g.trim()
                        .parse::<kaeso_core::id::GroupId>()
                        .map(|id| id.to_string())
                        .map_err(|_| ApiError::invalid("group", "`group` must be a group id."))
                })
                .transpose()?,
        })
    }

    fn prompt_id(&self) -> Option<Uuid> {
        self.prompt
            .as_deref()
            .and_then(|p| p.parse::<PromptId>().ok())
            .map(|id| id.uuid())
    }

    fn prompt_version(&self) -> ApiResult<Option<u32>> {
        match (self.prompt_version, &self.prompt) {
            (Some(_), None) => Err(ApiError::invalid(
                "prompt_version",
                "`prompt_version` goes with `prompt`; name the prompt too.",
            )),
            (Some(0), _) => Err(ApiError::invalid(
                "prompt_version",
                "`prompt_version` is a version number from 1.",
            )),
            (v, _) => Ok(v),
        }
    }

    fn score_filter(&self) -> ApiResult<Option<ch::ScoreFilter>> {
        if self.feedback.is_none() && self.min_score.is_none() && self.max_score.is_none() {
            return Ok(None);
        }
        if let Some(name) = &self.feedback
            && !feedback::valid_name(name)
        {
            return Err(ApiError::invalid(
                "feedback",
                feedback::Invalid::Name
                    .message()
                    .replace("`name`", "`feedback`"),
            ));
        }
        for (param, value) in [("min_score", self.min_score), ("max_score", self.max_score)] {
            if value.is_some_and(|v| !(0.0..=1.0).contains(&v)) {
                return Err(ApiError::invalid(
                    param,
                    format!("`{param}` must be a number from 0 to 1."),
                ));
            }
        }
        Ok(Some(ch::ScoreFilter {
            name: self.feedback.clone(),
            min: self.min_score,
            max: self.max_score,
        }))
    }
}

fn client_id_filter(field: &str, id: Option<&str>) -> ApiResult<Option<String>> {
    match id {
        None => Ok(None),
        Some(id) if client_session::valid_id(id) => Ok(Some(id.to_owned())),
        Some(_) => Err(ApiError::invalid(
            field,
            format!("`{field}` must be 1 to 128 printable ASCII characters."),
        )),
    }
}

fn class_filter(c: &str) -> ApiResult<String> {
    if client_session::valid_class(c) {
        Ok(c.to_owned())
    } else {
        Err(ApiError::invalid(
            "client_request_class",
            "`client_request_class` must be 1 to 32 lowercase letters, digits, `_` or `-`.",
        ))
    }
}

fn repository_filter(r: &str) -> ApiResult<String> {
    if client_session::valid_repository(r) {
        Ok(r.to_owned())
    } else {
        Err(ApiError::invalid(
            "repository",
            "`repository` must be a host and path such as `git.example.com/acme/shop`.",
        ))
    }
}

fn branch_filter(b: &str) -> ApiResult<String> {
    if client_session::valid_branch(b) {
        Ok(b.to_owned())
    } else {
        Err(ApiError::invalid(
            "branch",
            "`branch` must be 1 to 200 characters without line breaks or `:`.",
        ))
    }
}

fn client_filter(c: &str) -> ApiResult<String> {
    client_names()
        .into_iter()
        .find(|known| *known == c)
        .map(str::to_owned)
        .ok_or_else(|| {
            ApiError::invalid(
                "client",
                "`client` must be a client app, such as `codex` or `other`.",
            )
        })
}

fn message_filter(m: &str) -> ApiResult<String> {
    if (1..=200).contains(&m.chars().count()) {
        Ok(m.to_owned())
    } else {
        Err(ApiError::invalid(
            "error_message",
            "`error_message` must be 1 to 200 characters.",
        ))
    }
}

fn tag_filter(t: &str) -> ApiResult<String> {
    if crate::model_api::pipeline::valid_tag(t) {
        Ok(t.to_owned())
    } else {
        Err(ApiError::invalid(
            "tag",
            "`tag` must be 1 to 64 lowercase letters, digits, `.`, `_`, `:` or `-`.",
        ))
    }
}

fn endpoint_filter(e: &str) -> ApiResult<String> {
    crate::services::logs::ENDPOINTS
        .iter()
        .find(|known| **known == e)
        .map(|known| (*known).to_owned())
        .ok_or_else(|| {
            ApiError::invalid(
                "endpoint",
                "`endpoint` must be an endpoint, such as `responses`.",
            )
        })
}

// Up to the log's 12 decimal places, and never negative.
fn cost_filter(c: &str, money: &Money) -> ApiResult<String> {
    use std::str::FromStr as _;
    rust_decimal::Decimal::from_str(c.trim())
        .ok()
        .filter(|d| !d.is_sign_negative() && d.scale() <= 12)
        .and_then(|d| money.to_usd(d))
        .map(|d| d.round_dp(12).normalize().to_string())
        .ok_or_else(|| {
            ApiError::invalid("min_cost", "`min_cost` must be an amount, such as `0.5`.")
        })
}

const SOURCES: [&str; 5] = ["api", "playground", "eval", "observed", "route"];

fn label_filter(label: &str) -> ApiResult<String> {
    let label = label.trim();
    if label == route::ELSE_LABEL || route::valid_label(label) {
        Ok(label.to_owned())
    } else {
        Err(ApiError::invalid(
            "route_label",
            "`route_label` must be a label, such as `complex`, or `else`.",
        ))
    }
}

fn dialect_filter(field: &str, d: &str) -> ApiResult<String> {
    DialectId::ALL
        .iter()
        .find(|known| known.as_str() == d)
        .map(|known| known.as_str().to_owned())
        .ok_or_else(|| {
            ApiError::invalid(
                field,
                format!("`{field}` must be a format, such as `openai_responses`."),
            )
        })
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "Token counts of a request.")]
pub struct UsageView {
    #[doc = "Uncached input tokens."]
    pub input_tokens: u64,
    #[doc = "Output tokens (reasoning included)."]
    pub output_tokens: u64,
    #[doc = "Cache reads."]
    pub cache_read_tokens: u64,
    #[doc = "Cache writes."]
    pub cache_write_tokens: u64,
    #[doc = "Reasoning tokens."]
    pub reasoning_tokens: u64,
    #[doc = "Whether these counts are partly estimated: the stream ended (the app\n\
        went away, or the provider's stream broke off) before the provider\n\
        reported its final usage. Input then comes from the provider's\n\
        report at the start of the stream or its token-counting endpoint\n\
        (else about 4 bytes of the request per token), output from the\n\
        content received (at least one token per delta and per 4 bytes).\n\
        Costs and limits use the same numbers."]
    pub estimated: bool,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "The prompt a request was filled in from.")]
pub struct LogPromptView {
    #[doc = "The prompt's id."]
    pub id: PromptId,
    #[doc = "Its name when the request was made."]
    #[schema(example = "support-reply")]
    pub name: String,
    #[doc = "The version filled in."]
    #[schema(example = 3)]
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[schema(
    description = "The session, prompt and agent of the client app, such as Claude Code, that sent a request."
)]
pub struct LogClientSessionView {
    #[doc = "The session's id, such as Claude Code's `x-claude-code-session-id`."]
    #[schema(example = "1f0c6a44-8c1e-4f43-b3f4-2a8f6bd0a0e1")]
    pub id: String,
    #[doc = "The user prompt the request serves, subagent turns included; `null` for a\n\
        request the client tied to no prompt, such as a session title. Claude Code sends\n\
        it only with `CLAUDE_CODE_GATEWAY_HINT_HEADERS=1`."]
    pub prompt_id: Option<String>,
    #[doc = "The agent that sent the request; `null` for the session's main agent."]
    pub agent_id: Option<String>,
    #[doc = "The agent that started that agent; `null` unless it is nested."]
    pub parent_agent_id: Option<String>,
    #[doc = "What kind of agent sent it, such as `Explore`, `Plan` or `general-purpose`;\n\
        `null` for the main agent, and for a subagent's compactions and side requests."]
    #[schema(example = "Explore")]
    pub agent_type: Option<String>,
    #[doc = "What the request is to the client: Claude Code sends `main`, `subagent`,\n\
        `workflow`, `compaction` or `auxiliary`, only with\n\
        `CLAUDE_CODE_GATEWAY_HINT_HEADERS=1`; `null` when it sent none."]
    #[schema(example = "main")]
    pub request_class: Option<String>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "A request log entry.")]
pub struct LogView {
    #[doc = "The request id (also in `kaeso-request-id`)."]
    pub id: String,
    #[doc = "Arrival."]
    #[serde(with = "time::serde::rfc3339")]
    pub started_at: OffsetDateTime,
    #[doc = "Total time in milliseconds; `null` when it isn't known, for an observed request\n\
        whose source sends no timing."]
    pub duration_ms: Option<u32>,
    #[doc = "Time to the provider's first byte, in milliseconds."]
    pub ttfb_ms: Option<u32>,
    #[doc = "Time the app took to send the request body, in microseconds, from\n\
        when Kaeso began reading it until all of it had arrived; `null` when\n\
        it wasn't recorded."]
    pub request_upload_us: Option<u32>,
    #[doc = "Kaeso's own time before it called the provider, in microseconds:\n\
        the key, decoding, the catalogue, the provider credential, limits\n\
        and encoding, without the request upload; `null` when the request\n\
        ended before reaching the provider."]
    pub overhead_us: Option<u32>,
    #[doc = "The key; `null` for requests without one: those from the Playground\n\
        (`source` `playground`) and those a source reported (`observed`)."]
    pub key_id: Option<ApiKeyId>,
    #[doc = "Where the request came from: `api` (the model API, with a key),\n\
        `playground` (the console's Playground, as the member), `eval` (an eval run, as\n\
        the member who started it), `observed` (a source reported it; Kaeso didn't make\n\
        it) or `route` (a `classify` step labelling `routed_for`)."]
    #[schema(example = "api")]
    pub source: String,
    #[doc = "The source that reported an observed request; `null` for the gateway's own."]
    pub source_id: Option<SourceId>,
    #[doc = "`user` or `service_account`."]
    pub principal_kind: String,
    #[doc = "The user or service account."]
    pub principal_id: String,
    #[doc = "The endpoint, e.g. `chat/completions` or `decisions`, or the Gemini method on\n\
        the model, e.g. `models:generateContent`."]
    pub endpoint: String,
    #[doc = "The format the app sent."]
    pub ingress_dialect: String,
    #[doc = "The format Kaeso sent to the provider; empty when no provider was called."]
    pub egress_dialect: String,
    #[doc = "The provider."]
    pub provider: String,
    #[doc = "The model the app named."]
    pub requested_model: String,
    #[doc = "The provider model called."]
    pub model: String,
    #[doc = "The reasoning effort the request asked the model for, such as `high`: as Kaeso\n\
        sent it to the provider, once adapted to the model, or as a source reported it,\n\
        such as from a model named with its effort level (`gemini-3.8-flash-low`). `null`\n\
        when the request named none, and for requests logged before Kaeso recorded it."]
    #[schema(example = "high")]
    pub reasoning_effort: Option<String>,
    #[doc = "The request's feedback scores, by name."]
    pub feedback: Vec<FeedbackView>,
    #[doc = "The prompt of the project's library the request was filled in from; `null`\n\
        for a request without one."]
    pub prompt: Option<LogPromptView>,
    #[doc = "The eval run the request was part of; `null` for every other request."]
    pub eval_run_id: Option<EvalRunId>,
    #[doc = "The session, prompt and agent of the client app that sent the request, from\n\
        headers such as Claude Code's `x-claude-code-session-id`, or as a source reported\n\
        them; `null` when it named no session."]
    pub client_session: Option<LogClientSessionView>,
    #[doc = "Streamed."]
    pub stream: bool,
    #[doc = "The request's status: the HTTP status sent to the app; for a stream\n\
        that failed after its headers were sent, the status of the failure\n\
        (the provider's error status, else 502; 504 for a timeout); 499 when\n\
        the app went away before the end."]
    pub status: u16,
    #[doc = "The error kind, for failures: a kpp error kind (`invalid_request`,\n\
        `authentication`, `permission_denied`, `not_found`,\n\
        `request_too_large`, `rate_limited`, `overloaded`,\n\
        `context_too_long`, `content_filtered`, `unsupported`, `timeout`,\n\
        `billing`, `provider_error`), `stream_interrupted` when the\n\
        provider's stream broke off after the reply had started,\n\
        `client_disconnected` when the app went away before the end, or\n\
        `client_stalled` when the app stopped reading a stream for longer\n\
        than the stream idle timeout and Kaeso ended it."]
    pub error_kind: Option<String>,
    #[doc = "The error message, for failures."]
    pub error_message: Option<String>,
    #[doc = "Tokens."]
    pub usage: UsageView,
    #[doc = "Cost in USD at the prices of request time."]
    #[schema(value_type = String)]
    pub cost: String,
    #[doc = "Whether the cost is known. `false` when the model has no price for what the\n\
        request made or heard, such as a video model without a price per clip or a model\n\
        without a price per web search; `cost` then holds only what has a price."]
    pub cost_known: bool,
    #[doc = "`cost` in `currency`, at the ECB rate of the request's day (the latest for\n\
        days before the install's first rates); the same as `cost` in USD, and `null`\n\
        when the cost is unknown."]
    #[schema(example = "0.0042")]
    pub converted_cost: Option<String>,
    #[doc = "The organization's currency, which `converted_cost` is in."]
    #[schema(example = "EUR")]
    pub currency: String,
    #[doc = "What the cost rests on: `none` when nothing was billed, `measured` by Kaeso\n\
        when the provider bills by the length of audio it was sent but reported none\n\
        and Kaeso read the length from the file's header, `estimated` when Kaeso\n\
        estimated the tokens, `source` when Kaeso has no price for what the request\n\
        made and bills what its source or, for a video job, its provider said it cost,\n\
        or `reported` by the provider. Entries logged before `none` and `estimated`\n\
        existed say `reported`."]
    pub cost_basis: CostBasis,
    #[doc = "Whose prices costed it: `kpmr`, `project` (its own price or percentage),\n\
        `provider` (a charge it reported) or `source`; `null` when nothing was charged."]
    #[schema(value_type = Option<String>)]
    pub price_source: Option<LoggedPriceSource>,
    #[doc = "The project price version that costed it."]
    #[schema(value_type = Option<String>)]
    pub price_id: Option<kaeso_core::id::ProjectPriceId>,
    #[doc = "The token prices that costed it, in USD per million tokens, for its prompt's\n\
        length."]
    #[schema(value_type = Option<Object>)]
    pub prices: Option<kaeso_core::catalogue::Fields>,
    #[doc = "User agent."]
    pub user_agent: String,
    #[doc = "Client address."]
    pub client_ip: String,
    #[doc = "The provider's request id."]
    pub upstream_request_id: String,
    #[doc = "Whether content was logged."]
    pub has_content: bool,
    #[doc = "For streamed requests: how far the stream got."]
    pub stream_progress: Option<StreamProgressView>,
    #[doc = "The prompt-cache breakpoints (`cache_control`) in the request Kaeso\n\
        encoded for the provider, for requests in Anthropic's format\n\
        (`anthropic_messages`); `0` means Kaeso marked nothing. Anthropic then\n\
        caches nothing, but Anthropic-compatible providers may cache by\n\
        themselves, so `usage` says what was read and written. The\n\
        count stays when sending the encoded request then failed. `null` for\n\
        other formats, for requests refused before Kaeso encoded them and for\n\
        requests logged before Kaeso recorded it."]
    pub cache_breakpoints: Option<u16>,
    #[doc = "What the project's response cache did: `hit` (answered from the\n\
        cache, at no provider cost), `miss` (sent to the provider) or `bypass`\n\
        (not cacheable, such as a stream, or skipped by `Cache-Control`);\n\
        `null` when the cache was off."]
    pub response_cache: Option<ResponseCacheResult>,
    #[doc = "The alias the app named, whose route chose the model; `null` when the\n\
        app named a model."]
    #[schema(example = "chat-default")]
    pub alias: Option<String>,
    #[doc = "The model line the request named, such as `claude-opus-latest`, whose\n\
        target answered as `model`; `null` when it named no line."]
    #[schema(example = "claude-opus-latest")]
    pub line: Option<String>,
    #[doc = "The tries that failed before the one that answered, or before the last\n\
        one, in the order they were made: the steps of the alias's route that fell\n\
        back, and the tries a step made again after a short-lived failure\n\
        (`retried`)."]
    pub fallbacks: Vec<FallbackView>,
    #[doc = "What each `best` step of the alias's route chose for the request, in the\n\
        order it passed them; empty for a route without one."]
    pub route_choices: Vec<RouteChoiceView>,
    #[doc = "The labels the route's `classify` steps gave, in order."]
    pub route_labels: Vec<RouteLabelView>,
    #[doc = "For a request a `classify` step sent, the request it labelled."]
    pub routed_for: Option<kaeso_core::id::RequestId>,
    #[doc = "Agent protection rules it tripped."]
    pub agent_tripped: Vec<AgentTrippedView>,
    #[doc = "The groups the person who sent it was in at the time; empty for service\n\
        accounts, people in no group and requests logged before groups were recorded."]
    #[schema(value_type = Vec<String>, example = json!(["grp_01jz8k2m4n6p8q0r2s4t6v8w0y"]))]
    pub groups: Vec<String>,
    #[doc = "The searches Kaeso capped an uncapped web search at, for a spend budget."]
    pub search_cap: Option<u16>,
    #[doc = "The model a provider's router chose for the request, by the provider's id, when\n\
        `model` is such a router, as `openrouter/auto` is, or a model outside the project that\n\
        the provider says answered instead of `model`; `null` for other requests."]
    #[schema(example = "openai/gpt-5.4-mini")]
    pub chosen_model: Option<String>,
    #[doc = "What a media request took and made, such as images; `null` for other requests."]
    pub media: Option<MediaView>,
    #[doc = "The app's own tags from the `kaeso-tags` header, in the order it sent them."]
    #[schema(example = json!(["checkout", "eval-42"]))]
    pub tags: Vec<String>,
    #[doc = "The client app the user agent names, such as `codex` or `openai-python`;\n\
        `other` for one Kaeso doesn't know, `null` only when an app sent no user agent."]
    #[schema(value_type = Option<super::ClientApp>)]
    pub client: Option<String>,
    #[doc = "The client's name; for `other`, the one its user agent gives."]
    #[schema(example = "Codex")]
    pub client_name: Option<String>,
    #[doc = "The version the user agent gives beside that name."]
    #[schema(example = "0.59.0")]
    pub client_version: Option<String>,
    #[doc = "The repository a coding tool worked in: host and path, or a local folder's\n\
        name; `null` without one."]
    #[schema(example = "git.example.com/acme/shop")]
    pub repository: Option<String>,
    #[doc = "The branch it worked on; `null` without one."]
    #[schema(example = "main")]
    pub branch: Option<String>,
    #[doc = "The guardrails that checked the request and its reply, in the order they ran."]
    pub guardrails: Vec<GuardrailRunView>,
    #[doc = "The provider key that paid for the request, the last one it was sent with.\n\
        `null` when no provider was sent the request, and for requests logged before\n\
        Kaeso recorded it."]
    pub billed_to: Option<kaeso_core::id::CredentialId>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "One guardrail's check of a request or its reply.")]
pub struct GuardrailRunView {
    #[doc = "The guardrail."]
    pub guardrail: GuardrailId,
    #[doc = "Its name when it ran."]
    #[schema(example = "PII check")]
    pub name: String,
    #[doc = "When it checked."]
    pub phase: crate::services::guardrails::Phase,
    #[doc = "What it did; for a guardrail without a usable answer, what its On error setting\n\
        chose."]
    pub action: crate::services::guardrails::Action,
    #[doc = "The category the guardrail named, such as `pii`."]
    #[schema(example = "pii")]
    pub category: Option<String>,
    #[doc = "Why the guardrail gave no usable answer; `action` then follows its On error\n\
        setting."]
    pub failure: Option<crate::services::guardrails::Failure>,
    #[doc = "The HTTP status of a guardrail that answered with an error or no verdict."]
    pub status: Option<u16>,
    #[doc = "How long the guardrail took, in milliseconds."]
    pub duration_ms: u64,
    #[doc = "For built-in rules: how many values each kind found, such as `api_key`; never the\n\
        values."]
    #[schema(example = json!({ "api_key": 1 }))]
    pub found: std::collections::BTreeMap<String, u32>,
}

fn guardrail_runs(stored: &str) -> Vec<GuardrailRunView> {
    if stored.is_empty() {
        return Vec::new();
    }
    serde_json::from_str::<Vec<crate::services::guardrails::Run>>(stored)
        .unwrap_or_default()
        .into_iter()
        .map(|r| GuardrailRunView {
            guardrail: GuardrailId::from_uuid(r.guardrail),
            name: r.name,
            phase: r.phase,
            action: r.action,
            category: r.category,
            failure: r.failure,
            status: r.status,
            duration_ms: r.duration_ms,
            found: r.found,
        })
        .collect()
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "The media units of a request, such as the images it sent and made.")]
pub struct MediaView {
    #[doc = "The unit: `image`, `character` (text to speak), `millisecond` (audio), `video`\n\
        (videos made, with their milliseconds as the output) or `query` (the queries a rerank\n\
        was billed for)."]
    #[schema(example = "image")]
    pub unit: String,
    #[doc = "Units the app sent, such as the images of an edit, the characters to speak or\n\
        the length of the audio to transcribe; for `video`, the videos asked for or made."]
    pub input: u64,
    #[doc = "Units the provider made, such as images or the length of a sound or of videos."]
    pub output: u64,
    #[doc = "The size, quality, resolution, mode and style the request asked for or the\n\
        provider reported, such as `1024x1024 high` or `720p pro`, or the audio format or\n\
        transcript form, such as `mp3` or `verbose_json`; empty when unknown."]
    #[schema(example = "1024x1024 high")]
    pub detail: String,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(
    description = "A step of an alias's route that failed or was skipped, so the request moved on."
)]
pub struct FallbackView {
    #[doc = "The catalogue entry the step called."]
    pub catalogue_model_id: CatalogueModelId,
    #[doc = "Where the step is in the route, as in a trace."]
    #[schema(example = "route.fallback")]
    pub path: String,
    #[doc = "The model as `provider/model`."]
    #[schema(example = "openai/gpt-5")]
    pub model: String,
    #[doc = "The status the step failed with."]
    #[schema(example = 503)]
    pub status: u16,
    #[doc = "The error kind, as in `error_kind`."]
    #[schema(example = "overloaded")]
    pub error_kind: String,
    #[doc = "The error message."]
    pub error_message: String,
    #[doc = "How long the step took, in milliseconds; 0 when it was skipped."]
    pub duration_ms: u64,
    #[doc = "The step wasn't tried because it failed moments ago for a reason that\n\
        lasts; `status` and the error are from that failure."]
    pub skipped: bool,
    #[doc = "The step tried the same model again after this try, which failed for a\n\
        moment: the provider couldn't be reached, answered 5xx or was overloaded."]
    pub retried: bool,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(
    description = "What a `best` step of an alias's route chose for a request, and by which numbers."
)]
pub struct RouteChoiceView {
    #[doc = "Where the step is in the route, as in a trace."]
    #[schema(example = "route")]
    pub path: String,
    #[doc = "What the step compared its branches by."]
    pub by: kaeso_core::catalogue::route::BestBy,
    #[doc = "The branch the request tried first, from 0."]
    pub branch: u32,
    #[doc = "The branch went first to be measured, not for its numbers."]
    pub explored: bool,
    #[doc = "Every branch in the route's order."]
    pub branches: Vec<RouteChoiceBranchView>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(
    description = "A branch a `best` step compared, with its number when the request arrived."
)]
pub struct RouteChoiceBranchView {
    #[doc = "The first model the request reaches in the branch, as `provider/model`;\n\
        `null` when the key may not use it."]
    #[schema(example = "openai/gpt-5")]
    pub model: Option<String>,
    #[doc = "The number in the unit of `by`: for `latency` milliseconds to the first\n\
        token of a streamed request or to the whole reply of another, for\n\
        `throughput` output tokens per 1000 seconds, for `cost` billionths of a US\n\
        dollar, for `least_busy` requests in flight. `null` when it wasn't known or\n\
        the key may not use the branch's model."]
    #[schema(example = 412)]
    pub value: Option<u64>,
    #[doc = "For `latency` and `throughput`: how many recent requests the number\n\
        averaged."]
    #[schema(example = 37)]
    pub samples: Option<u32>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "The label a `classify` step of an alias's route gave a request.")]
pub struct RouteLabelView {
    #[doc = "Where the step is in the route, as in a trace."]
    #[schema(example = "route")]
    pub path: String,
    #[doc = "The decision model; `null` once it left the catalogue."]
    #[schema(example = "perplexity/pplx-decider-flash-v1.2")]
    pub model: Option<String>,
    #[doc = "The label, or `else`."]
    #[schema(example = "complex")]
    pub label: String,
    #[doc = "Why the request took `else`."]
    pub unclassified: Option<kaeso_core::catalogue::route::Unclassified>,
    #[doc = "The label's probability in percent."]
    #[schema(example = 91.25)]
    pub probability: Option<f64>,
    #[doc = "Reused from an earlier request with the same text."]
    pub cached: bool,
    #[doc = "Milliseconds the request waited for the label."]
    pub duration_ms: u64,
    #[doc = "The decision request, if one was sent."]
    pub request_id: Option<kaeso_core::id::RequestId>,
}

fn route_labels(stored: &str) -> Vec<RouteLabelView> {
    if stored.is_empty() {
        return Vec::new();
    }
    let read: Vec<crate::model_api::hooks::Classified> = serde_json::from_str(stored)
        .unwrap_or_else(|e| {
            tracing::warn!(error = %e, "a request log entry's route labels cannot be read");
            Vec::new()
        });
    read.into_iter()
        .map(|c| RouteLabelView {
            path: c.path,
            model: c.model,
            label: c.label,
            unclassified: c.unclassified,
            probability: c.basis_points.map(|bp| f64::from(bp) / 100.0),
            cached: c.cached,
            duration_ms: c.duration_ms,
            request_id: c.request_id.map(kaeso_core::id::RequestId::from_uuid),
        })
        .collect()
}

fn route_choices(stored: &str) -> Vec<RouteChoiceView> {
    if stored.is_empty() {
        return Vec::new();
    }
    let read: Vec<crate::model_api::hooks::Chose> =
        serde_json::from_str(stored).unwrap_or_else(|e| {
            tracing::warn!(error = %e, "a request log entry's route choices cannot be read");
            Vec::new()
        });
    read.into_iter()
        .map(|c| RouteChoiceView {
            path: c.path,
            by: c.by,
            branch: c.branch,
            explored: c.explored,
            branches: c
                .branches
                .into_iter()
                .map(|b| RouteChoiceBranchView {
                    model: b.model,
                    value: b.value,
                    samples: b.samples,
                })
                .collect(),
        })
        .collect()
}

fn fallbacks(stored: &str) -> Vec<FallbackView> {
    if stored.is_empty() {
        return Vec::new();
    }
    let read: Vec<crate::model_api::hooks::FellBack> =
        serde_json::from_str(stored).unwrap_or_else(|e| {
            tracing::warn!(error = %e, "a request log entry's fallbacks cannot be read");
            Vec::new()
        });
    read.into_iter()
        .map(|f| FallbackView {
            catalogue_model_id: CatalogueModelId::from_uuid(f.catalogue_model_id),
            path: f.path,
            model: f.model,
            status: f.status,
            error_kind: f.error_kind,
            error_message: f.error_message,
            duration_ms: f.duration_ms,
            skipped: f.skipped,
            retried: f.retried,
        })
        .collect()
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "How far a streamed reply got.")]
pub struct StreamProgressView {
    #[doc = "Stream events decoded from the provider."]
    pub events: u32,
    #[doc = "Bytes written to the app, keepalives included."]
    pub bytes: u64,
    #[doc = "Time from the request's arrival to the first reply bytes written to\n\
        the app, in milliseconds; `null` when none were."]
    pub first_byte_ms: Option<u32>,
    #[doc = "Keepalives the gateway wrote: after the keepalive interval without\n\
        output, and in place of what it held back or the app's format can't show."]
    pub keepalives: u32,
    #[doc = "Kaeso's time decoding the provider's events and encoding them for the\n\
        app, in microseconds, without the waits for the provider or the app;\n\
        `null` when it wasn't recorded."]
    pub processing_us: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, ToSchema)]
#[schema(description = "A feedback score of a request.")]
pub struct FeedbackView {
    #[doc = "The score's name; a request has one score of each name."]
    #[schema(example = "helpful")]
    pub name: String,
    #[doc = "The score from 0 to 1; `true` is 1 and `false` is 0."]
    #[schema(example = 1.0)]
    pub score: f64,
    #[doc = "How the score was sent: `number` or `boolean`."]
    #[schema(example = "boolean")]
    pub kind: String,
    #[doc = "The comment sent with the score; `null` without one, and for callers\n\
        without `logs.content.view`."]
    pub comment: Option<String>,
    #[doc = "The app's own name for the person who gave the score; `null` without one."]
    #[schema(example = "user-4821")]
    pub user: Option<String>,
    #[doc = "Who sent the score: an API key (`key`), a member (`user`) or a service\n\
        account (`service_account`)."]
    #[schema(example = "key")]
    pub author_kind: String,
    #[doc = "The id of that key, member or service account."]
    #[schema(example = "key_01m7h88803ep3sk3rt84ynzy2c")]
    pub author_id: String,
    #[doc = "When the score was last set."]
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

fn feedback_view(r: &FeedbackRow, comments: bool) -> FeedbackView {
    let none = |s: &str| (!s.is_empty()).then(|| s.to_owned());
    let author_id = match r.author_kind.as_str() {
        "key" => ApiKeyId::from_uuid(r.author_id).to_string(),
        "user" => UserId::from_uuid(r.author_id).to_string(),
        _ => ServiceAccountId::from_uuid(r.author_id).to_string(),
    };
    FeedbackView {
        name: r.name.clone(),
        score: r.score,
        kind: r.kind.clone(),
        comment: none(&r.comment).filter(|_| comments),
        user: none(&r.end_user),
        author_kind: r.author_kind.clone(),
        author_id,
        updated_at: r.updated_at,
    }
}

/// The scores of these requests, each with the uuid of the request it belongs to.
pub(crate) async fn feedback_of(
    clickhouse: &ClickHouse,
    org: Uuid,
    project: Uuid,
    requests: &[Uuid],
    comments: bool,
) -> Result<Vec<(Uuid, FeedbackView)>, kaeso_store::StoreError> {
    Ok(
        feedback_store::of_requests(clickhouse, org, project, requests)
            .await?
            .iter()
            .map(|r| (r.request_id, feedback_view(r, comments)))
            .collect(),
    )
}

fn scored(mut v: LogView, request: Uuid, scores: &[(Uuid, FeedbackView)]) -> LogView {
    v.feedback = scores
        .iter()
        .filter(|(id, _)| *id == request)
        .map(|(_, f)| f.clone())
        .collect();
    v
}

fn converted(mut v: LogView, money: &Money) -> LogView {
    if v.cost_known
        && let Ok(cost) = v.cost.parse::<rust_decimal::Decimal>()
    {
        v.converted_cost = money.text_on(cost, v.started_at.date());
    }
    v.currency.clone_from(&money.code);
    v
}

const MAX_OTHER_CLIENTS: usize = 3;

fn other_clients(user_agents: &[String]) -> Vec<String> {
    let names: std::collections::BTreeSet<String> = user_agents
        .iter()
        .filter_map(|ua| client_seen(ua, "").name)
        .collect();
    names.into_iter().take(MAX_OTHER_CLIENTS).collect()
}

fn view(r: &LogRow) -> LogView {
    let principal_id = if r.principal_kind == "user" {
        UserId::from_uuid(r.principal_id).to_string()
    } else {
        ServiceAccountId::from_uuid(r.principal_id).to_string()
    };
    let none = |s: &str| (!s.is_empty()).then(|| s.to_owned());
    let client = client_seen(&r.user_agent, &r.source);
    LogView {
        feedback: Vec::new(),
        id: RequestId::from_uuid(r.request_id).to_string(),
        started_at: r.started_at,
        duration_ms: (r.source != "observed" || r.duration_ms > 0).then_some(r.duration_ms),
        ttfb_ms: r.ttfb_ms,
        request_upload_us: r.request_upload_us,
        overhead_us: r.overhead_us,
        key_id: (!r.key_id.is_nil()).then(|| ApiKeyId::from_uuid(r.key_id)),
        source: r.source.clone(),
        source_id: (!r.source_id.is_nil()).then(|| SourceId::from_uuid(r.source_id)),
        principal_kind: r.principal_kind.clone(),
        principal_id,
        endpoint: r.endpoint.clone(),
        ingress_dialect: r.ingress_dialect.clone(),
        egress_dialect: r.egress_dialect.clone(),
        provider: r.provider.clone(),
        requested_model: r.requested_model.clone(),
        model: r.resolved_model.clone(),
        reasoning_effort: none(&r.reasoning_effort),
        stream: r.stream,
        status: r.status,
        error_kind: none(&r.error_kind),
        error_message: none(&r.error_message),
        usage: UsageView {
            input_tokens: r.input_tokens,
            output_tokens: r.output_tokens,
            cache_read_tokens: r.cache_read_tokens,
            cache_write_tokens: r.cache_write_tokens,
            reasoning_tokens: r.reasoning_tokens,
            estimated: r.usage_estimated,
        },
        cost: cost_from_raw(r.cost).to_string(),
        cost_known: r.cost_known,
        converted_cost: None,
        currency: kaeso_core::currency::USD.to_owned(),
        cost_basis: CostBasis::of(&r.cost_basis),
        price_source: LoggedPriceSource::of(&r.price_source),
        price_id: (!r.price_id.is_nil())
            .then(|| kaeso_core::id::ProjectPriceId::from_uuid(r.price_id)),
        prices: (!r.prices.is_empty())
            .then(|| {
                crate::services::catalogue::stored_prices(
                    serde_json::from_str(&r.prices).ok().as_ref(),
                )
            })
            .flatten(),
        user_agent: r.user_agent.clone(),
        client_ip: r.client_ip.clone(),
        upstream_request_id: r.upstream_request_id.clone(),
        has_content: r.has_content,
        stream_progress: r.stream.then_some(StreamProgressView {
            events: r.stream_events,
            bytes: r.stream_bytes,
            first_byte_ms: r.stream_first_byte_ms,
            keepalives: r.stream_keepalives,
            processing_us: r.stream_processing_us,
        }),
        cache_breakpoints: r.cache_breakpoints,
        response_cache: ResponseCacheResult::parse(&r.response_cache),
        alias: none(&r.alias),
        line: none(&r.line),
        fallbacks: fallbacks(&r.fallbacks),
        route_choices: route_choices(&r.route_choices),
        route_labels: route_labels(&r.route_classified),
        routed_for: (!r.routed_for.is_nil())
            .then(|| kaeso_core::id::RequestId::from_uuid(r.routed_for)),
        agent_tripped: serde_json::from_str(&r.agent_tripped).unwrap_or_default(),
        groups: r.groups.clone(),
        search_cap: (r.search_cap > 0).then_some(r.search_cap),
        chosen_model: none(&r.chosen_model),
        prompt: (!r.prompt_id.is_nil()).then(|| LogPromptView {
            id: PromptId::from_uuid(r.prompt_id),
            name: r.prompt_name.clone(),
            version: r.prompt_version,
        }),
        eval_run_id: (!r.eval_run_id.is_nil()).then(|| EvalRunId::from_uuid(r.eval_run_id)),
        client_session: none(&r.client_session_id).map(|id| LogClientSessionView {
            id,
            prompt_id: none(&r.client_prompt_id),
            agent_id: none(&r.client_agent_id),
            parent_agent_id: none(&r.client_parent_agent_id),
            agent_type: none(&r.client_agent_type),
            request_class: none(&r.client_request_class),
        }),
        media: (!r.media_unit.is_empty()).then(|| MediaView {
            unit: r.media_unit.clone(),
            input: r.media_input,
            output: r.media_output,
            detail: r.media_detail.clone(),
        }),
        tags: r.tags.clone(),
        client: none(client.id),
        client_name: client.name,
        client_version: client.version,
        repository: none(&r.repository),
        branch: none(&r.branch),
        guardrails: guardrail_runs(&r.guardrails),
        billed_to: (!r.credential_id.is_nil())
            .then(|| kaeso_core::id::CredentialId::from_uuid(r.credential_id)),
    }
}

fn encode_cursor(r: &LogRow) -> String {
    let millis = r.started_at.unix_timestamp_nanos() / 1_000_000;
    URL_SAFE_NO_PAD.encode(format!("{millis}.{}", r.request_id))
}

pub(crate) fn decode_cursor(c: &str) -> Option<(OffsetDateTime, Uuid)> {
    let text = String::from_utf8(URL_SAFE_NO_PAD.decode(c).ok()?).ok()?;
    let (millis, id) = text.split_once('.')?;
    let nanos = millis.parse::<i128>().ok()?.checked_mul(1_000_000)?;
    let at = OffsetDateTime::from_unix_timestamp_nanos(nanos).ok()?;
    Some((at, id.parse().ok()?))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/logs",
    summary = "The project's request log, newest first (metadata only).",
    description = "One entry per model request, kept for the org's metadata retention:\n\
    timings in milliseconds (`duration_ms`, `ttfb_ms`) and microseconds\n\
    (`request_upload_us`, `overhead_us`), status and `error_kind`, tokens, cost\n\
    in USD, key, member, model and route. Filters combine; `from` and `to` are\n\
    RFC 3339 times. To explain a spike in the usage timeline, list its bucket's\n\
    range with the same model or key and `failed=true`, or `min_duration_ms` set\n\
    to the bucket's `duration_p95_ms`. Pages hold up to 100 entries; pass\n\
    `next_cursor` as `after` for the next.",
    tag = "logs",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), PageParams, LogFilter),
    responses((status = 200, body = List<LogView>))
)]
pub async fn list(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Query(page): Query<PageParams>,
    Query(f): Query<LogFilter>,
) -> ApiResult<Json<List<LogView>>> {
    let money = Money::of(&state, &ctx.org()?.org.currency);
    let page = page.page_by(decode_cursor)?;
    let scope = ctx.project()?;
    let p = &scope.project;
    let clickhouse = log_store(&state)?;
    let rows = ch::search(
        clickhouse,
        p.org_id,
        p.id,
        &f.filter(&state, p.id, &money).await?,
        page.after,
        page.fetch(),
    )
    .await
    .map_err(unavailable)?;
    let ids: Vec<Uuid> = rows.iter().map(|r| r.request_id).collect();
    let comments = scope.rights.contains(ProjectRight::LogsContentView);
    let scores = feedback_of(clickhouse, p.org_id, p.id, &ids, comments)
        .await
        .map_err(unavailable)?;
    Ok(Json(List::from_page(&page, rows, encode_cursor, |r| {
        scored(converted(view(&r), &money), r.request_id, &scores)
    })))
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "A log entry with content.")]
pub struct LogEntryView {
    #[doc = "The metadata."]
    #[serde(flatten)]
    pub log: LogView,
    #[doc = "Content, for callers with `logs.content.view` when it was logged."]
    pub content: Option<ContentView>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "Request and reply bodies.")]
pub struct ContentView {
    #[doc = "The app's request body (JSON when it was JSON), with its keys in the order the app sent them."]
    #[schema(value_type = Object)]
    pub request: Box<RawValue>,
    #[doc = "The reply in KPP form, including what the app's format could not show."]
    #[schema(value_type = Object)]
    pub reply: Box<RawValue>,
    #[doc = "The values the request gave the variables of its library prompt, by name; `null` without a prompt or variables."]
    #[schema(value_type = Object)]
    pub prompt_variables: Box<RawValue>,
}

/// Logged JSON as it was written, so an object's keys keep their order: System One and Gemini
/// name their decision questions and options as object keys, and their answers come back in
/// that order. Text that isn't JSON is a JSON string; nothing logged is `null`.
pub(crate) fn stored_json(s: &str) -> Box<RawValue> {
    if s.is_empty() {
        return RawValue::NULL.to_owned();
    }
    RawValue::from_string(s.to_owned())
        .or_else(|_| serde_json::value::to_raw_value(s))
        .unwrap_or_else(|_| RawValue::NULL.to_owned())
}

fn content_view(c: &ch::ContentRow) -> ContentView {
    ContentView {
        request: stored_json(&c.request_body),
        reply: stored_json(&c.reply),
        prompt_variables: stored_json(&c.prompt_variables),
    }
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ErrorsParams {
    #[doc = "How many kinds of failure to return, from 1 to 50; 10 when left out."]
    pub limit: Option<u32>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(
    description = "One kind of failure: requests with the same error kind, status, provider and message once its numbers and ids are left out."
)]
pub struct ErrorGroupView {
    #[doc = "The error kind, such as `rate_limited`."]
    #[schema(example = "rate_limited")]
    pub error_kind: String,
    #[doc = "The HTTP status the app got."]
    #[schema(example = 429)]
    pub status: u16,
    #[doc = "The provider; empty when the request reached none."]
    #[schema(example = "openai")]
    pub provider: String,
    #[doc = "How many requests failed this way."]
    pub count: u64,
    #[doc = "When the first of them started."]
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String)]
    pub first_at: OffsetDateTime,
    #[doc = "When the newest of them started."]
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String)]
    pub last_at: OffsetDateTime,
    #[doc = "The newest one's error message."]
    #[schema(example = "Rate limit reached; retry after 12 s.")]
    pub example: String,
    #[doc = "The newest one's request id."]
    #[schema(value_type = String, example = "req_01m7h88803ep3sk3rt84ynzy2c")]
    pub request_id: String,
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/logs/errors",
    summary = "The most common failures among the requests the filters keep.",
    description = "Failed requests (status 400 and up) grouped by `error_kind`, `status`,\n\
    `provider` and their message with numbers, UUIDs and request ids left out, most\n\
    frequent first, each with its count, first and last time, the newest message and\n\
    the newest request's id. The filters are the request log's.",
    tag = "logs",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ErrorsParams, LogFilter),
    responses((status = 200, body = List<ErrorGroupView>))
)]
pub async fn errors(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Query(params): Query<ErrorsParams>,
    Query(f): Query<LogFilter>,
) -> ApiResult<Json<List<ErrorGroupView>>> {
    let limit = params.limit.unwrap_or(10);
    if !(1..=50).contains(&limit) {
        return Err(ApiError::invalid("limit", "`limit` must be 1 to 50."));
    }
    let p = &ctx.project()?.project;
    let money = Money::of(&state, &ctx.org()?.org.currency);
    let groups = ch::common_errors(
        log_store(&state)?,
        p.org_id,
        p.id,
        &f.filter(&state, p.id, &money).await?,
        limit,
    )
    .await
    .map_err(unavailable)?;
    Ok(Json(List::complete(
        groups
            .into_iter()
            .map(|g| ErrorGroupView {
                error_kind: g.error_kind,
                status: g.status,
                provider: g.provider,
                count: g.count,
                first_at: g.first_at,
                last_at: g.last_at,
                example: kaeso_core::secret::redact_tokens(&g.example),
                request_id: RequestId::from_uuid(g.request_id).to_string(),
            })
            .collect(),
    )))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SessionsParams {
    #[doc = "`session` (one entry per session), `prompt` (one per user prompt, and one for\n\
        each session's requests of no prompt) or `agent` (one per agent, and one for each\n\
        session's main agent); `session` when left out. With `client_session`, `prompt` and\n\
        `agent` split one session."]
    #[param(example = "prompt")]
    pub by: Option<String>,
    #[doc = "`recent` (the latest request first), `started` (the earliest first request\n\
        first, as they happened) or `cost` (the most expensive first); `recent` when left out."]
    #[param(example = "started")]
    pub sort: Option<String>,
    #[doc = "How many entries to return, from 1 to 500; 100 when left out."]
    #[param(minimum = 1, maximum = 500)]
    pub limit: Option<u32>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "The requests of one session, user prompt or agent of a client app.")]
pub struct ClientGroupView {
    #[doc = "The session's, prompt's or agent's id; `null` for the requests a session tied\n\
        to no prompt, such as its title, or for those of its main agent."]
    pub id: Option<String>,
    #[doc = "The session the entry belongs to."]
    #[schema(example = "1f0c6a44-8c1e-4f43-b3f4-2a8f6bd0a0e1")]
    pub session_id: String,
    #[doc = "Model requests, refusals included."]
    pub requests: u64,
    #[doc = "Of those, the ones answered with a status of 400 or above."]
    pub failed: u64,
    #[doc = "Of `requests`, those a source reported, which Kaeso saw but didn't carry. A session\n\
        whose requests are all observed can't be stopped."]
    pub observed: u64,
    #[doc = "Uncached input tokens."]
    pub input_tokens: u64,
    #[doc = "Output tokens (reasoning included)."]
    pub output_tokens: u64,
    #[doc = "Cache reads."]
    pub cache_read_tokens: u64,
    #[doc = "Cache writes."]
    pub cache_write_tokens: u64,
    #[doc = "Reasoning tokens."]
    pub reasoning_tokens: u64,
    #[doc = "Cost in USD at the prices of request time."]
    #[schema(value_type = String, example = "1.284")]
    pub cost: String,
    #[doc = "How many of its requests have a cost Kaeso doesn't know, which `cost` leaves out."]
    pub cost_unknown: u64,
    #[doc = "`cost` in `currency`, at the ECB rate of the day of its latest request; the same\n\
        as `cost` in USD."]
    #[schema(example = "1.19")]
    pub converted_cost: Option<String>,
    #[doc = "The organization's currency, which `converted_cost` is in."]
    #[schema(example = "EUR")]
    pub currency: String,
    #[doc = "When its first request started."]
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String)]
    pub first_at: OffsetDateTime,
    #[doc = "When its latest request started."]
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String)]
    pub last_at: OffsetDateTime,
    #[doc = "When the last of its requests to finish ended; `last_at` or later."]
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String)]
    pub ended_at: OffsetDateTime,
    #[doc = "With `by=agent`, the agent's type, such as `Explore`; `null` otherwise, for the\n\
        main agent, and when the client named none."]
    #[schema(example = "Explore")]
    pub agent_type: Option<String>,
    #[doc = "With `by=agent`, the agent that started this one; `null` otherwise and unless it\n\
        is nested."]
    pub parent_agent_id: Option<String>,
    #[doc = "The kinds of request it holds, as the client named them, such as `main` and\n\
        `compaction`, in alphabetical order."]
    pub request_classes: Vec<String>,
    #[doc = "Up to five of the models that answered, in alphabetical order."]
    pub models: Vec<String>,
    #[doc = "Up to three of the client apps Kaeso knows that sent its requests, as the\n\
        `client` filter names them, such as `opencode`, in alphabetical order."]
    #[schema(value_type = Vec<super::ClientApp>)]
    pub clients: Vec<String>,
    #[doc = "Up to three clients Kaeso doesn't know, by the name their user agent gives."]
    pub other_clients: Vec<String>,
    #[doc = "The repositories its requests came from, in alphabetical order; up to three."]
    pub repositories: Vec<String>,
    #[doc = "The branches its requests came from, in alphabetical order; up to three."]
    pub branches: Vec<String>,
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/logs/sessions",
    summary = "The sessions of client apps such as Claude Code, or one session by prompt or agent.",
    description = "The requests the filters keep that a client app tied to a session, with\n\
    their tokens and cost: one entry per session, or with `by=prompt` or `by=agent` per user\n\
    prompt or agent within its session. Claude Code names its session and agents in the\n\
    `x-claude-code-*` headers of every request, and its prompts and request kinds with\n\
    `CLAUDE_CODE_GATEWAY_HINT_HEADERS=1`; Codex its session, turns and agents in `session-id`,\n\
    `thread-id` and `x-codex-turn-metadata`; OpenCode its session in `x-opencode-session-id`;\n\
    any other app in `kaeso-session-id`, `kaeso-prompt-id` and `kaeso-agent-id`. Sources\n\
    report the sessions and prompts of Claude Code, Codex, Gemini CLI and Grok Build. To\n\
    split one session, pass its id as `client_session`; to list its requests, pass the same\n\
    filters to the request log. The filters are the request log's.",
    tag = "logs",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), SessionsParams, LogFilter),
    responses((status = 200, body = List<ClientGroupView>))
)]
pub async fn sessions(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Query(params): Query<SessionsParams>,
    Query(f): Query<LogFilter>,
) -> ApiResult<Json<List<ClientGroupView>>> {
    let limit = params.limit.unwrap_or(100);
    if !(1..=500).contains(&limit) {
        return Err(ApiError::invalid(
            "limit",
            "`limit` must be between 1 and 500.",
        ));
    }
    let by = match params.by.as_deref() {
        None | Some("session") => ch::ClientGroupBy::Session,
        Some("prompt") => ch::ClientGroupBy::Prompt,
        Some("agent") => ch::ClientGroupBy::Agent,
        Some(_) => {
            return Err(ApiError::invalid(
                "by",
                "Use `session`, `prompt` or `agent`.",
            ));
        }
    };
    let order = match params.sort.as_deref() {
        None | Some("recent") => ch::ClientGroupOrder::Recent,
        Some("started") => ch::ClientGroupOrder::Started,
        Some("cost") => ch::ClientGroupOrder::Cost,
        Some(_) => {
            return Err(ApiError::invalid(
                "sort",
                "Use `recent`, `started` or `cost`.",
            ));
        }
    };
    let p = &ctx.project()?.project;
    let money = Money::of(&state, &ctx.org()?.org.currency);
    let groups = ch::client_groups(
        log_store(&state)?,
        p.org_id,
        p.id,
        &f.filter(&state, p.id, &money).await?,
        by,
        order,
        limit,
    )
    .await
    .map_err(unavailable)?;
    let none = |s: String| (!s.is_empty()).then_some(s);
    Ok(Json(List::complete(
        groups
            .into_iter()
            .map(|g| {
                let cost = cost_from_raw(g.cost);
                ClientGroupView {
                    id: none(g.key),
                    session_id: g.session_id,
                    requests: g.requests,
                    failed: g.failed,
                    observed: g.observed,
                    input_tokens: g.input_tokens,
                    output_tokens: g.output_tokens,
                    cache_read_tokens: g.cache_read_tokens,
                    cache_write_tokens: g.cache_write_tokens,
                    reasoning_tokens: g.reasoning_tokens,
                    cost: cost.to_string(),
                    cost_unknown: g.cost_unknown,
                    converted_cost: money.text_on(cost, g.last_at.date()),
                    currency: money.code.clone(),
                    first_at: g.first_at,
                    last_at: g.last_at,
                    ended_at: g.ended_at,
                    agent_type: none(g.agent_type),
                    parent_agent_id: none(g.parent_agent_id),
                    request_classes: g.request_classes,
                    models: g.models,
                    clients: g.clients,
                    other_clients: other_clients(&g.other_user_agents),
                    repositories: g.repositories,
                    branches: g.branches,
                }
            })
            .collect(),
    )))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/logs/{log}",
    summary = "One log entry; content only with `logs.content.view`.",
    description = "The entry the request log lists, by its request id (the\n\
    `kaeso-request-id` header), plus the request and reply bodies when content\n\
    was logged and the caller holds `logs.content.view`.",
    tag = "logs",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("log" = RequestId, Path)),
    responses((status = 200, body = LogEntryView))
)]
pub async fn get(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
) -> ApiResult<Json<LogEntryView>> {
    let money = Money::of(&state, &ctx.org()?.org.currency);
    let id: RequestId = id.parse().map_err(|_| ApiError::not_found("log entry"))?;
    let scope = ctx.project()?;
    let p = &scope.project;
    let clickhouse = log_store(&state)?;
    let row = ch::get(clickhouse, p.org_id, p.id, id.uuid())
        .await
        .map_err(unavailable)?
        .ok_or_else(|| ApiError::not_found("log entry"))?;
    let content = if row.has_content && scope.rights.contains(ProjectRight::LogsContentView) {
        ch::contents(
            clickhouse,
            p.org_id,
            p.id,
            &[(row.request_id, row.started_at)],
        )
        .await
        .map_err(unavailable)?
        .first()
        .map(content_view)
    } else {
        None
    };
    let comments = scope.rights.contains(ProjectRight::LogsContentView);
    let scores = feedback_of(clickhouse, p.org_id, p.id, &[row.request_id], comments)
        .await
        .map_err(unavailable)?;
    Ok(Json(LogEntryView {
        log: scored(converted(view(&row), &money), row.request_id, &scores),
        content,
    }))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ExportParams {
    #[doc = "`jsonl` (default) or `csv` (metadata only)."]
    pub format: Option<String>,
    #[doc = "JSON Lines: include content (needs `logs.content.view`)."]
    pub include_content: Option<bool>,
}

const CSV_COLUMNS: &str = "id,started_at,duration_ms,ttfb_ms,key_id,principal_kind,principal_id,endpoint,ingress_dialect,egress_dialect,provider,requested_model,model,stream,status,error_kind,input_tokens,output_tokens,cache_read_tokens,cache_write_tokens,reasoning_tokens,cost_usd,{converted}user_agent,client_ip,upstream_request_id,stream_events,stream_bytes,stream_first_byte_ms,stream_keepalives,usage_estimated,source,overhead_us,stream_processing_us,cache_breakpoints,request_upload_us,response_cache,alias,fallbacks,media_unit,media_input,media_output,media_detail,cost_known,cost_basis,tags,client,client_version,guardrails,reasoning_effort,feedback,prompt,prompt_version,eval_run,route_labels,routed_for,client_session,client_prompt,client_agent,client_parent_agent,client_agent_type,client_request_class,repository,branch,price_source,price_id,groups,chosen_model";

// The cost in the organization's currency follows the USD one, named after its currency.
fn csv_header(money: &Money) -> String {
    let converted = if money.is_usd() {
        String::new()
    } else {
        format!("cost_{},", money.code.to_ascii_lowercase())
    };
    format!("{}\n", CSV_COLUMNS.replace("{converted}", &converted))
}

// OWASP CSV injection (https://owasp.org/www-community/attacks/CSV_Injection): quote every
// text cell and prefix `'` to one that starts a formula or holds a separator a spreadsheet
// may split on, and to a formula after such a separator, so no cell it yields is a formula.
const FORMULA_STARTS: [char; 10] = [
    '=', '+', '-', '@', '\t', '\r', '\u{FF1D}', '\u{FF0B}', '\u{FF0D}', '\u{FF20}',
];

const SPLIT_ON: [char; 3] = [';', '\t', '|'];

enum Cell {
    Text(String),
    Number(String),
}

pub(crate) fn csv_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    out.push('"');
    if s.starts_with(FORMULA_STARTS) || s.contains(SPLIT_ON) {
        out.push('\'');
    }
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(c);
        if c == '"' {
            out.push('"');
        }
        if SPLIT_ON.contains(&c) && chars.peek().is_some_and(|n| FORMULA_STARTS.contains(n)) {
            out.push('\'');
        }
    }
    out.push('"');
    out
}

fn csv_line(v: &LogView, money: &Money) -> String {
    use Cell::{Number, Text};
    let progress = v.stream_progress.as_ref();
    fn number<T: ToString>(n: Option<T>) -> Cell {
        Number(n.map(|n| n.to_string()).unwrap_or_default())
    }
    let cells = [
        Text(v.id.clone()),
        Text(v.started_at.format(&Rfc3339).unwrap_or_default()),
        number(v.duration_ms),
        number(v.ttfb_ms),
        Text(v.key_id.map(|k| k.to_string()).unwrap_or_default()),
        Text(v.principal_kind.clone()),
        Text(v.principal_id.clone()),
        Text(v.endpoint.clone()),
        Text(v.ingress_dialect.clone()),
        Text(v.egress_dialect.clone()),
        Text(v.provider.clone()),
        Text(v.requested_model.clone()),
        Text(v.model.clone()),
        Number(v.stream.to_string()),
        Number(v.status.to_string()),
        Text(v.error_kind.clone().unwrap_or_default()),
        Number(v.usage.input_tokens.to_string()),
        Number(v.usage.output_tokens.to_string()),
        Number(v.usage.cache_read_tokens.to_string()),
        Number(v.usage.cache_write_tokens.to_string()),
        Number(v.usage.reasoning_tokens.to_string()),
        Number(v.cost.clone()),
    ]
    .into_iter()
    .chain((!money.is_usd()).then(|| Number(v.converted_cost.clone().unwrap_or_default())))
    .chain([
        Text(v.user_agent.clone()),
        Text(v.client_ip.clone()),
        Text(v.upstream_request_id.clone()),
        number(progress.map(|p| p.events)),
        number(progress.map(|p| p.bytes)),
        number(progress.and_then(|p| p.first_byte_ms)),
        number(progress.map(|p| p.keepalives)),
        Number(v.usage.estimated.to_string()),
        Text(v.source.clone()),
        number(v.overhead_us),
        number(progress.and_then(|p| p.processing_us)),
        number(v.cache_breakpoints),
        number(v.request_upload_us),
        Text(
            v.response_cache
                .map(|c| c.as_str().to_owned())
                .unwrap_or_default(),
        ),
        Text(v.alias.clone().unwrap_or_default()),
        Text(
            v.fallbacks
                .iter()
                .map(|f| {
                    let how = if f.skipped {
                        " skipped"
                    } else if f.retried {
                        " retried"
                    } else {
                        ""
                    };
                    format!("{} {}{how}", f.model, f.status)
                })
                .collect::<Vec<_>>()
                .join("; "),
        ),
        Text(v.media.as_ref().map(|m| m.unit.clone()).unwrap_or_default()),
        number(v.media.as_ref().map(|m| m.input)),
        number(v.media.as_ref().map(|m| m.output)),
        Text(
            v.media
                .as_ref()
                .map(|m| m.detail.clone())
                .unwrap_or_default(),
        ),
        Number(v.cost_known.to_string()),
        Text(v.cost_basis.as_str().to_owned()),
        Text(v.tags.join(" ")),
        Text(v.client.clone().unwrap_or_default()),
        Text(v.client_version.clone().unwrap_or_default()),
        Text(
            v.guardrails
                .iter()
                .map(|g| format!("{}={}", g.name, g.action.as_str()))
                .collect::<Vec<_>>()
                .join("; "),
        ),
        Text(v.reasoning_effort.clone().unwrap_or_default()),
        Text(
            v.feedback
                .iter()
                .map(|f| format!("{}={}", f.name, f.score))
                .collect::<Vec<_>>()
                .join(", "),
        ),
        Text(
            v.prompt
                .as_ref()
                .map(|p| p.name.clone())
                .unwrap_or_default(),
        ),
        number(v.prompt.as_ref().map(|p| u64::from(p.version))),
        Text(v.eval_run_id.map(|e| e.to_string()).unwrap_or_default()),
        Text(
            v.route_labels
                .iter()
                .map(|l| format!("{}={}", l.path, l.label))
                .collect::<Vec<_>>()
                .join("; "),
        ),
        Text(v.routed_for.map(|r| r.to_string()).unwrap_or_default()),
    ])
    .chain({
        let c = v.client_session.as_ref();
        let text = |f: fn(&LogClientSessionView) -> Option<&String>| {
            Text(c.and_then(f).cloned().unwrap_or_default())
        };
        [
            text(|c| Some(&c.id)),
            text(|c| c.prompt_id.as_ref()),
            text(|c| c.agent_id.as_ref()),
            text(|c| c.parent_agent_id.as_ref()),
            text(|c| c.agent_type.as_ref()),
            text(|c| c.request_class.as_ref()),
        ]
    })
    .chain([
        Text(v.repository.clone().unwrap_or_default()),
        Text(v.branch.clone().unwrap_or_default()),
        Text(
            v.price_source
                .map(|p| p.as_str().to_owned())
                .unwrap_or_default(),
        ),
        Text(v.price_id.map(|p| p.to_string()).unwrap_or_default()),
    ])
    .chain([
        Text(v.groups.join(" ")),
        Text(v.chosen_model.clone().unwrap_or_default()),
    ])
    .collect::<Vec<_>>();
    let mut line = cells
        .iter()
        .map(|c| match c {
            Text(s) => csv_text(s),
            Number(s) if s.chars().all(|c| c.is_ascii_alphanumeric() || c == '.') => s.clone(),
            Number(s) => csv_text(s),
        })
        .collect::<Vec<_>>()
        .join(",");
    line.push('\n');
    line
}

// Rows read from ClickHouse at a time. Each read of a page costs about the same whatever its
// size, as ClickHouse reads every part's newest granules before the limit applies, so the
// export reads large pages and writes them out in chunks of `EXPORT_CHUNK`.
const EXPORT_PAGE: usize = 10_000;

const EXPORT_CHUNK: usize = 1000;

const EXPORT_CONTENT_BYTES: u64 = 64 << 20;

struct ExportState {
    clickhouse: ClickHouse,
    org: Uuid,
    project: Uuid,
    filter: Filter,
    after: Option<(OffsetDateTime, Uuid)>,
    content: bool,
    comments: bool,
    csv: bool,
    money: Money,
    done: bool,
    header: bool,
    pending: std::collections::VecDeque<LogRow>,
}

fn take_chunk(pending: &mut std::collections::VecDeque<LogRow>, content: bool) -> Vec<LogRow> {
    if !content {
        let n = pending.len().min(EXPORT_CHUNK);
        return pending.drain(..n).collect();
    }
    let mut bytes = 0u64;
    let mut chunk = Vec::new();
    while let Some(next) = pending.front() {
        if chunk.len() == EXPORT_CHUNK
            || !chunk.is_empty() && bytes.saturating_add(next.logical_bytes) > EXPORT_CONTENT_BYTES
        {
            break;
        }
        bytes = bytes.saturating_add(next.logical_bytes);
        if let Some(row) = pending.pop_front() {
            chunk.push(row);
        }
    }
    chunk
}

fn export_failed(s: &mut ExportState, e: &kaeso_store::StoreError) -> std::io::Error {
    tracing::warn!(error = %e, "log export stopped: ClickHouse failed");
    s.done = true;
    s.pending.clear();
    std::io::Error::other("ClickHouse failed during the export")
}

async fn next_chunk(s: &mut ExportState) -> Option<Result<Bytes, std::io::Error>> {
    if s.pending.is_empty() {
        if s.done {
            return None;
        }
        match ch::search(
            &s.clickhouse,
            s.org,
            s.project,
            &s.filter,
            s.after,
            EXPORT_PAGE as i64,
        )
        .await
        {
            Ok(rows) => {
                s.done = rows.len() < EXPORT_PAGE;
                s.after = rows.last().map(|r| (r.started_at, r.request_id));
                s.pending = rows.into();
            }
            Err(e) => return Some(Err(export_failed(s, &e))),
        }
    }
    let mut out = String::new();
    if s.header {
        out.push_str(&csv_header(&s.money));
        s.header = false;
    }
    let rows = take_chunk(&mut s.pending, s.content);
    let contents = if s.content {
        let logged: Vec<(Uuid, OffsetDateTime)> = rows
            .iter()
            .filter(|r| r.has_content)
            .map(|r| (r.request_id, r.started_at))
            .collect();
        match ch::contents(&s.clickhouse, s.org, s.project, &logged).await {
            Ok(c) => c,
            Err(e) => return Some(Err(export_failed(s, &e))),
        }
    } else {
        Vec::new()
    };
    let ids: Vec<Uuid> = rows.iter().map(|r| r.request_id).collect();
    let scores = match feedback_of(&s.clickhouse, s.org, s.project, &ids, s.comments).await {
        Ok(f) => f,
        Err(e) => return Some(Err(export_failed(s, &e))),
    };
    for r in &rows {
        let v = scored(converted(view(r), &s.money), r.request_id, &scores);
        if s.csv {
            out.push_str(&csv_line(&v, &s.money));
        } else {
            let line = if s.content {
                let content = contents
                    .iter()
                    .find(|c| c.request_id == r.request_id)
                    .map(content_view);
                serde_json::to_string(&LogEntryView { log: v, content })
            } else {
                serde_json::to_string(&v)
            };
            out.push_str(&line.unwrap_or_default());
            out.push('\n');
        }
    }
    Some(Ok(Bytes::from(out)))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/logs/export",
    summary = "Exports the log entries matching a filter, newest first, streamed in\n\
    batches: JSON Lines (metadata, plus content with `include_content=true`\n\
    and `logs.content.view`) or CSV (metadata only).",
    tag = "logs",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ExportParams, LogFilter),
    responses((status = 200, description = "JSON Lines or CSV.", content_type = "application/x-ndjson"))
)]
pub async fn export(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Query(params): Query<ExportParams>,
    Query(f): Query<LogFilter>,
) -> ApiResult<Response> {
    let csv = match params.format.as_deref() {
        None | Some("jsonl") => false,
        Some("csv") => true,
        Some(_) => return Err(ApiError::invalid("format", "Use `jsonl` or `csv`.")),
    };
    let scope = ctx.project()?;
    let content = params.include_content.unwrap_or(false);
    if content && (csv || !scope.rights.contains(ProjectRight::LogsContentView)) {
        return Err(if csv {
            ApiError::invalid("include_content", "CSV exports carry metadata only.")
        } else {
            ApiError::PermissionDenied(
                "Exporting content needs the right `logs.content.view`.".into(),
            )
        });
    }
    let money = Money::of(&state, &ctx.org()?.org.currency);
    let filter = f.filter(&state, scope.project.id, &money).await?;
    let clickhouse = log_store(&state)?.clone();
    ch::search(
        &clickhouse,
        scope.project.org_id,
        scope.project.id,
        &filter,
        None,
        1,
    )
    .await
    .map_err(unavailable)?;
    ctx.audit(Some(ctx.org()?.id()), Action::LogsExport)
        .target("project", ProjectId::from_uuid(scope.project.id))
        .after(
            serde_json::json!({ "format": if csv { "csv" } else { "jsonl" }, "content": content }),
        )
        .write(&mut *state.pg.acquire().await?)
        .await?;
    let start = ExportState {
        clickhouse,
        org: scope.project.org_id,
        project: scope.project.id,
        filter,
        after: None,
        content,
        comments: scope.rights.contains(ProjectRight::LogsContentView),
        csv,
        money,
        done: false,
        header: csv,
        pending: std::collections::VecDeque::new(),
    };
    let stream = futures::stream::unfold(start, |mut s| async move {
        next_chunk(&mut s).await.map(|item| (item, s))
    });
    let (org, project) = (scope.project.org_id, scope.project.id);
    let user = ctx.user_id().ok().map(|u| u.uuid());
    let done = async move {
        if let Some(user) = user {
            crate::services::notifications::system::export_finished(
                &state,
                org,
                Some(project),
                user,
                kaeso_mail::notices::Export::Logs,
            )
            .await;
        }
    };
    let stream = crate::services::notifications::system::when_done(stream, done);
    let mut resp = Response::new(Body::from_stream(stream));
    let (ct, ext) = if csv {
        ("text/csv; charset=utf-8", "csv")
    } else {
        ("application/x-ndjson", "jsonl")
    };
    resp.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(ct));
    if let Ok(v) = HeaderValue::from_str(&format!(
        "attachment; filename=\"kaeso-logs-{}.{ext}\"",
        ProjectId::from_uuid(scope.project.id)
    )) {
        resp.headers_mut().insert(header::CONTENT_DISPOSITION, v);
    }
    Ok(resp)
}

#[derive(Clone, Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A feedback score to give a request.")]
pub struct FeedbackSet {
    #[doc = "The score: a number from 0 to 1, or `true` or `false`."]
    pub score: feedback::Score,
    #[doc = "The score's name: 1 to 64 lowercase letters, digits, `.`, `_`, `:` or `-`;\n\
        `score` when left out. A request's earlier score of this name is replaced."]
    #[schema(example = "helpful")]
    pub name: Option<String>,
    #[doc = "A comment of at most 2000 characters."]
    pub comment: Option<String>,
    #[doc = "Your own name for the person who gave the score, at most 256 characters."]
    #[schema(example = "user-4821")]
    pub user: Option<String>,
}

const FEEDBACK_ARCHIVED: &str = "The project is archived; its requests cannot be scored.";

fn author(ctx: &Ctx) -> ApiResult<feedback::Author> {
    if let Some(account) = ctx.acting_service_account() {
        return Ok(feedback::Author::ServiceAccount(account));
    }
    ctx.acting_user()
        .map(|u| feedback::Author::User(u.uuid()))
        .ok_or_else(|| {
            ApiError::PermissionDenied("Scoring a request needs a member or a project key.".into())
        })
}

async fn scored_request(state: &AppState, ctx: &Ctx, id: &str) -> ApiResult<feedback::Scored> {
    let id: RequestId = id.parse().map_err(|_| ApiError::not_found("log entry"))?;
    let p = &ctx.project()?.project;
    feedback::request(state, log_store(state)?, p.org_id, p.id, id.uuid())
        .await
        .map_err(unavailable)?
        .ok_or_else(|| ApiError::not_found("log entry"))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/logs/{log}/feedback",
    summary = "A request's feedback scores, by name.",
    description = "The scores apps sent to `POST /v1/feedback` and members gave in the\n\
    console. Comments are left out for callers without `logs.content.view`.",
    tag = "logs",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("log" = RequestId, Path)),
    responses((status = 200, body = List<FeedbackView>))
)]
pub async fn list_feedback(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
) -> ApiResult<Json<List<FeedbackView>>> {
    let of = scored_request(&state, &ctx, &id).await?;
    let comments = ctx
        .project()?
        .rights
        .contains(ProjectRight::LogsContentView);
    let scores = feedback_of(
        log_store(&state)?,
        of.org_id,
        of.project_id,
        &[of.request_id],
        comments,
    )
    .await
    .map_err(unavailable)?;
    Ok(Json(List::complete(
        scores.into_iter().map(|(_, f)| f).collect(),
    )))
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/logs/{log}/feedback",
    summary = "Gives a request a feedback score, replacing its score of the same name.",
    description = "A request has one score of each name, so a second score with a name\n\
    replaces the first. The score is kept as long as the request's log entry.",
    tag = "logs",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("log" = RequestId, Path)),
    request_body = FeedbackSet,
    responses((status = 200, body = FeedbackView))
)]
pub async fn set_feedback(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
    JsonBody(req): JsonBody<FeedbackSet>,
) -> ApiResult<Json<FeedbackView>> {
    super::projects::ensure_active(&ctx, FEEDBACK_ARCHIVED)?;
    let given = feedback::check(req.score, req.name, req.comment, req.user)
        .map_err(|e| ApiError::invalid(e.param(), e.message()))?;
    let author = author(&ctx)?;
    let of = scored_request(&state, &ctx, &id).await?;
    let row = feedback::set(&state, log_store(&state)?, &of, &given, author)
        .await
        .map_err(unavailable)?;
    ctx.audit(Some(ctx.org()?.id()), Action::LogsFeedbackSet)
        .target("project", ProjectId::from_uuid(of.project_id))
        .after(serde_json::json!({
            "request_id": RequestId::from_uuid(of.request_id),
            "name": row.name,
            "score": row.score,
        }))
        .write(&mut *state.pg.acquire().await?)
        .await?;
    Ok(Json(feedback_view(&row, true)))
}

#[utoipa::path(
    delete,
    path = "/orgs/{org}/projects/{project}/logs/{log}/feedback/{name}",
    summary = "Removes a request's feedback score of this name.",
    tag = "logs",
    params(
        ("org" = OrgId, Path),
        ("project" = ProjectId, Path),
        ("log" = RequestId, Path),
        ("name" = String, Path, description = "The score's name.", example = "helpful"),
    ),
    responses((status = 204))
)]
pub async fn delete_feedback(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id, name)): Path<(String, String, String, String)>,
) -> ApiResult<StatusCode> {
    super::projects::ensure_active(&ctx, FEEDBACK_ARCHIVED)?;
    let author = author(&ctx)?;
    let of = scored_request(&state, &ctx, &id).await?;
    let removed = feedback::remove(&state, log_store(&state)?, &of, &name, author)
        .await
        .map_err(unavailable)?;
    if !removed {
        return Err(ApiError::not_found("feedback score"));
    }
    ctx.audit(Some(ctx.org()?.id()), Action::LogsFeedbackDelete)
        .target("project", ProjectId::from_uuid(of.project_id))
        .before(serde_json::json!({
            "request_id": RequestId::from_uuid(of.request_id),
            "name": name,
        }))
        .write(&mut *state.pg.acquire().await?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::csv_text;

    #[test]
    fn text_cells_are_quoted_and_never_read_as_formulas() {
        for (raw, written) in [
            ("claude-haiku-4-5", "\"claude-haiku-4-5\""),
            ("ua, with comma", "\"ua, with comma\""),
            ("say \"hi\"", "\"say \"\"hi\"\"\""),
            (
                "=HYPERLINK(\"https://evil.example\")",
                "\"'=HYPERLINK(\"\"https://evil.example\"\")\"",
            ),
            ("+1", "\"'+1\""),
            ("-2+3", "\"'-2+3\""),
            ("@SUM(A1)", "\"'@SUM(A1)\""),
            ("\u{FF1D}1+1", "\"'\u{FF1D}1+1\""),
            ("\tx", "\"'\tx\""),
            ("\r=1", "\"'\r=1\""),
            ("probe;=1+1", "\"'probe;'=1+1\""),
            ("a|=1", "\"'a|'=1\""),
            ("a\t=1", "\"'a\t'=1\""),
            ("a;b", "\"'a;b\""),
            ("a=1", "\"a=1\""),
            ("", "\"\""),
        ] {
            assert_eq!(csv_text(raw), written, "{raw:?}");
        }
    }
}
