use std::collections::BTreeMap;

use kaeso_core::provider::ProviderId;
use kaeso_core::providers::{
    CustomAuth, CustomProvider, DecisionsApi, Draft, MediaApi, MoreFormat,
};
use kaeso_core::servers::ServerKind;
use kaeso_kpp::DialectId;
use sqlx::{PgConnection, PgExecutor};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::StoreError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomProviderRow {
    pub id: Uuid,
    pub org_id: Uuid,
    pub provider: String,
    pub name: String,
    pub base_url: String,
    pub auth: String,
    pub generation: String,
    pub embeddings: Option<String>,
    pub count_tokens: Option<String>,
    pub more_formats: serde_json::Value,
    pub server: Option<String>,
    pub media: Vec<String>,
    pub decisions: Option<serde_json::Value>,
    pub created_by_kind: String,
    pub created_by_id: Option<Uuid>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub revision: i64,
}

fn corrupt(row: &CustomProviderRow, what: &str) -> StoreError {
    StoreError::Corrupt(format!("{what} of custom provider {}", row.id))
}

fn dialect(row: &CustomProviderRow, text: &str) -> Result<DialectId, StoreError> {
    text.parse().map_err(|_| corrupt(row, "a dialect"))
}

impl CustomProviderRow {
    pub fn custom_provider(&self) -> Result<CustomProvider, StoreError> {
        let draft = Draft {
            uuid: self.id,
            id: ProviderId::parse(&self.provider).map_err(|_| corrupt(self, "the id"))?,
            name: self.name.clone(),
            base_url: self.base_url.clone(),
            auth: CustomAuth::parse(&self.auth).ok_or_else(|| corrupt(self, "the auth style"))?,
            generation: dialect(self, &self.generation)?,
            embeddings: self
                .embeddings
                .as_deref()
                .map(|d| dialect(self, d))
                .transpose()?,
            count_tokens: self
                .count_tokens
                .as_deref()
                .map(|d| dialect(self, d))
                .transpose()?,
            more_formats: kaeso_core::stored::read::<Vec<MoreFormat>>(self.more_formats.clone())
                .map_err(|_| corrupt(self, "the further formats"))?,
            server: self
                .server
                .as_deref()
                .map(|s| ServerKind::parse(s).ok_or_else(|| corrupt(self, "the server")))
                .transpose()?,
            media: self
                .media
                .iter()
                .map(|m| MediaApi::parse(m).ok_or_else(|| corrupt(self, "a media API")))
                .collect::<Result<_, _>>()?,
            decisions: self
                .decisions
                .clone()
                .map(kaeso_core::stored::read::<DecisionsApi>)
                .transpose()
                .map_err(|_| corrupt(self, "the decisions API"))?,
        };
        CustomProvider::new(draft).map_err(|p| corrupt(self, &format!("{p:?}")))
    }
}

#[derive(Clone, Debug)]
pub struct Fields<'a> {
    pub name: &'a str,
    pub base_url: &'a str,
    pub auth: &'a str,
    pub generation: &'a str,
    pub embeddings: Option<&'a str>,
    pub count_tokens: Option<&'a str>,
    pub more_formats: serde_json::Value,
    pub server: Option<&'a str>,
    pub media: Vec<String>,
    pub decisions: Option<serde_json::Value>,
}

