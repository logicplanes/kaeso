use std::collections::{BTreeMap, BTreeSet, HashMap};

use kaeso_core::catalogue::prices::PriceVersion;
use kaeso_core::catalogue::resolve::{Access, Alias, Catalogue, UnreadableAlias};
use kaeso_core::catalogue::route::Step;
use kaeso_core::catalogue::{Availability, Entry, Fields};
use kaeso_core::id::CatalogueModelId;
use kaeso_core::kpmr;
use kaeso_core::providers::OrgProviders;
use kaeso_core::stored;
use serde::ser::SerializeStruct;
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgExecutor};
use time::OffsetDateTime;
use uuid::Uuid;

use super::credentials::{self, KeyInUse};
use crate::StoreError;

#[derive(Clone, Debug)]
pub struct SnapshotRow {
    pub fetched_at: OffsetDateTime,
    pub source_url: String,
    pub content_hash: Vec<u8>,
    pub format: Option<Vec<u8>>,
    // Text, not a `serde_json::Value`: the catalogue parses straight into its types, without a
    // tree several times its size built and dropped on every load.
    pub data: String,
}

pub async fn snapshot(db: impl PgExecutor<'_>) -> Result<Option<SnapshotRow>, StoreError> {
    Ok(sqlx::query_as!(
        SnapshotRow,
        "SELECT fetched_at, source_url, content_hash, format, data::text AS \"data!\" \
         FROM kpmr_snapshot WHERE id = 1"
    )
    .fetch_optional(db)
    .await?)
}

#[derive(Clone, Debug)]
pub struct SyncState {
    pub fetched_at: OffsetDateTime,
    pub source_url: String,
    pub content_hash: Vec<u8>,
    pub etag: Option<String>,
    pub format: Option<Vec<u8>>,
    pub last_attempt_at: Option<OffsetDateTime>,
    pub last_error: Option<String>,
}

pub async fn sync_state(db: impl PgExecutor<'_>) -> Result<Option<SyncState>, StoreError> {
    Ok(sqlx::query_as!(
        SyncState,
        "SELECT fetched_at, source_url, content_hash, etag, format, last_attempt_at, last_error FROM kpmr_snapshot WHERE id = 1"
    )
    .fetch_optional(db)
    .await?)
}

pub struct NewSnapshot<'a> {
    pub fetched_at: OffsetDateTime,
    pub source_url: &'a str,
    pub content_hash: &'a [u8],
    pub etag: Option<&'a str>,
    pub format: &'a [u8],
    pub data: &'a str,
    pub model_count: i32,
}

