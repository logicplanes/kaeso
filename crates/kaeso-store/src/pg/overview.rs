use rust_decimal::Decimal;
use sqlx::PgExecutor;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::StoreError;

/// What a stretch of a day used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Used {
    pub requests: i64,
    pub errors: i64,
    /// Of every kind, the cache's included.
    pub tokens: i64,
    pub cost: Decimal,
}

impl Used {
    pub fn add(&mut self, o: &Used) {
        self.requests = self.requests.saturating_add(o.requests);
        self.errors = self.errors.saturating_add(o.errors);
        self.tokens = self.tokens.saturating_add(o.tokens);
        self.cost += o.cost;
    }
}

/// Where a quarter hour of a past day stands to the one that is running today.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Before,
    Running,
    After,
}

/// The day, counted from the first of those asked for, and what it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DayUsed {
    /// A quarter hour of the day, counted from its first, over all projects.
    Quarter(usize, usize, Used),
    /// A project's part of the day.
    Project(usize, Uuid, Part, Used),
}

/// A past day, and the quarter hour of it at the time of day it is now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PastSpan {
    pub start: OffsetDateTime,
    pub end: OffsetDateTime,
    pub now: OffsetDateTime,
}

/// What `org`, or one of its projects, used on each of `days`, by quarter hour and by project.
pub async fn days_used(
    db: impl PgExecutor<'_>,
    org: Uuid,
    projects: Option<&[Uuid]>,
    days: &[PastSpan],
) -> Result<Vec<DayUsed>, StoreError> {
    let starts: Vec<OffsetDateTime> = days.iter().map(|d| d.start).collect();
    let ends: Vec<OffsetDateTime> = days.iter().map(|d| d.end).collect();
    let nows: Vec<OffsetDateTime> = days.iter().map(|d| d.now).collect();
    let rows = sqlx::query!(
        "SELECT n AS \"n!\", q AS \"q?\", project_id AS \"project_id?\", part AS \"part?\", \
           sum(requests)::bigint AS \"requests!\", sum(errors)::bigint AS \"errors!\", \
           sum(tokens)::bigint AS \"tokens!\", sum(cost) AS \"cost!\" \
         FROM (SELECT d.n, u.project_id, u.requests, u.errors, u.cost, \
             u.input_tokens + u.output_tokens + u.cache_read_tokens + u.cache_write_tokens AS tokens, \
             (extract(epoch FROM u.quarter - d.start) / 900)::int AS q, \
             sign(extract(epoch FROM u.quarter - d.now))::int AS part \
           FROM unnest($3::timestamptz[], $4::timestamptz[], $5::timestamptz[]) WITH ORDINALITY AS d (start, stop, now, n) \
           JOIN usage_quarter_hours u ON u.quarter >= d.start AND u.quarter < d.stop \
           WHERE u.org_id = $1 AND ($2::uuid[] IS NULL OR u.project_id = ANY($2))) used \
         GROUP BY GROUPING SETS ((n, q), (n, project_id, part))",
        org,
        projects,
        &starts,
        &ends,
        &nows
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            let day = usize::try_from(r.n).ok()?.checked_sub(1)?;
            let used = Used {
                requests: r.requests,
                errors: r.errors,
                tokens: r.tokens,
                cost: r.cost,
            };
            match (r.q, r.project_id, r.part) {
                (Some(q), None, _) => Some(DayUsed::Quarter(day, usize::try_from(q).ok()?, used)),
                (None, Some(project), Some(part)) => {
                    let part = match part {
                        ..0 => Part::Before,
                        0 => Part::Running,
                        1.. => Part::After,
                    };
                    Some(DayUsed::Project(day, project, part, used))
                }
                _ => None,
            }
        })
        .collect())
}

/// What today holds: quarter hours over everything, and hours of each project of an organization or
/// of each model of a project, both counted from the day's first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TodayUsed {
    Quarter(usize, Used),
    Project(Uuid, usize, Used),
    Model(String, usize, Used),
}

