use serde_json::Value;
use sqlx::PgExecutor;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::StoreError;

#[derive(Clone, Debug, PartialEq)]
pub struct SharedLink {
    pub id: Uuid,
    pub org_id: Uuid,
    pub project_id: Option<Uuid>,
    pub kind: String,
    pub member_id: Option<Uuid>,
    pub title: String,
    pub created_by: Uuid,
    pub created_at: OffsetDateTime,
    pub expires_at: Option<OffsetDateTime>,
    pub revoked_at: Option<OffsetDateTime>,
    pub live: bool,
    pub period_days: Option<i32>,
    pub from_day: Option<Date>,
    pub to_day: Option<Date>,
    pub snapshot: Option<Value>,
    pub metric: String,
    pub show_costs: bool,
    pub hide_members: bool,
    pub hide_keys: bool,
    pub hide_projects: bool,
    pub hide_organization: bool,
    pub audience: String,
    pub views: i64,
    pub last_opened_at: Option<OffsetDateTime>,
    /// All a snapshot's maker could see; `None` for live links and snapshots made before it was kept.
    pub kept: Option<Value>,
    /// The master key its token is sealed with; `None` for a link whose token isn't kept.
    pub token_key_id: Option<String>,
    /// The parts of its page it leaves out, as its breakdowns name them.
    pub leave_out: Vec<String>,
    /// Whether whoever made or last changed it was shown what its page has beyond sums: which
    /// project uses which model, and the days of each member and key. `false` for one from before.
    pub detailed: bool,
}

impl SharedLink {
    /// Whether nothing somebody chooses about a link differs; opening it and rotating keys are no choice.
    #[must_use]
    pub fn same_choices(&self, other: &SharedLink) -> bool {
        *self
            == SharedLink {
                views: self.views,
                last_opened_at: self.last_opened_at,
                token_key_id: self.token_key_id.clone(),
                ..other.clone()
            }
    }
}

/// A link's token: the hash that opens it and the token itself, as `kaeso_crypto::seal` makes it.
#[derive(Clone, Copy, Debug)]
pub struct Token<'a> {
    pub hash: &'a [u8],
    pub ciphertext: &'a [u8],
    pub nonce: &'a [u8],
    pub wrapped_key: &'a [u8],
    pub key_id: &'a str,
}

#[derive(Clone, Debug)]
pub struct SealedRow {
    pub id: Uuid,
    pub ciphertext: Vec<u8>,
    pub nonce: Vec<u8>,
    pub wrapped_key: Vec<u8>,
    pub key_id: String,
}

#[derive(Clone, Debug)]
pub struct NewLink<'a> {
    pub link: &'a SharedLink,
    pub token: Token<'a>,
}

pub async fn insert(db: impl PgExecutor<'_>, new: &NewLink<'_>) -> Result<(), StoreError> {
    let l = new.link;
    sqlx::query!(
        "INSERT INTO shared_links (id, org_id, project_id, kind, member_id, title, token_hash, \
         created_by, created_at, expires_at, live, period_days, from_day, to_day, snapshot, metric, \
         show_costs, hide_members, hide_keys, hide_projects, audience, hide_organization, kept, \
         token_ciphertext, token_nonce, token_wrapped_key, token_key_id, leave_out, detailed) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, \
         $20, $21, $22, $23, $24, $25, $26, $27, $28, $29)",
        l.id,
        l.org_id,
        l.project_id,
        l.kind,
        l.member_id,
        l.title,
        new.token.hash,
        l.created_by,
        l.created_at,
        l.expires_at,
        l.live,
        l.period_days,
        l.from_day,
        l.to_day,
        l.snapshot,
        l.metric,
        l.show_costs,
        l.hide_members,
        l.hide_keys,
        l.hide_projects,
        l.audience,
        l.hide_organization,
        l.kept,
        new.token.ciphertext,
        new.token.nonce,
        new.token.wrapped_key,
        new.token.key_id,
        &l.leave_out,
        l.detailed
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Writes what can change about a link; `false` when it was revoked meanwhile.
pub async fn update(db: impl PgExecutor<'_>, l: &SharedLink) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "UPDATE shared_links SET title = $3, expires_at = $4, live = $5, period_days = $6, \
         from_day = $7, to_day = $8, snapshot = $9, kept = $10, metric = $11, show_costs = $12, \
         hide_members = $13, hide_keys = $14, hide_projects = $15, hide_organization = $16, \
         audience = $17, leave_out = $18, detailed = $19 WHERE org_id = $1 AND id = $2 AND revoked_at IS NULL",
        l.org_id,
        l.id,
        l.title,
        l.expires_at,
        l.live,
        l.period_days,
        l.from_day,
        l.to_day,
        l.snapshot,
        l.kept,
        l.metric,
        l.show_costs,
        l.hide_members,
        l.hide_keys,
        l.hide_projects,
        l.hide_organization,
        l.audience,
        &l.leave_out,
        l.detailed
    )
    .execute(db)
    .await?
    .rows_affected()
        > 0)
}

