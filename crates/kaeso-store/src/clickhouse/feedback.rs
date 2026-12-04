use clickhouse::Row;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use super::{Bounded, ClickHouse};
use crate::StoreError;

#[derive(Clone, Debug, PartialEq, Row, Serialize, Deserialize)]
pub struct FeedbackRow {
    #[serde(with = "clickhouse::serde::uuid")]
    pub request_id: Uuid,
    #[serde(with = "clickhouse::serde::uuid")]
    pub org_id: Uuid,
    #[serde(with = "clickhouse::serde::uuid")]
    pub project_id: Uuid,
    /// When the scored request started, so a score is deleted with its request's time range.
    #[serde(with = "clickhouse::serde::time::datetime64::millis")]
    pub started_at: OffsetDateTime,
    pub name: String,
    pub score: f64,
    /// `number` or `boolean`, as the score was sent.
    pub kind: String,
    pub comment: String,
    pub end_user: String,
    /// `key`, `user` or `service_account`.
    pub author_kind: String,
    #[serde(with = "clickhouse::serde::uuid")]
    pub author_id: Uuid,
    /// The newest row of a request's name is its score.
    #[serde(with = "clickhouse::serde::time::datetime64::micros")]
    pub updated_at: OffsetDateTime,
    pub deleted: bool,
    /// The scored request's expiry, so a score never outlives it.
    #[serde(with = "clickhouse::serde::time::datetime")]
    pub expires_at: OffsetDateTime,
}

// Apps send scores one at a time: without `async_insert` every score would be a part of its
// own, and ClickHouse refuses inserts once a partition holds too many parts.
pub async fn write(ch: &ClickHouse, row: &FeedbackRow) -> Result<(), StoreError> {
    async {
        let mut insert = ch
            .client()
            .insert::<FeedbackRow>("request_feedback")
            .await?
            .with_setting("async_insert", "1")
            .with_setting("wait_for_async_insert", "1");
        insert.write(row).await?;
        insert.end().await
    }
    .bounded(ch)
    .await
}

/// The scores of the given requests, by request and then by name; deleted ones are left out.
pub async fn of_requests(
    ch: &ClickHouse,
    org: Uuid,
    project: Uuid,
    requests: &[Uuid],
) -> Result<Vec<FeedbackRow>, StoreError> {
    if requests.is_empty() {
        return Ok(Vec::new());
    }
    Ok(ch
        .client()
        .query(
            "SELECT ?fields FROM request_feedback FINAL \
             WHERE org_id = ? AND project_id = ? AND request_id IN ? AND NOT deleted \
             ORDER BY request_id, name",
        )
        .bind(org)
        .bind(project)
        .bind(requests)
        .fetch_all::<FeedbackRow>()
        .bounded(ch)
        .await?)
}

pub async fn get(
    ch: &ClickHouse,
    org: Uuid,
    project: Uuid,
    request: Uuid,
    name: &str,
) -> Result<Option<FeedbackRow>, StoreError> {
    Ok(ch
        .client()
        .query(
            "SELECT ?fields FROM request_feedback FINAL \
             WHERE org_id = ? AND project_id = ? AND request_id = ? AND name = ? AND NOT deleted \
             LIMIT 1",
        )
        .bind(org)
        .bind(project)
        .bind(request)
        .bind(name)
        .fetch_optional::<FeedbackRow>()
        .bounded(ch)
        .await?)
}
