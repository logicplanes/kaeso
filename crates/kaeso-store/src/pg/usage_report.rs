use sqlx::PgExecutor;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::StoreError;

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub enabled: bool,
    pub install_id: String,
    pub started_at: OffsetDateTime,
    pub notice_closed_at: Option<OffsetDateTime>,
    pub next_at: Option<OffsetDateTime>,
    pub last_sent_at: Option<OffsetDateTime>,
    pub last_report: Option<serde_json::Value>,
    pub last_error: Option<String>,
}

pub async fn seed(
    db: impl PgExecutor<'_>,
    install_id: &str,
    at: OffsetDateTime,
) -> Result<(), StoreError> {
    sqlx::query!(
        "INSERT INTO usage_report (id, install_id, started_at) VALUES (1, $1, $2) \
         ON CONFLICT (id) DO NOTHING",
        install_id,
        at,
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn get(db: impl PgExecutor<'_>) -> Result<Row, StoreError> {
    sqlx::query_as!(
        Row,
        "SELECT enabled, install_id, started_at, notice_closed_at, next_at, last_sent_at, \
         last_report, last_error FROM usage_report WHERE id = 1"
    )
    .fetch_optional(db)
    .await?
    .ok_or_else(|| StoreError::Corrupt("the usage report row is missing".into()))
}

// Either choice answers the notice, so it isn't shown again.
pub async fn set_enabled(
    db: impl PgExecutor<'_>,
    enabled: bool,
    at: OffsetDateTime,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE usage_report SET enabled = $1, notice_closed_at = COALESCE(notice_closed_at, $2), \
         updated_at = now() WHERE id = 1",
        enabled,
        at,
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn replace_install_id(
    db: impl PgExecutor<'_>,
    install_id: &str,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE usage_report SET install_id = $1, updated_at = now() WHERE id = 1",
        install_id,
    )
    .execute(db)
    .await?;
    Ok(())
}

// Moves the next report before sending, so two replicas never send for the same period.
pub async fn claim(
    db: impl PgExecutor<'_>,
    now: OffsetDateTime,
    next: OffsetDateTime,
) -> Result<bool, StoreError> {
    let claimed = sqlx::query!(
        "UPDATE usage_report SET next_at = $2, updated_at = now() \
         WHERE id = 1 AND enabled AND (next_at IS NULL OR next_at <= $1)",
        now,
        next,
    )
    .execute(db)
    .await?;
    Ok(claimed.rows_affected() == 1)
}

pub async fn record(
    db: impl PgExecutor<'_>,
    at: OffsetDateTime,
    sent: Result<&serde_json::Value, &str>,
    next: Option<OffsetDateTime>,
) -> Result<(), StoreError> {
    let (report, error) = match sent {
        Ok(report) => (Some(report), None),
        Err(e) => (None, Some(e)),
    };
    sqlx::query!(
        "UPDATE usage_report SET \
         last_sent_at = CASE WHEN $2::jsonb IS NULL THEN last_sent_at ELSE $1 END, \
         last_report = COALESCE($2, last_report), last_error = $3, \
         next_at = GREATEST(next_at, $4), updated_at = now() WHERE id = 1",
        at,
        report,
        error,
        next,
    )
    .execute(db)
    .await?;
    Ok(())
}

// Rows external sources reported (`source_id`) are traffic the gateway never processed.
pub async fn requests_on(db: impl PgExecutor<'_>, day: Date) -> Result<i64, StoreError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT COALESCE(sum(requests), 0)::bigint AS "requests!" FROM usage_daily
         WHERE day = $1 AND source_id IS NULL"#,
        day,
    )
    .fetch_one(db)
    .await?)
}

pub async fn beat(db: &sqlx::PgPool, replica: Uuid, at: OffsetDateTime) -> Result<(), StoreError> {
    sqlx::query!(
        "INSERT INTO gateway_replicas (replica, seen_at) VALUES ($1, $2) \
         ON CONFLICT (replica) DO UPDATE SET seen_at = GREATEST(gateway_replicas.seen_at, EXCLUDED.seen_at)",
        replica,
        at,
    )
    .execute(db)
    .await?;
    sqlx::query!(
        "DELETE FROM gateway_replicas WHERE seen_at < $1::timestamptz - interval '1 hour'",
        at,
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn replicas(db: impl PgExecutor<'_>, since: OffsetDateTime) -> Result<i64, StoreError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!" FROM gateway_replicas WHERE seen_at >= $1"#,
        since,
    )
    .fetch_one(db)
    .await?)
}
