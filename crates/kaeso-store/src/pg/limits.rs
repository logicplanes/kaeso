use std::collections::HashSet;

use kaeso_core::limits::{
    Kind, Limit, Measure, NamedModel, Past, Period, Resets, Scope, ScopedModel, Since, Subject,
    Weekday,
};
use rust_decimal::{Decimal, RoundingStrategy};
use sqlx::{PgConnection, PgExecutor};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::StoreError;
use crate::pg::zone_days;

#[derive(Clone, Debug)]
pub struct LimitRow {
    pub id: Uuid,
    pub org_id: Uuid,
    /// `None` for an organization's limit.
    pub project_id: Option<Uuid>,
    pub level: String,
    pub user_id: Option<Uuid>,
    pub service_account_id: Option<Uuid>,
    pub api_key_id: Option<Uuid>,
    /// The group a group's limit counts.
    pub group_id: Option<Uuid>,
    /// Whether a group's limit counts each member on their own.
    pub each_member: bool,
    pub kind: String,
    pub scoped: bool,
    /// The catalogue models its scope names, and beside each the provider that serves it and
    /// the provider's model it calls.
    pub models: Vec<Uuid>,
    pub model_providers: Vec<String>,
    pub models_called: Vec<String>,
    /// The providers' models an organization's limit names.
    pub named_providers: Vec<String>,
    pub named_models: Vec<String>,
    pub providers: Vec<String>,
    pub projects: Vec<Uuid>,
    pub period: String,
    pub rolling: Option<i16>,
    pub reset_hour: i16,
    pub week_starts_on: String,
    pub reset_day: i16,
    pub measure: String,
    /// The organization's time zone for limits, else the instance's.
    pub zone: Option<String>,
    /// When that zone last changed, in Unix microseconds.
    pub zone_changed: Option<i64>,
    pub amount: Decimal,
    pub currency: Option<String>,
    pub hard: bool,
    pub alert_thresholds: Vec<i16>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub revision: i64,
}

impl LimitRow {
    pub fn limit(&self) -> Result<Limit, StoreError> {
        let corrupt = |what: &str| StoreError::Corrupt(format!("limit {}: {what}", self.id));
        let subject = match (
            self.level.as_str(),
            self.project_id,
            self.user_id,
            self.service_account_id,
            self.api_key_id,
        ) {
            ("group", None, None, None, None) => {
                Subject::Group(self.group_id.ok_or_else(|| corrupt("group"))?)
            }
            ("org", None, None, None, None) => Subject::Org(self.org_id),
            ("project", Some(p), None, None, None) => Subject::Project(p),
            ("member", Some(_), Some(u), None, None) => Subject::User(u),
            ("member", Some(_), None, Some(s), None) => Subject::ServiceAccount(s),
            ("key", Some(_), None, None, Some(k)) => Subject::Key(k),
            _ => return Err(corrupt("subject")),
        };
        if self.models.len() != self.model_providers.len()
            || self.models.len() != self.models_called.len()
            || self.named_providers.len() != self.named_models.len()
        {
            return Err(corrupt("scope"));
        }
        let scope = Scope::new(
            self.models
                .iter()
                .zip(&self.model_providers)
                .zip(&self.models_called)
                .map(|((id, provider), called)| ScopedModel {
                    id: *id,
                    provider: provider.clone(),
                    called: called.clone(),
                })
                .collect(),
            self.providers.clone(),
        )
        .with_named(
            self.named_providers
                .iter()
                .zip(&self.named_models)
                .map(|(provider, model)| NamedModel {
                    provider: provider.clone(),
                    model: model.clone(),
                })
                .collect(),
        );
        if scope.is_every() == self.scoped {
            return Err(corrupt("scope"));
        }
        Ok(Limit {
            id: self.id,
            subject,
            kind: Kind::parse(&self.kind).ok_or_else(|| corrupt("kind"))?,
            scope,
            period: Period::parse(&self.period).ok_or_else(|| corrupt("period"))?,
            rolling: match self.rolling {
                Some(n) => Some(u16::try_from(n).map_err(|_| corrupt("rolling"))?),
                None => None,
            },
            resets: Resets {
                hour: u8::try_from(self.reset_hour).map_err(|_| corrupt("reset hour"))?,
                weekday: Weekday::parse(&self.week_starts_on)
                    .ok_or_else(|| corrupt("week start"))?,
                day: u8::try_from(self.reset_day).map_err(|_| corrupt("reset day"))?,
            },
            measure: Measure::parse(&self.measure).ok_or_else(|| corrupt("measure"))?,
            zone: self.zone.clone(),
            zone_changed: self.zone_changed,
            amount: self.amount,
            currency: self.currency.clone(),
            hard: self.hard,
            thresholds: self
                .alert_thresholds
                .iter()
                .filter_map(|t| u8::try_from(*t).ok())
                .collect(),
            projects: self.projects.clone(),
            session: None,
            each: self.each_member,
            bound: None,
            bound_org: None,
        })
    }
}

fn subject_columns(s: Subject) -> (&'static str, Option<Uuid>, Option<Uuid>, Option<Uuid>) {
    match s {
        Subject::Org(_) => ("org", None, None, None),
        Subject::Group(_) => ("group", None, None, None),
        Subject::Project(_) => ("project", None, None, None),
        Subject::User(u) => ("member", Some(u), None, None),
        Subject::ServiceAccount(a) => ("member", None, Some(a), None),
        Subject::Key(k) => ("key", None, None, Some(k)),
    }
}

fn group_of(s: Subject) -> Option<Uuid> {
    match s {
        Subject::Group(g) => Some(g),
        _ => None,
    }
}

fn named(l: &Limit) -> Vec<String> {
    l.scope.named.iter().map(ToString::to_string).collect()
}

/// `project_id` is `None` for an organization's limit.
pub async fn insert(
    db: &mut PgConnection,
    org_id: Uuid,
    project_id: Option<Uuid>,
    l: &Limit,
) -> Result<bool, StoreError> {
    let (level, user, account, key) = subject_columns(l.subject);
    let thresholds: Vec<i16> = l.thresholds.iter().map(|t| i16::from(*t)).collect();
    let r = sqlx::query!(
        "INSERT INTO limits (id, org_id, project_id, level, user_id, service_account_id, api_key_id, kind, \
         scoped, period, amount, currency, hard, alert_thresholds, projects_named, rolling, reset_hour, \
         week_starts_on, reset_day, measure, group_id, each_member) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22) \
         ON CONFLICT DO NOTHING",
        l.id,
        org_id,
        project_id,
        level,
        user,
        account,
        key,
        l.kind.as_str(),
        !l.scope.is_every(),
        l.period.as_str(),
        l.amount,
        l.currency.as_deref(),
        l.hard,
        &thresholds,
        !l.projects.is_empty(),
        l.rolling.map(|n| i16::try_from(n).unwrap_or(i16::MAX)),
        i16::from(l.resets.hour),
        l.resets.weekday.as_str(),
        i16::from(l.resets.day),
        l.measure.as_str(),
        group_of(l.subject),
        l.each
    )
    .execute(&mut *db)
    .await?;
    if r.rows_affected() != 1 {
        return Ok(false);
    }
    add_scope(db, l).await?;
    add_projects(db, org_id, l).await?;
    Ok(true)
}

