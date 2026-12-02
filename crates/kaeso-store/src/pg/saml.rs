use sqlx::PgExecutor;
use uuid::Uuid;

use crate::StoreError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub org_id: Uuid,
    pub sso_url: String,
    pub certificates: Vec<String>,
    pub metadata_url: Option<String>,
    pub name_id_format: String,
    pub email_attribute: Option<String>,
    pub name_attribute: Option<String>,
    pub groups_attribute: Option<String>,
    pub idp_initiated: bool,
}

pub async fn get(db: impl PgExecutor<'_>, org_id: Uuid) -> Result<Option<Settings>, StoreError> {
    Ok(sqlx::query_as!(
        Settings,
        "SELECT org_id, sso_url, certificates, metadata_url, name_id_format, email_attribute, \
         name_attribute, groups_attribute, idp_initiated FROM org_saml WHERE org_id = $1",
        org_id
    )
    .fetch_optional(db)
    .await?)
}

pub async fn upsert(db: impl PgExecutor<'_>, s: &Settings) -> Result<(), StoreError> {
    sqlx::query!(
        "INSERT INTO org_saml (org_id, sso_url, certificates, metadata_url, name_id_format, \
         email_attribute, name_attribute, groups_attribute, idp_initiated) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) ON CONFLICT (org_id) DO UPDATE SET \
         sso_url = $2, certificates = $3, metadata_url = $4, name_id_format = $5, \
         email_attribute = $6, name_attribute = $7, groups_attribute = $8, idp_initiated = $9",
        s.org_id,
        s.sso_url,
        &s.certificates,
        s.metadata_url,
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
