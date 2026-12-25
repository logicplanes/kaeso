use std::collections::BTreeMap;

use kaeso_core::catalogue::Fields;
use kaeso_core::catalogue::prices::{PRICE_FIELDS, PriceSchedule, PriceVersion};
use kaeso_core::stored;
use rust_decimal::Decimal;
use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::StoreError;

/// One version of a project's price for a model, or for every model of a provider.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PriceRow {
    pub id: Uuid,
    pub org_id: Uuid,
    pub project_id: Uuid,
    pub provider: String,
    pub model_id: Option<String>,
    pub starts_at: OffsetDateTime,
    pub prices: Option<serde_json::Value>,
    pub percent: Option<Decimal>,
    pub removed: bool,
    pub note: String,
    pub catalogue: Option<serde_json::Value>,
    pub created_by_kind: String,
    pub created_by_id: Option<Uuid>,
    pub created_at: OffsetDateTime,
}

impl PriceRow {
    pub fn prices(&self) -> Result<Option<Fields>, StoreError> {
        self.prices
            .as_ref()
            .map(|v| stored::read(v.clone()))
            .transpose()
            .map_err(|e| StoreError::Corrupt(format!("prices of project price {}: {e}", self.id)))
    }

    pub fn catalogue(&self) -> Option<Fields> {
        self.catalogue
            .as_ref()
            .and_then(|v| stored::read(v.clone()).ok())
    }

    pub fn version(&self) -> Result<PriceVersion, StoreError> {
        Ok(PriceVersion {
            id: self.id,
            starts_at: self.starts_at,
            prices: self.prices()?,
            percent: self.percent,
            removed: self.removed,
        })
    }
}

#[derive(Clone, Debug)]
pub struct NewPrice<'a> {
    pub id: Uuid,
    pub org_id: Uuid,
    pub project_id: Uuid,
    pub provider: &'a str,
    pub model_id: Option<&'a str>,
    pub starts_at: OffsetDateTime,
    pub prices: Option<&'a serde_json::Value>,
    pub percent: Option<Decimal>,
    pub removed: bool,
    pub note: &'a str,
    pub catalogue: Option<&'a serde_json::Value>,
    pub created_by_kind: &'a str,
    pub created_by_id: Option<Uuid>,
    pub created_at: OffsetDateTime,
}

/// Adds a version. A version already set to start at the same time for the same model or
/// provider is replaced, and returned.
pub async fn insert(
    db: &mut sqlx::PgConnection,
    p: &NewPrice<'_>,
) -> Result<Option<PriceRow>, StoreError> {
    let replaced = sqlx::query_as!(
        PriceRow,
        "DELETE FROM project_prices WHERE project_id = $1 AND provider = $2 \
         AND model_id IS NOT DISTINCT FROM $3 AND starts_at = $4 \
         RETURNING id, org_id, project_id, provider, model_id, starts_at, prices, percent, removed, note, \
         catalogue, created_by_kind, created_by_id, created_at",
        p.project_id,
        p.provider,
        p.model_id,
        p.starts_at
    )
    .fetch_optional(&mut *db)
    .await?;
    sqlx::query!(
        "INSERT INTO project_prices (id, org_id, project_id, provider, model_id, starts_at, prices, percent, \
         removed, note, catalogue, created_by_kind, created_by_id, created_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
        p.id,
        p.org_id,
        p.project_id,
        p.provider,
        p.model_id,
        p.starts_at,
        p.prices,
        p.percent,
        p.removed,
        p.note,
        p.catalogue,
        p.created_by_kind,
        p.created_by_id,
        p.created_at
    )
    .execute(&mut *db)
    .await?;
    Ok(replaced)
}