pub async fn put_snapshot(db: impl PgExecutor<'_>, s: NewSnapshot<'_>) -> Result<(), StoreError> {
    sqlx::query!(
        "INSERT INTO kpmr_snapshot (id, fetched_at, source_url, content_hash, etag, format, data, model_count, last_attempt_at) \
         VALUES (1, $1, $2, $3, $4, $5, ($6::text)::jsonb, $7, $1) \
         ON CONFLICT (id) DO UPDATE SET fetched_at = $1, source_url = $2, content_hash = $3, etag = $4, format = $5, \
         data = EXCLUDED.data, model_count = $7, last_attempt_at = $1, last_error = NULL, updated_at = now()",
        s.fetched_at,
        s.source_url,
        s.content_hash,
        s.etag,
        s.format,
        s.data,
        s.model_count
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn put_source(
    db: impl PgExecutor<'_>,
    source_url: &str,
    etag: Option<&str>,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE kpmr_snapshot SET source_url = $1, etag = $2, updated_at = now() WHERE id = 1",
        source_url,
        etag
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn record_attempt(
    db: impl PgExecutor<'_>,
    at: OffsetDateTime,
    error: Option<&str>,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE kpmr_snapshot SET last_attempt_at = $1, last_error = $2, updated_at = now() WHERE id = 1",
        at,
        error
    )
    .execute(db)
    .await?;
    Ok(())
}

#[derive(Clone, Debug)]
pub struct EntryRow {
    pub id: Uuid,
    pub org_id: Uuid,
    pub project_id: Uuid,
    pub provider: String,
    pub model_id: String,
    pub overrides: serde_json::Value,
    pub custom: bool,
    pub delisted_at: Option<OffsetDateTime>,
    pub last_known: Option<serde_json::Value>,
    pub availability: Option<String>,
    pub availability_checked_at: Option<OffsetDateTime>,
    pub created_by_kind: String,
    pub created_by_id: Option<Uuid>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub revision: i64,
    /// For a model line: the provider's model it calls now.
    pub line_target: Option<String>,
}

impl EntryRow {
    pub fn entry(&self) -> Result<Entry, StoreError> {
        let overrides: Fields = stored::read(self.overrides.clone()).map_err(|e| {
            StoreError::Corrupt(format!("overrides of catalogue model {}: {e}", self.id))
        })?;
        let last_known = match &self.last_known {
            Some(v) => Some(
                serde_json::from_value::<kpmr::Model>(v.clone()).map_err(|e| {
                    StoreError::Corrupt(format!("catalogue model {}: {e}", self.id))
                })?,
            ),
            None => None,
        };
        let availability = match self.availability.as_deref() {
            Some(text) => Some(Availability::parse(text).ok_or_else(|| {
                StoreError::Corrupt(format!(
                    "availability `{text}` of catalogue model {}",
                    self.id
                ))
            })?),
            None => None,
        };
        Ok(Entry {
            id: self.id,
            provider: self.provider.clone(),
            model_id: self.model_id.clone(),
            // Prices live in `project_prices`; the overrides keep a copy only for earlier
            // releases.
            overrides: overrides.without_prices(),
            custom: self.custom,
            delisted: self.delisted_at.is_some(),
            last_known,
            availability,
            availability_checked_at: self.availability_checked_at,
            target: self.line_target.clone(),
            prices: None,
        })
    }
}

#[derive(Clone, Debug)]
pub struct NewEntry<'a> {
    pub id: Uuid,
    pub org_id: Uuid,
    pub project_id: Uuid,
    pub provider: &'a str,
    pub model_id: &'a str,
    pub overrides: &'a serde_json::Value,
    pub custom: bool,
    pub created_by_kind: &'a str,
    pub created_by_id: Option<Uuid>,
}

pub async fn insert(db: impl PgExecutor<'_>, e: &NewEntry<'_>) -> Result<bool, StoreError> {
    let r = sqlx::query!(
        "INSERT INTO catalogue_models (id, org_id, project_id, provider, model_id, overrides, custom, created_by_kind, created_by_id) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) ON CONFLICT (project_id, provider, model_id) DO NOTHING",
        e.id,
        e.org_id,
        e.project_id,
        e.provider,
        e.model_id,
        e.overrides,
        e.custom,
        e.created_by_kind,
        e.created_by_id
    )
    .execute(db)
    .await?;
    Ok(r.rows_affected() == 1)
}

pub async fn get(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    id: Uuid,
) -> Result<Option<EntryRow>, StoreError> {
    Ok(sqlx::query_as!(
        EntryRow,
        "SELECT id, org_id, project_id, provider, model_id, overrides, custom, delisted_at, last_known, \
         availability, availability_checked_at, created_by_kind, created_by_id, created_at, updated_at, revision, line_target \
         FROM catalogue_models WHERE project_id = $1 AND id = $2",
        project_id,
        id
    )
    .fetch_optional(db)
    .await?)
}

pub async fn in_org(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    id: Uuid,
) -> Result<Option<EntryRow>, StoreError> {
    Ok(sqlx::query_as!(
        EntryRow,
        "SELECT id, org_id, project_id, provider, model_id, overrides, custom, delisted_at, last_known, \
         availability, availability_checked_at, created_by_kind, created_by_id, created_at, updated_at, revision, line_target \
         FROM catalogue_models WHERE org_id = $1 AND id = $2",
        org_id,
        id
    )
    .fetch_optional(db)
    .await?)
}

pub async fn get_for_update(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    id: Uuid,
) -> Result<Option<EntryRow>, StoreError> {
    Ok(sqlx::query_as!(
        EntryRow,
        "SELECT id, org_id, project_id, provider, model_id, overrides, custom, delisted_at, last_known, \
         availability, availability_checked_at, created_by_kind, created_by_id, created_at, updated_at, revision, line_target \
         FROM catalogue_models \
         WHERE project_id = $1 AND id = $2 FOR UPDATE",
        project_id,
        id
    )
    .fetch_optional(db)
    .await?)
}

pub async fn by_model(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    provider: &str,
    model_id: &str,
) -> Result<Option<EntryRow>, StoreError> {
    Ok(sqlx::query_as!(
        EntryRow,
        "SELECT id, org_id, project_id, provider, model_id, overrides, custom, delisted_at, last_known, \
         availability, availability_checked_at, created_by_kind, created_by_id, created_at, updated_at, revision, line_target \
         FROM catalogue_models WHERE project_id = $1 AND provider = $2 AND model_id = $3",
        project_id,
        provider,
        model_id
    )
    .fetch_optional(db)
    .await?)
}

pub async fn list(db: impl PgExecutor<'_>, project_id: Uuid) -> Result<Vec<EntryRow>, StoreError> {
    Ok(sqlx::query_as!(
        EntryRow,
        "SELECT id, org_id, project_id, provider, model_id, overrides, custom, delisted_at, last_known, \
         availability, availability_checked_at, created_by_kind, created_by_id, created_at, updated_at, revision, line_target \
         FROM catalogue_models WHERE project_id = $1 \
         ORDER BY provider, model_id",
        project_id
    )
    .fetch_all(db)
    .await?)
}

pub async fn set_overrides(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    id: Uuid,
    overrides: &serde_json::Value,
) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "UPDATE catalogue_models SET overrides = $3, revision = revision + 1, updated_at = now() \
         WHERE project_id = $1 AND id = $2",
        project_id,
        id,
        overrides
    )
    .execute(db)
    .await?
    .rows_affected()
        == 1)
}

pub async fn delete(
    db: &mut sqlx::PgConnection,
    project_id: Uuid,
    id: Uuid,
) -> Result<bool, StoreError> {
    let deleted = sqlx::query!(
        "DELETE FROM catalogue_models WHERE project_id = $1 AND id = $2",
        project_id,
        id
    )
    .execute(&mut *db)
    .await?
    .rows_affected()
        == 1;
    if deleted {
        forget_in_group_lists(db, &[project_id], &[id]).await?;
    }
    Ok(deleted)
}

/// The narrower of two model lists, where `None` is every model.
pub fn narrowest(a: Option<BTreeSet<Uuid>>, b: Option<BTreeSet<Uuid>>) -> Option<BTreeSet<Uuid>> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.intersection(&b).copied().collect()),
        (a, b) => a.or(b),
    }
}

