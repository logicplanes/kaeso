use ipnet::IpNet;
use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use super::keys::KeyAuth;
use crate::StoreError;

#[derive(Debug)]
pub struct Entry {
    pub id: Uuid,
    pub name: String,
    pub issuer: String,
    pub audience: String,
    pub clients: Vec<String>,
    pub allowed_networks: Vec<IpNet>,
    pub enabled: bool,
    pub archived_at: Option<OffsetDateTime>,
    pub last_used_at: Option<OffsetDateTime>,
}

pub async fn list(db: impl PgExecutor<'_>, project: Uuid) -> Result<Vec<Entry>, StoreError> {
    Ok(sqlx::query_as!(
        Entry,
        "SELECT id, name, oidc_issuer AS \"issuer!\", oidc_audience AS \"audience!\", oidc_clients AS clients, allowed_networks, \
         disabled_at IS NULL AS \"enabled!\", archived_at, last_used_at FROM api_keys \
         WHERE project_id = $1 AND oidc_audience IS NOT NULL \
         ORDER BY name, id",
        project
    )
    .fetch_all(db)
    .await?)
}

pub async fn ids(db: impl PgExecutor<'_>, project: Uuid) -> Result<Vec<Uuid>, StoreError> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM api_keys WHERE project_id = $1 AND oidc_audience IS NOT NULL",
        project
    )
    .fetch_all(db)
    .await?)
}

pub async fn lock(
    db: impl PgExecutor<'_>,
    project: Uuid,
    id: Uuid,
) -> Result<Option<Entry>, StoreError> {
    Ok(sqlx::query_as!(
        Entry,
        "SELECT id, name, oidc_issuer AS \"issuer!\", oidc_audience AS \"audience!\", oidc_clients AS clients, allowed_networks, \
         disabled_at IS NULL AS \"enabled!\", archived_at, last_used_at FROM api_keys \
         WHERE project_id = $1 AND id = $2 AND oidc_audience IS NOT NULL AND archived_at IS NULL \
         FOR NO KEY UPDATE",
        project,
        id
    )
    .fetch_optional(db)
    .await?)
}

pub struct NewEntry<'a> {
    pub org: Uuid,
    pub project: Uuid,
    pub actor: Uuid,
    pub entry: &'a Entry,
}

