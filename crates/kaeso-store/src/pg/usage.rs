use rust_decimal::Decimal;
use sqlx::{PgExecutor, PgPool};
use time::{Date, Duration, PrimitiveDateTime};
use uuid::Uuid;

use crate::StoreError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupBy {
    Day,
    Week,
    Month,
    Project,
    Model,
    Provider,
    Key,
    Member,
    Route,
    /// The provider key that paid, the nil id for requests no provider was sent.
    BilledTo,
    /// The source that reported observed requests, the nil id for the gateway's own.
    Source,
}

impl GroupBy {
    fn key(self) -> &'static str {
        match self {
            GroupBy::Day => "to_char(day, 'YYYY-MM-DD')",
            GroupBy::Week => "to_char(date_trunc('week', day), 'YYYY-MM-DD')",
            GroupBy::Month => "to_char(date_trunc('month', day), 'YYYY-MM-DD')",
            GroupBy::Project => "project_id::text",
            GroupBy::Model => "provider || '/' || model_id",
            GroupBy::Provider => "provider",
            // A source's requests have no key: they group as the source, never as the
            // Playground's nil key.
            GroupBy::Key => {
                "CASE WHEN source_id IS NOT NULL THEN 'source:' || source_id::text \
                 ELSE coalesce(api_key_id, '00000000-0000-0000-0000-000000000000')::text END"
            }
            GroupBy::Member => {
                "CASE WHEN user_id IS NOT NULL THEN 'user:' || user_id::text \
                 ELSE 'service_account:' || coalesce(service_account_id, '00000000-0000-0000-0000-000000000000')::text END"
            }
            GroupBy::Route => "ingress_dialect || ':' || egress_dialect || ':' || provider",
            GroupBy::BilledTo => {
                "coalesce(credential_id, '00000000-0000-0000-0000-000000000000')::text"
            }
            GroupBy::Source => "coalesce(source_id, '00000000-0000-0000-0000-000000000000')::text",
        }
    }

    /// What `key` is made of.
    fn columns(self) -> &'static [&'static str] {
        match self {
            GroupBy::Day | GroupBy::Week | GroupBy::Month => &["day"],
            GroupBy::Project => &["project_id"],
            GroupBy::Model => &["provider", "model_id"],
            GroupBy::Provider => &["provider"],
            GroupBy::Key => &["api_key_id", "source_id"],
            GroupBy::Member => &["service_account_id", "user_id"],
            GroupBy::Route => &["egress_dialect", "ingress_dialect", "provider"],
            GroupBy::BilledTo => &["credential_id"],
            GroupBy::Source => &["source_id"],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Member {
    User(Uuid),
    ServiceAccount(Uuid),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Model {
    pub provider: Option<String>,
    pub id: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Route {
    pub ingress_dialect: String,
    pub egress_dialect: String,
    pub provider: String,
}

// `key` is the nil id for the Playground's requests, which have no key.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    pub provider: Option<String>,
    pub model: Option<Model>,
    pub key: Option<Uuid>,
    pub member: Option<Member>,
    pub route: Option<Route>,
    /// The provider key that paid; the nil id for requests no provider was sent.
    pub billed_to: Option<Uuid>,
    /// The source that reported the requests; the nil id for the gateway's own.
    pub source: Option<Uuid>,
}

impl Filter {
    pub fn narrows_requests(&self) -> bool {
        *self != Filter::default()
    }

    fn user(&self) -> Option<Uuid> {
        match self.member {
            Some(Member::User(u)) => Some(u),
            _ => None,
        }
    }

    fn service_account(&self) -> Option<Uuid> {
        match self.member {
            Some(Member::ServiceAccount(s)) => Some(s),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct UsageGroup {
    pub key: String,
    pub requests: i64,
    pub errors: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read_tokens: i64,
    pub cache_write_tokens: i64,
    pub reasoning_tokens: i64,
    pub cost: Decimal,
    #[sqlx(flatten)]
    pub media: crate::pg::limits::MediaSums,
}

pub async fn usage(
    db: impl PgExecutor<'_>,
    org: Uuid,
    project: Option<Uuid>,
    from: Date,
    to: Date,
    group: GroupBy,
    filter: &Filter,
) -> Result<Vec<UsageGroup>, StoreError> {
    // The grouping expression comes from the enum above, never from input; the
    // values are bound. "C" orders keys by bytes, as the API always has.
    let sql = format!(
        "SELECT {key} AS key, sum(requests)::bigint AS requests, sum(errors)::bigint AS errors, \
         sum(input_tokens)::bigint AS input_tokens, sum(output_tokens)::bigint AS output_tokens, \
         sum(cache_read_tokens)::bigint AS cache_read_tokens, sum(cache_write_tokens)::bigint AS cache_write_tokens, \
         sum(reasoning_tokens)::bigint AS reasoning_tokens, sum(cost) AS cost, \
         sum(unpriced)::bigint AS unpriced, sum(images)::bigint AS images, sum(characters)::bigint AS characters, \
         sum(audio_ms)::bigint AS audio_ms, sum(videos)::bigint AS videos, sum(video_ms)::bigint AS video_ms \
         FROM usage_daily WHERE org_id = $1 AND ($2::uuid IS NULL OR project_id = $2) AND day >= $3 AND day <= $4 \
         AND ($5::text IS NULL OR provider = $5) AND ($6::text IS NULL OR model_id = $6) \
         AND ($7::uuid IS NULL OR (coalesce(api_key_id, '00000000-0000-0000-0000-000000000000') = $7 AND source_id IS NULL)) \
         AND ($8::uuid IS NULL OR user_id = $8) \
         AND ($9::uuid IS NULL OR (user_id IS NULL AND service_account_id = $9)) \
         AND ($10::text IS NULL OR (ingress_dialect = $10 AND egress_dialect = $11 AND provider = $12)) \
         AND ($13::text IS NULL OR provider = $13) \
         AND ($14::uuid IS NULL OR coalesce(credential_id, '00000000-0000-0000-0000-000000000000') = $14) \
         AND ($15::uuid IS NULL OR coalesce(source_id, '00000000-0000-0000-0000-000000000000') = $15) \
         GROUP BY 1 ORDER BY ({key}) COLLATE \"C\"",
        key = group.key()
    );
    let route = filter.route.as_ref();
    let model = filter.model.as_ref();
    Ok(sqlx::query_as::<_, UsageGroup>(sqlx::AssertSqlSafe(sql))
        .bind(org)
        .bind(project)
        .bind(from)
        .bind(to)
        .bind(filter.provider.as_deref())
        .bind(model.map(|m| m.id.as_str()))
        .bind(filter.key)
        .bind(filter.user())
        .bind(filter.service_account())
        .bind(route.map(|r| r.ingress_dialect.as_str()))
        .bind(route.map(|r| r.egress_dialect.as_str()))
        .bind(route.map(|r| r.provider.as_str()))
        .bind(model.and_then(|m| m.provider.as_deref()))
        .bind(filter.billed_to)
        .bind(filter.source)
        .fetch_all(db)
        .await?)
}

/// What the largest groups of a split are the largest by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TopBy {
    Requests,
    Tokens,
    Cost,
    Errors,
}

impl TopBy {
    fn sum(self) -> &'static str {
        match self {
            TopBy::Requests => "sum(requests)",
            TopBy::Tokens => {
                "sum(input_tokens + output_tokens + cache_read_tokens + cache_write_tokens)"
            }
            TopBy::Cost => "sum(cost)",
            TopBy::Errors => "sum(errors)",
        }
    }
}

/// The groups usage is split into: the `top` largest of the period or of the one before it, and
/// within each the `then_top` largest by `then`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Split {
    pub by: GroupBy,
    pub top: u32,
    pub then: Option<GroupBy>,
    pub then_top: u32,
    pub top_by: TopBy,
}

/// How long a step of a split is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Hour,
    Day,
    Week,
    Month,
}

impl Step {
    fn start(self) -> &'static str {
        match self {
            Step::Hour => "day",
            Step::Day => "day::timestamp",
            // A Monday plus whole weeks: half the time of `date_trunc` over a year's rows.
            Step::Week => "(day - (day - date '2001-01-01') % 7)::timestamp",
            Step::Month => "date_trunc('month', day::timestamp)",
        }
    }
}

/// What a split reads, in UTC: the period, and the stretch before it that it is compared with. Of
/// each, `until` ends what is over and can be compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplitDays {
    pub step: Step,
    pub from: Date,
    pub to: Date,
    pub until: PrimitiveDateTime,
    pub before: Option<SplitBefore>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplitBefore {
    pub from: Date,
    pub to: Date,
    pub until: PrimitiveDateTime,
}

/// What one step of one group holds.
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct SplitPart {
    /// When the step began, in UTC.
    pub at: PrimitiveDateTime,
    /// Whether it is of the period, not of the stretch before.
    pub now: bool,
    /// Whether it isn't over yet, or stands beside what isn't.
    pub open: bool,
    /// `None` for all groups that aren't among the largest.
    pub split: Option<String>,
    /// `None` for all parts of the group that aren't among its largest.
    pub part: Option<String>,
    /// How many groups there are in all, and how many parts in this one.
    pub groups: i64,
    pub parts: Option<i64>,
    pub requests: i64,
    pub errors: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read_tokens: i64,
    pub cache_write_tokens: i64,
    pub cost: Decimal,
    pub cost_usd: Decimal,
    /// Requests without a known price; only the request log counts them here.
    pub unpriced: i64,
}

// Quarter hours as hours, with the columns only daily rows have left empty.
const HOURS: &str = "(SELECT date_trunc('hour', quarter AT TIME ZONE 'UTC') AS day, org_id, project_id, user_id, \
     service_account_id, api_key_id, provider, model_id, source_id, '' AS ingress_dialect, '' AS egress_dialect, \
     NULL::uuid AS credential_id, requests, errors, input_tokens, output_tokens, cache_read_tokens, \
     cache_write_tokens, cost FROM usage_quarter_hours \
     WHERE org_id = $1 AND quarter >= $3::timestamp AT TIME ZONE 'UTC' \
     AND quarter < ($4::date + 1)::timestamp AT TIME ZONE 'UTC')";

/// Usage split by step and group. `rates` holds what a dollar was worth on each day in the currency
/// costs are wanted in; `None` leaves them in dollars. By hour it knows neither formats nor the key
/// that paid.
pub async fn usage_split(
    pool: &PgPool,
    org: Uuid,
    project: Option<Uuid>,
    days: SplitDays,
    split: Split,
    rates: Option<&[(Date, Decimal)]>,
    filter: &Filter,
) -> Result<Vec<SplitPart>, StoreError> {
    let mut columns = split.by.columns().to_vec();
    columns.extend(split.then.map_or(&[][..], GroupBy::columns));
    columns.sort_unstable();
    columns.dedup();
    let (cost, usd, rate) = if rates.is_some() {
        (
            "sum(cost * coalesce(per_usd, 0))",
            "sum(cost)",
            "LEFT JOIN unnest($22::date[], $23::numeric[]) AS rate (rate_day, per_usd) ON rate_day = u.day::date",
        )
    } else {
        ("sum(cost)", "NULL::numeric", "")
    };
    let size = split.top_by.sum();
    let largest = format!(
        "greatest({size} FILTER (WHERE now), {size} FILTER (WHERE NOT now)) DESC NULLS LAST"
    );
    // As `usage`: the expressions come from the enums, the values are bound. The one pass over the
    // stored rows groups by their own columns; names and ranks are made of the few rows it leaves.
    let sql = format!(
        "WITH read AS MATERIALIZED (SELECT {start} AS at, day >= $17 AS now, \
         CASE WHEN day >= $17 THEN day >= $19 ELSE day >= $20 END AS open, {columns}, \
         sum(requests)::bigint AS requests, sum(errors)::bigint AS errors, \
         sum(input_tokens)::bigint AS input_tokens, sum(output_tokens)::bigint AS output_tokens, \
         sum(cache_read_tokens)::bigint AS cache_read_tokens, sum(cache_write_tokens)::bigint AS cache_write_tokens, \
         {cost} AS cost, {usd} AS cost_usd FROM {from} u {rate} \
         WHERE org_id = $1 AND ($2::uuid IS NULL OR project_id = $2) AND {inside} \
         AND (day >= $17 OR day < $18) \
         AND ($5::text IS NULL OR provider = $5) AND ($6::text IS NULL OR model_id = $6) \
         AND ($7::uuid IS NULL OR (coalesce(api_key_id, '00000000-0000-0000-0000-000000000000') = $7 AND source_id IS NULL)) \
         AND ($8::uuid IS NULL OR user_id = $8) \
         AND ($9::uuid IS NULL OR (user_id IS NULL AND service_account_id = $9)) \
         AND ($10::text IS NULL OR (ingress_dialect = $10 AND egress_dialect = $11 AND provider = $12)) \
         AND ($13::text IS NULL OR provider = $13) \
         AND ($14::uuid IS NULL OR coalesce(credential_id, '00000000-0000-0000-0000-000000000000') = $14) \
         AND ($15::uuid IS NULL OR coalesce(source_id, '00000000-0000-0000-0000-000000000000') = $15) \
                  GROUP BY 1, 2, 3, {columns}), \
         used AS (SELECT at, now, open, {by} AS split, {then} AS part, requests, errors, input_tokens, \
         output_tokens, cache_read_tokens, cache_write_tokens, cost, cost_usd FROM read), \
         largest AS (SELECT split FROM used GROUP BY split ORDER BY {largest}, split COLLATE \"C\" LIMIT $16), \
         ranked AS (SELECT split, part, count(*) OVER (PARTITION BY split) AS parts, \
         row_number() OVER (PARTITION BY split ORDER BY {largest}, part COLLATE \"C\") AS place \
         FROM used JOIN largest USING (split) GROUP BY split, part) \
         SELECT u.at, u.now, u.open, r.split, CASE WHEN r.place <= $21 THEN r.part END AS part, \
         (SELECT count(DISTINCT split) FROM used) AS groups, max(r.parts) AS parts, \
         sum(requests)::bigint AS requests, sum(errors)::bigint AS errors, \
         sum(input_tokens)::bigint AS input_tokens, sum(output_tokens)::bigint AS output_tokens, \
         sum(cache_read_tokens)::bigint AS cache_read_tokens, sum(cache_write_tokens)::bigint AS cache_write_tokens, \
         sum(cost) AS cost, sum(coalesce(cost_usd, cost)) AS cost_usd, 0::bigint AS unpriced \
         FROM used u LEFT JOIN ranked r ON r.split = u.split AND r.part = u.part \
         GROUP BY 1, 2, 3, 4, 5",
        start = days.step.start(),
        columns = columns.join(", "),
        from = if days.step == Step::Hour {
            HOURS
        } else {
            "usage_daily"
        },
        inside = if days.step == Step::Hour {
            "true"
        } else {
            "day >= $3 AND day <= $4"
        },
        by = split.by.key(),
        then = split.then.map_or("''", GroupBy::key),
    );
    let route = filter.route.as_ref();
    let model = filter.model.as_ref();
    let from = days.from.midnight();
    let before = days.before;
    let (rate_days, per_usd): (Vec<Date>, Vec<Decimal>) =
        rates.unwrap_or_default().iter().copied().unzip();
    let mut tx = pool.begin().await?;
    // PostgreSQL expects a group for every day and would sort all rows on disk, although there are
    // only as many as steps and groups: most splits fit into this memory.
    sqlx::query!(
        "SELECT set_config('work_mem', '32MB', true) AS memory, set_config('enable_sort', 'off', true) AS sort"
    )
    .fetch_one(&mut *tx)
    .await?;
    let read = sqlx::query_as::<_, SplitPart>(sqlx::AssertSqlSafe(sql))
        .bind(org)
        .bind(project)
        .bind(before.map_or(days.from, |b| b.from))
        .bind(days.to)
        .bind(filter.provider.as_deref())
        .bind(model.map(|m| m.id.as_str()))
        .bind(filter.key)
        .bind(filter.user())
        .bind(filter.service_account())
        .bind(route.map(|r| r.ingress_dialect.as_str()))
        .bind(route.map(|r| r.egress_dialect.as_str()))
        .bind(route.map(|r| r.provider.as_str()))
        .bind(model.and_then(|m| m.provider.as_deref()))
        .bind(filter.billed_to)
        .bind(filter.source)
        .bind(i64::from(split.top))
        .bind(from)
        .bind(before.map_or(from, |b| b.to.midnight().saturating_add(Duration::DAY)))
        .bind(days.until)
        .bind(before.map_or(from, |b| b.until))
        .bind(i64::from(split.then_top))
        .bind(rate_days)
        .bind(per_usd)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(read)
}

/// What only some requests have: no known price, or media.
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct SplitMedia {
    pub split: String,
    pub part: String,
    #[sqlx(flatten)]
    pub media: crate::pg::limits::MediaSums,
}

/// The requests without a known price and the media of the days `from` to `to`, by group and part.
/// Beside `usage_split`, which every request is added up in: this reads only the rows that have any.
pub async fn split_media(
    db: impl PgExecutor<'_>,
    org: Uuid,
    project: Option<Uuid>,
    (from, to): (Date, Date),
    (by, then): (GroupBy, Option<GroupBy>),
    filter: &Filter,
) -> Result<Vec<SplitMedia>, StoreError> {
    let sql = format!(
        "SELECT {by} AS split, {then} AS part, sum(unpriced)::bigint AS unpriced, \
         sum(images)::bigint AS images, sum(characters)::bigint AS characters, \
         sum(audio_ms)::bigint AS audio_ms, sum(videos)::bigint AS videos, sum(video_ms)::bigint AS video_ms \
         FROM usage_daily WHERE org_id = $1 AND ($2::uuid IS NULL OR project_id = $2) \
         AND day >= $3 AND day <= $4 \
         AND ($5::text IS NULL OR provider = $5) AND ($6::text IS NULL OR model_id = $6) \
         AND ($7::uuid IS NULL OR (coalesce(api_key_id, '00000000-0000-0000-0000-000000000000') = $7 AND source_id IS NULL)) \
         AND ($8::uuid IS NULL OR user_id = $8) \
         AND ($9::uuid IS NULL OR (user_id IS NULL AND service_account_id = $9)) \
         AND ($10::text IS NULL OR (ingress_dialect = $10 AND egress_dialect = $11 AND provider = $12)) \
         AND ($13::text IS NULL OR provider = $13) \
         AND ($14::uuid IS NULL OR coalesce(credential_id, '00000000-0000-0000-0000-000000000000') = $14) \
         AND ($15::uuid IS NULL OR coalesce(source_id, '00000000-0000-0000-0000-000000000000') = $15) \
         AND unpriced + images + characters + audio_ms + videos + video_ms > 0 GROUP BY 1, 2",
        by = by.key(),
        then = then.map_or("''", GroupBy::key),
    );
    let route = filter.route.as_ref();
    let model = filter.model.as_ref();
    Ok(sqlx::query_as::<_, SplitMedia>(sqlx::AssertSqlSafe(sql))
        .bind(org)
        .bind(project)
        .bind(from)
        .bind(to)
        .bind(filter.provider.as_deref())
        .bind(model.map(|m| m.id.as_str()))
        .bind(filter.key)
        .bind(filter.user())
        .bind(filter.service_account())
        .bind(route.map(|r| r.ingress_dialect.as_str()))
        .bind(route.map(|r| r.egress_dialect.as_str()))
        .bind(route.map(|r| r.provider.as_str()))
        .bind(model.and_then(|m| m.provider.as_deref()))
        .bind(filter.billed_to)
        .bind(filter.source)
        .fetch_all(db)
        .await?)
}

/// A model, and the day from which its calls are counted by day.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Counted {
    pub provider: String,
    pub model_id: String,
    pub since: Date,
}