/// Gives a link a new address; the old one stops at once. `false` when it was revoked meanwhile.
pub async fn set_token(
    db: impl PgExecutor<'_>,
    org: Uuid,
    id: Uuid,
    token: &Token<'_>,
    detailed: bool,
) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "UPDATE shared_links SET token_hash = $3, token_ciphertext = $4, token_nonce = $5, \
         token_wrapped_key = $6, token_key_id = $7, detailed = $8 \
         WHERE org_id = $1 AND id = $2 AND revoked_at IS NULL",
        org,
        id,
        token.hash,
        token.ciphertext,
        token.nonce,
        token.wrapped_key,
        token.key_id,
        detailed
    )
    .execute(db)
    .await?
    .rows_affected()
        > 0)
}

/// The sealed token of a link that still works; `None` for one from before it was kept.
pub async fn sealed(
    db: impl PgExecutor<'_>,
    org: Uuid,
    id: Uuid,
) -> Result<Option<SealedRow>, StoreError> {
    Ok(sqlx::query_as!(
        SealedRow,
        "SELECT id, token_ciphertext AS \"ciphertext!\", token_nonce AS \"nonce!\", \
         token_wrapped_key AS \"wrapped_key!\", token_key_id AS \"key_id!\" FROM shared_links \
         WHERE org_id = $1 AND id = $2 AND revoked_at IS NULL AND token_key_id IS NOT NULL",
        org,
        id
    )
    .fetch_optional(db)
    .await?)
}

pub async fn all_sealed(db: impl PgExecutor<'_>) -> Result<Vec<SealedRow>, StoreError> {
    Ok(sqlx::query_as!(
        SealedRow,
        "SELECT id, token_ciphertext AS \"ciphertext!\", token_nonce AS \"nonce!\", \
         token_wrapped_key AS \"wrapped_key!\", token_key_id AS \"key_id!\" FROM shared_links \
         WHERE token_key_id IS NOT NULL ORDER BY id"
    )
    .fetch_all(db)
    .await?)
}

pub async fn set_wrapped_key(
    db: impl PgExecutor<'_>,
    id: Uuid,
    old: &[u8],
    wrapped_key: &[u8],
    key_id: &str,
) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "UPDATE shared_links SET token_wrapped_key = $3, token_key_id = $4 \
         WHERE id = $1 AND token_wrapped_key = $2",
        id,
        old,
        wrapped_key,
        key_id
    )
    .execute(db)
    .await?
    .rows_affected()
        > 0)
}

/// The link a token opens, without `kept`: its page shows only what `snapshot` holds.
pub async fn by_token(
    db: impl PgExecutor<'_>,
    token_hash: &[u8],
) -> Result<Option<SharedLink>, StoreError> {
    Ok(sqlx::query_as!(
        SharedLink,
        "SELECT id, org_id, project_id, kind, member_id, title, created_by, created_at, expires_at, \
         revoked_at, live, period_days, from_day, to_day, snapshot, metric, show_costs, hide_members, \
         hide_keys, hide_projects, hide_organization, audience, views, last_opened_at, \
         NULL::jsonb AS kept, \
         token_key_id, leave_out, detailed \
         FROM shared_links WHERE token_hash = $1",
        token_hash
    )
    .fetch_optional(db)
    .await?)
}