pub async fn insert(db: impl PgExecutor<'_>, new: NewEntry<'_>) -> Result<(), StoreError> {
    let e = new.entry;
    sqlx::query!(
        "INSERT INTO api_keys (id, org_id, project_id, name, secret_hash, secret_prefix, secret_last4, \
         inference, platform, created_by_kind, created_by_id, oidc_issuer, oidc_audience, disabled_at, disabled_reason, oidc_clients, allowed_networks) \
         VALUES ($1, $2, $3, $4, uuid_send($1), '', '', true, false, 'user', $5, $6, $7, \
         CASE WHEN NOT $8 THEN now() END, CASE WHEN NOT $8 THEN 'manual' END, $9, $10)",
        e.id,
        new.org,
        new.project,
        e.name,
        new.actor,
        e.issuer,
        e.audience,
        e.enabled,
        &e.clients,
        &e.allowed_networks
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn update(
    db: impl PgExecutor<'_>,
    project: Uuid,
    e: &Entry,
    archive: bool,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE api_keys SET name = $3, oidc_audience = $4, \
         disabled_at = CASE WHEN NOT $5 THEN COALESCE(disabled_at, now()) END, \
         disabled_reason = CASE WHEN NOT $5 THEN 'manual' END, \
         archived_at = CASE WHEN $6 THEN now() END, oidc_clients = $7, allowed_networks = $8, updated_at = now() \
         WHERE project_id = $1 AND id = $2 AND oidc_audience IS NOT NULL AND archived_at IS NULL",
        project,
        e.id,
        e.name,
        e.audience,
        e.enabled,
        archive,
        &e.clients,
        &e.allowed_networks
    )
    .execute(db)
    .await?;
    Ok(())
}

pub struct Candidate {
    pub id: Uuid,
    /// The client apps the entry accepts tokens of; empty for any app.
    pub clients: Vec<String>,
}

/// The entries a token may use.
pub enum Found {
    None,
    One(Candidate),
    /// More than one project takes it, and the request named none.
    Several,
}

/// The enabled entry of `project` that trusts this issuer and one of these audiences, while the
/// organization's OIDC connection still has that issuer.
pub async fn candidate(
    db: impl PgExecutor<'_>,
    project: Uuid,
    issuer: &str,
    audiences: &[String],
) -> Result<Found, StoreError> {
    let found = sqlx::query_as!(
        Candidate,
        "SELECT k.id, k.oidc_clients AS clients FROM api_keys k JOIN org_oidc c ON c.org_id = k.org_id \
         JOIN organizations o ON o.id = k.org_id JOIN projects p ON p.id = k.project_id \
         WHERE k.project_id = $1 AND k.oidc_issuer = $2 AND k.oidc_audience = ANY($3) \
         AND k.disabled_at IS NULL AND k.archived_at IS NULL AND p.archived_at IS NULL \
         AND o.state = 'active' AND c.protocol = 'oidc' AND c.issuer = k.oidc_issuer LIMIT 1",
        project,
        issuer,
        audiences
    )
    .fetch_optional(db)
    .await?;
    Ok(found.map_or(Found::None, Found::One))
}

/// The entry a token that names no project may use: the one, among the organizations where its
/// subject signs in through that issuer, that trusts the issuer for one of its audiences.
pub async fn inferred(
    db: impl PgExecutor<'_>,
    issuer: &str,
    subject: &str,
    audiences: &[String],
) -> Result<Found, StoreError> {
    let mut rows = sqlx::query_as!(
        Candidate,
        "SELECT k.id, k.oidc_clients AS clients FROM api_keys k JOIN org_oidc c ON c.org_id = k.org_id \
         JOIN organizations o ON o.id = k.org_id JOIN projects p ON p.id = k.project_id \
         JOIN sso_identities i ON i.org_id = k.org_id AND i.issuer = c.issuer AND i.subject = $2 \
         WHERE k.oidc_issuer = $1 AND k.oidc_audience = ANY($3) \
         AND k.disabled_at IS NULL AND k.archived_at IS NULL AND p.archived_at IS NULL \
         AND o.state = 'active' AND c.protocol = 'oidc' AND c.issuer = k.oidc_issuer LIMIT 2",
        issuer,
        subject,
        audiences
    )
    .fetch_all(db)
    .await?;
    Ok(match (rows.pop(), rows.is_empty()) {
        (None, _) => Found::None,
        (Some(one), true) => Found::One(one),
        (Some(_), false) => Found::Several,
    })
}

/// The caller behind a verified token: the account linked to `(issuer, subject)` through SSO, with
/// its organization grant and, when it has one, its project grant. Rights decide the rest, as they
/// do for the member's own keys, so an org role that reaches every project counts too.
pub async fn member(
    db: impl PgExecutor<'_>,
    id: Uuid,
    issuer: &str,
    subject: &str,
    audiences: &[String],
) -> Result<Option<KeyAuth>, StoreError> {
    Ok(sqlx::query_as!(
        KeyAuth,
        "SELECT k.id, k.secret_hash, k.org_id, o.state AS org_state, k.project_id, p.archived_at AS project_archived_at, \
         u.id AS \"user_id?\", u.state AS \"user_state?\", k.service_account_id, NULL::timestamptz AS service_account_archived_at, \
         k.inference, k.platform, k.tools, k.expires_at, k.disabled_at, k.archived_at, k.last_used_at, \
         om.preset AS \"org_preset?\", om.rights_added AS org_rights_added, om.rights_removed AS org_rights_removed, \
         om.role_id AS \"org_role_id?\", orr.rights AS \"org_role_rights?\", orr.project_rights AS \"org_role_project_rights?\", \
         pm.preset AS \"project_preset?\", pm.role_id AS \"project_role_id?\", prr.rights AS \"project_role_rights?\", \
         COALESCE(pm.rights_added, '{}') AS \"project_rights_added!\", COALESCE(pm.rights_removed, '{}') AS \"project_rights_removed!\", \
         om.group_presets AS org_group_presets, om.group_rights AS org_group_rights, \
         om.group_project_rights AS org_group_project_rights, \
         COALESCE(pm.group_presets, '{}') AS \"project_group_presets!\", COALESCE(pm.group_rights, '{}') AS \"project_group_rights!\", \
         o.allowed_networks AS org_allowed_networks, p.allowed_networks AS project_allowed_networks, k.allowed_networks \
         FROM api_keys k JOIN organizations o ON o.id = k.org_id JOIN projects p ON p.id = k.project_id \
         JOIN org_oidc c ON c.org_id = k.org_id \
         JOIN sso_identities i ON i.org_id = k.org_id AND i.issuer = c.issuer AND i.subject = $3 \
         JOIN users u ON u.id = i.user_id \
         JOIN org_memberships om ON om.org_id = k.org_id AND om.user_id = u.id \
         LEFT JOIN project_memberships pm ON pm.project_id = k.project_id AND pm.user_id = u.id \
         LEFT JOIN org_roles orr ON orr.id = om.role_id LEFT JOIN org_roles prr ON prr.id = pm.role_id \
         WHERE k.id = $1 AND k.oidc_issuer = $2 AND k.oidc_audience = ANY($4) AND c.protocol = 'oidc' \
         AND c.issuer = k.oidc_issuer AND u.state = 'active' \
         AND o.state = 'active' AND k.disabled_at IS NULL AND k.archived_at IS NULL AND p.archived_at IS NULL",
        id,
        issuer,
        subject,
        audiences
    )
    .fetch_optional(db)
    .await?)
}