/// A model's requests of one day, key or member: one of `day`, `key`, `user` and
/// `service_account` is set, and none of them for requests without a key or member.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelCalls {
    pub provider: String,
    pub model_id: String,
    pub day: Option<Date>,
    pub key: Option<Uuid>,
    pub user: Option<Uuid>,
    pub service_account: Option<Uuid>,
    /// Since the model's own first day.
    pub requests: i64,
    /// Since the day all models share.
    pub recent: i64,
}

/// The requests of a project's `models` by day, oldest first, and by key and member, in one
/// query however many models there are. No model's `since` is later than `recent`.
pub async fn calls_of_models(
    db: impl PgExecutor<'_>,
    org: Uuid,
    project: Uuid,
    models: &[Counted],
    recent: Date,
    to: Date,
) -> Result<Vec<ModelCalls>, StoreError> {
    let providers: Vec<String> = models.iter().map(|m| m.provider.clone()).collect();
    let ids: Vec<String> = models.iter().map(|m| m.model_id.clone()).collect();
    let since: Vec<Date> = models.iter().map(|m| m.since).collect();
    let first = since.iter().min().copied().unwrap_or(recent);
    Ok(sqlx::query_as!(
        ModelCalls,
        "WITH counted AS (SELECT * FROM unnest($3::text[], $4::text[], $5::date[]) AS c (provider, model_id, since)), \
         calls AS (SELECT u.provider, u.model_id, u.day, u.user_id, u.requests, \
         CASE WHEN u.source_id IS NULL THEN u.api_key_id END AS key_id, \
         CASE WHEN u.user_id IS NULL THEN u.service_account_id END AS account_id \
         FROM usage_daily u JOIN counted c ON c.provider = u.provider AND c.model_id = u.model_id AND u.day >= c.since \
         WHERE u.org_id = $1 AND u.project_id = $2 AND u.day >= $6 AND u.day <= $7) \
         SELECT provider AS \"provider!\", model_id AS \"model_id!\", day AS \"day?\", key_id AS \"key?\", \
         user_id AS \"user?\", account_id AS \"service_account?\", sum(requests)::bigint AS \"requests!\", \
         coalesce(sum(requests) FILTER (WHERE calls.day >= $8), 0)::bigint AS \"recent!\" \
         FROM calls GROUP BY provider, model_id, GROUPING SETS ((day), (key_id), (user_id, account_id)) \
         ORDER BY day",
        org,
        project,
        &providers,
        &ids,
        &since,
        first,
        to,
        recent,
    )
    .fetch_all(db)
    .await?)
}

