use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::StoreError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogJob {
    pub id: Uuid,
    pub org_id: Uuid,
    pub project_id: Option<Uuid>,
    pub kind: String,
    pub from_at: OffsetDateTime,
    pub to_at: OffsetDateTime,
    pub requested_by_kind: String,
    pub requested_by_id: Option<Uuid>,
    pub created_at: OffsetDateTime,
    pub attempts: i32,
    pub last_error: Option<String>,
    pub done_at: Option<OffsetDateTime>,
}

/// A deletion of an organization's logs in a time range, asked for at `created_at`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deletion {
    pub org_id: Uuid,
    pub project_id: Option<Uuid>,
    pub from_at: OffsetDateTime,
    pub to_at: OffsetDateTime,
    pub created_at: OffsetDateTime,
}

impl Deletion {
    /// Whether it covers a request of `org`'s `project` that started at `at`, before the
    /// deletion was asked for: such a request's log was meant to go with it.
    pub fn covers(&self, org: Uuid, project: Uuid, at: OffsetDateTime) -> bool {
        self.org_id == org
            && self.project_id.is_none_or(|p| p == project)
            && self.from_at <= at
            && at < self.to_at
            && at < self.created_at
    }
}

/// The deletions asked for after `since`.
pub async fn deletions_since(
    db: impl PgExecutor<'_>,
    since: OffsetDateTime,
) -> Result<Vec<Deletion>, StoreError> {
    let rows: Vec<(
        Uuid,
        Option<Uuid>,
        OffsetDateTime,
        OffsetDateTime,
        OffsetDateTime,
    )> = sqlx::query_as(
        "SELECT org_id, project_id, from_at, to_at, created_at FROM log_jobs \
             WHERE kind = 'deletion' AND created_at > $1",
    )
    .bind(since)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(org_id, project_id, from_at, to_at, created_at)| Deletion {
                org_id,
                project_id,
                from_at,
                to_at,
                created_at,
            },
        )
        .collect())
}

pub struct NewLogJob<'a> {
    pub id: Uuid,
    pub org_id: Uuid,
    pub project_id: Option<Uuid>,
    pub kind: &'a str,
    pub from_at: OffsetDateTime,
    pub to_at: OffsetDateTime,
    pub requested_by_kind: &'a str,
    pub requested_by_id: Option<Uuid>,
}

pub async fn enqueue(db: impl PgExecutor<'_>, job: &NewLogJob<'_>) -> Result<(), StoreError> {
    sqlx::query!(
        "INSERT INTO log_jobs (id, org_id, project_id, kind, from_at, to_at, requested_by_kind, requested_by_id) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        job.id,
        job.org_id,
        job.project_id,
        job.kind,
        job.from_at,
        job.to_at,
        job.requested_by_kind,
        job.requested_by_id
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn pending(db: impl PgExecutor<'_>, limit: i64) -> Result<Vec<LogJob>, StoreError> {
    Ok(sqlx::query_as!(
        LogJob,
        "SELECT id, org_id, project_id, kind, from_at, to_at, requested_by_kind, requested_by_id, created_at, attempts, \
         last_error, done_at FROM log_jobs WHERE done_at IS NULL ORDER BY attempts, created_at LIMIT $1",
        limit
    )
    .fetch_all(db)
    .await?)
}

pub async fn pending_deletions(db: impl PgExecutor<'_>, org_id: Uuid) -> Result<i64, StoreError> {
    Ok(sqlx::query_scalar!(
        "SELECT count(*) AS \"n!\" FROM log_jobs WHERE org_id = $1 AND kind = 'deletion' AND done_at IS NULL",
        org_id
    )
    .fetch_one(db)
    .await?)
}

pub async fn list(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    limit: i64,
) -> Result<Vec<LogJob>, StoreError> {
    Ok(sqlx::query_as!(
        LogJob,
        "SELECT id, org_id, project_id, kind, from_at, to_at, requested_by_kind, requested_by_id, created_at, attempts, \
         last_error, done_at FROM log_jobs WHERE org_id = $1 ORDER BY created_at DESC LIMIT $2",
        org_id,
        limit
    )
    .fetch_all(db)
    .await?)
}

pub async fn finish(
    db: impl PgExecutor<'_>,
    id: Uuid,
    at: OffsetDateTime,
    error: Option<&str>,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE log_jobs SET attempts = attempts + 1, last_error = $3, \
         done_at = CASE WHEN $3::text IS NULL THEN $2::timestamptz ELSE NULL END WHERE id = $1",
        id,
        at,
        error
    )
    .execute(db)
    .await?;
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogSettings {
    pub org_content: bool,
    pub project_content: bool,
    pub org_media: bool,
    pub project_media: bool,
    pub metadata_days: i32,
    pub content_days: i32,
}

pub async fn settings(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
) -> Result<Option<LogSettings>, StoreError> {
    Ok(sqlx::query_as!(
        LogSettings,
        "SELECT o.content_logging AS org_content, p.content_logging AS project_content, \
         o.keep_media AS org_media, p.keep_media AS project_media, \
         o.metadata_retention_days AS metadata_days, o.content_retention_days AS content_days \
         FROM projects p JOIN organizations o ON o.id = p.org_id WHERE p.id = $1",
        project_id
    )
    .fetch_optional(db)
    .await?)
}
