//! Usage by day of the install's time zone, in `usage_zone_days` beside the UTC days of
//! `usage_daily`. Each write adds to both. A new zone is counted day by day beside the days shown,
//! which stay what they were until all of it is there; the days whose quarter hours are no longer
//! kept stay as they were counted.

use std::ops::Not;
use std::sync::atomic::{AtomicI32, Ordering};

use kaeso_core::calendar::Zone;
use rust_decimal::Decimal;
use sqlx::{PgConnection, PgExecutor, PgPool};
use time::{Date, Duration, OffsetDateTime, UtcOffset};

use crate::StoreError;
use crate::pg::limits::{QUARTERS_KEPT, UsageRow};
use crate::pg::locks;
use crate::pg::usage::{Days, ToolUsageRow};

/// The days usage is shown by.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counted {
    pub zone: Zone,
    /// The first whole day of `zone` when there is usage from before it, whose days are those of
    /// UTC or of a zone the install had then.
    pub whole_since: Option<Date>,
    /// The zone of the days before, where there are any.
    pub before: Option<String>,
}

impl Counted {
    /// Where the days of its zone are read.
    pub fn days(&self) -> Days {
        if self.zone == Zone::default() && self.whole_since.is_none() {
            Days::Utc
        } else {
            Days::Local
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Run {
    run: i32,
    zone: Zone,
    active: bool,
    // The first day of `usage_zone_days`.
    since: Date,
    // The first day of this run, and where it begins: where the day before it ends.
    seam: Date,
    seam_start: OffsetDateTime,
    whole_since: Option<Date>,
    // The earliest day that is counted.
    counted_from: Date,
}

struct Row {
    run: i32,
    zone: String,
    active: bool,
    since: Date,
    seam: Date,
    seam_start: OffsetDateTime,
    whole_since: Option<Date>,
    counted_from: Date,
}

impl From<Row> for Run {
    fn from(r: Row) -> Run {
        Run {
            run: r.run,
            zone: Zone::new(&r.zone),
            active: r.active,
            since: r.since,
            seam: r.seam,
            seam_start: r.seam_start.to_offset(UtcOffset::UTC),
            whole_since: r.whole_since,
            counted_from: r.counted_from,
        }
    }
}

impl Run {
    /// The day something used at `at` counts for in this run; `None` where it counts in another,
    /// or will when its day is counted.
    fn day(&self, at: OffsetDateTime) -> Option<Date> {
        let day = self.zone.date(at);
        if at >= self.seam_start {
            return Some(day.max(self.seam)).filter(|d| *d >= self.counted_from);
        }
        // Reported months late, in days another run counted.
        (self.active && at >= self.since.midnight().assume_utc() && self.seam > self.since)
            .then(|| day.clamp(self.since, self.seam.previous_day().unwrap_or(self.since)))
    }
}

pub async fn counted(db: impl PgExecutor<'_>) -> Result<Counted, StoreError> {
    let active =
        sqlx::query!("SELECT zone, whole_since, zone_before FROM usage_zone_runs WHERE active")
            .fetch_optional(db)
            .await?;
    Ok(active.map_or_else(Counted::default, |r| Counted {
        zone: Zone::new(&r.zone),
        before: r.whole_since.map(|_| r.zone_before),
        whole_since: r.whole_since,
    }))
}

async fn runs(db: impl PgExecutor<'_>) -> Result<Vec<Run>, StoreError> {
    let rows = sqlx::query_as!(
        Row,
        "SELECT run, zone, active, since, seam, seam_start, whole_since, counted_from FROM usage_zone_runs \
         ORDER BY active DESC"
    )
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(Run::from).collect())
}

/// The runs a write adds to, none of which changes before it is committed.
pub(crate) async fn held(db: &mut PgConnection) -> Result<Vec<Run>, StoreError> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock_shared($1) AS held",
        locks::USAGE_ZONE
    )
    .fetch_one(&mut *db)
    .await?;
    runs(db).await
}

// Waits until no write is under way, and lets none begin before the transaction ends.
async fn hold(db: &mut PgConnection) -> Result<(), StoreError> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock($1) AS held",
        locks::USAGE_ZONE
    )
    .fetch_one(db)
    .await?;
    Ok(())
}

