use kaeso_core::limits::{Kind, Limit, Period, Scope, ScopedModel, Subject};
use rust_decimal::Decimal;
use sqlx::{PgConnection, PgExecutor};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::StoreError;

#[derive(Clone, Debug)]
pub struct LimitRow {
    pub id: Uuid,
    pub org_id: Uuid,
    pub project_id: Uuid,
    pub level: String,
    pub user_id: Option<Uuid>,
    pub service_account_id: Option<Uuid>,
    pub api_key_id: Option<Uuid>,
    pub kind: String,
    pub scoped: bool,
    /// The catalogue models its scope names, and beside each the provider that serves it.
    pub models: Vec<Uuid>,
    pub model_providers: Vec<String>,
    pub providers: Vec<String>,
    pub period: String,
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
            self.user_id,
            self.service_account_id,
            self.api_key_id,
        ) {
            ("project", None, None, None) => Subject::Project(self.project_id),
            ("member", Some(u), None, None) => Subject::User(u),
            ("member", None, Some(s), None) => Subject::ServiceAccount(s),
            ("key", None, None, Some(k)) => Subject::Key(k),
            _ => return Err(corrupt("subject")),
        };
        if self.models.len() != self.model_providers.len() {
            return Err(corrupt("scope"));
        }
        let scope = Scope::new(
            self.models
                .iter()
                .zip(&self.model_providers)
                .map(|(id, provider)| ScopedModel {
                    id: *id,
                    provider: provider.clone(),
                })
                .collect(),
            self.providers.clone(),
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
            amount: self.amount,
            currency: self.currency.clone(),
            hard: self.hard,
            thresholds: self
                .alert_thresholds
                .iter()
                .filter_map(|t| u8::try_from(*t).ok())
                .collect(),
        })
    }
}

fn subject_columns(s: Subject) -> (&'static str, Option<Uuid>, Option<Uuid>, Option<Uuid>) {
    match s {
        Subject::Project(_) => ("project", None, None, None),
        Subject::User(u) => ("member", Some(u), None, None),
        Subject::ServiceAccount(a) => ("member", None, Some(a), None),
        Subject::Key(k) => ("key", None, None, Some(k)),
    }
}

pub async fn insert(
    db: &mut PgConnection,
    org_id: Uuid,
    project_id: Uuid,
    l: &Limit,
) -> Result<bool, StoreError> {
    let (level, user, account, key) = subject_columns(l.subject);
    let thresholds: Vec<i16> = l.thresholds.iter().map(|t| i16::from(*t)).collect();
    let r = sqlx::query!(
        "INSERT INTO limits (id, org_id, project_id, level, user_id, service_account_id, api_key_id, kind, \
         scoped, period, amount, currency, hard, alert_thresholds) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14) ON CONFLICT DO NOTHING",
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
        &thresholds
    )
    .execute(&mut *db)
    .await?;
    if r.rows_affected() != 1 {
        return Ok(false);
    }
    add_scope(db, l).await?;
    Ok(true)
}

async fn add_scope(db: &mut PgConnection, l: &Limit) -> Result<(), StoreError> {
    sqlx::query!(
        "INSERT INTO limit_scopes (limit_id, catalogue_model_id, provider) \
         SELECT $1::uuid, m, NULL::text FROM unnest($2::uuid[]) AS m \
         UNION ALL SELECT $1::uuid, NULL::uuid, p FROM unnest($3::text[]) AS p \
         ON CONFLICT DO NOTHING",
        l.id,
        &l.scope.model_ids(),
        &l.scope.providers
    )
    .execute(&mut *db)
    .await?;
    Ok(())
}

pub async fn update(
    db: &mut PgConnection,
    project_id: Uuid,
    l: &Limit,
) -> Result<bool, StoreError> {
    let thresholds: Vec<i16> = l.thresholds.iter().map(|t| i16::from(*t)).collect();
    let changed = sqlx::query!(
        "UPDATE limits SET amount = $3, currency = $6, hard = $4, alert_thresholds = $5, scoped = $7, \
         revision = revision + 1, updated_at = now() WHERE project_id = $1 AND id = $2",
        project_id,
        l.id,
        l.amount,
        l.hard,
        &thresholds,
        l.currency.as_deref(),
        !l.scope.is_every()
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
         AND (provider IS NULL OR provider <> ALL($3::text[]))",
        l.id,
        &l.scope.model_ids(),
        &l.scope.providers
    )
    .execute(&mut *db)
    .await?;
    Ok(true)
}

