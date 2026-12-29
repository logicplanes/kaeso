use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::StoreError;

pub async fn user_of(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    issuer: &str,
    subject: &str,
) -> Result<Option<Uuid>, StoreError> {
    Ok(sqlx::query_scalar!(
        "SELECT user_id FROM sso_identities WHERE org_id = $1 AND issuer = $2 AND subject = $3 FOR SHARE",
        org_id,
        issuer,
        subject
    )
    .fetch_optional(db)
    .await?)
}

/// Marks an account the organization's identity provider made, so its first single sign-on binds
/// the identity that signs in.
pub async fn add_pending(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
) -> Result<(), StoreError> {
    sqlx::query!(
        "INSERT INTO sso_identities (org_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
        org_id,
        user_id
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn bind_pending(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
    issuer: &str,
    subject: &str,
    now: OffsetDateTime,
) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "UPDATE sso_identities SET issuer = $3, subject = $4, linked_at = $5 \
         WHERE org_id = $1 AND user_id = $2 AND subject IS NULL",
        org_id,
        user_id,
        issuer,
        subject,
        now
    )
    .execute(db)
    .await?
    .rows_affected()
        == 1)
}

pub async fn link(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
    issuer: &str,
    subject: &str,
    now: OffsetDateTime,
) -> Result<(), StoreError> {
    sqlx::query!(
        "INSERT INTO sso_identities (org_id, user_id, issuer, subject, linked_at) \
         VALUES ($1, $2, $3, $4, $5) \
         ON CONFLICT (org_id, user_id) DO UPDATE SET issuer = $3, subject = $4, linked_at = $5",
        org_id,
        user_id,
        issuer,
        subject,
        now
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn unlink(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    user_id: Uuid,
) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "DELETE FROM sso_identities WHERE org_id = $1 AND user_id = $2",
        org_id,
        user_id
    )
    .execute(db)
    .await?
    .rows_affected()
        == 1)
}

/// Drops the organization's accounts still waiting for their first single sign-on, and those
/// linked to `issuer`: none of them follows to the provider that is connected now.
pub async fn forget_provider(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    issuer: Option<&str>,
) -> Result<u64, StoreError> {
    Ok(sqlx::query!(
        "DELETE FROM sso_identities WHERE org_id = $1 AND (issuer IS NULL OR issuer = $2)",
        org_id,
        issuer
    )
    .execute(db)
    .await?
    .rows_affected())
}

#[derive(Clone, Debug)]
pub struct Linkable {
    pub org_id: Uuid,
    pub org_name: String,
    pub provider_name: Option<String>,
    pub linked_at: Option<OffsetDateTime>,
    pub confirms_sign_in: Option<bool>,
}

pub async fn linkable(db: impl PgExecutor<'_>, user_id: Uuid) -> Result<Vec<Linkable>, StoreError> {
    Ok(sqlx::query_as!(
        Linkable,
        "SELECT o.id AS org_id, o.name AS org_name, c.display_name AS provider_name, i.linked_at, \
         c.confirms_sign_in \
         FROM org_memberships m \
         JOIN organizations o ON o.id = m.org_id \
         JOIN org_oidc c ON c.org_id = m.org_id \
         LEFT JOIN sso_identities i ON i.org_id = m.org_id AND i.user_id = m.user_id AND i.issuer = c.issuer \
         WHERE m.user_id = $1 \
         ORDER BY o.name, o.id",
        user_id
    )
    .fetch_all(db)
    .await?)
}

/// Which of these users can sign in through the org's single sign-on: their account is linked
/// to its provider, or will be at their first sign-in through it.
pub async fn among(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    user_ids: &[Uuid],
) -> Result<Vec<Uuid>, StoreError> {
    Ok(sqlx::query_scalar!(
        "SELECT user_id FROM sso_identities WHERE org_id = $1 AND user_id = ANY($2)",
        org_id,
        user_ids
    )
    .fetch_all(db)
    .await?)
}