fn at(day: Date, quarter: Option<OffsetDateTime>) -> OffsetDateTime {
    quarter.unwrap_or_else(|| day.midnight().assume_utc())
}

/// The number of a run, and `rows` with the day each counts for in it.
pub(crate) fn in_run(run: &Run, rows: &[UsageRow]) -> (i32, Vec<UsageRow>) {
    let rows = rows.iter().filter_map(|r| {
        Some(UsageRow {
            day: run.day(at(r.day, r.quarter))?,
            ..r.clone()
        })
    });
    (run.run, rows.collect())
}

/// Tool calls written at `now` by the days shown. A run that isn't shown yet has none: they come
/// with it. Only their UTC day is known, and they are written within seconds: each counts for the
/// day it is then, or was at the end of its UTC day just before. Delivered later, as after an
/// outage, it counts for the day it was at that day's noon.
pub(crate) fn tools_in_zone(
    runs: &[Run],
    rows: &[ToolUsageRow],
    now: OffsetDateTime,
) -> Vec<ToolUsageRow> {
    let Some(run) = runs.iter().find(|r| r.active) else {
        return Vec::new();
    };
    rows.iter()
        .filter_map(|r| {
            let start = r.day.midnight().assume_utc();
            let end = start.saturating_add(Duration::DAY);
            let at = if now < end.saturating_add(Duration::MINUTE) {
                now.clamp(start, end.saturating_sub(Duration::SECOND))
            } else {
                start.saturating_add(Duration::hours(12))
            };
            Some(ToolUsageRow {
                day: run.day(at)?,
                ..*r
            })
        })
        .collect()
}

/// What a step did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Days are shown in the zone, and none is missing.
    Settled,
    /// There is more to do.
    Going,
    /// The last day was counted: from now on days are shown in the zone.
    Shown,
}

/// How far a zone is counted that isn't shown yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    pub zone: String,
    pub days: i64,
    pub of: i64,
}

pub async fn progress(
    db: impl PgExecutor<'_>,
    now: OffsetDateTime,
) -> Result<Option<Progress>, StoreError> {
    let run = runs(db).await?.into_iter().find(|r| !r.active);
    Ok(run.map(|r| {
        let last = latest(&r.zone, now);
        Progress {
            days: (last - r.counted_from).whole_days() + 1,
            of: (last - r.seam).whole_days() + 1,
            zone: r.zone.name().to_owned(),
        }
    }))
}

// A little less than quarter hours are kept, so none is deleted while it is read here.
const COUNTED_AGAIN: Duration = Duration::days(QUARTERS_KEPT.whole_days() - 2);
// A gateway whose clock is ahead writes usage of days to come.
const AHEAD: Duration = Duration::days(2);
const DELETED_AT_ONCE: i64 = 5_000;

fn latest(zone: &Zone, now: OffsetDateTime) -> Date {
    zone.date(now).saturating_add(AHEAD)
}

/// The run beside which a gateway found no rows of another: looking for them reads every day. When
/// another gateway ends one unnoticed, its rows aren't shown and go before the next run begins.
#[derive(Debug, Default)]
pub struct Tidied(AtomicI32);

impl Tidied {
    // Runs are counted from 1.
    const NONE: i32 = 0;

    fn is(&self, run: &Run) -> bool {
        self.0.load(Ordering::Relaxed) == run.run
    }

    fn set(&self, run: Option<&Run>) {
        self.0
            .store(run.map_or(Self::NONE, |r| r.run), Ordering::Relaxed);
    }
}