async fn add_scope(db: &mut PgConnection, l: &Limit) -> Result<(), StoreError> {
    let (named_providers, named_models): (Vec<String>, Vec<String>) = l
        .scope
        .named
        .iter()
        .map(|n| (n.provider.clone(), n.model.clone()))
        .unzip();
    sqlx::query!(
        "INSERT INTO limit_scopes (limit_id, catalogue_model_id, provider, model_id) \
         SELECT $1::uuid, m, NULL::text, NULL::text FROM unnest($2::uuid[]) AS m \
         UNION ALL SELECT $1::uuid, NULL::uuid, p, NULL::text FROM unnest($3::text[]) AS p \
         UNION ALL SELECT $1::uuid, NULL::uuid, np, nm FROM unnest($4::text[], $5::text[]) AS n(np, nm) \
         ON CONFLICT DO NOTHING",
        l.id,
        &l.scope.model_ids(),
        &l.scope.providers,
        &named_providers,
        &named_models
    )
    .execute(&mut *db)
    .await?;
    Ok(())
}

async fn add_projects(db: &mut PgConnection, org_id: Uuid, l: &Limit) -> Result<(), StoreError> {
    if l.projects.is_empty() {
        return Ok(());
    }
    sqlx::query!(
        "INSERT INTO limit_projects (limit_id, org_id, project_id) \
         SELECT $1, $2, p FROM unnest($3::uuid[]) AS p ON CONFLICT DO NOTHING",
        l.id,
        org_id,
        &l.projects
    )
    .execute(&mut *db)
    .await?;
    Ok(())
}

/// `project_id` is `None` for an organization's limit.
pub async fn update(
    db: &mut PgConnection,
    org_id: Uuid,
    project_id: Option<Uuid>,
    l: &Limit,
) -> Result<bool, StoreError> {
    let thresholds: Vec<i16> = l.thresholds.iter().map(|t| i16::from(*t)).collect();
    let changed = sqlx::query!(
        "UPDATE limits SET amount = $4, currency = $7, hard = $5, alert_thresholds = $6, scoped = $8, \
         projects_named = $9, revision = revision + 1, updated_at = now() \
         WHERE org_id = $1 AND project_id IS NOT DISTINCT FROM $2 AND id = $3",
        org_id,
        project_id,
        l.id,
        l.amount,
        l.hard,
        &thresholds,
        l.currency.as_deref(),
        !l.scope.is_every(),
        !l.projects.is_empty()
    )
    .execute(&mut *db)
    .await?
    .rows_affected()
        == 1;
    if !changed {
        return Ok(false);
    }
    // New entries first and `scoped` already set: the trigger that drops a limit whose scope
    // empties must never see this one empty on the way.
    add_scope(db, l).await?;
    sqlx::query!(
        "DELETE FROM limit_scopes WHERE limit_id = $1 \
         AND (catalogue_model_id IS NULL OR catalogue_model_id <> ALL($2::uuid[])) \
         AND (provider IS NULL OR model_id IS NOT NULL OR provider <> ALL($3::text[])) \
         AND (model_id IS NULL OR provider || '/' || model_id <> ALL($4::text[]))",
        l.id,
        &l.scope.model_ids(),
        &l.scope.providers,
        &named(l)
    )
    .execute(&mut *db)
    .await?;
    add_projects(db, org_id, l).await?;
    sqlx::query!(
        "DELETE FROM limit_projects WHERE limit_id = $1 AND project_id <> ALL($2::uuid[])",
        l.id,
        &l.projects
    )
    .execute(&mut *db)
    .await?;
    Ok(true)
}

/// What [`forget_provider`] changed: the projects whose limits named the provider, and whether
/// one of the organization's own limits did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Forgotten {
    pub projects: Vec<Uuid>,
    pub org: bool,
}

/// Takes a provider and its models out of the scope of every limit of an organization, as when
/// its custom provider is deleted; a limit that named nothing else goes with it.
pub async fn forget_provider(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    provider: &str,
) -> Result<Forgotten, StoreError> {
    let touched = sqlx::query_scalar!(
        "DELETE FROM limit_scopes s USING limits l WHERE s.limit_id = l.id AND l.org_id = $1 \
         AND s.provider = $2 RETURNING l.project_id",
        org_id,
        provider
    )
    .fetch_all(db)
    .await?;
    let mut forgotten = Forgotten {
        org: touched.iter().any(Option::is_none),
        projects: touched.into_iter().flatten().collect(),
    };
    forgotten.projects.sort_unstable();
    forgotten.projects.dedup();
    Ok(forgotten)
}

pub async fn delete(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    id: Uuid,
) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "DELETE FROM limits WHERE project_id = $1 AND id = $2",
        project_id,
        id
    )
    .execute(db)
    .await?
    .rows_affected()
        == 1)
}

pub async fn delete_of_org(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "DELETE FROM limits WHERE org_id = $1 AND level IN ('org', 'group') AND id = $2",
        org_id,
        id
    )
    .execute(db)
    .await?
    .rows_affected()
        == 1)
}

pub async fn delete_of_user(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    project_id: Option<Uuid>,
    user_id: Uuid,
) -> Result<Vec<Uuid>, StoreError> {
    let mut projects = sqlx::query_scalar!(
        "DELETE FROM limits WHERE org_id = $1 AND ($2::uuid IS NULL OR project_id = $2) AND user_id = $3 \
         RETURNING project_id AS \"project_id!\"",
        org_id,
        project_id,
        user_id
    )
    .fetch_all(db)
    .await?;
    projects.sort_unstable();
    projects.dedup();
    Ok(projects)
}

/// Deletes a user's own limits in every organization; answers with the projects they were in.
pub async fn delete_all_of_user(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
) -> Result<Vec<Uuid>, StoreError> {
    let mut projects = sqlx::query_scalar!(
        "DELETE FROM limits WHERE user_id = $1 RETURNING project_id AS \"project_id!\"",
        user_id
    )
    .fetch_all(db)
    .await?;
    projects.sort_unstable();
    projects.dedup();
    Ok(projects)
}