/// The models a member's groups let them use in a project, when only groups make them a member
/// there and those list models; `None` otherwise.
pub async fn group_models(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    user_id: Uuid,
) -> Result<Option<BTreeSet<Uuid>>, StoreError> {
    Ok(sqlx::query_scalar!(
        "SELECT pm.group_models FROM project_memberships pm WHERE pm.project_id = $1 AND pm.user_id = $2 \
         AND pm.preset = 'custom' AND pm.role_id IS NULL AND NOT EXISTS (SELECT 1 FROM org_memberships om \
         JOIN projects p ON p.org_id = om.org_id WHERE p.id = pm.project_id AND om.user_id = pm.user_id \
         AND om.preset IN ('owner', 'admin'))",
        project_id,
        user_id
    )
    .fetch_optional(db)
    .await?
    .flatten()
    .map(|m| m.into_iter().collect()))
}

/// Takes removed catalogue models out of the model lists groups give and of what memberships
/// hold from them.
pub(crate) async fn forget_in_group_lists(
    db: &mut sqlx::PgConnection,
    projects: &[Uuid],
    ids: &[Uuid],
) -> Result<(), StoreError> {
    if ids.is_empty() {
        return Ok(());
    }
    // Sorted, as groups are applied again with sorted lists.
    sqlx::query!(
        "UPDATE org_group_roles SET models = ARRAY(SELECT m FROM unnest(models) m WHERE m <> ALL($2) ORDER BY m) \
         WHERE project_id = ANY($1) AND models && $2",
        projects,
        ids
    )
    .execute(&mut *db)
    .await?;
    sqlx::query!(
        "UPDATE project_memberships SET group_models = \
         ARRAY(SELECT m FROM unnest(group_models) m WHERE m <> ALL($2) ORDER BY m) \
         WHERE project_id = ANY($1) AND group_models && $2",
        projects,
        ids
    )
    .execute(&mut *db)
    .await?;
    Ok(())
}

pub async fn of_model(
    db: impl PgExecutor<'_>,
    provider: &str,
    model_id: &str,
) -> Result<Vec<EntryRow>, StoreError> {
    Ok(sqlx::query_as!(
        EntryRow,
        "SELECT id, org_id, project_id, provider, model_id, overrides, custom, delisted_at, last_known, \
         availability, availability_checked_at, created_by_kind, created_by_id, created_at, updated_at, revision, line_target \
         FROM catalogue_models \
         WHERE provider = $1 AND model_id = $2 AND NOT custom AND line_target IS NULL",
        provider,
        model_id
    )
    .fetch_all(db)
    .await?)
}

pub async fn listed_models(
    db: impl PgExecutor<'_>,
) -> Result<Vec<(String, String, bool)>, StoreError> {
    let rows = sqlx::query!(
        "SELECT provider, model_id, bool_or(delisted_at IS NOT NULL) AS \"delisted!\" FROM catalogue_models \
         WHERE NOT custom AND line_target IS NULL GROUP BY provider, model_id"
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.provider, r.model_id, r.delisted))
        .collect())
}

pub async fn mark_delisted(
    db: impl PgExecutor<'_>,
    provider: &str,
    model_id: &str,
    at: OffsetDateTime,
    last_known: &serde_json::Value,
) -> Result<Vec<Uuid>, StoreError> {
    Ok(sqlx::query_scalar!(
        "UPDATE catalogue_models SET delisted_at = $3, last_known = $4, revision = revision + 1, updated_at = now() \
         WHERE provider = $1 AND model_id = $2 AND NOT custom AND delisted_at IS NULL RETURNING project_id",
        provider,
        model_id,
        at,
        last_known
    )
    .fetch_all(db)
    .await?)
}

pub async fn mark_listed(
    db: impl PgExecutor<'_>,
    provider: &str,
    model_id: &str,
) -> Result<Vec<Uuid>, StoreError> {
    Ok(sqlx::query_scalar!(
        "UPDATE catalogue_models SET delisted_at = NULL, last_known = NULL, revision = revision + 1, updated_at = now() \
         WHERE provider = $1 AND model_id = $2 AND delisted_at IS NOT NULL RETURNING project_id",
        provider,
        model_id
    )
    .fetch_all(db)
    .await?)
}

#[derive(Clone, Copy, Debug)]
pub struct Answer<'a> {
    pub org_id: Uuid,
    pub project_id: Uuid,
    pub entry: Uuid,
    pub provider: &'a str,
    pub key: KeyInUse,
    pub availability: Availability,
    pub at: OffsetDateTime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recorded {
    Changed,
    Unchanged,
    KeyChanged,
    EntryGone,
}

pub async fn record_availability(
    tx: &mut PgConnection,
    answer: &Answer<'_>,
) -> Result<Recorded, StoreError> {
    credentials::lock_provider(&mut *tx, answer.org_id, answer.provider).await?;
    let current =
        credentials::key_in_use(&mut *tx, answer.org_id, answer.project_id, answer.provider)
            .await?;
    if current != Some(answer.key) {
        return Ok(Recorded::KeyChanged);
    }
    let changed = sqlx::query_scalar!(
        "UPDATE catalogue_models c SET availability = $5, availability_checked_at = $6 \
         FROM catalogue_models prev \
         WHERE c.org_id = $1 AND c.project_id = $2 AND c.id = $3 AND c.provider = $4 AND prev.id = c.id \
         RETURNING prev.availability IS DISTINCT FROM c.availability AS \"changed!\"",
        answer.org_id,
        answer.project_id,
        answer.entry,
        answer.provider,
        answer.availability.as_str(),
        answer.at
    )
    .fetch_optional(&mut *tx)
    .await?;
    Ok(match changed {
        Some(true) => Recorded::Changed,
        Some(false) => Recorded::Unchanged,
        None => Recorded::EntryGone,
    })
}