impl<'a> Fields<'a> {
    pub fn of(p: &'a CustomProvider) -> Fields<'a> {
        Fields {
            name: p.name(),
            base_url: p.base_url().as_str(),
            auth: p.auth().as_str(),
            generation: p.generation().as_str(),
            embeddings: p.embeddings().map(DialectId::as_str),
            count_tokens: p.count_tokens().map(DialectId::as_str),
            more_formats: serde_json::json!(p.more_formats()),
            server: p.server().map(ServerKind::as_str),
            media: p.media().iter().map(|m| m.as_str().to_owned()).collect(),
            decisions: p.decisions().and_then(|d| serde_json::to_value(d).ok()),
        }
    }
}

pub async fn list(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
) -> Result<Vec<CustomProviderRow>, StoreError> {
    Ok(sqlx::query_as!(
        CustomProviderRow,
        "SELECT id, org_id, provider, name, base_url, auth, generation, embeddings, count_tokens, \
         more_formats, server, media, decisions, created_by_kind, created_by_id, created_at, updated_at, revision \
         FROM custom_providers WHERE org_id = $1 ORDER BY provider",
        org_id
    )
    .fetch_all(db)
    .await?)
}

pub async fn of_project(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
) -> Result<Vec<CustomProviderRow>, StoreError> {
    Ok(sqlx::query_as!(
        CustomProviderRow,
        "SELECT c.id, c.org_id, c.provider, c.name, c.base_url, c.auth, c.generation, c.embeddings, \
         c.count_tokens, c.more_formats, c.server, c.media, c.decisions, c.created_by_kind, c.created_by_id, c.created_at, c.updated_at, c.revision \
         FROM custom_providers c JOIN projects p ON p.org_id = c.org_id \
         WHERE p.id = $1 ORDER BY c.provider",
        project_id
    )
    .fetch_all(db)
    .await?)
}

pub async fn get(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    provider: &str,
) -> Result<Option<CustomProviderRow>, StoreError> {
    Ok(sqlx::query_as!(
        CustomProviderRow,
        "SELECT id, org_id, provider, name, base_url, auth, generation, embeddings, count_tokens, \
         more_formats, server, media, decisions, created_by_kind, created_by_id, created_at, updated_at, revision \
         FROM custom_providers WHERE org_id = $1 AND provider = $2",
        org_id,
        provider
    )
    .fetch_optional(db)
    .await?)
}

pub async fn get_for_update(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    provider: &str,
) -> Result<Option<CustomProviderRow>, StoreError> {
    Ok(sqlx::query_as!(
        CustomProviderRow,
        "SELECT id, org_id, provider, name, base_url, auth, generation, embeddings, count_tokens, \
         more_formats, server, media, decisions, created_by_kind, created_by_id, created_at, updated_at, revision \
         FROM custom_providers WHERE org_id = $1 AND provider = $2 FOR UPDATE",
        org_id,
        provider
    )
    .fetch_optional(db)
    .await?)
}

pub struct NewCustomProvider<'a> {
    pub id: Uuid,
    pub org_id: Uuid,
    pub provider: &'a str,
    pub fields: Fields<'a>,
    pub created_by_kind: &'a str,
    pub created_by_id: Option<Uuid>,
}

pub async fn insert(
    db: impl PgExecutor<'_>,
    p: &NewCustomProvider<'_>,
) -> Result<bool, StoreError> {
    let f = &p.fields;
    let r = sqlx::query!(
        "INSERT INTO custom_providers (id, org_id, provider, name, base_url, auth, generation, embeddings, \
         count_tokens, more_formats, server, media, decisions, created_by_kind, created_by_id) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15) \
         ON CONFLICT (org_id, provider) DO NOTHING",
        p.id,
        p.org_id,
        p.provider,
        f.name,
        f.base_url,
        f.auth,
        f.generation,
        f.embeddings,
        f.count_tokens,
        f.more_formats,
        f.server,
        &f.media,
        f.decisions,
        p.created_by_kind,
        p.created_by_id
    )
    .execute(db)
    .await?;
    Ok(r.rows_affected() == 1)
}

pub async fn update(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    provider: &str,
    f: &Fields<'_>,
) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "UPDATE custom_providers SET name = $3, base_url = $4, auth = $5, generation = $6, embeddings = $7, \
         count_tokens = $8, more_formats = $9, server = $10, media = $11, decisions = $12, \
         revision = revision + 1, updated_at = now() WHERE org_id = $1 AND provider = $2",
        org_id,
        provider,
        f.name,
        f.base_url,
        f.auth,
        f.generation,
        f.embeddings,
        f.count_tokens,
        f.more_formats,
        f.server,
        &f.media,
        f.decisions
    )
    .execute(db)
    .await?
    .rows_affected()
        == 1)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Removed {
    pub credentials: u64,
    pub models: u64,
    pub projects: Vec<Uuid>,
    /// Whether one of the organization's own limits named the provider.
    pub org_limits: bool,
}

