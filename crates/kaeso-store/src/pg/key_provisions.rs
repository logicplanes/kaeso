use serde_json::Value;
use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::StoreError;

#[derive(Clone, Debug, PartialEq)]
pub struct KeyProvision {
    pub id: Uuid,
    pub org_id: Uuid,
    pub project_id: Uuid,
    pub project_name: String,
    pub user_id: Uuid,
    pub user_name: Option<String>,
    pub issued_by: Uuid,
    pub issuer_name: Option<String>,
    pub name: String,
    pub request: Value,
    pub created_at: OffsetDateTime,
    pub expires_at: OffsetDateTime,
    pub claimed_at: Option<OffsetDateTime>,
    pub key_id: Option<Uuid>,
    pub revoked_at: Option<OffsetDateTime>,
}

pub struct NewKeyProvision<'a> {
    pub id: Uuid,
    pub org_id: Uuid,
    pub project_id: Uuid,
    pub user_id: Uuid,
    pub issued_by: Uuid,
    pub name: &'a str,
    pub request: &'a Value,
    pub created_at: OffsetDateTime,
    pub expires_at: OffsetDateTime,
}

pub async fn insert(db: impl PgExecutor<'_>, p: &NewKeyProvision<'_>) -> Result<(), StoreError> {
    sqlx::query!(
        "INSERT INTO key_provisions (id, org_id, project_id, user_id, issued_by, name, request, created_at, expires_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        p.id,
        p.org_id,
        p.project_id,
        p.user_id,
        p.issued_by,
        p.name,
        p.request,
        p.created_at,
        p.expires_at
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn get(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    id: Uuid,
) -> Result<Option<KeyProvision>, StoreError> {
    Ok(sqlx::query_as!(
        KeyProvision,
        "SELECT k.id, k.org_id, k.project_id, p.name AS project_name, k.user_id, u.name AS user_name, k.issued_by, \
         i.name AS issuer_name, k.name, k.request, k.created_at, k.expires_at, k.claimed_at, k.key_id, k.revoked_at \
         FROM key_provisions k JOIN projects p ON p.id = k.project_id JOIN users u ON u.id = k.user_id \
         JOIN users i ON i.id = k.issued_by WHERE k.project_id = $1 AND k.id = $2",
        project_id,
        id
    )
    .fetch_optional(db)
    .await?)
}

/// Locks the provision until the transaction ends, so two claims, or a claim and a revocation,
/// can't both take it.
pub async fn hold(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    id: Uuid,
) -> Result<Option<KeyProvision>, StoreError> {
    Ok(sqlx::query_as!(
        KeyProvision,
        "SELECT k.id, k.org_id, k.project_id, p.name AS project_name, k.user_id, u.name AS user_name, k.issued_by, \
         i.name AS issuer_name, k.name, k.request, k.created_at, k.expires_at, k.claimed_at, k.key_id, k.revoked_at \
         FROM key_provisions k JOIN projects p ON p.id = k.project_id JOIN users u ON u.id = k.user_id \
         JOIN users i ON i.id = k.issued_by WHERE k.project_id = $1 AND k.id = $2 FOR UPDATE OF k",
        project_id,
        id
    )
    .fetch_optional(db)
    .await?)
}

pub async fn list(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    user_id: Option<Uuid>,
    include_closed: bool,
    now: OffsetDateTime,
    after: Option<Uuid>,
    limit: i64,
) -> Result<Vec<KeyProvision>, StoreError> {
    Ok(sqlx::query_as!(
        KeyProvision,
        "SELECT k.id, k.org_id, k.project_id, p.name AS project_name, k.user_id, u.name AS user_name, k.issued_by, \
         i.name AS issuer_name, k.name, k.request, k.created_at, k.expires_at, k.claimed_at, k.key_id, k.revoked_at \
         FROM key_provisions k JOIN projects p ON p.id = k.project_id JOIN users u ON u.id = k.user_id \
         JOIN users i ON i.id = k.issued_by WHERE k.project_id = $1 AND ($2::uuid IS NULL OR k.user_id = $2) \
         AND ($6 OR (k.claimed_at IS NULL AND k.revoked_at IS NULL AND k.expires_at > $3)) \
         AND ($4::uuid IS NULL OR k.id > $4) ORDER BY k.id LIMIT $5",
        project_id,
        user_id,
        now,
        after,
        limit,
        include_closed
    )
    .fetch_all(db)
    .await?)
}

pub async fn list_of_user(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    orgs: &[Uuid],
    projects: Option<&[Uuid]>,
    now: OffsetDateTime,
    after: Option<Uuid>,
    limit: i64,
) -> Result<Vec<KeyProvision>, StoreError> {
    Ok(sqlx::query_as!(
        KeyProvision,
        "SELECT k.id, k.org_id, k.project_id, p.name AS project_name, k.user_id, u.name AS user_name, k.issued_by, \
         i.name AS issuer_name, k.name, k.request, k.created_at, k.expires_at, k.claimed_at, k.key_id, k.revoked_at \
         FROM key_provisions k JOIN projects p ON p.id = k.project_id JOIN users u ON u.id = k.user_id \
         JOIN users i ON i.id = k.issued_by WHERE k.user_id = $1 AND k.org_id = ANY($2) \
         AND ($3::uuid[] IS NULL OR k.project_id = ANY($3)) AND p.archived_at IS NULL \
         AND k.claimed_at IS NULL AND k.revoked_at IS NULL AND k.expires_at > $4 \
         AND ($5::uuid IS NULL OR k.id > $5) ORDER BY k.id LIMIT $6",
        user_id,
        orgs,
        projects,
        now,
        after,
        limit
    )
    .fetch_all(db)
    .await?)
}

pub async fn claim(
    db: impl PgExecutor<'_>,
    id: Uuid,
    key_id: Uuid,
    now: OffsetDateTime,
) -> Result<bool, StoreError> {
    let done = sqlx::query!(
        "UPDATE key_provisions SET claimed_at = $3, key_id = $2 \
         WHERE id = $1 AND claimed_at IS NULL AND revoked_at IS NULL AND expires_at > $3",
        id,
        key_id,
        now
    )
    .execute(db)
    .await?;
    Ok(done.rows_affected() == 1)
}

pub async fn revoke(
    db: impl PgExecutor<'_>,
    id: Uuid,
    now: OffsetDateTime,
) -> Result<bool, StoreError> {
    let done = sqlx::query!(
        "UPDATE key_provisions SET revoked_at = $2 \
         WHERE id = $1 AND claimed_at IS NULL AND revoked_at IS NULL AND expires_at > $2",
        id,
        now
    )
    .execute(db)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Withdraws the keys that wait for a person whose account is deleted, and those that person
/// provisioned: nobody could claim either any more.
pub async fn withdraw_of_user(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    now: OffsetDateTime,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE key_provisions SET revoked_at = $2 WHERE (user_id = $1 OR issued_by = $1) \
         AND claimed_at IS NULL AND revoked_at IS NULL AND expires_at > $2",
        user_id,
        now
    )
    .execute(db)
    .await?;
    Ok(())
}