pub async fn get(
    db: impl PgExecutor<'_>,
    org: Uuid,
    id: Uuid,
) -> Result<Option<SharedLink>, StoreError> {
    Ok(sqlx::query_as!(
        SharedLink,
        "SELECT id, org_id, project_id, kind, member_id, title, created_by, created_at, expires_at, \
         revoked_at, live, period_days, from_day, to_day, snapshot, metric, show_costs, hide_members, \
         hide_keys, hide_projects, hide_organization, audience, views, last_opened_at, kept, \
         token_key_id, leave_out, detailed \
         FROM shared_links WHERE org_id = $1 AND id = $2",
        org,
        id
    )
    .fetch_optional(db)
    .await?)
}

/// A link that isn't revoked, held until the transaction ends.
pub async fn locked(
    db: impl PgExecutor<'_>,
    org: Uuid,
    id: Uuid,
) -> Result<Option<SharedLink>, StoreError> {
    Ok(sqlx::query_as!(
        SharedLink,
        "SELECT id, org_id, project_id, kind, member_id, title, created_by, created_at, expires_at, \
         revoked_at, live, period_days, from_day, to_day, snapshot, metric, show_costs, hide_members, \
         hide_keys, hide_projects, hide_organization, audience, views, last_opened_at, kept, \
         token_key_id, leave_out, detailed \
         FROM shared_links WHERE org_id = $1 AND id = $2 AND revoked_at IS NULL FOR UPDATE",
        org,
        id
    )
    .fetch_optional(db)
    .await?)
}

/// Forgets the addresses of revoked links that a gateway from before it kept them left behind.
pub async fn forget_revoked(db: impl PgExecutor<'_>) -> Result<u64, StoreError> {
    Ok(sqlx::query!(
        "UPDATE shared_links SET token_ciphertext = NULL, token_nonce = NULL, \
         token_wrapped_key = NULL, token_key_id = NULL \
         WHERE revoked_at IS NOT NULL AND token_key_id IS NOT NULL"
    )
    .execute(db)
    .await?
    .rows_affected())
}

/// The links of an organization that still work, newest first; only `creator`'s when given. Without
/// their numbers, of which each can hold megabytes.
pub async fn list(
    db: impl PgExecutor<'_>,
    org: Uuid,
    creator: Option<Uuid>,
    now: OffsetDateTime,
) -> Result<Vec<SharedLink>, StoreError> {
    Ok(sqlx::query_as!(
        SharedLink,
        "SELECT id, org_id, project_id, kind, member_id, title, created_by, created_at, expires_at, \
         revoked_at, live, period_days, from_day, to_day, NULL::jsonb AS snapshot, metric, show_costs, hide_members, \
         hide_keys, hide_projects, hide_organization, audience, views, last_opened_at, \
         NULL::jsonb AS kept, \
         token_key_id, leave_out, detailed \
         FROM shared_links WHERE org_id = $1 AND ($2::uuid IS NULL OR created_by = $2) \
         AND revoked_at IS NULL AND (expires_at IS NULL OR expires_at > $3) \
         ORDER BY created_at DESC, id DESC",
        org,
        creator,
        now
    )
    .fetch_all(db)
    .await?)
}

pub async fn revoke(
    db: impl PgExecutor<'_>,
    id: Uuid,
    by: Option<Uuid>,
    at: OffsetDateTime,
) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "UPDATE shared_links SET revoked_at = $3, revoked_by = $2, token_ciphertext = NULL, \
         token_nonce = NULL, token_wrapped_key = NULL, token_key_id = NULL \
         WHERE id = $1 AND revoked_at IS NULL",
        id,
        by,
        at
    )
    .execute(db)
    .await?
    .rows_affected()
        > 0)
}

pub async fn opened(
    db: impl PgExecutor<'_>,
    id: Uuid,
    at: OffsetDateTime,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE shared_links SET views = views + 1, last_opened_at = $2 WHERE id = $1",
        id,
        at
    )
    .execute(db)
    .await?;
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Policy {
    pub allow: String,
    pub max_days: Option<i32>,
}