/// Takes a provider out of the scope of every limit of an organization, as when its custom
/// provider is deleted; a limit that named nothing else goes with it.
pub async fn forget_provider(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    provider: &str,
) -> Result<Vec<Uuid>, StoreError> {
    let mut projects = sqlx::query_scalar!(
        "DELETE FROM limit_scopes s USING limits l WHERE s.limit_id = l.id AND l.org_id = $1 \
         AND s.provider = $2 RETURNING l.project_id",
        org_id,
        provider
    )
    .fetch_all(db)
    .await?;
    projects.sort_unstable();
    projects.dedup();
    Ok(projects)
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

pub async fn delete_of_user(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    project_id: Option<Uuid>,
    user_id: Uuid,
) -> Result<Vec<Uuid>, StoreError> {
    let mut projects = sqlx::query_scalar!(
        "DELETE FROM limits WHERE org_id = $1 AND ($2::uuid IS NULL OR project_id = $2) AND user_id = $3 \
         RETURNING project_id",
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

pub async fn get(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    id: Uuid,
) -> Result<Option<LimitRow>, StoreError> {
    Ok(sqlx::query_as!(
        LimitRow,
        "SELECT l.id, l.org_id, l.project_id, l.level, l.user_id, l.service_account_id, l.api_key_id, l.kind, l.scoped, \
         coalesce(s.models, '{}') AS \"models!\", coalesce(s.model_providers, '{}') AS \"model_providers!\", \
         coalesce(s.providers, '{}') AS \"providers!\", l.period, l.amount, l.currency, l.hard, l.alert_thresholds, \
         l.created_at, l.updated_at, l.revision FROM limits l LEFT JOIN LATERAL ( \
           SELECT array_agg(x.catalogue_model_id ORDER BY x.catalogue_model_id) FILTER (WHERE x.catalogue_model_id IS NOT NULL) AS models, \
             array_agg(c.provider ORDER BY x.catalogue_model_id) FILTER (WHERE x.catalogue_model_id IS NOT NULL) AS model_providers, \
             array_agg(x.provider ORDER BY x.provider) FILTER (WHERE x.provider IS NOT NULL) AS providers \
           FROM limit_scopes x LEFT JOIN catalogue_models c ON c.id = x.catalogue_model_id WHERE x.limit_id = l.id) s ON true WHERE l.project_id = $1 AND l.id = $2 \
         AND NOT (l.scoped AND s.models IS NULL AND s.providers IS NULL)",
        project_id,
        id
    )
    .fetch_optional(db)
    .await?)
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

pub async fn list(db: impl PgExecutor<'_>, project_id: Uuid) -> Result<Vec<LimitRow>, StoreError> {
    Ok(sqlx::query_as!(
        LimitRow,
        "SELECT l.id, l.org_id, l.project_id, l.level, l.user_id, l.service_account_id, l.api_key_id, l.kind, l.scoped, \
         coalesce(s.models, '{}') AS \"models!\", coalesce(s.model_providers, '{}') AS \"model_providers!\", \
         coalesce(s.providers, '{}') AS \"providers!\", l.period, l.amount, l.currency, l.hard, l.alert_thresholds, \
         l.created_at, l.updated_at, l.revision FROM limits l LEFT JOIN LATERAL ( \
           SELECT array_agg(x.catalogue_model_id ORDER BY x.catalogue_model_id) FILTER (WHERE x.catalogue_model_id IS NOT NULL) AS models, \
             array_agg(c.provider ORDER BY x.catalogue_model_id) FILTER (WHERE x.catalogue_model_id IS NOT NULL) AS model_providers, \
             array_agg(x.provider ORDER BY x.provider) FILTER (WHERE x.provider IS NOT NULL) AS providers \
           FROM limit_scopes x LEFT JOIN catalogue_models c ON c.id = x.catalogue_model_id WHERE x.limit_id = l.id) s ON true WHERE l.project_id = $1 \
         AND NOT (l.scoped AND s.models IS NULL AND s.providers IS NULL) ORDER BY l.level, l.id",
        project_id
    )
    .fetch_all(db)
    .await?)
}

pub async fn list_org(db: impl PgExecutor<'_>, org_id: Uuid) -> Result<Vec<LimitRow>, StoreError> {
    Ok(sqlx::query_as!(
        LimitRow,
        "SELECT l.id, l.org_id, l.project_id, l.level, l.user_id, l.service_account_id, l.api_key_id, l.kind, l.scoped, \
         coalesce(s.models, '{}') AS \"models!\", coalesce(s.model_providers, '{}') AS \"model_providers!\", \
         coalesce(s.providers, '{}') AS \"providers!\", l.period, l.amount, l.currency, l.hard, l.alert_thresholds, \
         l.created_at, l.updated_at, l.revision FROM limits l LEFT JOIN LATERAL ( \
           SELECT array_agg(x.catalogue_model_id ORDER BY x.catalogue_model_id) FILTER (WHERE x.catalogue_model_id IS NOT NULL) AS models, \
             array_agg(c.provider ORDER BY x.catalogue_model_id) FILTER (WHERE x.catalogue_model_id IS NOT NULL) AS model_providers, \
             array_agg(x.provider ORDER BY x.provider) FILTER (WHERE x.provider IS NOT NULL) AS providers \
           FROM limit_scopes x LEFT JOIN catalogue_models c ON c.id = x.catalogue_model_id WHERE x.limit_id = l.id) s ON true WHERE l.org_id = $1 \
         AND NOT (l.scoped AND s.models IS NULL AND s.providers IS NULL) ORDER BY l.id",
        org_id
    )
    .fetch_all(db)
    .await?)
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

pub async fn add_usage(db: impl PgExecutor<'_>, rows: &[UsageRow]) -> Result<(), StoreError> {
    if rows.is_empty() {
        return Ok(());
    }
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
    sqlx::query!(
        "INSERT INTO usage_daily AS u (day, org_id, project_id, user_id, service_account_id, api_key_id, \
           catalogue_model_id, model_id, provider, ingress_dialect, egress_dialect, requests, errors, input_tokens, \
           output_tokens, cache_read_tokens, cache_write_tokens, reasoning_tokens, cost, unpriced, images, characters, \
           audio_ms, videos, video_ms, credential_id, source_id) \
         SELECT * FROM unnest($1::date[], $2::uuid[], $3::uuid[], $4::uuid[], $5::uuid[], $6::uuid[], $7::uuid[], \
           $8::text[], $9::text[], $10::text[], $11::text[], $12::bigint[], $13::bigint[], $14::bigint[], $15::bigint[], \
           $16::bigint[], $17::bigint[], $18::bigint[], $19::numeric[], $20::bigint[], $21::bigint[], $22::bigint[], \
           $23::bigint[], $24::bigint[], $25::bigint[], $26::uuid[], $27::uuid[]) \
         ON CONFLICT (project_id, day, api_key_id, user_id, service_account_id, provider, model_id, ingress_dialect, \
           egress_dialect, credential_id, source_id) DO UPDATE SET \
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
    )
    .execute(db)
    .await?;
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Used {
    pub tokens: i64,
    pub cost: Decimal,
    pub succeeded: i64,
}

pub async fn used(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    subject: Subject,
    scope: &Scope,
    since: Option<Date>,
) -> Result<Used, StoreError> {
    let (level, user, account, key) = subject_columns(subject);
    let r = sqlx::query!(
        "SELECT coalesce(sum(input_tokens + output_tokens + cache_read_tokens + cache_write_tokens), 0)::bigint AS \"tokens!\", \
           coalesce(sum(cost), 0) AS \"cost!\", coalesce(sum(requests - errors), 0)::bigint AS \"succeeded!\" FROM usage_daily WHERE project_id = $1 \
           AND ($2 <> 'member' OR user_id IS NOT DISTINCT FROM $3 AND service_account_id IS NOT DISTINCT FROM $4) \
           AND ($5::uuid IS NULL OR api_key_id = $5) \
           AND ($6 OR catalogue_model_id = ANY($7::uuid[]) OR provider = ANY($8::text[])) \
           AND ($9::date IS NULL OR day >= $9)",
        project_id,
        level,
        user,
        account,
        key,
        scope.is_every(),
        &scope.model_ids(),
        &scope.providers,
        since
    )
    .fetch_one(db)
    .await?;
    Ok(Used {
        tokens: r.tokens,
        cost: r.cost,
        succeeded: r.succeeded,
    })
}

/// The part of [`used`] that sources reported, which Kaeso counts but can't refuse.
pub async fn used_observed(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    subject: Subject,
    scope: &Scope,
    since: Option<Date>,
) -> Result<Used, StoreError> {
    let (level, user, account, key) = subject_columns(subject);
    let r = sqlx::query!(
        "SELECT coalesce(sum(input_tokens + output_tokens + cache_read_tokens + cache_write_tokens), 0)::bigint AS \"tokens!\", \
           coalesce(sum(cost), 0) AS \"cost!\", coalesce(sum(requests - errors), 0)::bigint AS \"succeeded!\" FROM usage_daily WHERE project_id = $1 \
           AND source_id IS NOT NULL \
           AND ($2 <> 'member' OR user_id IS NOT DISTINCT FROM $3 AND service_account_id IS NOT DISTINCT FROM $4) \
           AND ($5::uuid IS NULL OR api_key_id = $5) \
           AND ($6 OR catalogue_model_id = ANY($7::uuid[]) OR provider = ANY($8::text[])) \
           AND ($9::date IS NULL OR day >= $9)",
        project_id,
        level,
        user,
        account,
        key,
        scope.is_every(),
        &scope.model_ids(),
        &scope.providers,
        since
    )
    .fetch_one(db)
    .await?;
    Ok(Used {
        tokens: r.tokens,
        cost: r.cost,
        succeeded: r.succeeded,
    })
}

pub async fn mark_alert(
    db: impl PgExecutor<'_>,
    limit_id: Uuid,
    period_start: Date,
    threshold: u8,
) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "INSERT INTO budget_alerts_sent (limit_id, period_start, threshold) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
        limit_id,
        period_start,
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