pub async fn costs_by_day(
    db: impl PgExecutor<'_>,
    org: Uuid,
    project: Option<Uuid>,
    from: Date,
    to: Date,
    group: GroupBy,
    filter: &Filter,
) -> Result<Vec<(String, Date, Decimal)>, StoreError> {
    // As `usage`: the grouping expression comes from the enum, the values are bound.
    let sql = format!(
        "SELECT {key} AS key, day, sum(cost) AS cost \
         FROM usage_daily WHERE org_id = $1 AND ($2::uuid IS NULL OR project_id = $2) AND day >= $3 AND day <= $4 \
         AND ($5::text IS NULL OR provider = $5) AND ($6::text IS NULL OR model_id = $6) \
         AND ($7::uuid IS NULL OR (coalesce(api_key_id, '00000000-0000-0000-0000-000000000000') = $7 AND source_id IS NULL)) \
         AND ($8::uuid IS NULL OR user_id = $8) \
         AND ($9::uuid IS NULL OR (user_id IS NULL AND service_account_id = $9)) \
         AND ($10::text IS NULL OR (ingress_dialect = $10 AND egress_dialect = $11 AND provider = $12)) \
         AND ($13::text IS NULL OR provider = $13) \
         AND ($14::uuid IS NULL OR coalesce(source_id, '00000000-0000-0000-0000-000000000000') = $14) \
         AND ($15::uuid IS NULL OR coalesce(credential_id, '00000000-0000-0000-0000-000000000000') = $15) \
         GROUP BY 1, 2",
        key = group.key()
    );
    let route = filter.route.as_ref();
    let model = filter.model.as_ref();
    Ok(
        sqlx::query_as::<_, (String, Date, Decimal)>(sqlx::AssertSqlSafe(sql))
            .bind(org)
            .bind(project)
            .bind(from)
            .bind(to)
            .bind(filter.provider.as_deref())
            .bind(model.map(|m| m.id.as_str()))
            .bind(filter.key)
            .bind(filter.user())
            .bind(filter.service_account())
            .bind(route.map(|r| r.ingress_dialect.as_str()))
            .bind(route.map(|r| r.egress_dialect.as_str()))
            .bind(route.map(|r| r.provider.as_str()))
            .bind(model.and_then(|m| m.provider.as_deref()))
            .bind(filter.source)
            .bind(filter.billed_to)
            .fetch_all(db)
            .await?,
    )
}

