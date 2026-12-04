use sqlx::PgExecutor;
use time::OffsetDateTime;

use crate::StoreError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub enabled: bool,
    pub public_key: Option<Vec<u8>>,
    pub ciphertext: Option<Vec<u8>>,
    pub nonce: Option<Vec<u8>>,
    pub wrapped_key: Option<Vec<u8>>,
    pub key_id: Option<String>,
    pub registered_at: Option<OffsetDateTime>,
    pub closed_until: Option<OffsetDateTime>,
    pub last_sent_at: Option<OffsetDateTime>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedKey<'a> {
    pub public_key: &'a [u8],
    pub ciphertext: &'a [u8],
    pub nonce: &'a [u8],
    pub wrapped_key: &'a [u8],
    pub key_id: &'a str,
}

pub async fn get(db: impl PgExecutor<'_>) -> Result<Row, StoreError> {
    sqlx::query_as!(
        Row,
        "SELECT enabled, public_key, ciphertext, nonce, wrapped_key, key_id, \
         registered_at, closed_until, last_sent_at FROM kaeso_feedback WHERE id = 1"
    )
    .fetch_optional(db)
    .await?
    .ok_or_else(|| StoreError::Corrupt("the feedback row is missing".into()))
}

// The instance admins' switch alone, for every console start.
pub async fn enabled(db: impl PgExecutor<'_>) -> Result<bool, StoreError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT COALESCE((SELECT enabled FROM kaeso_feedback WHERE id = 1), false) AS "enabled!""#
    )
    .fetch_one(db)
    .await?)
}

pub async fn set_enabled(db: impl PgExecutor<'_>, enabled: bool) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE kaeso_feedback SET enabled = $1, updated_at = now() WHERE id = 1",
        enabled
    )
    .execute(db)
    .await?;
    Ok(())
}

// Only replaces the key the caller read, so two gateways making a key at once keep one of them.
pub async fn set_key(
    db: impl PgExecutor<'_>,
    replaces: Option<&[u8]>,
    key: &SealedKey<'_>,
) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "UPDATE kaeso_feedback SET public_key = $2, ciphertext = $3, nonce = $4, wrapped_key = $5, \
         key_id = $6, registered_at = NULL, updated_at = now() \
         WHERE id = 1 AND public_key IS NOT DISTINCT FROM $1",
        replaces,
        key.public_key,
        key.ciphertext,
        key.nonce,
        key.wrapped_key,
        key.key_id,
    )
    .execute(db)
    .await?
    .rows_affected()
        == 1)
}

pub async fn set_registered(
    db: impl PgExecutor<'_>,
    public_key: &[u8],
    at: Option<OffsetDateTime>,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE kaeso_feedback SET registered_at = $2, updated_at = now() \
         WHERE id = 1 AND public_key = $1",
        public_key,
        at,
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn set_closed(
    db: impl PgExecutor<'_>,
    until: Option<OffsetDateTime>,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE kaeso_feedback SET closed_until = $1, updated_at = now() WHERE id = 1",
        until
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn sent(db: impl PgExecutor<'_>, at: OffsetDateTime) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE kaeso_feedback SET last_sent_at = $1, closed_until = NULL, updated_at = now() \
         WHERE id = 1",
        at
    )
    .execute(db)
    .await?;
    Ok(())
}

#[derive(Clone, Debug)]
pub struct SealedRow {
    pub ciphertext: Vec<u8>,
    pub nonce: Vec<u8>,
    pub wrapped_key: Vec<u8>,
    pub key_id: String,
}

pub async fn all_sealed(db: impl PgExecutor<'_>) -> Result<Vec<SealedRow>, StoreError> {
    Ok(sqlx::query_as!(
        SealedRow,
        r#"SELECT ciphertext AS "ciphertext!", nonce AS "nonce!", wrapped_key AS "wrapped_key!",
           key_id AS "key_id!" FROM kaeso_feedback WHERE id = 1 AND ciphertext IS NOT NULL"#
    )
    .fetch_all(db)
    .await?)
}

pub async fn set_wrapped_key(
    db: impl PgExecutor<'_>,
    old_wrapped_key: &[u8],
    wrapped_key: &[u8],
    key_id: &str,
) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "UPDATE kaeso_feedback SET wrapped_key = $2, key_id = $3 \
         WHERE id = 1 AND wrapped_key = $1",
        old_wrapped_key,
        wrapped_key,
        key_id
    )
    .execute(db)
    .await?
    .rows_affected()
        == 1)
}
