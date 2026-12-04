use clickhouse::Row;
use serde::Deserialize;
use time::OffsetDateTime;
use uuid::Uuid;

use super::logs::TIMED;
use super::{Bounded, ClickHouse};
use crate::StoreError;

/// What one version of a prompt served on one day, UTC.
#[derive(Clone, Debug, PartialEq, Row, Deserialize)]
pub struct VersionDay {
    pub version: u32,
    pub day_unix: i64,
    pub requests: u64,
    pub failed: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cost: i128,
    /// The summed duration of the timed requests; named apart from `duration_ms`, which the
    /// condition reads.
    pub timed_ms: u64,
    pub timed: u64,
    #[serde(with = "clickhouse::serde::time::datetime64::millis")]
    pub last_at: OffsetDateTime,
}

/// The feedback scores of one version's requests under one name.
#[derive(Clone, Debug, PartialEq, Row, Deserialize)]
pub struct VersionScore {
    pub version: u32,
    pub name: String,
    pub count: u64,
    pub mean: f64,
}

pub async fn usage(
    ch: &ClickHouse,
    org: Uuid,
    project: Uuid,
    prompt: Uuid,
    from: OffsetDateTime,
    to: OffsetDateTime,
) -> Result<Vec<VersionDay>, StoreError> {
    let sql = format!(
        "SELECT prompt_version AS version, toInt64(toUnixTimestamp(toStartOfDay(started_at, 'UTC'))) AS day_unix, \
           count() AS requests, countIf(status >= 400) AS failed, sum(input_tokens) AS input_tokens, \
           sum(output_tokens) AS output_tokens, sum(cost) AS cost, \
           sumIf(toUInt64(duration_ms), {TIMED}) AS timed_ms, countIf({TIMED}) AS timed, \
           max(started_at) AS last_at \
         FROM request_log \
         WHERE org_id = ? AND project_id = ? AND prompt_id = ? \
           AND started_at >= fromUnixTimestamp64Milli(?) AND started_at < fromUnixTimestamp64Milli(?) \
         GROUP BY version, day_unix ORDER BY version, day_unix"
    );
    Ok(ch
        .client()
        .query(&sql)
        .bind(org)
        .bind(project)
        .bind(prompt)
        .bind(millis(from))
        .bind(millis(to))
        .fetch_all::<VersionDay>()
        .bounded(ch)
        .await?)
}

pub async fn scores(
    ch: &ClickHouse,
    org: Uuid,
    project: Uuid,
    prompt: Uuid,
    from: OffsetDateTime,
    to: OffsetDateTime,
) -> Result<Vec<VersionScore>, StoreError> {
    // A score carries its request's start, so the same range keeps both sides to the
    // partitions they need.
    Ok(ch
        .client()
        .query(
            "SELECT l.prompt_version AS version, f.name AS name, count() AS count, avg(f.score) AS mean \
             FROM request_feedback AS f FINAL \
             INNER JOIN (SELECT request_id, prompt_version FROM request_log \
               WHERE org_id = ? AND project_id = ? AND prompt_id = ? \
                 AND started_at >= fromUnixTimestamp64Milli(?) AND started_at < fromUnixTimestamp64Milli(?)) AS l \
             ON f.request_id = l.request_id \
             WHERE f.org_id = ? AND f.project_id = ? AND NOT f.deleted \
               AND f.started_at >= fromUnixTimestamp64Milli(?) AND f.started_at < fromUnixTimestamp64Milli(?) \
             GROUP BY version, name ORDER BY version, name",
        )
        .bind(org)
        .bind(project)
        .bind(prompt)
        .bind(millis(from))
        .bind(millis(to))
        .bind(org)
        .bind(project)
        .bind(millis(from))
        .bind(millis(to))
        .fetch_all::<VersionScore>()
        .bounded(ch)
        .await?)
}

fn millis(t: OffsetDateTime) -> i64 {
    i64::try_from(t.unix_timestamp_nanos() / 1_000_000).unwrap_or(0)
}