/// The limits that count one of `keys` alone.
pub async fn ids_of_keys(db: impl PgExecutor<'_>, keys: &[Uuid]) -> Result<Vec<Uuid>, StoreError> {
    if keys.is_empty() {
        return Ok(Vec::new());
    }
    Ok(sqlx::query_scalar!(
        "SELECT id FROM limits WHERE api_key_id = ANY($1) ORDER BY id",
        keys
    )
    .fetch_all(db)
    .await?)
}

/// Deletes at most `max` limits of keys that are archived already, which a gateway of an earlier
/// release leaves behind, and answers with what they were.
pub async fn take_of_archived_keys(
    db: &mut PgConnection,
    max: i64,
) -> Result<Vec<LimitRow>, StoreError> {
    let left = sqlx::query!(
        "SELECT l.id, l.project_id AS \"project_id!\" FROM limits l JOIN api_keys k ON k.id = l.api_key_id \
         WHERE k.archived_at IS NOT NULL ORDER BY l.project_id, l.id LIMIT $1",
        max
    )
    .fetch_all(&mut *db)
    .await?;
    let mut projects: Vec<Uuid> = left.iter().map(|l| l.project_id).collect();
    projects.dedup();
    for project in projects {
        lock_project(&mut *db, project).await?;
    }
    let ids: Vec<Uuid> = left.into_iter().map(|l| l.id).collect();
    take(db, &ids).await
}

/// Deletes limits and answers with what they were; one that someone else deleted meanwhile isn't
/// among them. Under their projects' limits locks nobody changes one in between.
pub async fn take(db: &mut PgConnection, ids: &[Uuid]) -> Result<Vec<LimitRow>, StoreError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut rows = select(
        &mut *db,
        Which {
            ids: Some(ids),
            ..Which::default()
        },
    )
    .await?;
    let deleted: HashSet<Uuid> =
        sqlx::query_scalar!("DELETE FROM limits WHERE id = ANY($1) RETURNING id", ids)
            .fetch_all(db)
            .await?
            .into_iter()
            .collect();
    rows.retain(|r| deleted.contains(&r.id));
    Ok(rows)
}

/// Which limits [`select`] reads.
#[derive(Clone, Copy, Debug, Default)]
struct Which<'a> {
    org: Option<Uuid>,
    project: Option<Uuid>,
    ids: Option<&'a [Uuid]>,
    org_level: bool,
}

// A limit whose scope or project set lost every entry it named is skipped, never read as one
// for every request or every project.
async fn select(db: impl PgExecutor<'_>, w: Which<'_>) -> Result<Vec<LimitRow>, StoreError> {
    Ok(sqlx::query_as!(
        LimitRow,
        "SELECT l.id, l.org_id, l.project_id, l.level, l.user_id, l.service_account_id, l.api_key_id, \
         l.group_id, l.each_member, l.kind, l.scoped, \
         coalesce(s.models, '{}') AS \"models!\", coalesce(s.model_providers, '{}') AS \"model_providers!\", \
         coalesce(s.models_called, '{}') AS \"models_called!\", \
         coalesce(s.named_providers, '{}') AS \"named_providers!\", coalesce(s.named_models, '{}') AS \"named_models!\", \
         coalesce(s.providers, '{}') AS \"providers!\", coalesce(lp.projects, '{}') AS \"projects!\", \
         l.period, l.rolling, l.reset_hour, l.week_starts_on, l.reset_day, l.measure, \
         coalesce(o.limits_time_zone, (SELECT i.timezone FROM instance_settings i LIMIT 1)) AS zone, \
         (extract(epoch FROM greatest(o.limits_time_zone_changed_at, \
           (SELECT i.timezone_changed_at FROM instance_settings i LIMIT 1))) * 1000000)::bigint AS zone_changed, \
         l.amount, l.currency, l.hard, l.alert_thresholds, \
         l.created_at, l.updated_at, l.revision FROM limits l JOIN organizations o ON o.id = l.org_id \
         LEFT JOIN LATERAL ( \
           SELECT array_agg(x.catalogue_model_id ORDER BY x.catalogue_model_id) FILTER (WHERE x.catalogue_model_id IS NOT NULL) AS models, \
             array_agg(c.provider ORDER BY x.catalogue_model_id) FILTER (WHERE x.catalogue_model_id IS NOT NULL) AS model_providers, \
             array_agg(coalesce(c.line_target, c.model_id) ORDER BY x.catalogue_model_id) FILTER (WHERE x.catalogue_model_id IS NOT NULL) AS models_called, \
             array_agg(x.provider ORDER BY x.provider, x.model_id) FILTER (WHERE x.model_id IS NOT NULL) AS named_providers, \
             array_agg(x.model_id ORDER BY x.provider, x.model_id) FILTER (WHERE x.model_id IS NOT NULL) AS named_models, \
             array_agg(x.provider ORDER BY x.provider) FILTER (WHERE x.provider IS NOT NULL AND x.model_id IS NULL) AS providers \
           FROM limit_scopes x LEFT JOIN catalogue_models c ON c.id = x.catalogue_model_id WHERE x.limit_id = l.id) s ON true \
         LEFT JOIN LATERAL (SELECT array_agg(p.project_id ORDER BY p.project_id) AS projects \
           FROM limit_projects p WHERE p.limit_id = l.id) lp ON true \
         WHERE ($1::uuid IS NULL OR l.org_id = $1) AND ($2::uuid IS NULL OR l.project_id = $2) \
         AND ($3::uuid[] IS NULL OR l.id = ANY($3)) AND (NOT $4 OR l.level IN ('org', 'group')) \
         AND NOT (l.scoped AND s.models IS NULL AND s.providers IS NULL AND s.named_models IS NULL) \
         AND NOT (l.projects_named AND lp.projects IS NULL) ORDER BY l.level, l.id",
        w.org,
        w.project,
        w.ids,
        w.org_level
    )
    .fetch_all(db)
    .await?)
}

pub async fn get(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    id: Uuid,
) -> Result<Option<LimitRow>, StoreError> {
    let rows = select(
        db,
        Which {
            project: Some(project_id),
            ids: Some(&[id]),
            ..Which::default()
        },
    )
    .await?;
    Ok(rows.into_iter().next())
}

/// One of the organization's own limits.
pub async fn get_of_org(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> Result<Option<LimitRow>, StoreError> {
    let rows = select(
        db,
        Which {
            org: Some(org_id),
            ids: Some(&[id]),
            org_level: true,
            ..Which::default()
        },
    )
    .await?;
    Ok(rows.into_iter().next())
}

pub async fn lock_project(db: impl PgExecutor<'_>, project_id: Uuid) -> Result<(), StoreError> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended('limits:' || $1::uuid::text, 0))",
        project_id
    )
    .execute(db)
    .await?;
    Ok(())
}