/// Brings usage by day a step nearer to `zone`: one day counted, some rows of an earlier run
/// deleted, or a day repaired that an older gateway wrote beside. Each is short, as writes wait
/// for it, and what is done stays done when it is interrupted. One gateway at a time takes them.
pub async fn step(
    pool: &PgPool,
    tidied: &Tidied,
    zone: &Zone,
    now: OffsetDateTime,
) -> Result<Step, StoreError> {
    let all = runs(pool).await?;
    let active = all.iter().find(|r| r.active);
    let counting = all.iter().find(|r| !r.active);
    let is_shown = match active {
        Some(run) => run.zone == *zone,
        None => *zone == Zone::default(),
    };
    if let Some(run) = counting
        && (is_shown || run.zone != *zone)
    {
        // The zone changed while it was being counted, perhaps by another gateway.
        tidied.set(None);
        let mut tx = pool.begin().await?;
        hold(&mut tx).await?;
        sqlx::query!("DELETE FROM usage_zone_runs WHERE run = $1", run.run)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        return Ok(Step::Going);
    }
    // Always looked for before a run begins or goes on: rows of an ended one that come to lie before
    // its seam would be shown.
    let settled = active.filter(|_| is_shown && counting.is_none());
    if settled.is_none_or(|run| !tidied.is(run)) {
        if tidy(pool, active).await? {
            return Ok(Step::Going);
        }
        tidied.set(settled);
    }
    match (counting, active) {
        (Some(run), _) => count_next(pool, run, active, now).await,
        (None, Some(run)) if is_shown => mend(pool, run, now).await,
        (None, None) if is_shown => Ok(Step::Settled),
        _ => begin(pool, active, zone, now).await.map(|()| Step::Going),
    }
}

// Rows no run holds any more; `true` while there may be others.
async fn tidy(pool: &PgPool, active: Option<&Run>) -> Result<bool, StoreError> {
    let deleted = sqlx::query!(
        "DELETE FROM usage_zone_days WHERE ctid = ANY(ARRAY(SELECT ctid FROM usage_zone_days \
           WHERE run <> ALL(ARRAY(SELECT run FROM usage_zone_runs)) AND ($1::date IS NULL OR day >= $1) LIMIT $2))",
        active.map(|r| r.seam),
        DELETED_AT_ONCE
    )
    .execute(pool)
    .await?
    .rows_affected();
    Ok(deleted > 0)
}

