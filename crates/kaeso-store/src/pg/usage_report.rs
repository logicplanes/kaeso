use sqlx::PgExecutor;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::StoreError;

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    // An instance admin's choice, which holds only for the report schema it was given for.
    pub enabled: bool,
    pub consent_schema: Option<i16>,
    pub next_at: Option<OffsetDateTime>,
    pub last_sent_at: Option<OffsetDateTime>,
    pub last_report: Option<serde_json::Value>,
    pub last_error: Option<String>,
}

pub async fn seed(db: impl PgExecutor<'_>) -> Result<(), StoreError> {
    sqlx::query!("INSERT INTO usage_report (id) VALUES (1) ON CONFLICT (id) DO NOTHING")
        .execute(db)
        .await?;
    Ok(())
}

pub async fn get(db: impl PgExecutor<'_>) -> Result<Row, StoreError> {
    sqlx::query_as!(
        Row,
        "SELECT enabled, consent_schema, next_at, last_sent_at, last_report, last_error \
         FROM usage_report WHERE id = 1"
    )
    .fetch_optional(db)
    .await?
    .ok_or_else(|| StoreError::Corrupt("the usage report row is missing".into()))
}

// Either choice answers the question for this schema, so it isn't asked again until a new one.
pub async fn choose(db: impl PgExecutor<'_>, enabled: bool, schema: i16) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE usage_report SET enabled = $1, consent_schema = $2, updated_at = now() WHERE id = 1",
        enabled,
        schema,
    )
    .execute(db)
    .await?;
    Ok(())
}

// Moves the next report before sending, so two replicas never send for the same day, and checks
// the consent again in the same statement, so a choice made meanwhile is never overtaken.
pub async fn claim(
    db: impl PgExecutor<'_>,
    now: OffsetDateTime,
    next: OffsetDateTime,
    by_config: bool,
    schema: i16,
) -> Result<bool, StoreError> {
    let claimed = sqlx::query!(
        "UPDATE usage_report SET next_at = $2, updated_at = now() \
         WHERE id = 1 AND (next_at IS NULL OR next_at <= $1) \
         AND ($3 OR (enabled AND consent_schema = $4))",
        now,
        next,
        by_config,
        schema,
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

/// Whether a request of an app or the Playground ever succeeded here; one that a source reports never
/// went through Kaeso.
pub async fn went_through(db: impl PgExecutor<'_>) -> Result<bool, StoreError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM usage_daily WHERE source_id IS NULL AND requests > errors) AS "any!""#
    )
    .fetch_one(db)
    .await?)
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

pub async fn leave(db: impl PgExecutor<'_>, replica: Uuid) -> Result<(), StoreError> {
    sqlx::query!("DELETE FROM gateway_replicas WHERE replica = $1", replica)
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