/// The organization's limits lock: every limit change in the organization takes it before a
/// project's, so a project's limits and the organization's are checked against each other.
pub async fn lock_org(db: impl PgExecutor<'_>, org_id: Uuid) -> Result<(), StoreError> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended('limits-org:' || $1::uuid::text, 0))",
        org_id
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn list(db: impl PgExecutor<'_>, project_id: Uuid) -> Result<Vec<LimitRow>, StoreError> {
    select(
        db,
        Which {
            project: Some(project_id),
            ..Which::default()
        },
    )
    .await
}

/// Every limit in the organization, its own and its projects'.
pub async fn list_org(db: impl PgExecutor<'_>, org_id: Uuid) -> Result<Vec<LimitRow>, StoreError> {
    select(
        db,
        Which {
            org: Some(org_id),
            ..Which::default()
        },
    )
    .await
}

/// The organization's own limits.
pub async fn list_of_org(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
) -> Result<Vec<LimitRow>, StoreError> {
    select(
        db,
        Which {
            org: Some(org_id),
            org_level: true,
            ..Which::default()
        },
    )
    .await
}

/// What a group's media requests made or heard, and how many of its requests had no known price.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct MediaSums {
    pub unpriced: i64,
    pub images: i64,
    pub characters: i64,
    pub audio_ms: i64,
    pub videos: i64,
    pub video_ms: i64,
}

