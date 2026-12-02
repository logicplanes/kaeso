use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::StoreError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub org_id: Uuid,
    pub sso_url: String,
    pub certificates: Vec<String>,
    pub metadata_url: Option<String>,
    pub metadata_read_at: Option<OffsetDateTime>,
    pub metadata_checked_at: Option<OffsetDateTime>,
    pub name_id_format: String,
    pub email_attribute: Option<String>,
    pub name_attribute: Option<String>,
    pub groups_attribute: Option<String>,
    pub idp_initiated: bool,
}

pub async fn get(db: impl PgExecutor<'_>, org_id: Uuid) -> Result<Option<Settings>, StoreError> {
    Ok(sqlx::query_as!(
        Settings,
        "SELECT org_id, sso_url, certificates, metadata_url, metadata_read_at, metadata_checked_at, \
         name_id_format, email_attribute, name_attribute, groups_attribute, idp_initiated \
         FROM org_saml WHERE org_id = $1",
        org_id
    )
    .fetch_optional(db)
    .await?)
}

pub async fn upsert(db: impl PgExecutor<'_>, s: &Settings) -> Result<(), StoreError> {
    sqlx::query!(
        "INSERT INTO org_saml (org_id, sso_url, certificates, metadata_url, metadata_read_at, \
         metadata_checked_at, name_id_format, email_attribute, name_attribute, groups_attribute, \
         idp_initiated) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) ON CONFLICT (org_id) DO UPDATE SET \
         sso_url = $2, certificates = $3, metadata_url = $4, metadata_read_at = $5, \
         metadata_checked_at = $6, name_id_format = $7, email_attribute = $8, \
         name_attribute = $9, groups_attribute = $10, idp_initiated = $11",
        s.org_id,
        s.sso_url,
        &s.certificates,
        s.metadata_url,
        s.metadata_read_at,
        s.metadata_checked_at,
        s.name_id_format,
        s.email_attribute,
        s.name_attribute,
        s.groups_attribute,
        s.idp_initiated
    )
    .execute(db)
    .await?;
    Ok(())
}

/// The SAML connections whose metadata address was last checked before `before`.
pub async fn checked_before(
    db: impl PgExecutor<'_>,
    before: OffsetDateTime,
) -> Result<Vec<Uuid>, StoreError> {
    Ok(sqlx::query_scalar!(
        "SELECT s.org_id FROM org_saml s JOIN org_oidc c ON c.org_id = s.org_id \
         WHERE c.protocol = 'saml' AND s.metadata_url IS NOT NULL AND s.metadata_checked_at < $1 \
         ORDER BY s.metadata_checked_at",
        before
    )
    .fetch_all(db)
    .await?)
}

/// Locks the settings row for a metadata refresh, so an admin's save waits or wins.
pub async fn lock(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
) -> Result<Option<Settings>, StoreError> {
    Ok(sqlx::query_as!(
        Settings,
        "SELECT org_id, sso_url, certificates, metadata_url, metadata_read_at, metadata_checked_at, \
         name_id_format, email_attribute, name_attribute, groups_attribute, idp_initiated \
         FROM org_saml WHERE org_id = $1 FOR UPDATE",
        org_id
    )
    .fetch_optional(db)
    .await?)
}

pub async fn record_read(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    sso_url: &str,
    certificates: &[String],
    at: OffsetDateTime,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE org_saml SET sso_url = $2, certificates = $3, metadata_read_at = $4, \
         metadata_checked_at = $4 WHERE org_id = $1",
        org_id,
        sso_url,
        certificates,
        at
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Records a read that failed or wasn't applied, so the next one waits its turn.
pub async fn record_check(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    at: OffsetDateTime,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE org_saml SET metadata_checked_at = $2 WHERE org_id = $1 AND metadata_url IS NOT NULL",
        org_id,
        at
    )
    .execute(db)
    .await?;
    Ok(())
}