pub async fn today_used(
    db: impl PgExecutor<'_>,
    org: Uuid,
    project: Option<Uuid>,
    (start, end): (OffsetDateTime, OffsetDateTime),
) -> Result<Vec<TodayUsed>, StoreError> {
    let rows = sqlx::query!(
        "SELECT q AS \"q?\", h AS \"h?\", project_id AS \"project_id?\", model AS \"model?\", \
           sum(requests)::bigint AS \"requests!\", sum(errors)::bigint AS \"errors!\", \
           sum(tokens)::bigint AS \"tokens!\", sum(cost) AS \"cost!\" \
         FROM (SELECT (extract(epoch FROM quarter - $3) / 900)::int AS q, \
             floor(extract(epoch FROM quarter - $3) / 3600)::int AS h, \
             CASE WHEN $2::uuid IS NULL THEN project_id END AS project_id, \
             CASE WHEN $2::uuid IS NOT NULL THEN provider || '/' || model_id END AS model, \
             requests, errors, cost, \
             input_tokens + output_tokens + cache_read_tokens + cache_write_tokens AS tokens \
           FROM usage_quarter_hours WHERE org_id = $1 AND ($2::uuid IS NULL OR project_id = $2) \
           AND quarter >= $3 AND quarter < $4) used \
         GROUP BY GROUPING SETS ((q), (h, project_id, model))",
        org,
        project,
        start,
        end
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            let used = Used {
                requests: r.requests,
                errors: r.errors,
                tokens: r.tokens,
                cost: r.cost,
            };
            if let Some(q) = r.q {
                return Some(TodayUsed::Quarter(usize::try_from(q).ok()?, used));
            }
            let hour = usize::try_from(r.h?).ok()?;
            match (r.project_id, r.model) {
                (Some(project), _) => Some(TodayUsed::Project(project, hour, used)),
                (None, Some(model)) => Some(TodayUsed::Model(model, hour, used)),
                (None, None) => None,
            }
        })
        .collect())
}

/// The first day with usage of each project of `org`, or of one, that has any.
pub async fn first_days(
    db: impl PgExecutor<'_>,
    org: Uuid,
    project: Option<Uuid>,
) -> Result<Vec<(Uuid, Date)>, StoreError> {
    // A project's first row by the index on project and day; the smallest day of all rows would
    // read every row the organization ever wrote.
    let rows = sqlx::query!(
        "SELECT p.id, u.day FROM projects p CROSS JOIN LATERAL \
           (SELECT day FROM usage_daily WHERE project_id = p.id ORDER BY day LIMIT 1) u \
         WHERE p.org_id = $1 AND ($2::uuid IS NULL OR p.id = $2)",
        org,
        project
    )
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|r| (r.id, r.day)).collect())
}

/// The first day `org`, or one of its projects, used anything.
pub async fn first_day(
    db: impl PgExecutor<'_>,
    org: Uuid,
    project: Option<Uuid>,
) -> Result<Option<Date>, StoreError> {
    let first = match project {
        None => {
            sqlx::query_scalar!(
                "SELECT day FROM usage_daily WHERE org_id = $1 ORDER BY day LIMIT 1",
                org
            )
            .fetch_optional(db)
            .await?
        }
        Some(project) => {
            sqlx::query_scalar!(
                "SELECT day FROM usage_daily WHERE org_id = $1 AND project_id = $2 ORDER BY day LIMIT 1",
                org,
                project
            )
            .fetch_optional(db)
            .await?
        }
    };
    Ok(first)
}

/// When quarter hours began to be kept; days before have none.
pub async fn quarters_since(db: impl PgExecutor<'_>) -> Result<OffsetDateTime, StoreError> {
    Ok(
        sqlx::query_scalar!("SELECT since FROM usage_quarter_hours_since")
            .fetch_one(db)
            .await?,
    )
}

/// A day's requests and what they cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DaySum {
    pub day: Date,
    pub requests: i64,
    pub cost: Decimal,
}

/// The days from `from` on, those without usage left out.
pub async fn days_from(
    db: impl PgExecutor<'_>,
    org: Uuid,
    project: Option<Uuid>,
    from: Date,
) -> Result<Vec<DaySum>, StoreError> {
    Ok(sqlx::query_as!(
        DaySum,
        "SELECT day, sum(requests)::bigint AS \"requests!\", sum(cost) AS \"cost!\" FROM usage_daily \
         WHERE org_id = $1 AND ($2::uuid IS NULL OR project_id = $2) AND day >= $3 GROUP BY day ORDER BY day",
        org,
        project,
        from
    )
    .fetch_all(db)
    .await?)
}
