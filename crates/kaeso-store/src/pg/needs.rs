//! What waits for somebody in an organization, or in one of its projects: each kind is one read
//! across all of its projects. Archived projects may be among them; `active` tells them apart.

use sqlx::PgExecutor;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::StoreError;

/// Those of `projects` that `org` has and that aren't archived.
pub async fn active(
    db: impl PgExecutor<'_>,
    org: Uuid,
    projects: &[Uuid],
) -> Result<Vec<Uuid>, StoreError> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM projects WHERE org_id = $1 AND id = ANY($2) AND archived_at IS NULL",
        org,
        projects
    )
    .fetch_all(db)
    .await?)
}

/// A provider key that is refused or signed out, and a project that uses it.
#[derive(Clone, Debug)]
pub struct RefusedKey {
    pub id: Uuid,
    pub provider: String,
    pub name: String,
    pub auth_error: Option<String>,
    pub refused_at: Option<OffsetDateTime>,
    pub project_id: Uuid,
}

pub async fn refused_keys(
    db: impl PgExecutor<'_>,
    org: Uuid,
    project: Option<Uuid>,
) -> Result<Vec<RefusedKey>, StoreError> {
    // The default key serves every project without a key of its own for the provider; those with
    // none of the provider's models never use it.
    Ok(sqlx::query_as!(
        RefusedKey,
        "SELECT c.id, c.provider, c.name, c.auth_error, c.refused_at, p.id AS project_id \
         FROM provider_credentials c JOIN projects p ON p.org_id = c.org_id AND p.archived_at IS NULL \
         WHERE c.org_id = $1 AND ($2::uuid IS NULL OR p.id = $2) \
         AND (c.refused_at IS NOT NULL OR c.auth_error IS NOT NULL) AND ( \
             EXISTS (SELECT 1 FROM project_provider_keys a WHERE a.credential_id = c.id AND a.project_id = p.id) \
             OR (c.is_default \
                 AND NOT EXISTS (SELECT 1 FROM project_provider_keys a WHERE a.project_id = p.id AND a.provider = c.provider) \
                 AND EXISTS (SELECT 1 FROM catalogue_models m WHERE m.project_id = p.id AND m.provider = c.provider))) \
         ORDER BY c.id, p.id",
        org,
        project
    )
    .fetch_all(db)
    .await?)
}

/// How many requests paid with each of `keys` failed on `day`, by project.
pub async fn failed_with_keys(
    db: impl PgExecutor<'_>,
    org: Uuid,
    day: Date,
    keys: &[Uuid],
) -> Result<Vec<(Uuid, Uuid, i64)>, StoreError> {
    let rows = sqlx::query!(
        "SELECT credential_id AS \"credential_id!\", project_id AS \"project_id!\", sum(errors)::bigint AS \"errors!\" \
         FROM usage_local_days WHERE org_id = $1 AND day = $2 AND credential_id = ANY($3) GROUP BY 1, 2",
        org,
        day,
        keys
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.credential_id, r.project_id, r.errors))
        .collect())
}

/// A model of a project's catalogue that was called lately.
#[derive(Clone, Debug)]
pub struct CalledModel {
    pub project_id: Uuid,
    pub provider: String,
    pub model_id: String,
    pub serve_replacement: bool,
}