pub async fn clear_availability(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    provider: &str,
) -> Result<Vec<Uuid>, StoreError> {
    Ok(sqlx::query_scalar!(
        "UPDATE catalogue_models SET availability = NULL, availability_checked_at = NULL \
         WHERE org_id = $1 AND provider = $2 AND availability IS NOT NULL RETURNING project_id",
        org_id,
        provider
    )
    .fetch_all(db)
    .await?)
}

#[derive(Clone, Debug)]
pub struct AliasRow {
    pub id: Uuid,
    pub project_id: Uuid,
    pub name: String,
    pub route: Step,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

struct StoredAlias {
    id: Uuid,
    project_id: Uuid,
    name: String,
    route: serde_json::Value,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
}

impl StoredAlias {
    fn read(self) -> Result<AliasRow, UnreadableAlias> {
        match stored::read(self.route.clone()) {
            Ok(route) => Ok(AliasRow {
                id: self.id,
                project_id: self.project_id,
                name: self.name,
                route,
                created_at: self.created_at,
                updated_at: self.updated_at,
            }),
            Err(e) => {
                tracing::warn!(error = %e, project_id = %self.project_id, alias = %self.id, "cannot read an alias's route; requests that name it are refused");
                Err(UnreadableAlias {
                    models: stored::models_named(&self.route),
                    id: self.id,
                    name: self.name,
                })
            }
        }
    }
}

/// A project's aliases. Whoever asks what uses a model has to count those this release can't read
/// too, because a newer one stored a step or a rule it doesn't know.
#[derive(Clone, Debug, Default)]
pub struct ProjectAliases {
    pub readable: Vec<AliasRow>,
    pub unreadable: Vec<UnreadableAlias>,
}

impl ProjectAliases {
    /// The names of the aliases that use each model.
    pub fn by_model(&self) -> HashMap<Uuid, Vec<String>> {
        let mut out: HashMap<Uuid, Vec<String>> = HashMap::new();
        let readable = self.readable.iter().map(|a| (&a.name, a.route.models()));
        let unreadable = self.unreadable.iter().map(|a| (&a.name, a.models.clone()));
        for (name, models) in readable.chain(unreadable) {
            for model in models {
                out.entry(model.uuid()).or_default().push(name.clone());
            }
        }
        out
    }

    /// The names of the aliases that use one model.
    pub fn using(&self, model: Uuid) -> Vec<String> {
        let model = CatalogueModelId::from_uuid(model);
        let readable = self.readable.iter().filter(|a| a.route.uses(model));
        let unreadable = self.unreadable.iter().filter(|a| a.models.contains(&model));
        readable
            .map(|a| a.name.clone())
            .chain(unreadable.map(|a| a.name.clone()))
            .collect()
    }