/// The versions in force at `now` and every one set to start later, of each model and provider
/// of the project, oldest first.
pub async fn of_project(
    db: impl PgExecutor<'_>,
    project: Uuid,
    now: OffsetDateTime,
) -> Result<Vec<PriceRow>, StoreError> {
    Ok(sqlx::query_as!(
        PriceRow,
        "SELECT p.id, p.org_id, p.project_id, p.provider, p.model_id, p.starts_at, p.prices, p.percent, \
         p.removed, p.note, p.catalogue, p.created_by_kind, p.created_by_id, p.created_at \
         FROM project_prices p WHERE p.project_id = $1 AND p.starts_at >= COALESCE(( \
           SELECT max(q.starts_at) FROM project_prices q WHERE q.project_id = p.project_id \
           AND q.provider = p.provider AND q.model_id IS NOT DISTINCT FROM p.model_id AND q.starts_at <= $2 \
         ), '-infinity') \
         ORDER BY p.provider, p.model_id NULLS FIRST, p.starts_at",
        project,
        now
    )
    .fetch_all(db)
    .await?)
}

/// Every version of the project, newest start first, of one provider and, given, one model
/// (`""` for the provider's own versions), after the version `after` names.
pub async fn history(
    db: impl PgExecutor<'_>,
    project: Uuid,
    (provider, model): (Option<&str>, Option<&str>),
    after: Option<(OffsetDateTime, Uuid)>,
    limit: i64,
) -> Result<Vec<PriceRow>, StoreError> {
    let (at, id) = after.unzip();
    Ok(sqlx::query_as!(
        PriceRow,
        "SELECT id, org_id, project_id, provider, model_id, starts_at, prices, percent, removed, note, \
         catalogue, created_by_kind, created_by_id, created_at \
         FROM project_prices WHERE project_id = $1 AND ($2::text IS NULL OR provider = $2) \
         AND ($3::text IS NULL OR COALESCE(model_id, '') = $3) \
         AND ($4::timestamptz IS NULL OR (starts_at, id) < ($4, $5)) \
         ORDER BY starts_at DESC, id DESC LIMIT $6",
        project,
        provider,
        model,
        at,
        id,
        limit
    )
    .fetch_all(db)
    .await?)
}

pub async fn get(
    db: impl PgExecutor<'_>,
    project: Uuid,
    id: Uuid,
) -> Result<Option<PriceRow>, StoreError> {
    Ok(sqlx::query_as!(
        PriceRow,
        "SELECT id, org_id, project_id, provider, model_id, starts_at, prices, percent, removed, note, \
         catalogue, created_by_kind, created_by_id, created_at \
         FROM project_prices WHERE project_id = $1 AND id = $2",
        project,
        id
    )
    .fetch_optional(db)
    .await?)
}

/// The latest version of a model's or provider's price that started by `at`, a removal
/// included.
pub async fn in_force(
    db: impl PgExecutor<'_>,
    project: Uuid,
    provider: &str,
    model: Option<&str>,
    at: OffsetDateTime,
) -> Result<Option<PriceRow>, StoreError> {
    Ok(sqlx::query_as!(
        PriceRow,
        "SELECT id, org_id, project_id, provider, model_id, starts_at, prices, percent, removed, note, \
         catalogue, created_by_kind, created_by_id, created_at \
         FROM project_prices WHERE project_id = $1 AND provider = $2 AND model_id IS NOT DISTINCT FROM $3 \
         AND starts_at <= $4 ORDER BY starts_at DESC LIMIT 1",
        project,
        provider,
        model,
        at
    )
    .fetch_optional(db)
    .await?)
}

/// The versions of a model's or provider's price that start after `now`, oldest first.
pub async fn scheduled(
    db: impl PgExecutor<'_>,
    project: Uuid,
    provider: &str,
    model: Option<&str>,
    now: OffsetDateTime,
) -> Result<Vec<PriceRow>, StoreError> {
    Ok(sqlx::query_as!(
        PriceRow,
        "SELECT id, org_id, project_id, provider, model_id, starts_at, prices, percent, removed, note, \
         catalogue, created_by_kind, created_by_id, created_at \
         FROM project_prices WHERE project_id = $1 AND provider = $2 AND model_id IS NOT DISTINCT FROM $3 \
         AND starts_at > $4 ORDER BY starts_at",
        project,
        provider,
        model,
        now
    )
    .fetch_all(db)
    .await?)
}