pub async fn delete(
    db: &mut PgConnection,
    org_id: Uuid,
    provider: &str,
) -> Result<Option<Removed>, StoreError> {
    // The provider and its models leave limit scopes: the organization's limits lock and each
    // project's come first, in the order a limit change takes them, and in one order across
    // projects.
    crate::pg::limits::lock_org(&mut *db, org_id).await?;
    let limited = sqlx::query_scalar!(
        "SELECT DISTINCT project_id AS \"project_id!\" FROM limits WHERE org_id = $1 AND project_id IS NOT NULL \
         ORDER BY project_id",
        org_id
    )
    .fetch_all(&mut *db)
    .await?;
    for project in limited {
        crate::pg::limits::lock_project(&mut *db, project).await?;
    }
    let gone = sqlx::query!(
        "DELETE FROM custom_providers WHERE org_id = $1 AND provider = $2",
        org_id,
        provider
    )
    .execute(&mut *db)
    .await?
    .rows_affected();
    if gone == 0 {
        return Ok(None);
    }
    let credentials = sqlx::query!(
        "DELETE FROM provider_credentials WHERE org_id = $1 AND provider = $2",
        org_id,
        provider
    )
    .execute(&mut *db)
    .await?
    .rows_affected();
    let removed = sqlx::query!(
        "DELETE FROM catalogue_models WHERE org_id = $1 AND provider = $2 RETURNING id, project_id",
        org_id,
        provider
    )
    .fetch_all(&mut *db)
    .await?;
    let ids: Vec<Uuid> = removed.iter().map(|r| r.id).collect();
    let mut projects: Vec<Uuid> = removed.into_iter().map(|r| r.project_id).collect();
    super::catalogue::forget_in_group_lists(&mut *db, &projects, &ids).await?;
    let models = u64::try_from(projects.len()).unwrap_or(u64::MAX);
    let forgotten = crate::pg::limits::forget_provider(&mut *db, org_id, provider).await?;
    projects.extend(forgotten.projects);
    projects.sort_unstable();
    projects.dedup();
    Ok(Some(Removed {
        credentials,
        models,
        projects,
        org_limits: forgotten.org,
    }))
}

/// Sends the provider's models that name `from` as their own format in `to` from now on, in every
/// project. The projects, one for each model.
pub async fn move_models(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    provider: &str,
    from: DialectId,
    to: DialectId,
) -> Result<Vec<Uuid>, StoreError> {
    Ok(sqlx::query_scalar!(
        "UPDATE catalogue_models SET overrides = jsonb_set(overrides, '{egress_dialect}', to_jsonb($4::text)), \
         availability = NULL, availability_checked_at = NULL, revision = revision + 1, updated_at = now() \
         WHERE org_id = $1 AND provider = $2 AND overrides ->> 'egress_dialect' = $3 RETURNING project_id",
        org_id,
        provider,
        from.as_str(),
        to.as_str()
    )
    .fetch_all(db)
    .await?)
}

/// How many models of the provider name `format` as their own, and the first of them by id.
pub async fn sent_in(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    provider: &str,
    format: DialectId,
) -> Result<(i64, Option<String>), StoreError> {
    let r = sqlx::query!(
        "SELECT count(*) AS \"models!\", min(model_id) AS first FROM catalogue_models \
         WHERE org_id = $1 AND provider = $2 AND overrides ->> 'egress_dialect' = $3",
        org_id,
        provider,
        format.as_str()
    )
    .fetch_one(db)
    .await?;
    Ok((r.models, r.first))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InUse {
    pub keys: i64,
    pub models: i64,
    pub projects: i64,
}

pub async fn in_use(
    db: &mut PgConnection,
    org_id: Uuid,
) -> Result<BTreeMap<String, InUse>, StoreError> {
    let mut out: BTreeMap<String, InUse> = BTreeMap::new();
    let keys = sqlx::query!(
        "SELECT c.provider, count(k.id) AS \"keys!\" FROM custom_providers c \
         JOIN provider_credentials k ON k.org_id = c.org_id AND k.provider = c.provider \
         WHERE c.org_id = $1 GROUP BY c.provider",
        org_id
    )
    .fetch_all(&mut *db)
    .await?;
    for r in keys {
        out.entry(r.provider).or_default().keys = r.keys;
    }
    let models = sqlx::query!(
        "SELECT c.provider, count(m.id) AS \"models!\", count(DISTINCT m.project_id) AS \"projects!\" \
         FROM custom_providers c JOIN catalogue_models m ON m.org_id = c.org_id AND m.provider = c.provider \
         WHERE c.org_id = $1 GROUP BY c.provider",
        org_id
    )
    .fetch_all(&mut *db)
    .await?;
    for r in models {
        let u = out.entry(r.provider).or_default();
        u.models = r.models;
        u.projects = r.projects;
    }
    Ok(out)
}

pub async fn org_projects(db: impl PgExecutor<'_>, org_id: Uuid) -> Result<Vec<Uuid>, StoreError> {
    Ok(
        sqlx::query_scalar!("SELECT id FROM projects WHERE org_id = $1", org_id)
            .fetch_all(db)
            .await?,
    )
}