impl MediaSums {
    pub fn add(&mut self, o: &MediaSums) {
        self.unpriced = self.unpriced.saturating_add(o.unpriced);
        self.images = self.images.saturating_add(o.images);
        self.characters = self.characters.saturating_add(o.characters);
        self.audio_ms = self.audio_ms.saturating_add(o.audio_ms);
        self.videos = self.videos.saturating_add(o.videos);
        self.video_ms = self.video_ms.saturating_add(o.video_ms);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageRow {
    pub day: Date,
    /// The UTC quarter hour it fell in; a row without one counts at its day's start.
    pub quarter: Option<OffsetDateTime>,
    pub org_id: Uuid,
    pub project_id: Uuid,
    pub user_id: Option<Uuid>,
    pub service_account_id: Option<Uuid>,
    pub api_key_id: Option<Uuid>,
    pub catalogue_model_id: Option<Uuid>,
    pub model_id: String,
    pub provider: String,
    pub ingress_dialect: String,
    pub egress_dialect: String,
    /// The provider key that paid; `None` for requests no provider was sent.
    pub credential_id: Option<Uuid>,
    /// The source that reported observed requests; `None` for the gateway's own.
    pub source_id: Option<Uuid>,
    pub requests: i64,
    pub errors: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read_tokens: i64,
    pub cache_write_tokens: i64,
    pub reasoning_tokens: i64,
    pub cost: Decimal,
    pub media: MediaSums,
}

/// Adds usage to its days and its quarter hours together, so a limit never reads one without the other.
pub async fn add_usage(pool: &sqlx::PgPool, rows: &[UsageRow]) -> Result<(), StoreError> {
    if rows.is_empty() {
        return Ok(());
    }
    let mut tx = pool.begin().await?;
    let runs = zone_days::held(&mut tx).await?;
    add_rows(&mut tx, &runs, rows).await?;
    tx.commit().await?;
    Ok(())
}

async fn add_rows(
    db: &mut PgConnection,
    runs: &[zone_days::Run],
    rows: &[UsageRow],
) -> Result<(), StoreError> {
    add_daily(db, Days::Utc, &merged(rows, |r| (r.day, None))).await?;
    if !runs.is_empty() {
        let rows = costing_their_quarters(rows);
        for run in runs {
            let (run, in_zone) = zone_days::in_run(run, &rows);
            if !in_zone.is_empty() {
                add_daily(db, Days::Zone(run), &merged(&in_zone, |r| (r.day, None))).await?;
            }
        }
    }
    add_quarters(db, &merged(rows, |r| (r.day, Some(quarter_of(r))))).await
}

const COST_PLACES: u32 = 9;

// Each table rounds what it adds up to nine places, and a day keeps rows apart that a quarter hour adds
// up. `zone_days` compares the two, so rows of one quarter hour share exactly what it keeps.
fn costing_their_quarters(rows: &[UsageRow]) -> Vec<UsageRow> {
    let kept = |cost: Decimal| {
        cost.round_dp_with_strategy(COST_PLACES, RoundingStrategy::MidpointAwayFromZero)
    };
    let mut sums: std::collections::HashMap<_, Decimal> = std::collections::HashMap::new();
    rows.iter()
        .map(|r| {
            let sum = sums
                .entry(key_of(r, r.day, Some(quarter_of(r))))
                .or_default();
            let before = kept(*sum);
            *sum += r.cost;
            UsageRow {
                cost: kept(*sum) - before,
                ..r.clone()
            }
        })
        .collect()
}

/// How long the ids of usage writes are kept: a write sent again within this time adds nothing.
pub const WRITES_KEPT: time::Duration = time::Duration::days(30);

/// Adds model and tool usage in one transaction under `id`, unless a write with that id was
/// committed before, by this gateway or another; then it adds nothing and returns `false`.
pub async fn add_usage_once(
    pool: &sqlx::PgPool,
    id: Uuid,
    at: OffsetDateTime,
    rows: &[UsageRow],
    tools: &[crate::pg::usage::ToolUsageRow],
) -> Result<bool, StoreError> {
    let mut tx = pool.begin().await?;
    // The id goes first: a write of the same id under way elsewhere holds it until it commits or
    // rolls back, and only then does this one learn whether it is the first.
    let first = sqlx::query!(
        "INSERT INTO usage_writes (id, written_at) VALUES ($1, $2) ON CONFLICT (id) DO NOTHING",
        id,
        at
    )
    .execute(&mut *tx)
    .await?
    .rows_affected()
        == 1;
    if !first {
        tx.rollback().await?;
        return Ok(false);
    }
    let runs = zone_days::held(&mut tx).await?;
    if !rows.is_empty() {
        add_rows(&mut tx, &runs, rows).await?;
    }
    crate::pg::usage::add_tools(&mut tx, &runs, at, tools).await?;
    tx.commit().await?;
    Ok(true)
}

/// Forgets the ids of usage writes from before `before`.
pub async fn prune_usage_writes(
    db: impl PgExecutor<'_>,
    before: OffsetDateTime,
) -> Result<u64, StoreError> {
    Ok(
        sqlx::query!("DELETE FROM usage_writes WHERE written_at < $1", before)
            .execute(db)
            .await?
            .rows_affected(),
    )
}

fn quarter_of(r: &UsageRow) -> OffsetDateTime {
    r.quarter
        .unwrap_or_else(|| r.day.with_time(time::Time::MIDNIGHT).assume_utc())
}

// What a table's row is of: a day's, or with `quarter` that of a quarter hour.
fn key_of(
    r: &UsageRow,
    day: Date,
    quarter: Option<OffsetDateTime>,
) -> impl Eq + std::hash::Hash + use<> {
    (
        day,
        quarter,
        r.project_id,
        r.api_key_id,
        r.user_id,
        r.service_account_id,
        r.provider.clone(),
        r.model_id.clone(),
        quarter.is_none().then(|| {
            (
                r.ingress_dialect.clone(),
                r.egress_dialect.clone(),
                r.credential_id,
            )
        }),
        r.source_id,
    )
}

// A single upsert can't touch a row twice, so rows that share a table's key (quarters of one day,
// or dialects and provider keys of one quarter) are summed first.
fn merged(
    rows: &[UsageRow],
    when: impl Fn(&UsageRow) -> (Date, Option<OffsetDateTime>),
) -> Vec<UsageRow> {
    let mut out: Vec<UsageRow> = Vec::new();
    let mut at: std::collections::HashMap<_, usize> = std::collections::HashMap::new();
    for r in rows {
        let (day, quarter) = when(r);
        let key = key_of(r, day, quarter);
        match at.get(&key).and_then(|i| out.get_mut(*i)) {
            Some(o) => {
                o.requests = o.requests.saturating_add(r.requests);
                o.errors = o.errors.saturating_add(r.errors);
                o.input_tokens = o.input_tokens.saturating_add(r.input_tokens);
                o.output_tokens = o.output_tokens.saturating_add(r.output_tokens);
                o.cache_read_tokens = o.cache_read_tokens.saturating_add(r.cache_read_tokens);
                o.cache_write_tokens = o.cache_write_tokens.saturating_add(r.cache_write_tokens);
                o.reasoning_tokens = o.reasoning_tokens.saturating_add(r.reasoning_tokens);
                o.cost += r.cost;
                o.media.add(&r.media);
                o.catalogue_model_id = o.catalogue_model_id.or(r.catalogue_model_id);
            }
            None => {
                at.insert(key, out.len());
                out.push(UsageRow {
                    day,
                    quarter,
                    ..r.clone()
                });
            }
        }
    }
    out
}

async fn add_quarters(db: &mut PgConnection, rows: &[UsageRow]) -> Result<(), StoreError> {
    macro_rules! col {
        ($f:ident) => {
            rows.iter().map(|r| r.$f.clone()).collect::<Vec<_>>()
        };
    }
    let quarters: Vec<OffsetDateTime> = rows.iter().map(quarter_of).collect();
    sqlx::query!(
        "INSERT INTO usage_quarter_hours AS u (quarter, org_id, project_id, user_id, service_account_id, api_key_id, \
           catalogue_model_id, model_id, provider, source_id, requests, errors, input_tokens, output_tokens, \
           cache_read_tokens, cache_write_tokens, cost) \
         SELECT * FROM unnest($1::timestamptz[], $2::uuid[], $3::uuid[], $4::uuid[], $5::uuid[], $6::uuid[], \
           $7::uuid[], $8::text[], $9::text[], $10::uuid[], $11::bigint[], $12::bigint[], $13::bigint[], \
           $14::bigint[], $15::bigint[], $16::bigint[], $17::numeric[]) \
         ON CONFLICT (project_id, quarter, api_key_id, user_id, service_account_id, provider, model_id, source_id) \
         DO UPDATE SET requests = u.requests + excluded.requests, errors = u.errors + excluded.errors, \
           input_tokens = u.input_tokens + excluded.input_tokens, \
           output_tokens = u.output_tokens + excluded.output_tokens, \
           cache_read_tokens = u.cache_read_tokens + excluded.cache_read_tokens, \
           cache_write_tokens = u.cache_write_tokens + excluded.cache_write_tokens, cost = u.cost + excluded.cost, \
           catalogue_model_id = coalesce(excluded.catalogue_model_id, u.catalogue_model_id)",
        &quarters,
        &col!(org_id),
        &col!(project_id),
        &col!(user_id) as &[Option<Uuid>],
        &col!(service_account_id) as &[Option<Uuid>],
        &col!(api_key_id) as &[Option<Uuid>],
        &col!(catalogue_model_id) as &[Option<Uuid>],
        &col!(model_id),
        &col!(provider),
        &col!(source_id) as &[Option<Uuid>],
        &col!(requests),
        &col!(errors),
        &col!(input_tokens),
        &col!(output_tokens),
        &col!(cache_read_tokens),
        &col!(cache_write_tokens),
        &col!(cost)
    )
    .execute(&mut *db)
    .await?;
    Ok(())
}

/// How long quarter-hour usage and window alerts are kept: the longest rolling window and a little more.
pub const QUARTERS_KEPT: time::Duration = time::Duration::days(95);

/// Drops quarter-hour usage and window alerts from before `before`; daily usage keeps the rest.
pub async fn prune_quarters(
    db: &mut PgConnection,
    before: OffsetDateTime,
) -> Result<u64, StoreError> {
    let quarters = sqlx::query!("DELETE FROM usage_quarter_hours WHERE quarter < $1", before)
        .execute(&mut *db)
        .await?
        .rows_affected();
    let alerts = sqlx::query!(
        "DELETE FROM limit_alerts_sent WHERE window_start < $1",
        before
    )
    .execute(&mut *db)
    .await?
    .rows_affected();
    Ok(quarters + alerts)
}

// Whose days rows are added to.
#[derive(Clone, Copy)]
enum Days {
    Utc,
    Zone(i32),
}

async fn add_daily(db: &mut PgConnection, days: Days, rows: &[UsageRow]) -> Result<(), StoreError> {
    macro_rules! col {
        ($f:ident) => {
            rows.iter().map(|r| r.$f.clone()).collect::<Vec<_>>()
        };
    }
    macro_rules! media {
        ($f:ident) => {
            rows.iter().map(|r| r.media.$f).collect::<Vec<_>>()
        };
    }
    macro_rules! add {
        ($into:literal, $from:literal, $row:literal $(, $run:expr)?) => {
            sqlx::query!(
                $into + "day, org_id, project_id, user_id, service_account_id, api_key_id, \
           catalogue_model_id, model_id, provider, ingress_dialect, egress_dialect, requests, errors, input_tokens, \
           output_tokens, cache_read_tokens, cache_write_tokens, reasoning_tokens, cost, unpriced, images, characters, \
           audio_ms, videos, video_ms, credential_id, source_id) " + $from + "unnest($1::date[], $2::uuid[], $3::uuid[], $4::uuid[], $5::uuid[], $6::uuid[], $7::uuid[], \
           $8::text[], $9::text[], $10::text[], $11::text[], $12::bigint[], $13::bigint[], $14::bigint[], $15::bigint[], \
           $16::bigint[], $17::bigint[], $18::bigint[], $19::numeric[], $20::bigint[], $21::bigint[], $22::bigint[], \
           $23::bigint[], $24::bigint[], $25::bigint[], $26::uuid[], $27::uuid[]) AS r \
         ON CONFLICT (project_id, day, api_key_id, user_id, service_account_id, provider, model_id, ingress_dialect, \
           egress_dialect, credential_id, source_id" + $row + ") DO UPDATE SET \
           requests = u.requests + excluded.requests, errors = u.errors + excluded.errors, \
           input_tokens = u.input_tokens + excluded.input_tokens, \
           output_tokens = u.output_tokens + excluded.output_tokens, \
           cache_read_tokens = u.cache_read_tokens + excluded.cache_read_tokens, \
           cache_write_tokens = u.cache_write_tokens + excluded.cache_write_tokens, \
           reasoning_tokens = u.reasoning_tokens + excluded.reasoning_tokens, cost = u.cost + excluded.cost, \
           unpriced = u.unpriced + excluded.unpriced, images = u.images + excluded.images, \
           characters = u.characters + excluded.characters, audio_ms = u.audio_ms + excluded.audio_ms, \
           videos = u.videos + excluded.videos, video_ms = u.video_ms + excluded.video_ms, \
           catalogue_model_id = coalesce(excluded.catalogue_model_id, u.catalogue_model_id)",
        &col!(day),
        &col!(org_id),
        &col!(project_id),
        &col!(user_id) as &[Option<Uuid>],
        &col!(service_account_id) as &[Option<Uuid>],
        &col!(api_key_id) as &[Option<Uuid>],
        &col!(catalogue_model_id) as &[Option<Uuid>],
        &col!(model_id),
        &col!(provider),
        &col!(ingress_dialect),
        &col!(egress_dialect),
        &col!(requests),
        &col!(errors),
        &col!(input_tokens),
        &col!(output_tokens),
        &col!(cache_read_tokens),
        &col!(cache_write_tokens),
        &col!(reasoning_tokens),
        &col!(cost),
        &media!(unpriced),
        &media!(images),
        &media!(characters),
        &media!(audio_ms),
        &media!(videos),
        &media!(video_ms),
        &col!(credential_id) as &[Option<Uuid>],
        &col!(source_id) as &[Option<Uuid>]
                $(, $run)?
            )
            .execute(&mut *db)
            .await?
        };
    }
    match days {
        Days::Utc => add!("INSERT INTO usage_daily AS u (", "SELECT r.* FROM ", ""),
        Days::Zone(run) => add!(
            "INSERT INTO usage_zone_days AS u (run, ",
            "SELECT $28::integer, r.* FROM ",
            ", run",
            run
        ),
    };
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Used {
    /// Every token: input, output and both kinds of cache.
    pub tokens: i64,
    pub input: i64,
    pub output: i64,
    pub cache_read: i64,
    pub cache_write: i64,
    pub cost: Decimal,
    pub succeeded: i64,
}

impl Used {
    pub fn add(&mut self, o: &Used) {
        self.tokens = self.tokens.saturating_add(o.tokens);
        self.input = self.input.saturating_add(o.input);
        self.output = self.output.saturating_add(o.output);
        self.cache_read = self.cache_read.saturating_add(o.cache_read);
        self.cache_write = self.cache_write.saturating_add(o.cache_write);
        self.cost += o.cost;
        self.succeeded = self.succeeded.saturating_add(o.succeeded);
    }

    fn of(
        input: i64,
        output: i64,
        cache_read: i64,
        cache_write: i64,
        cost: Decimal,
        succeeded: i64,
    ) -> Used {
        Used {
            tokens: input
                .saturating_add(output)
                .saturating_add(cache_read)
                .saturating_add(cache_write),
            input,
            output,
            cache_read,
            cache_write,
            cost,
            succeeded,
        }
    }
}

/// What one UTC hour of a window used; a day from before quarter-hour usage was kept counts at its
/// first hour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HourUsed {
    pub hour: OffsetDateTime,
    pub used: Used,
}

/// What the statement that sums a limit's usage says beside it, as of the same moment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Beside {
    /// The writes asked for that the sums hold already.
    pub written: Vec<Uuid>,
    /// The members of the group whose limit it is.
    pub members: Vec<Uuid>,
}

/// Whose usage a limit counts: a project's, or an organization's projects (all when none are named),
/// narrowed to a member or key and to its scope; with `observed`, only what sources reported.
struct Counted<'a> {
    org: Option<Uuid>,
    projects: Vec<Uuid>,
    subject: Subject,
    /// For a group's limit: the group, whose members' usage in its organization counts.
    group: Option<Uuid>,
    scope: &'a Scope,
    named: Vec<String>,
    observed: bool,
}