/// Those of `models` (each a provider and a model id) that projects have and called since `since`,
/// also as the model a line stands on when the line doesn't move by itself.
pub async fn called_models(
    db: impl PgExecutor<'_>,
    org: Uuid,
    project: Option<Uuid>,
    (providers, models): (&[String], &[String]),
    since: Date,
) -> Result<Vec<CalledModel>, StoreError> {
    Ok(sqlx::query_as!(
        CalledModel,
        "SELECT DISTINCT c.project_id, m.provider AS \"provider!\", m.model_id AS \"model_id!\", \
         COALESCE(s.serve_replacement, false) AS \"serve_replacement!\" \
         FROM unnest($3::text[], $4::text[]) AS m (provider, model_id) \
         JOIN catalogue_models c ON c.provider = m.provider AND COALESCE(c.line_target, c.model_id) = m.model_id AND NOT c.custom \
         LEFT JOIN catalogue_lines l ON l.catalogue_model_id = c.id \
         LEFT JOIN project_model_lifecycle s ON s.project_id = c.project_id \
         WHERE c.org_id = $1 AND ($2::uuid IS NULL OR c.project_id = $2) \
         AND (l.policy IS NULL OR l.policy IN ('ask', 'pin')) AND EXISTS ( \
             SELECT 1 FROM usage_daily u WHERE u.project_id = c.project_id AND u.day >= $5 \
             AND u.provider = m.provider AND u.model_id = m.model_id) \
         ORDER BY 2, 3, 1",
        org,
        project,
        providers,
        models,
        since
    )
    .fetch_all(db)
    .await?)
}

/// A model line whose move to a new model a project wants to be asked about.
#[derive(Clone, Debug)]
pub struct WaitingLine {
    pub catalogue_model_id: Uuid,
    pub project_id: Uuid,
    pub provider: String,
    pub line: String,
    pub target: String,
    pub pending: String,
    pub pending_since: OffsetDateTime,
}

pub async fn waiting_lines(
    db: impl PgExecutor<'_>,
    org: Uuid,
    project: Option<Uuid>,
) -> Result<Vec<WaitingLine>, StoreError> {
    Ok(sqlx::query_as!(
        WaitingLine,
        "SELECT l.catalogue_model_id, l.project_id, l.provider, l.line, c.line_target AS \"target!\", \
         l.pending AS \"pending!\", l.pending_since AS \"pending_since!\" \
         FROM catalogue_lines l JOIN catalogue_models c ON c.id = l.catalogue_model_id \
         WHERE l.org_id = $1 AND ($2::uuid IS NULL OR l.project_id = $2) AND l.policy = 'ask' \
         AND l.pending IS NOT NULL AND c.line_target IS NOT NULL ORDER BY l.catalogue_model_id",
        org,
        project
    )
    .fetch_all(db)
    .await?)
}

/// Changed tools of one MCP server that wait for a yes and that a project has switched on.
#[derive(Clone, Debug)]
pub struct ChangedTools {
    pub server_id: Uuid,
    pub server: String,
    pub project_id: Uuid,
    pub tools: Vec<Uuid>,
    pub since: Option<OffsetDateTime>,
}

pub async fn changed_tools(
    db: impl PgExecutor<'_>,
    org: Uuid,
    project: Option<Uuid>,
) -> Result<Vec<ChangedTools>, StoreError> {
    Ok(sqlx::query_as!(
        ChangedTools,
        "SELECT t.server_id, s.name AS server, p.project_id, array_agg(t.id ORDER BY t.id) AS \"tools!\", \
         min(t.changed_at) AS since \
         FROM mcp_tools t JOIN mcp_servers s ON s.id = t.server_id \
         JOIN project_tools p ON p.tool_id = t.id AND p.enabled \
         JOIN projects o ON o.id = p.project_id AND o.archived_at IS NULL \
         WHERE t.org_id = $1 AND ($2::uuid IS NULL OR p.project_id = $2) AND t.state = 'changed' \
         GROUP BY t.server_id, s.name, p.project_id ORDER BY t.server_id, p.project_id",
        org,
        project
    )
    .fetch_all(db)
    .await?)
}

/// An MCP server whose connection for everyone is signed out, and a project that uses it.
#[derive(Clone, Debug)]
pub struct SignedOutServer {
    pub server_id: Uuid,
    pub server: String,
    pub project_id: Uuid,
    pub since: OffsetDateTime,
}