/// How many models and providers of the project have a price of their own now or later.
pub async fn priced(
    db: impl PgExecutor<'_>,
    project: Uuid,
    now: OffsetDateTime,
) -> Result<i64, StoreError> {
    Ok(sqlx::query_scalar!(
        "SELECT count(*) AS \"n!\" FROM (SELECT provider, model_id FROM project_prices WHERE project_id = $1 \
         GROUP BY provider, model_id HAVING bool_or(starts_at > $2) \
         OR NOT coalesce((array_agg(removed ORDER BY starts_at DESC) FILTER (WHERE starts_at <= $2))[1], true)) k",
        project,
        now
    )
    .fetch_one(db)
    .await?)
}

/// Removes a version that hasn't started at `now`; one in force or past stays as history.
pub async fn delete_pending(
    db: impl PgExecutor<'_>,
    project: Uuid,
    id: Uuid,
    now: OffsetDateTime,
) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "DELETE FROM project_prices WHERE project_id = $1 AND id = $2 AND starts_at > $3",
        project,
        id,
        now
    )
    .execute(db)
    .await?
    .rows_affected()
        == 1)
}

/// Serializes a project's price changes, so two changes to one model can't both start from the
/// same version.
pub async fn lock_project(db: impl PgExecutor<'_>, project: Uuid) -> Result<(), StoreError> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended('project-prices:' || $1::text, 0))",
        project.to_string()
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Writes the prices in force now into the overrides of the model's catalogue entry, which an
/// earlier release reads instead of this table while an update rolls out or after it is
/// undone. `None` takes them out.
pub async fn mirror(
    db: impl PgExecutor<'_>,
    project: Uuid,
    provider: &str,
    model: &str,
    prices: Option<&serde_json::Value>,
) -> Result<(), StoreError> {
    let keys: Vec<String> = PRICE_FIELDS.iter().map(|k| (*k).to_owned()).collect();
    sqlx::query!(
        "UPDATE catalogue_models SET overrides = (overrides - $4::text[]) || COALESCE($5, '{}'::jsonb), \
         revision = revision + 1, updated_at = now() \
         WHERE project_id = $1 AND provider = $2 AND model_id = $3 \
         AND overrides IS DISTINCT FROM (overrides - $4::text[]) || COALESCE($5, '{}'::jsonb)",
        project,
        provider,
        model,
        &keys,
        prices
    )
    .execute(db)
    .await?;
    Ok(())
}

/// The project's versions, as each catalogue entry of `provider` and `model` reads them.
#[derive(Clone, Debug, Default)]
pub struct Schedules {
    models: BTreeMap<(String, String), Vec<PriceVersion>>,
    providers: BTreeMap<String, Vec<PriceVersion>>,
}

impl Schedules {
    pub fn new(rows: &[PriceRow]) -> Result<Schedules, StoreError> {
        let mut out = Schedules::default();
        for r in rows {
            let v = r.version()?;
            match &r.model_id {
                Some(m) => out
                    .models
                    .entry((r.provider.clone(), m.clone()))
                    .or_default()
                    .push(v),
                None => out.providers.entry(r.provider.clone()).or_default().push(v),
            }
        }
        for list in out.models.values_mut().chain(out.providers.values_mut()) {
            list.sort_by_key(|v| v.starts_at);
        }
        Ok(out)
    }

    pub fn providers(&self) -> BTreeMap<String, Vec<PriceVersion>> {
        self.providers.clone()
    }

    /// The schedule of a catalogue entry; `None` when the project has no price for it.
    pub fn of(&self, provider: &str, model: &str) -> Option<PriceSchedule> {
        let model = self
            .models
            .get(&(provider.to_owned(), model.to_owned()))
            .cloned()
            .unwrap_or_default();
        let provider = self.providers.get(provider).cloned().unwrap_or_default();
        let schedule = PriceSchedule { model, provider };
        (!schedule.is_empty()).then_some(schedule)
    }
}