impl<'a> Counted<'a> {
    fn of_project(
        project: Uuid,
        subject: Subject,
        scope: &'a Scope,
        observed: bool,
    ) -> Counted<'a> {
        Counted {
            org: None,
            projects: vec![project],
            subject,
            group: None,
            scope,
            named: Vec::new(),
            observed,
        }
    }

    fn of_org(org: Uuid, l: &'a Limit, observed: bool) -> Counted<'a> {
        Counted {
            org: Some(org),
            ..Counted::of_group(l, observed)
        }
    }

    /// A group's limit counts its members' use in the group's organization: together, or for
    /// `each` the use of the member it is bound to.
    fn of_group(l: &'a Limit, observed: bool) -> Counted<'a> {
        let (subject, group) = match (l.subject, l.each, l.bound) {
            (Subject::Group(g), true, Some(member)) => (Subject::User(member), Some(g)),
            (Subject::Group(g), _, _) => (l.subject, Some(g)),
            (s, _, _) => (s, None),
        };
        Counted {
            org: l.bound_org,
            projects: l.projects.clone(),
            subject,
            group,
            scope: &l.scope,
            named: named(l),
            observed,
        }
    }
}

async fn used_daily(
    db: impl PgExecutor<'_>,
    c: &Counted<'_>,
    (since, last): (Option<Date>, Option<Date>),
    writes: &[Uuid],
) -> Result<(Used, Beside), StoreError> {
    let (level, user, account, key) = subject_columns(c.subject);
    let r = sqlx::query!(
        "SELECT coalesce(sum(input_tokens), 0)::bigint AS \"input!\", coalesce(sum(output_tokens), 0)::bigint AS \"output!\", \
           coalesce(sum(cache_read_tokens), 0)::bigint AS \"cache_read!\", coalesce(sum(cache_write_tokens), 0)::bigint AS \"cache_write!\", \
           coalesce(sum(cost), 0) AS \"cost!\", coalesce(sum(requests - errors), 0)::bigint AS \"succeeded!\", \
           ARRAY(SELECT id FROM usage_writes WHERE id = ANY($14::uuid[])) AS \"written!\", \
           ARRAY(SELECT user_id FROM org_group_members WHERE group_id = $13) AS \"members!\" FROM usage_daily \
         WHERE ($1::uuid IS NULL OR org_id = $1) AND (cardinality($2::uuid[]) = 0 OR project_id = ANY($2)) \
           AND (NOT $3 OR source_id IS NOT NULL) \
           AND ($4 <> 'member' OR user_id IS NOT DISTINCT FROM $5 AND service_account_id IS NOT DISTINCT FROM $6) \
           AND ($7::uuid IS NULL OR api_key_id = $7) \
           AND ($13::uuid IS NULL OR (org_id, user_id) IN (SELECT gm.org_id, gm.user_id FROM org_group_members gm WHERE gm.group_id = $13)) \
           AND ($8 OR catalogue_model_id = ANY($9::uuid[]) OR provider = ANY($10::text[]) \
             OR provider || '/' || model_id = ANY($11::text[])) \
           AND ($12::date IS NULL OR day >= $12) AND ($15::date IS NULL OR day <= $15)",
        c.org,
        &c.projects,
        c.observed,
        level,
        user,
        account,
        key,
        c.scope.is_every(),
        &c.scope.model_ids(),
        &c.scope.providers,
        &c.named,
        since,
        c.group,
        writes,
        last
    )
    .fetch_one(db)
    .await?;
    let used = Used::of(
        r.input,
        r.output,
        r.cache_read,
        r.cache_write,
        r.cost,
        r.succeeded,
    );
    Ok((
        used,
        Beside {
            written: r.written,
            members: r.members,
        },
    ))
}

// `from` is a whole quarter hour; rows come by quarter, or by day before quarters were kept, when
// the whole days that start at or after `from` stand in for them. Quarters began within a day, so
// that day counts too, less what its quarters hold: what it used before the first of them. Its
// total and what is taken off it share their conditions, as one without the other miscounts.
async fn used_by_quarter(
    db: impl PgExecutor<'_>,
    c: &Counted<'_>,
    (from, until): (OffsetDateTime, Option<OffsetDateTime>),
    writes: &[Uuid],
) -> Result<(Vec<(OffsetDateTime, Used)>, Beside), StoreError> {
    let (level, user, account, key) = subject_columns(c.subject);
    let rows = sqlx::query!(
        "WITH kept AS (SELECT since, date_trunc('day', since, 'UTC') AS began FROM usage_quarter_hours_since), \
         rows AS ( \
           SELECT quarter, input_tokens, output_tokens, cache_read_tokens, cache_write_tokens, cost, requests - errors AS succeeded, \
             org_id, project_id, source_id, user_id, service_account_id, api_key_id, catalogue_model_id, provider, model_id \
           FROM usage_quarter_hours, kept WHERE quarter >= greatest($12, kept.since) \
           UNION ALL \
           SELECT before.* FROM kept, LATERAL ( \
             SELECT day::timestamp AT TIME ZONE 'UTC' AS start, input_tokens, output_tokens, cache_read_tokens, cache_write_tokens, cost, \
               requests - errors, org_id, project_id, source_id, user_id, service_account_id, api_key_id, catalogue_model_id, provider, model_id \
             FROM usage_daily WHERE day <= (kept.began AT TIME ZONE 'UTC')::date \
             UNION ALL \
             SELECT kept.began, -input_tokens, -output_tokens, -cache_read_tokens, -cache_write_tokens, -cost, \
               errors - requests, org_id, project_id, source_id, user_id, service_account_id, api_key_id, catalogue_model_id, provider, model_id \
             FROM usage_quarter_hours WHERE quarter >= kept.since AND quarter < kept.began + interval '24 hours' \
           ) before WHERE $12 < kept.since AND before.start >= $12) \
         SELECT NULL::timestamptz AS quarter, 0::bigint AS \"input!\", 0::bigint AS \"output!\", 0::bigint AS \"cache_read!\", \
           0::bigint AS \"cache_write!\", 0::numeric AS \"cost!\", 0::bigint AS \"succeeded!\", \
           ARRAY(SELECT id FROM usage_writes WHERE id = ANY($14::uuid[])) AS written, \
           ARRAY(SELECT user_id FROM org_group_members WHERE group_id = $13) AS members \
         UNION ALL \
         SELECT quarter, sum(input_tokens)::bigint, sum(output_tokens)::bigint, sum(cache_read_tokens)::bigint, \
           sum(cache_write_tokens)::bigint, sum(cost), sum(succeeded)::bigint, NULL, NULL FROM rows \
         WHERE ($1::uuid IS NULL OR org_id = $1) AND (cardinality($2::uuid[]) = 0 OR project_id = ANY($2)) \
           AND (NOT $3 OR source_id IS NOT NULL) \
           AND ($4 <> 'member' OR user_id IS NOT DISTINCT FROM $5 AND service_account_id IS NOT DISTINCT FROM $6) \
           AND ($7::uuid IS NULL OR api_key_id = $7) \
           AND ($13::uuid IS NULL OR (org_id, user_id) IN (SELECT gm.org_id, gm.user_id FROM org_group_members gm WHERE gm.group_id = $13)) \
           AND ($8 OR catalogue_model_id = ANY($9::uuid[]) OR provider = ANY($10::text[]) \
             OR provider || '/' || model_id = ANY($11::text[])) \
           AND ($15::timestamptz IS NULL OR quarter < $15) \
         GROUP BY quarter ORDER BY quarter NULLS FIRST",
        c.org,
        &c.projects,
        c.observed,
        level,
        user,
        account,
        key,
        c.scope.is_every(),
        &c.scope.model_ids(),
        &c.scope.providers,
        &c.named,
        from,
        c.group,
        writes,
        until
    )
    .fetch_all(db)
    .await?;
    let mut quarters = Vec::with_capacity(rows.len());
    let mut beside = Beside::default();
    for r in rows {
        // The one row without a quarter holds what goes beside the sums.
        let Some(quarter) = r.quarter else {
            beside = Beside {
                written: r.written.unwrap_or_default(),
                members: r.members.unwrap_or_default(),
            };
            continue;
        };
        let used = Used::of(
            r.input,
            r.output,
            r.cache_read,
            r.cache_write,
            r.cost,
            r.succeeded,
        );
        quarters.push((quarter, used));
    }
    Ok((quarters, beside))
}

fn whole(at: OffsetDateTime, secs: i64) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(at.unix_timestamp().div_euclid(secs) * secs).unwrap_or(at)
}