pub async fn signed_out_servers(
    db: impl PgExecutor<'_>,
    org: Uuid,
    project: Option<Uuid>,
) -> Result<Vec<SignedOutServer>, StoreError> {
    Ok(sqlx::query_as!(
        SignedOutServer,
        "SELECT s.id AS server_id, s.name AS server, p.project_id, c.updated_at AS since \
         FROM mcp_connections c JOIN mcp_servers s ON s.id = c.server_id \
         JOIN project_mcp_servers p ON p.server_id = s.id \
         JOIN projects o ON o.id = p.project_id AND o.archived_at IS NULL \
         WHERE c.org_id = $1 AND ($2::uuid IS NULL OR p.project_id = $2) AND c.user_id IS NULL \
         AND c.auth_error IS NOT NULL AND s.credential_mode = 'shared' ORDER BY s.id, p.project_id",
        org,
        project
    )
    .fetch_all(db)
    .await?)
}

/// An API key that expires soon although apps use it.
#[derive(Clone, Debug)]
pub struct ExpiringKey {
    pub id: Uuid,
    pub name: String,
    pub project_id: Uuid,
    pub user_id: Option<Uuid>,
    pub service_account_id: Option<Uuid>,
    pub expires_at: OffsetDateTime,
}

/// The keys that expire from `now` to `until`, were used since `used_since` and have no successor
/// yet, soonest first.
pub async fn expiring_keys(
    db: impl PgExecutor<'_>,
    org: Uuid,
    project: Option<Uuid>,
    (now, until): (OffsetDateTime, OffsetDateTime),
    used_since: OffsetDateTime,
) -> Result<Vec<ExpiringKey>, StoreError> {
    Ok(sqlx::query_as!(
        ExpiringKey,
        "SELECT id, name, project_id, user_id, service_account_id, expires_at AS \"expires_at!\" FROM api_keys \
         WHERE org_id = $1 AND ($2::uuid IS NULL OR project_id = $2) AND expires_at > $3 AND expires_at <= $4 \
         AND last_used_at >= $5 AND archived_at IS NULL AND disabled_at IS NULL AND replaced_by IS NULL ORDER BY expires_at, id",
        org,
        project,
        now,
        until,
        used_since
    )
    .fetch_all(db)
    .await?)
}

/// A webhook Kaeso turned off because its receiver kept failing.
#[derive(Clone, Debug)]
pub struct StoppedWebhook {
    pub id: Uuid,
    pub name: String,
    pub project_id: Option<Uuid>,
    pub last_status: Option<i32>,
    pub since: OffsetDateTime,
}

/// The webhooks Kaeso turned off; with `project`, only those of that project's events.
pub async fn stopped_webhooks(
    db: impl PgExecutor<'_>,
    org: Uuid,
    project: Option<Uuid>,
) -> Result<Vec<StoppedWebhook>, StoreError> {
    Ok(sqlx::query_as!(
        StoppedWebhook,
        "SELECT id, name, project_id, last_status, COALESCE(last_attempt_at, updated_at) AS \"since!\" \
         FROM notification_webhooks WHERE org_id = $1 AND ($2::uuid IS NULL OR project_id = $2) \
         AND NOT enabled AND disabled_reason = 'failures' AND (project_id IS NULL OR EXISTS ( \
             SELECT 1 FROM projects p WHERE p.id = project_id AND p.archived_at IS NULL)) ORDER BY id",
        org,
        project
    )
    .fetch_all(db)
    .await?)
}

/// An hour of a project's day, counted from the day's start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hour {
    pub project_id: Uuid,
    pub hour: i32,
    pub requests: i64,
    pub errors: i64,
}