pub async fn span(
    db: impl PgExecutor<'_>,
    org: Uuid,
    project: Option<Uuid>,
) -> Result<Option<(Date, Date)>, StoreError> {
    let r = sqlx::query!(
        "SELECT min(day) AS first, max(day) AS last FROM usage_daily \
         WHERE org_id = $1 AND ($2::uuid IS NULL OR project_id = $2)",
        org,
        project
    )
    .fetch_one(db)
    .await?;
    Ok(r.first.zip(r.last))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolUsageRow {
    pub day: Date,
    pub org_id: Uuid,
    pub project_id: Uuid,
    pub server_id: Uuid,
    pub calls: i64,
    pub errors: i64,
}

pub async fn add_tool_usage(
    db: impl PgExecutor<'_>,
    rows: &[ToolUsageRow],
) -> Result<(), StoreError> {
    if rows.is_empty() {
        return Ok(());
    }
    let days: Vec<Date> = rows.iter().map(|r| r.day).collect();
    let orgs: Vec<Uuid> = rows.iter().map(|r| r.org_id).collect();
    let projects: Vec<Uuid> = rows.iter().map(|r| r.project_id).collect();
    let servers: Vec<Uuid> = rows.iter().map(|r| r.server_id).collect();
    let calls: Vec<i64> = rows.iter().map(|r| r.calls).collect();
    let errors: Vec<i64> = rows.iter().map(|r| r.errors).collect();
    sqlx::query!(
        "INSERT INTO tool_usage_daily (day, org_id, project_id, server_id, calls, errors) \
         SELECT * FROM UNNEST($1::date[], $2::uuid[], $3::uuid[], $4::uuid[], $5::bigint[], $6::bigint[]) \
         ON CONFLICT (project_id, day, server_id) DO UPDATE SET calls = tool_usage_daily.calls + EXCLUDED.calls, \
         errors = tool_usage_daily.errors + EXCLUDED.errors",
        &days,
        &orgs,
        &projects,
        &servers,
        &calls,
        &errors
    )
    .execute(db)
    .await?;
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct ToolUsageGroup {
    pub key: String,
    pub calls: i64,
    pub errors: i64,
}

/// The tool calls of an organization by day and project.
pub async fn tool_calls_by_project(
    db: impl PgExecutor<'_>,
    org: Uuid,
    project: Option<Uuid>,
    (from, to): (Date, Date),
) -> Result<Vec<(Date, ToolUsageGroup)>, StoreError> {
    let rows = sqlx::query!(
        "SELECT day, project_id::text AS \"key!\", sum(calls)::bigint AS \"calls!\", sum(errors)::bigint AS \"errors!\" \
         FROM tool_usage_daily WHERE org_id = $1 AND ($2::uuid IS NULL OR project_id = $2) \
         AND day >= $3 AND day <= $4 GROUP BY day, project_id",
        org,
        project,
        from,
        to
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let used = ToolUsageGroup {
                key: r.key,
                calls: r.calls,
                errors: r.errors,
            };
            (r.day, used)
        })
        .collect())
}

// Tool calls are counted by day, project and server only, so only those groupings and no
// other filter have them.
pub async fn tool_usage(
    db: impl PgExecutor<'_>,
    org: Uuid,
    project: Option<Uuid>,
    from: Date,
    to: Date,
    group: GroupBy,
    filter: &Filter,
) -> Result<Vec<ToolUsageGroup>, StoreError> {
    if filter.narrows_requests()
        || !matches!(
            group,
            GroupBy::Day | GroupBy::Week | GroupBy::Month | GroupBy::Project
        )
    {
        return Ok(Vec::new());
    }
    let sql = format!(
        "SELECT {key} AS key, sum(calls)::bigint AS calls, sum(errors)::bigint AS errors \
         FROM tool_usage_daily WHERE org_id = $1 AND ($2::uuid IS NULL OR project_id = $2) \
         AND day >= $3 AND day <= $4 GROUP BY 1 ORDER BY ({key}) COLLATE \"C\"",
        key = group.key()
    );
    Ok(
        sqlx::query_as::<_, ToolUsageGroup>(sqlx::AssertSqlSafe(sql))
            .bind(org)
            .bind(project)
            .bind(from)
            .bind(to)
            .fetch_all(db)
            .await?,
    )
}