async fn used_since(
    db: impl PgExecutor<'_>,
    c: &Counted<'_>,
    past: Past,
    writes: &[Uuid],
) -> Result<(Used, Beside), StoreError> {
    match past.since {
        Since::Ever => used_daily(db, c, (None, past.last_day()), writes).await,
        Since::Days(day) => used_daily(db, c, (Some(day), past.last_day()), writes).await,
        Since::At(at) => {
            let span = (whole(at, 900), past.until);
            let (quarters, beside) = used_by_quarter(db, c, span, writes).await?;
            let mut sum = Used::default();
            for (_, used) in &quarters {
                sum.add(used);
            }
            Ok((sum, beside))
        }
    }
}

// `project` is the project of a project's limit; an organization's or a group's names its own.
fn counted(project: Option<Uuid>, l: &Limit) -> Option<Counted<'_>> {
    match (l.subject, project) {
        (Subject::Org(org), _) => Some(Counted::of_org(org, l, false)),
        (Subject::Group(_), _) => Some(Counted::of_group(l, false)),
        (subject, Some(p)) => Some(Counted::of_project(p, subject, &l.scope, false)),
        (_, None) => None,
    }
}

/// What a limit has used in `past`, and which of `writes` that holds, from one
/// statement: a write counts in both or in neither. `project` is the project of a project's
/// limit; an organization's limit names its own.
pub async fn used_beside(
    db: impl PgExecutor<'_>,
    project: Option<Uuid>,
    l: &Limit,
    past: Past,
    writes: &[Uuid],
) -> Result<(Used, Beside), StoreError> {
    match counted(project, l) {
        Some(c) => used_since(db, &c, past, writes).await,
        None => Ok((Used::default(), Beside::default())),
    }
}