/// The hours from `start` to `end`, a day, in which at least `fewest` requests failed, and at least
/// one in `share` did.
pub async fn failing_hours(
    db: impl PgExecutor<'_>,
    org: Uuid,
    project: Option<Uuid>,
    (start, end): (OffsetDateTime, OffsetDateTime),
    (fewest, share): (i64, i64),
) -> Result<Vec<Hour>, StoreError> {
    Ok(sqlx::query_as!(
        Hour,
        "SELECT project_id, (extract(epoch FROM quarter - $3) / 3600)::int AS \"hour!\", \
         sum(requests)::bigint AS \"requests!\", sum(errors)::bigint AS \"errors!\" FROM ( \
             SELECT project_id, date_bin('1 hour', quarter, $3) AS quarter, requests, errors \
             FROM usage_quarter_hours WHERE org_id = $1 AND ($2::uuid IS NULL OR project_id = $2) \
             AND quarter >= $3 AND quarter < $4) u \
         GROUP BY 1, 2 HAVING sum(errors) >= $5::bigint AND sum(errors) * $6::bigint >= sum(requests) ORDER BY 1, 2",
        org,
        project,
        start,
        end,
        fewest,
        share
    )
    .fetch_all(db)
    .await?)
}

/// How many requests of `projects` failed in each hour of `days`, each from its start to its end,
/// with the day counted from the first of them. Hours without a failure are left out.
pub async fn failed_by_hour(
    db: impl PgExecutor<'_>,
    org: Uuid,
    projects: &[Uuid],
    days: &[(OffsetDateTime, OffsetDateTime)],
) -> Result<Vec<(usize, Hour)>, StoreError> {
    let (starts, ends): (Vec<OffsetDateTime>, Vec<OffsetDateTime>) = days.iter().copied().unzip();
    let rows = sqlx::query!(
        "SELECT d.n AS \"n!\", u.project_id, (extract(epoch FROM date_bin('1 hour', u.quarter, d.start) - d.start) / 3600)::int AS \"hour!\", \
         sum(u.requests)::bigint AS \"requests!\", sum(u.errors)::bigint AS \"errors!\" \
         FROM unnest($3::timestamptz[], $4::timestamptz[]) WITH ORDINALITY AS d (start, stop, n) \
         JOIN usage_quarter_hours u ON u.quarter >= d.start AND u.quarter < d.stop \
         WHERE u.org_id = $1 AND u.project_id = ANY($2) AND u.errors > 0 GROUP BY 1, 2, 3",
        org,
        projects,
        &starts,
        &ends
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            let day = usize::try_from(r.n).ok()?.checked_sub(1)?;
            let hour = Hour {
                project_id: r.project_id,
                hour: r.hour,
                requests: r.requests,
                errors: r.errors,
            };
            Some((day, hour))
        })
        .collect())
}

/// The last day each of the organization's projects used anything.
pub async fn last_days(
    db: impl PgExecutor<'_>,
    org: Uuid,
    project: Option<Uuid>,
) -> Result<Vec<(Uuid, Date)>, StoreError> {
    let rows = sqlx::query!(
        "SELECT p.id, u.day FROM projects p CROSS JOIN LATERAL \
           (SELECT day FROM usage_daily WHERE project_id = p.id ORDER BY day DESC LIMIT 1) u \
         WHERE p.org_id = $1 AND ($2::uuid IS NULL OR p.id = $2)",
        org,
        project
    )
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|r| (r.id, r.day)).collect())
}

/// The last day a key, a member or a service account of a project used anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LastUse {
    pub api_key_id: Option<Uuid>,
    pub user_id: Option<Uuid>,
    pub service_account_id: Option<Uuid>,
    pub day: Date,
}

pub async fn last_uses(
    db: impl PgExecutor<'_>,
    org: Uuid,
    project: Uuid,
) -> Result<Vec<LastUse>, StoreError> {
    Ok(sqlx::query_as!(
        LastUse,
        "SELECT api_key_id, user_id, service_account_id, max(day) AS \"day!\" FROM usage_daily \
         WHERE org_id = $1 AND project_id = $2 GROUP BY 1, 2, 3",
        org,
        project
    )
    .fetch_all(db)
    .await?)
}