pub async fn policy(db: impl PgExecutor<'_>, org: Uuid) -> Result<Policy, StoreError> {
    Ok(sqlx::query_as!(
        Policy,
        "SELECT shared_links AS allow, shared_link_max_days AS max_days FROM organizations WHERE id = $1",
        org
    )
    .fetch_optional(db)
    .await?
    .unwrap_or(Policy {
        allow: "off".into(),
        max_days: Some(1),
    }))
}

pub async fn set_policy(
    db: impl PgExecutor<'_>,
    org: Uuid,
    policy: &Policy,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE organizations SET shared_links = $2, shared_link_max_days = $3 WHERE id = $1",
        org,
        policy.allow,
        policy.max_days
    )
    .execute(db)
    .await?;
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstanceSwitches {
    pub shared_links: bool,
    pub share_mark: bool,
}

pub async fn instance(db: impl PgExecutor<'_>) -> Result<InstanceSwitches, StoreError> {
    Ok(sqlx::query_as!(
        InstanceSwitches,
        "SELECT shared_links, share_mark FROM instance_settings"
    )
    .fetch_optional(db)
    .await?
    .unwrap_or(InstanceSwitches {
        shared_links: true,
        share_mark: true,
    }))
}

pub async fn set_instance(
    db: impl PgExecutor<'_>,
    switches: InstanceSwitches,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE instance_settings SET shared_links = $1, share_mark = $2, updated_at = now()",
        switches.shared_links,
        switches.share_mark
    )
    .execute(db)
    .await?;
    Ok(())
}

/// The names a shared link shows. An identity provider can send an address as a person's name: it is
/// left out, for a link never shows one.
pub async fn user_names(
    db: impl PgExecutor<'_>,
    ids: &[Uuid],
) -> Result<Vec<(Uuid, String)>, StoreError> {
    Ok(sqlx::query!(
        "SELECT id, name AS \"name!\" FROM users WHERE id = ANY($1) \
         AND name <> '' AND strpos(name, '@') = 0",
        ids
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| (r.id, r.name))
    .collect())
}

pub async fn key_names(
    db: impl PgExecutor<'_>,
    ids: &[Uuid],
) -> Result<Vec<(Uuid, String)>, StoreError> {
    Ok(
        sqlx::query!("SELECT id, name FROM api_keys WHERE id = ANY($1)", ids)
            .fetch_all(db)
            .await?
            .into_iter()
            .map(|r| (r.id, r.name))
            .collect(),
    )
}

pub async fn source_names(
    db: impl PgExecutor<'_>,
    ids: &[Uuid],
) -> Result<Vec<(Uuid, String)>, StoreError> {
    Ok(
        sqlx::query!("SELECT id, name FROM sources WHERE id = ANY($1)", ids)
            .fetch_all(db)
            .await?
            .into_iter()
            .map(|r| (r.id, r.name))
            .collect(),
    )
}

pub async fn service_account_names(
    db: impl PgExecutor<'_>,
    ids: &[Uuid],
) -> Result<Vec<(Uuid, String)>, StoreError> {
    Ok(sqlx::query!(
        "SELECT id, name FROM service_accounts WHERE id = ANY($1)",
        ids
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| (r.id, r.name))
    .collect())
}

/// Every project of an organization with its name, the oldest first, archived ones too.
pub async fn project_names(
    db: impl PgExecutor<'_>,
    org: Uuid,
) -> Result<Vec<(Uuid, String)>, StoreError> {
    Ok(sqlx::query!(
        "SELECT id, name FROM projects WHERE org_id = $1 ORDER BY created_at, id",
        org
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| (r.id, r.name))
    .collect())
}

pub async fn model_names(
    db: impl PgExecutor<'_>,
    ids: &[Uuid],
) -> Result<Vec<(Uuid, String)>, StoreError> {
    Ok(sqlx::query!(
        "SELECT id, provider || '/' || model_id AS \"name!\" FROM catalogue_models WHERE id = ANY($1)",
        ids
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| (r.id, r.name))
    .collect())
}