/// The part of what a project's limit has used that sources reported, which Kaeso counts but can't refuse.
pub async fn used_observed(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    subject: Subject,
    scope: &Scope,
    past: Past,
) -> Result<Used, StoreError> {
    used_since(
        db,
        &Counted::of_project(project_id, subject, scope, true),
        past,
        &[],
    )
    .await
    .map(|(used, _)| used)
}

/// The part of what an organization's limit has used that sources reported, of every project or
/// of those it names.
pub async fn observed_of_org(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    l: &Limit,
    past: Past,
) -> Result<Used, StoreError> {
    used_since(db, &Counted::of_org(org_id, l, true), past, &[])
        .await
        .map(|(used, _)| used)
}

/// The part of what a group's limit has used that sources reported.
pub async fn observed_of_group(
    db: impl PgExecutor<'_>,
    l: &Limit,
    past: Past,
) -> Result<Used, StoreError> {
    used_since(db, &Counted::of_group(l, true), past, &[])
        .await
        .map(|(used, _)| used)
}

/// [`used_beside`] for each hour from `from` on, for a rolling window's hourly counts.
pub async fn used_by_hour(
    db: impl PgExecutor<'_>,
    project: Option<Uuid>,
    l: &Limit,
    (from, until): (OffsetDateTime, Option<OffsetDateTime>),
    writes: &[Uuid],
) -> Result<(Vec<HourUsed>, Beside), StoreError> {
    let Some(counted) = counted(project, l) else {
        return Ok((Vec::new(), Beside::default()));
    };
    let mut hours: Vec<HourUsed> = Vec::new();
    let (quarters, beside) =
        used_by_quarter(db, &counted, (whole(from, 3600), until), writes).await?;
    for (quarter, used) in quarters {
        let hour = whole(quarter, 3600);
        match hours.last_mut() {
            Some(h) if h.hour == hour => h.used.add(&used),
            _ => hours.push(HourUsed { hour, used }),
        }
    }
    Ok((hours, beside))
}

/// Owners and admins of the organization who get its budget alerts.
pub async fn org_alert_recipients(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
) -> Result<Vec<(Uuid, String)>, StoreError> {
    let rows = sqlx::query!(
        "SELECT DISTINCT u.id, u.email AS \"email!\" FROM users u \
         JOIN org_memberships m ON m.user_id = u.id AND m.org_id = $1 AND m.preset IN ('owner', 'admin') \
         WHERE u.state = 'active' AND u.email IS NOT NULL \
         AND NOT EXISTS (SELECT 1 FROM notification_settings s \
                         WHERE s.user_id = u.id AND s.kind = 'budget_alerts' AND s.delivery = 'off') \
         AND NOT EXISTS (SELECT 1 FROM notification_mutes n WHERE n.user_id = u.id AND n.org_id = $1)",
        org_id
    )
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|r| (r.id, r.email)).collect())
}

/// Marks an alert sent for a period, once; `false` when it was already, or the limit is gone.
pub async fn mark_alert(
    db: impl PgExecutor<'_>,
    limit_id: Uuid,
    period_start: Date,
    threshold: u8,
) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "INSERT INTO budget_alerts_sent (limit_id, period_start, threshold) \
         SELECT id, $2, $3 FROM limits WHERE id = $1 FOR KEY SHARE ON CONFLICT DO NOTHING",
        limit_id,
        period_start,
        i16::from(threshold)
    )
    .execute(db)
    .await?
    .rows_affected()
        == 1)
}

/// Marks an alert sent for a window by its start, once; `false` when it was already,
/// or the limit is gone.
pub async fn mark_window_alert(
    db: impl PgExecutor<'_>,
    limit_id: Uuid,
    window_start: OffsetDateTime,
    threshold: u8,
) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "INSERT INTO limit_alerts_sent (limit_id, window_start, threshold) \
         SELECT id, $2, $3 FROM limits WHERE id = $1 FOR KEY SHARE ON CONFLICT DO NOTHING",
        limit_id,
        window_start,
        i16::from(threshold)
    )
    .execute(db)
    .await?
    .rows_affected()
        == 1)
}

pub async fn alert_recipients(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
) -> Result<Vec<(Uuid, String)>, StoreError> {
    let rows = sqlx::query!(
        "SELECT DISTINCT u.id, u.email AS \"email!\" FROM users u \
         WHERE u.state = 'active' AND u.email IS NOT NULL AND ( \
           u.id IN (SELECT user_id FROM project_memberships WHERE project_id = $1 AND preset = 'admin') \
           OR u.id IN (SELECT m.user_id FROM org_memberships m JOIN projects p ON p.org_id = m.org_id \
                       WHERE p.id = $1 AND m.preset IN ('owner', 'admin'))) \
         AND NOT EXISTS (SELECT 1 FROM notification_settings s \
                         WHERE s.user_id = u.id AND s.kind = 'budget_alerts' AND s.delivery = 'off') \
         AND NOT EXISTS (SELECT 1 FROM notification_mutes n JOIN projects p ON p.org_id = n.org_id \
                         WHERE n.user_id = u.id AND p.id = $1)",
        project_id
    )
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|r| (r.id, r.email)).collect())
}