    /// An alias this release can't read whose route names the model.
    pub fn unreadable_using(&self, model: Uuid) -> Option<&UnreadableAlias> {
        let model = CatalogueModelId::from_uuid(model);
        self.unreadable.iter().find(|a| a.models.contains(&model))
    }
}

fn route_json(route: &Step) -> Result<serde_json::Value, StoreError> {
    serde_json::to_value(route).map_err(|e| StoreError::Corrupt(format!("route: {e}")))
}

pub async fn insert_alias(
    db: impl PgExecutor<'_>,
    id: Uuid,
    org_id: Uuid,
    project_id: Uuid,
    name: &str,
    route: &Step,
) -> Result<bool, StoreError> {
    let r = sqlx::query!(
        "INSERT INTO aliases (id, org_id, project_id, name, route) VALUES ($1, $2, $3, $4, $5) \
         ON CONFLICT (project_id, name) DO NOTHING",
        id,
        org_id,
        project_id,
        name,
        route_json(route)?
    )
    .execute(db)
    .await?;
    Ok(r.rows_affected() == 1)
}

// Holds the project's alias names for the rest of the transaction: names that differ only in
// case, `_` or `-` are refused by the gateway, which no constraint can check for it.
pub async fn lock_alias_names(db: impl PgExecutor<'_>, project_id: Uuid) -> Result<(), StoreError> {
    sqlx::query!(
        "SELECT pg_advisory_xact_lock(hashtextextended('alias_names:' || $1::uuid::text, 0))",
        project_id
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn alias_names(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
) -> Result<Vec<(Uuid, String)>, StoreError> {
    Ok(sqlx::query!(
        "SELECT id, name FROM aliases WHERE project_id = $1 ORDER BY name",
        project_id
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| (r.id, r.name))
    .collect())
}

/// The models of several projects, as [`list`] returns each project's.
pub async fn list_of_projects(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    project_ids: &[Uuid],
) -> Result<Vec<EntryRow>, StoreError> {
    Ok(sqlx::query_as!(
        EntryRow,
        "SELECT id, org_id, project_id, provider, model_id, overrides, custom, delisted_at, last_known, \
         availability, availability_checked_at, created_by_kind, created_by_id, created_at, updated_at, revision, line_target \
         FROM catalogue_models WHERE org_id = $1 AND project_id = ANY($2) \
         ORDER BY project_id, provider, model_id",
        org_id,
        project_ids
    )
    .fetch_all(db)
    .await?)
}

pub async fn list_aliases(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
) -> Result<ProjectAliases, StoreError> {
    let stored = sqlx::query_as!(
        StoredAlias,
        "SELECT id, project_id, name, route, created_at, updated_at FROM aliases \
         WHERE project_id = $1 ORDER BY name",
        project_id
    )
    .fetch_all(db)
    .await?;
    let mut out = ProjectAliases::default();
    for alias in stored {
        match alias.read() {
            Ok(row) => out.readable.push(row),
            Err(unreadable) => out.unreadable.push(unreadable),
        }
    }
    Ok(out)
}

pub async fn get_alias(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    id: Uuid,
) -> Result<Option<Result<AliasRow, UnreadableAlias>>, StoreError> {
    Ok(sqlx::query_as!(
        StoredAlias,
        "SELECT id, project_id, name, route, created_at, updated_at FROM aliases \
         WHERE project_id = $1 AND id = $2",
        project_id,
        id
    )
    .fetch_optional(db)
    .await?
    .map(StoredAlias::read))
}

// Writes only what changes: a name or route read earlier could undo another change made since. A
// new route keeps what a newer release stored in the steps that stay.
pub async fn update_alias(
    db: &mut sqlx::PgConnection,
    project_id: Uuid,
    id: Uuid,
    name: Option<&str>,
    route: Option<&Step>,
) -> Result<Option<bool>, StoreError> {
    let route = match route {
        Some(route) => {
            let stored = sqlx::query_scalar!(
                "SELECT route FROM aliases WHERE project_id = $1 AND id = $2 FOR UPDATE",
                project_id,
                id
            )
            .fetch_optional(&mut *db)
            .await?;
            Some(match stored {
                Some(stored) => stored::keeping(&stored, route)
                    .map_err(|e| StoreError::Corrupt(format!("route: {e}")))?,
                None => route_json(route)?,
            })
        }
        None => None,
    };
    let r = sqlx::query!(
        "UPDATE aliases SET name = COALESCE($3, name), route = COALESCE($4, route), updated_at = now() \
         WHERE project_id = $1 AND id = $2",
        project_id,
        id,
        name,
        route
    )
    .execute(db)
    .await;
    match r {
        Ok(r) => Ok(Some(r.rows_affected() == 1)),
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Removes an alias and gives its name and its route as stored, which this release may not be able
/// to read.
pub async fn delete_alias(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    id: Uuid,
) -> Result<Option<(String, serde_json::Value)>, StoreError> {
    Ok(sqlx::query!(
        "DELETE FROM aliases WHERE project_id = $1 AND id = $2 RETURNING name, route",
        project_id,
        id
    )
    .fetch_optional(db)
    .await?
    .map(|r| (r.name, r.route)))
}

pub async fn delete_aliases(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    ids: &[Uuid],
) -> Result<u64, StoreError> {
    if ids.is_empty() {
        return Ok(0);
    }
    Ok(sqlx::query!(
        "DELETE FROM aliases WHERE project_id = $1 AND id = ANY($2)",
        project_id,
        ids
    )
    .execute(db)
    .await?
    .rows_affected())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    Membership(Uuid),
    ServiceAccount(Uuid),
    Key(Uuid),
}

pub async fn access(
    db: &mut sqlx::PgConnection,
    project_id: Uuid,
    subject: Subject,
) -> Result<Option<BTreeSet<Uuid>>, StoreError> {
    let restricted = match subject {
        Subject::Membership(id) => sqlx::query_scalar!(
            "SELECT models_restricted FROM project_memberships WHERE project_id = $1 AND id = $2",
            project_id,
            id
        )
        .fetch_optional(&mut *db)
        .await?,
        Subject::ServiceAccount(id) => {
            sqlx::query_scalar!(
                "SELECT models_restricted FROM service_accounts WHERE project_id = $1 AND id = $2",
                project_id,
                id
            )
            .fetch_optional(&mut *db)
            .await?
        }
        Subject::Key(id) => {
            sqlx::query_scalar!(
                "SELECT models_restricted FROM api_keys WHERE project_id = $1 AND id = $2",
                project_id,
                id
            )
            .fetch_optional(&mut *db)
            .await?
        }
    };
    if restricted != Some(true) {
        return Ok(None);
    }
    let (m, s, k) = ids(subject);
    let models = sqlx::query_scalar!(
        "SELECT catalogue_model_id FROM model_access WHERE project_id = $1 \
         AND membership_id IS NOT DISTINCT FROM $2 AND service_account_id IS NOT DISTINCT FROM $3 \
         AND api_key_id IS NOT DISTINCT FROM $4",
        project_id,
        m,
        s,
        k
    )
    .fetch_all(&mut *db)
    .await?;
    Ok(Some(models.into_iter().collect()))
}

fn ids(subject: Subject) -> (Option<Uuid>, Option<Uuid>, Option<Uuid>) {
    match subject {
        Subject::Membership(id) => (Some(id), None, None),
        Subject::ServiceAccount(id) => (None, Some(id), None),
        Subject::Key(id) => (None, None, Some(id)),
    }
}

pub async fn set_access(
    db: &mut sqlx::PgConnection,
    project_id: Uuid,
    subject: Subject,
    models: Option<&BTreeSet<Uuid>>,
) -> Result<(), StoreError> {
    let restricted = models.is_some();
    match subject {
        Subject::Membership(id) => {
            sqlx::query!(
                "UPDATE project_memberships SET models_restricted = $3, updated_at = now() WHERE project_id = $1 AND id = $2",
                project_id,
                id,
                restricted
            )
            .execute(&mut *db)
            .await?;
        }
        Subject::ServiceAccount(id) => {
            sqlx::query!(
                "UPDATE service_accounts SET models_restricted = $3, updated_at = now() WHERE project_id = $1 AND id = $2",
                project_id,
                id,
                restricted
            )
            .execute(&mut *db)
            .await?;
        }
        Subject::Key(id) => {
            sqlx::query!(
                "UPDATE api_keys SET models_restricted = $3, updated_at = now() WHERE project_id = $1 AND id = $2",
                project_id,
                id,
                restricted
            )
            .execute(&mut *db)
            .await?;
        }
    }
    let (m, s, k) = ids(subject);
    sqlx::query!(
        "DELETE FROM model_access WHERE project_id = $1 AND membership_id IS NOT DISTINCT FROM $2 \
         AND service_account_id IS NOT DISTINCT FROM $3 AND api_key_id IS NOT DISTINCT FROM $4",
        project_id,
        m,
        s,
        k
    )
    .execute(&mut *db)
    .await?;
    if let Some(models) = models {
        let list: Vec<Uuid> = models.iter().copied().collect();
        sqlx::query!(
            "INSERT INTO model_access (project_id, membership_id, service_account_id, api_key_id, catalogue_model_id) \
             SELECT $1, $2, $3, $4, unnest($5::uuid[])",
            project_id,
            m,
            s,
            k,
            &list
        )
        .execute(&mut *db)
        .await?;
    }
    Ok(())
}

pub async fn prune_key_lists(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    user_id: Option<Uuid>,
    service_account_id: Option<Uuid>,
    allowed: &BTreeSet<Uuid>,
) -> Result<Vec<Uuid>, StoreError> {
    let list: Vec<Uuid> = allowed.iter().copied().collect();
    Ok(sqlx::query_scalar!(
        "DELETE FROM model_access ma USING api_keys k WHERE ma.api_key_id = k.id AND k.project_id = $1 \
         AND k.user_id IS NOT DISTINCT FROM $2 AND k.service_account_id IS NOT DISTINCT FROM $3 \
         AND ma.catalogue_model_id <> ALL($4::uuid[]) RETURNING k.id",
        project_id,
        user_id,
        service_account_id,
        &list
    )
    .fetch_all(db)
    .await?)
}

pub async fn clear_service_account(
    db: impl PgExecutor<'_>,
    service_account_id: Uuid,
) -> Result<(), StoreError> {
    sqlx::query!(
        "DELETE FROM model_access WHERE service_account_id = $1",
        service_account_id
    )
    .execute(db)
    .await?;
    Ok(())
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(from = "Stored")]
pub struct ProjectModels {
    pub catalogue: Catalogue,
    pub providers: OrgProviders,
    pub users: BTreeMap<Uuid, BTreeSet<Uuid>>,
    pub service_accounts: BTreeMap<Uuid, BTreeSet<Uuid>>,
    pub keys: BTreeMap<Uuid, BTreeSet<Uuid>>,
    pub open: BTreeSet<Uuid>,
    /// The project's retries: how many times a request that names a model, or an alias step
    /// that sets none, tries the model again after a short-lived failure.
    pub retries: u8,
    /// Whether requests that name a retired model are answered by its replacement.
    pub serve_replacement: bool,
    /// The project's percentages of every model of a provider, by provider, for models outside
    /// the catalogue such as those a source reports; each entry has them in its own schedule.
    pub provider_prices: BTreeMap<String, Vec<PriceVersion>>,
}

#[derive(Deserialize)]
struct Stored {
    entries: Vec<Entry>,
    aliases: Vec<Alias>,
    #[serde(default)]
    unreadable: Vec<UnreadableAlias>,
    users: BTreeMap<Uuid, BTreeSet<Uuid>>,
    service_accounts: BTreeMap<Uuid, BTreeSet<Uuid>>,
    keys: BTreeMap<Uuid, BTreeSet<Uuid>>,
    #[serde(default)]
    open: BTreeSet<Uuid>,
    #[serde(default)]
    providers: OrgProviders,
    #[serde(default)]
    retries: u8,
    #[serde(default)]
    serve_replacement: bool,
    #[serde(default)]
    provider_prices: BTreeMap<String, Vec<PriceVersion>>,
}

impl From<Stored> for ProjectModels {
    fn from(s: Stored) -> ProjectModels {
        ProjectModels {
            catalogue: Catalogue::new(s.entries, s.aliases).with_unreadable(s.unreadable),
            providers: s.providers,
            users: s.users,
            service_accounts: s.service_accounts,
            keys: s.keys,
            open: s.open,
            retries: s.retries,
            serve_replacement: s.serve_replacement,
            provider_prices: s.provider_prices,
        }
    }
}

impl Serialize for ProjectModels {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut out = serializer.serialize_struct("ProjectModels", 11)?;
        out.serialize_field("entries", self.catalogue.entries())?;
        out.serialize_field("aliases", self.catalogue.aliases())?;
        out.serialize_field("unreadable", self.catalogue.unreadable())?;
        out.serialize_field("users", &self.users)?;
        out.serialize_field("service_accounts", &self.service_accounts)?;
        out.serialize_field("keys", &self.keys)?;
        out.serialize_field("open", &self.open)?;
        out.serialize_field("providers", &self.providers)?;
        out.serialize_field("retries", &self.retries)?;
        out.serialize_field("serve_replacement", &self.serve_replacement)?;
        out.serialize_field("provider_prices", &self.provider_prices)?;
        out.end()
    }
}

static NOTHING: BTreeSet<Uuid> = BTreeSet::new();

pub async fn project_models(
    db: &mut sqlx::PgConnection,
    project_id: Uuid,
    now: OffsetDateTime,
) -> Result<ProjectModels, StoreError> {
    let prices = super::prices::Schedules::new(
        &super::prices::of_project(&mut *db, project_id, now).await?,
    )?;
    let entries = list(&mut *db, project_id)
        .await?
        .iter()
        .map(|row| {
            let mut entry = row.entry()?;
            entry.prices = prices.of(&entry.provider, &entry.model_id);
            Ok(entry)
        })
        .collect::<Result<Vec<_>, StoreError>>()?;
    let stored = list_aliases(&mut *db, project_id).await?;
    let aliases = stored
        .readable
        .into_iter()
        .map(|a| Alias {
            id: a.id,
            name: a.name,
            route: a.route,
        })
        .collect();
    let providers = super::custom_providers::of_project(&mut *db, project_id)
        .await?
        .iter()
        .map(super::custom_providers::CustomProviderRow::custom_provider)
        .collect::<Result<Vec<_>, _>>()?;
    let retries = sqlx::query_scalar!("SELECT retries FROM projects WHERE id = $1", project_id)
        .fetch_optional(&mut *db)
        .await?
        .unwrap_or(0);
    let serve_replacement = super::model_lifecycle::settings(&mut *db, project_id)
        .await?
        .serve_replacement;
    let mut out = ProjectModels {
        catalogue: Catalogue::new(entries, aliases).with_unreadable(stored.unreadable),
        providers: OrgProviders::new(providers),
        retries: u8::try_from(retries).unwrap_or(0),
        serve_replacement,
        provider_prices: prices.providers(),
        ..ProjectModels::default()
    };
    // A member's models: their own list, if any, within what their role reaches: every model
    // with a role of their own, else the models their groups let them use.
    let users = sqlx::query!(
        r#"SELECT pm.user_id, pm.models_restricted,
           CASE WHEN pm.preset = 'custom' AND pm.role_id IS NULL AND NOT EXISTS (SELECT 1 FROM org_memberships om
             JOIN projects p ON p.org_id = om.org_id WHERE p.id = pm.project_id AND om.user_id = pm.user_id
             AND om.preset IN ('owner', 'admin')) THEN pm.group_models END AS "groups?",
           ma.catalogue_model_id AS "model?" FROM project_memberships pm
           LEFT JOIN model_access ma ON ma.membership_id = pm.id AND pm.models_restricted
           WHERE pm.project_id = $1 AND (pm.models_restricted
             OR (pm.preset = 'custom' AND pm.role_id IS NULL AND pm.group_models IS NOT NULL))"#,
        project_id
    )
    .fetch_all(&mut *db)
    .await?;
    let mut groups: BTreeMap<Uuid, BTreeSet<Uuid>> = BTreeMap::new();
    let mut own: BTreeMap<Uuid, Option<BTreeSet<Uuid>>> = BTreeMap::new();
    for r in users {
        if let Some(g) = r.groups {
            groups
                .entry(r.user_id)
                .or_insert_with(|| g.into_iter().collect());
        }
        let list = own.entry(r.user_id).or_insert(None);
        if r.models_restricted {
            list.get_or_insert_with(BTreeSet::new).extend(r.model);
        }
    }
    for (user, list) in own {
        let models = match (list, groups.remove(&user)) {
            (Some(own), Some(groups)) => own.intersection(&groups).copied().collect(),
            (Some(only), None) | (None, Some(only)) => only,
            (None, None) => continue,
        };
        out.users.insert(user, models);
    }
    let accounts = sqlx::query!(
        "SELECT s.id, s.models_restricted, ma.catalogue_model_id AS \"model?\" FROM service_accounts s \
         LEFT JOIN model_access ma ON ma.service_account_id = s.id AND s.models_restricted \
         WHERE s.project_id = $1",
        project_id
    )
    .fetch_all(&mut *db)
    .await?;
    for r in accounts {
        if r.models_restricted {
            out.service_accounts
                .entry(r.id)
                .or_default()
                .extend(r.model);
        } else {
            out.open.insert(r.id);
        }
    }
    let keys = sqlx::query!(
        "SELECT k.id, k.models_restricted, ma.catalogue_model_id AS \"model?\" FROM api_keys k \
         LEFT JOIN model_access ma ON ma.api_key_id = k.id AND k.models_restricted \
         WHERE k.project_id = $1 AND k.archived_at IS NULL",
        project_id
    )
    .fetch_all(&mut *db)
    .await?;
    for r in keys {
        if r.models_restricted {
            out.keys.entry(r.id).or_default().extend(r.model);
        } else {
            out.open.insert(r.id);
        }
    }
    Ok(out)
}

impl ProjectModels {
    // A key or service account this value doesn't list was created after it was loaded,
    // perhaps with a model list: it gets no model rather than every one.
    fn listed<'a>(
        &self,
        id: Uuid,
        restricted: &'a BTreeMap<Uuid, BTreeSet<Uuid>>,
    ) -> Option<&'a BTreeSet<Uuid>> {
        match restricted.get(&id) {
            Some(models) => Some(models),
            None if self.open.contains(&id) => None,
            None => Some(&NOTHING),
        }
    }

    pub fn knows(&self, key: Option<Uuid>, service_account: Option<Uuid>) -> bool {
        let known = |id: Uuid, restricted: &BTreeMap<Uuid, BTreeSet<Uuid>>| {
            restricted.contains_key(&id) || self.open.contains(&id)
        };
        key.is_none_or(|k| known(k, &self.keys))
            && service_account.is_none_or(|s| known(s, &self.service_accounts))
    }

    pub fn access(
        &self,
        key: Option<Uuid>,
        user: Option<Uuid>,
        service_account: Option<Uuid>,
    ) -> Access<'_> {
        let member = match (user, service_account) {
            (Some(u), _) => self.users.get(&u),
            (None, Some(s)) => self.listed(s, &self.service_accounts),
            (None, None) => Some(&NOTHING),
        };
        Access {
            member,
            key: key.and_then(|k| self.listed(k, &self.keys)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(provider: &str, model: &str) -> Entry {
        Entry {
            id: Uuid::now_v7(),
            provider: provider.into(),
            model_id: model.into(),
            overrides: Fields::default(),
            custom: false,
            delisted: false,
            last_known: None,
            availability: None,
            availability_checked_at: None,
            target: None,
            prices: None,
        }
    }

    #[test]
    fn cached_project_models_keep_their_shape_and_resolve_after_reading_back() {
        let gpt = entry("openai", "gpt-4o");
        let user = Uuid::now_v7();
        let models = ProjectModels {
            catalogue: Catalogue::new(
                vec![gpt.clone()],
                vec![Alias {
                    id: Uuid::now_v7(),
                    name: "fast".into(),
                    route: Step::model(kaeso_core::id::CatalogueModelId::from_uuid(gpt.id)),
                }],
            )
            .with_unreadable(vec![UnreadableAlias {
                id: Uuid::now_v7(),
                name: "newer".into(),
                models: BTreeSet::from([CatalogueModelId::from_uuid(gpt.id)]),
            }]),
            users: BTreeMap::from([(user, BTreeSet::from([gpt.id]))]),
            retries: 2,
            ..ProjectModels::default()
        };
        let json = serde_json::to_value(&models).unwrap();
        let mut keys: Vec<&str> = json
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "aliases",
                "entries",
                "keys",
                "open",
                "provider_prices",
                "providers",
                "retries",
                "serve_replacement",
                "service_accounts",
                "unreadable",
                "users"
            ]
        );
        assert_eq!(json["aliases"][0]["name"], "fast");
        let mut older = json.clone();
        let back: ProjectModels = serde_json::from_value(json).unwrap();
        assert_eq!(back, models);
        assert!(matches!(
            back.catalogue.resolve("fast"),
            Ok(kaeso_core::catalogue::resolve::Resolved::Alias(a)) if a.route.primary() == Some(kaeso_core::id::CatalogueModelId::from_uuid(gpt.id))
        ));
        assert!(back.catalogue.resolve("newer").is_err());
        assert_eq!(
            back.catalogue.resolve_model("openai/gpt-4o").unwrap().0,
            &gpt
        );
        assert!(back.access(None, Some(user), None).allows(gpt.id));
        assert!(!back.access(None, None, None).allows(gpt.id));
        older.as_object_mut().unwrap().remove("open");
        older.as_object_mut().unwrap().remove("providers");
        older.as_object_mut().unwrap().remove("retries");
        let older: ProjectModels = serde_json::from_value(older).unwrap();
        assert!(
            older.open.is_empty()
                && older.providers == OrgProviders::default()
                && older.retries == 0,
            "a value cached before `open`, `providers` and `retries` reads back"
        );
    }

    #[test]
    fn a_key_or_service_account_the_cached_lists_do_not_know_may_use_no_model() {
        let gpt = entry("openai", "gpt-4o");
        let (restricted_user, restricted_key, open_key, open_account) = (
            Uuid::now_v7(),
            Uuid::now_v7(),
            Uuid::now_v7(),
            Uuid::now_v7(),
        );
        let models = ProjectModels {
            catalogue: Catalogue::new(vec![gpt.clone()], vec![]),
            users: BTreeMap::from([(restricted_user, BTreeSet::new())]),
            keys: BTreeMap::from([(restricted_key, BTreeSet::new())]),
            open: BTreeSet::from([open_key, open_account]),
            ..ProjectModels::default()
        };
        let (new_key, new_account, other_user) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
        assert!(
            !models
                .access(Some(restricted_key), Some(other_user), None)
                .allows(gpt.id)
        );
        assert!(
            !models
                .access(Some(open_key), Some(restricted_user), None)
                .allows(gpt.id)
        );
        assert!(
            models
                .access(Some(open_key), Some(other_user), None)
                .allows(gpt.id)
        );
        assert!(
            models
                .access(Some(open_key), None, Some(open_account))
                .allows(gpt.id)
        );
        assert!(
            !models
                .access(Some(new_key), Some(other_user), None)
                .allows(gpt.id),
            "a key created after the value was cached gets nothing"
        );
        assert!(
            !models
                .access(Some(open_key), None, Some(new_account))
                .allows(gpt.id)
        );
        assert!(models.knows(Some(open_key), Some(open_account)));
        assert!(models.knows(Some(restricted_key), None));
        assert!(!models.knows(Some(new_key), None));
        assert!(!models.knows(Some(open_key), Some(new_account)));
        assert!(models.knows(None, None));
    }
}