async fn begin(
    pool: &PgPool,
    active: Option<&Run>,
    zone: &Zone,
    now: OffsetDateTime,
) -> Result<(), StoreError> {
    let mut tx = pool.begin().await?;
    let seam = seam(&mut tx, active, now).await?;
    let next = latest(zone, now).saturating_add(Duration::DAY);
    let whole_since = seam
        .is_all
        .not()
        .then(|| seam.day.saturating_add(Duration::DAY));
    hold(&mut tx).await?;
    sqlx::query!(
        "INSERT INTO usage_zone_runs (zone, active, since, seam, seam_start, whole_since, counted_from, zone_before) \
         VALUES ($1, false, $2, $3, $4, $5, $6, $7)",
        zone.name(),
        active.map_or(seam.day, |r| r.since),
        seam.day,
        seam.start,
        whole_since,
        next.max(seam.day),
        active.map_or("UTC", |r| r.zone.name())
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

struct Seam {
    day: Date,
    start: OffsetDateTime,
    // Whether nothing was used before it.
    is_all: bool,
}

// The first day whose quarter hours are all kept, by the days as they are counted now.
async fn seam(
    db: &mut PgConnection,
    active: Option<&Run>,
    now: OffsetDateTime,
) -> Result<Seam, StoreError> {
    let since = crate::pg::overview::quarters_since(&mut *db)
        .await?
        .to_offset(UtcOffset::UTC);
    let kept = since.max(now - COUNTED_AGAIN);
    if let Some(run) = active {
        let is_all = run.whole_since.is_none();
        if run.seam_start >= kept || (is_all && kept == since) {
            return Ok(Seam {
                day: run.seam,
                start: run.seam_start,
                is_all,
            });
        }
        let day = std::iter::successors(run.seam.next_day(), |d| d.next_day())
            .find(|d| run.zone.start(*d) >= kept)
            .unwrap_or(run.seam);
        return Ok(Seam {
            day,
            start: run.zone.start(day),
            is_all: false,
        });
    }
    let first = kept.date();
    let is_all = kept == since
        && !sqlx::query_scalar!(
            "SELECT EXISTS (SELECT 1 FROM usage_daily WHERE day < $1) AS \"older!\"",
            first
        )
        .fetch_one(&mut *db)
        .await?;
    let day = if is_all {
        // The first request may have come on the day before in the zone.
        first.saturating_sub(Duration::DAY)
    } else if kept == first.midnight().assume_utc() {
        first
    } else {
        first.saturating_add(Duration::DAY)
    };
    Ok(Seam {
        day,
        start: day.midnight().assume_utc(),
        is_all,
    })
}

async fn count_next(
    pool: &PgPool,
    run: &Run,
    active: Option<&Run>,
    now: OffsetDateTime,
) -> Result<Step, StoreError> {
    let mut tx = pool.begin().await?;
    hold(&mut tx).await?;
    if run.counted_from > run.seam {
        let day = run.counted_from.saturating_sub(Duration::DAY);
        count(&mut tx, run, day).await?;
        sqlx::query!(
            "UPDATE usage_zone_runs SET counted_from = $2 WHERE run = $1",
            run.run,
            day
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        return Ok(Step::Going);
    }
    if active.is_none() {
        // Nobody kept when tools were called, only on which day.
        sqlx::query!(
            "INSERT INTO tool_usage_zone_days (day, org_id, project_id, server_id, calls, errors) \
             SELECT day, org_id, project_id, server_id, calls, errors FROM tool_usage_daily WHERE day >= $1",
            run.since
        )
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query!("DELETE FROM usage_zone_runs WHERE active")
        .execute(&mut *tx)
        .await?;
    sqlx::query!(
        "UPDATE usage_zone_runs SET active = true WHERE run = $1",
        run.run
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    tracing::debug!(zone = run.zone.name(), at = %now, "usage is shown by day of the zone");
    Ok(Step::Shown)
}

// A gateway of a version before these days runs on beside this one for a while in an update, and
// adds to `usage_daily` and the quarter hours only. What it writes is of today or yesterday, or
// older where it was away and delivers late: those days take turns, one at each call.
async fn mend(pool: &PgPool, run: &Run, now: OffsetDateTime) -> Result<Step, StoreError> {
    let today = run.zone.date(now);
    let turn = now.unix_timestamp() / 60 % (COUNTED_AGAIN.whole_days() - 2);
    let older = today.saturating_sub(Duration::days(2 + turn));
    let older = (older > run.seam && run.zone.start(older) >= now - COUNTED_AGAIN).then_some(older);
    let days = [
        Some(today),
        Some(today.saturating_sub(Duration::DAY)),
        older,
    ];
    for day in days.into_iter().flatten() {
        if day < run.seam {
            continue;
        }
        let found = gap(pool, run, day).await?;
        if found.is_settled {
            continue;
        }
        let mut tx = pool.begin().await?;
        hold(&mut tx).await?;
        sqlx::query!(
            "DELETE FROM usage_zone_days WHERE run = $1 AND day = $2 \
             AND org_id = ANY(ARRAY(SELECT id FROM organizations))",
            run.run,
            day
        )
        .execute(&mut *tx)
        .await?;
        // What is left comes from the statement that counts: an older gateway doesn't wait for the
        // lock, and what it writes in between would be taken for a difference that stays.
        let (requests, cost) = count(&mut tx, run, day).await?;
        let left = Gap {
            requests,
            cost,
            ..found
        };
        note(&mut tx, run, day, &left).await?;
        tx.commit().await?;
        if !left.is_none() && !left.is_known {
            tracing::warn!(
                %day,
                requests = left.requests,
                cost = %left.cost,
                "a day's quarter hours hold more or less usage than the day; it is left as counted"
            );
        }
    }
    let is_missing = sqlx::query_scalar!(
        "SELECT EXISTS (SELECT 1 FROM (SELECT project_id, server_id, sum(calls) AS calls FROM tool_usage_daily \
             WHERE day >= $1 GROUP BY 1, 2) u \
           LEFT JOIN (SELECT project_id, server_id, sum(calls) AS calls FROM tool_usage_zone_days GROUP BY 1, 2) s \
             USING (project_id, server_id) \
           WHERE u.calls > coalesce(s.calls, 0)) AS \"missing!\"",
        run.since
    )
    .fetch_one(pool)
    .await?;
    if !is_missing {
        return Ok(Step::Settled);
    }
    let mut tx = pool.begin().await?;
    hold(&mut tx).await?;
    // Both hold every call since then, only on another day.
    sqlx::query!(
        "INSERT INTO tool_usage_zone_days AS z (day, org_id, project_id, server_id, calls, errors) \
         SELECT $1, u.org_id, u.project_id, u.server_id, u.calls - coalesce(s.calls, 0), \
           greatest(u.errors - coalesce(s.errors, 0), 0) \
         FROM (SELECT org_id, project_id, server_id, sum(calls)::bigint AS calls, sum(errors)::bigint AS errors \
             FROM tool_usage_daily WHERE day >= $2 GROUP BY 1, 2, 3) u \
         LEFT JOIN (SELECT project_id, server_id, sum(calls)::bigint AS calls, sum(errors)::bigint AS errors \
             FROM tool_usage_zone_days GROUP BY 1, 2) s USING (project_id, server_id) \
         WHERE u.calls > coalesce(s.calls, 0) \
         ON CONFLICT (project_id, day, server_id) DO UPDATE SET calls = z.calls + EXCLUDED.calls, \
           errors = z.errors + EXCLUDED.errors",
        today,
        run.since
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Step::Settled)
}

/// How much more a day's quarter hours hold than the day.
struct Gap {
    requests: i64,
    cost: Decimal,
    // Whether an earlier count left one.
    is_known: bool,
    // Whether there is none, or just the one an earlier count left. Every write adds the same to
    // both, so it only changes by what an older gateway writes.
    is_settled: bool,
}

impl Gap {
    fn is_none(&self) -> bool {
        self.requests == 0 && self.cost.is_zero()
    }
}

async fn gap(db: impl PgExecutor<'_>, run: &Run, day: Date) -> Result<Gap, StoreError> {
    let (start, end) = run.span(day);
    Ok(sqlx::query_as!(
        Gap,
        "SELECT d.requests AS \"requests!\", d.cost AS \"cost!\", g.run IS NOT NULL AS \"is_known!\", \
           (d.requests = 0 AND d.cost = 0 OR coalesce(d.requests = g.requests AND d.cost = g.cost, false)) \
             AS \"is_settled!\" \
         FROM (SELECT (q.requests - z.requests)::bigint AS requests, q.cost - z.cost AS cost \
             FROM (SELECT coalesce(sum(requests), 0) AS requests, coalesce(sum(cost), 0) AS cost \
                 FROM usage_quarter_hours WHERE quarter >= $1 AND quarter < $2) q, \
               (SELECT coalesce(sum(requests), 0) AS requests, coalesce(sum(cost), 0) AS cost FROM usage_zone_days \
                 WHERE run = $3 AND day = $4 AND org_id = ANY(ARRAY(SELECT id FROM organizations))) z) d \
         LEFT JOIN usage_zone_gaps g ON g.run = $3 AND g.day = $4",
        start,
        end,
        run.run,
        day
    )
    .fetch_one(db)
    .await?)
}

// Keeps what counting a day again left, so it isn't counted for that once more.
async fn note(db: &mut PgConnection, run: &Run, day: Date, left: &Gap) -> Result<(), StoreError> {
    if left.is_none() {
        sqlx::query!(
            "DELETE FROM usage_zone_gaps WHERE run = $1 AND day = $2",
            run.run,
            day
        )
        .execute(db)
        .await?;
        return Ok(());
    }
    sqlx::query!(
        "INSERT INTO usage_zone_gaps (run, day, requests, cost) VALUES ($1, $2, $3, $4) \
         ON CONFLICT (run, day) DO UPDATE SET requests = excluded.requests, cost = excluded.cost",
        run.run,
        day,
        left.requests,
        left.cost
    )
    .execute(db)
    .await?;
    Ok(())
}

impl Run {
    fn span(&self, day: Date) -> (OffsetDateTime, OffsetDateTime) {
        let start = if day == self.seam {
            self.seam_start
        } else {
            self.zone.start(day)
        };
        let next = day.saturating_add(Duration::DAY);
        (start, self.zone.start(next))
    }
}

// What the rows of `usage_daily` and the quarter hours both tell apart.
const SHARED: [&str; 7] = [
    "project_id",
    "api_key_id",
    "user_id",
    "service_account_id",
    "provider",
    "model_id",
    "source_id",
];
const IDS: [&str; 4] = ["api_key_id", "user_id", "service_account_id", "source_id"];
// What only `usage_daily` tells apart.
const OWN: [&str; 3] = ["ingress_dialect", "egress_dialect", "credential_id"];
const BY_QUARTER: [&str; 6] = [
    "requests",
    "errors",
    "input_tokens",
    "output_tokens",
    "cache_read_tokens",
    "cache_write_tokens",
];
const BY_DAY: [&str; 7] = [
    "reasoning_tokens",
    "unpriced",
    "images",
    "characters",
    "audio_ms",
    "videos",
    "video_ms",
];

// Each row of `usage_daily` is cut where a day of the zone begins, as its quarter hours say. They
// don't know the formats, the provider key that paid, media or what had no price: rows that differ
// only by those share what a stretch used by their size, and such counts follow the requests.
// Rounding what has been given out so far, not each share, keeps every sum as it was. Where the rows
// themselves have none of it, as when each cost less than a table keeps, the first gets all.
// Answers how much more its quarter hours hold than it counted.
async fn count(db: &mut PgConnection, run: &Run, day: Date) -> Result<(i64, Decimal), StoreError> {
    let (from, to) = run.span(day);
    let last = to
        .saturating_sub(Duration::NANOSECOND)
        .to_offset(UtcOffset::UTC);
    let first = from.to_offset(UtcOffset::UTC).date();
    // The whole UTC days it reaches into, as a row can only be cut as a whole.
    let around = run.zone.stretches(
        first.midnight().assume_utc(),
        last.date()
            .saturating_add(Duration::DAY)
            .midnight()
            .assume_utc(),
    );
    let mut cuts = Vec::with_capacity(around.len() + 1);
    for s in around {
        if s.start < run.seam_start && run.seam_start < s.end {
            cuts.push((s.start, run.seam_start, s.utc, None));
            cuts.push((run.seam_start, s.end, s.utc, Some(s.day.max(run.seam))));
        } else {
            let day = (s.start >= run.seam_start).then(|| s.day.max(run.seam));
            cuts.push((s.start, s.end, s.utc, day));
        }
    }
    let starts: Vec<OffsetDateTime> = cuts.iter().map(|c| c.0).collect();
    let ends: Vec<OffsetDateTime> = cuts.iter().map(|c| c.1).collect();
    let utc: Vec<Date> = cuts.iter().map(|c| c.2).collect();
    let days: Vec<Option<Date>> = cuts.iter().map(|c| c.3).collect();

    let nil = "'00000000-0000-0000-0000-000000000000'";
    let key = |table: &str| {
        SHARED
            .map(|c| {
                if IDS.contains(&c) {
                    format!("coalesce({table}.{c}, {nil})")
                } else {
                    format!("{table}.{c}")
                }
            })
            .join(", ")
    };
    let sums = |columns: &[&str]| {
        columns
            .iter()
            .map(|c| format!("sum({c}) AS {c}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let shares = BY_QUARTER
        .iter()
        .map(|c| (*c, 0))
        .chain([("cost", 9)])
        .map(|(c, places)| {
            format!(
                "coalesce(round(p_{c} * sum({c}) OVER beside / nullif(sum({c}) OVER alike, 0), {places}) \
                 - round(p_{c} * (sum({c}) OVER beside - {c}) / nullif(sum({c}) OVER alike, 0), {places}), \
                 CASE WHEN row_number() OVER beside = 1 THEN p_{c} ELSE 0 END) AS {c}"
            )
        })
        .chain(BY_DAY.iter().map(|c| {
            format!(
                "CASE WHEN sum(p_requests) OVER whole > 0 \
                 THEN round({c} * sum(p_requests) OVER along / sum(p_requests) OVER whole) \
                 - round({c} * (sum(p_requests) OVER along - p_requests) / sum(p_requests) OVER whole) \
                 WHEN row_number() OVER along = 1 THEN {c} ELSE 0 END AS {c}"
            )
        }))
        .collect::<Vec<_>>()
        .join(", ");
    let measures = [&BY_QUARTER[..], &["cost"], &BY_DAY[..]].concat();
    let columns = [&SHARED[..], &OWN[..]].concat().join(", ");
    let sql = format!(
        "WITH pieces AS (SELECT s.utc, s.day AS zone_day, {of_quarter}, {quarter_sums} \
           FROM unnest($1::timestamptz[], $2::timestamptz[], $3::date[], $4::date[]) AS s (start, stop, utc, day) \
           JOIN usage_quarter_hours q ON q.quarter >= s.start AND q.quarter < s.stop \
           GROUP BY 1, 2, {of_quarter_group}), \
         rows AS (SELECT d.*, row_number() OVER () AS id FROM usage_daily d \
           WHERE d.org_id = ANY(ARRAY(SELECT id FROM organizations)) AND d.day = ANY($3)), \
         cut AS (SELECT d.*, p.utc IS NULL AS uncut, p.zone_day, {pieces} \
           FROM rows d LEFT JOIN pieces p ON p.utc = d.day AND ({row_key}) = ({piece_key})), \
         shared AS (SELECT day, uncut, zone_day, org_id, catalogue_model_id, {columns}, {shares} FROM cut WHERE NOT uncut \
           WINDOW alike AS (PARTITION BY day, zone_day, {shared}), \
             beside AS (PARTITION BY day, zone_day, {shared} ORDER BY id), \
             whole AS (PARTITION BY id), along AS (PARTITION BY id ORDER BY zone_day NULLS FIRST) \
           UNION ALL SELECT day, uncut, NULL, org_id, catalogue_model_id, {columns}, {measures} FROM cut WHERE uncut), \
         counted AS (INSERT INTO usage_zone_days (run, day, org_id, catalogue_model_id, {columns}, {measures}) \
         SELECT $5, $6, org_id, \
           (array_agg(catalogue_model_id) FILTER (WHERE catalogue_model_id IS NOT NULL))[1], {columns}, {all_sums} \
         FROM shared WHERE zone_day = $6 OR uncut AND day::timestamp AT TIME ZONE 'UTC' >= $7 AND greatest(day, $8) = $6 \
         GROUP BY org_id, {columns} HAVING {any} RETURNING requests, cost) \
         SELECT (q.requests - c.requests)::bigint, q.cost - c.cost \
         FROM (SELECT coalesce(sum(requests), 0) AS requests, coalesce(sum(cost), 0) AS cost \
             FROM usage_quarter_hours WHERE quarter >= $9 AND quarter < $10) q, \
           (SELECT coalesce(sum(requests), 0) AS requests, coalesce(sum(cost), 0) AS cost FROM counted) c",
        of_quarter = SHARED
            .map(|c| {
                if IDS.contains(&c) {
                    format!("coalesce(q.{c}, {nil}) AS {c}")
                } else {
                    format!("q.{c}")
                }
            })
            .join(", "),
        of_quarter_group = key("q"),
        quarter_sums = sums(&[&BY_QUARTER[..], &["cost"]].concat()),
        pieces = BY_QUARTER
            .iter()
            .chain(&["cost"])
            .map(|c| format!("p.{c} AS p_{c}"))
            .collect::<Vec<_>>()
            .join(", "),
        row_key = key("d"),
        piece_key = SHARED.map(|c| format!("p.{c}")).join(", "),
        shared = SHARED.join(", "),
        measures = measures.join(", "),
        all_sums = sums(&measures),
        any = measures
            .iter()
            .map(|c| format!("sum({c}) <> 0"))
            .collect::<Vec<_>>()
            .join(" OR "),
    );
    // Names of columns only; the values are bound.
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(starts)
        .bind(ends)
        .bind(utc)
        .bind(days)
        .bind(run.run)
        .bind(day)
        .bind(run.seam_start)
        .bind(run.seam)
        .bind(from)
        .bind(to)
        .fetch_one(db)
        .await?)
}
