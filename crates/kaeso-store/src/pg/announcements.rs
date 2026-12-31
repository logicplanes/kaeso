use sqlx::{PgConnection, PgExecutor};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::StoreError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub enabled: bool,
    pub etag: Option<String>,
    pub read_by: Option<String>,
}

pub async fn settings(db: impl PgExecutor<'_>) -> Result<Settings, StoreError> {
    sqlx::query_as!(
        Settings,
        "SELECT enabled, etag, read_by FROM announcement_settings WHERE id = 1"
    )
    .fetch_optional(db)
    .await?
    .ok_or_else(|| StoreError::Corrupt("the announcement settings row is missing".into()))
}

/// Whether the switch is on, which it then stays until the transaction ends.
pub async fn is_on(db: impl PgExecutor<'_>) -> Result<bool, StoreError> {
    Ok(
        sqlx::query_scalar!("SELECT enabled FROM announcement_settings WHERE id = 1 FOR UPDATE")
            .fetch_optional(db)
            .await?
            .unwrap_or(false),
    )
}

pub async fn set_enabled(db: impl PgExecutor<'_>, enabled: bool) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE announcement_settings SET enabled = $1, updated_at = now() WHERE id = 1",
        enabled
    )
    .execute(db)
    .await?;
    Ok(())
}

// `read_by` names the version and the keys the list was read with: another may read more in it.
pub async fn set_read(
    db: impl PgExecutor<'_>,
    etag: Option<&str>,
    read_by: &str,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE announcement_settings SET etag = $1, read_by = $2, updated_at = now() WHERE id = 1",
        etag,
        read_by,
    )
    .execute(db)
    .await?;
    Ok(())
}

#[derive(Clone, Debug)]
pub struct New {
    pub id: Uuid,
    pub starts_at: OffsetDateTime,
    pub ends_at: OffsetDateTime,
    pub from_version: String,
    pub picture: Option<String>,
    pub words: serde_json::Value,
    pub pictures: Vec<Picture>,
}

#[derive(Clone, Debug)]
pub struct Picture {
    pub hash: String,
    pub content_type: String,
    pub data: Vec<u8>,
}

/// Every announcement known, also those taken back: nothing under these ids is new.
pub async fn known(db: impl PgExecutor<'_>) -> Result<Vec<Uuid>, StoreError> {
    Ok(sqlx::query_scalar!("SELECT id FROM announcements")
        .fetch_all(db)
        .await?)
}

/// Keeps a new announcement with its pictures; one known under its id, or taken back, stays as it is.
pub async fn insert(db: &mut PgConnection, new: &New) -> Result<(), StoreError> {
    let inserted = sqlx::query!(
        "INSERT INTO announcements (id, starts_at, ends_at, from_version, picture, words) \
         VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (id) DO NOTHING",
        new.id,
        new.starts_at,
        new.ends_at,
        new.from_version,
        new.picture,
        new.words,
    )
    .execute(&mut *db)
    .await?
    .rows_affected();
    if inserted == 0 {
        return Ok(());
    }
    for p in &new.pictures {
        sqlx::query!(
            "INSERT INTO announcement_pictures (announcement_id, hash, content_type, data) \
             VALUES ($1, $2, $3, $4)",
            new.id,
            p.hash,
            p.content_type,
            p.data,
        )
        .execute(&mut *db)
        .await?;
    }
    Ok(())
}

/// Takes one back for good: its words and pictures go, its id stays until the later of both ends.
pub async fn withdraw(
    db: &mut PgConnection,
    id: Uuid,
    ends_at: OffsetDateTime,
) -> Result<(), StoreError> {
    sqlx::query!(
        "INSERT INTO announcements AS a (id, ends_at, withdrawn) VALUES ($1, $2, true) \
         ON CONFLICT (id) DO UPDATE SET withdrawn = true, ends_at = GREATEST(a.ends_at, $2), \
         starts_at = NULL, from_version = NULL, picture = NULL, words = NULL",
        id,
        ends_at,
    )
    .execute(&mut *db)
    .await?;
    sqlx::query!(
        "DELETE FROM announcement_pictures WHERE announcement_id = $1",
        id
    )
    .execute(&mut *db)
    .await?;
    Ok(())
}

/// Only what the last list named is shown; one that is missing there waits, and may come back.
pub async fn set_listed(db: impl PgExecutor<'_>, ids: &[Uuid]) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE announcements SET listed = (id = ANY($1)) WHERE listed <> (id = ANY($1))",
        ids
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Hides what is kept until a list is read anew, which it then is whether it changed or not.
pub async fn forget_list(db: impl PgExecutor<'_>) -> Result<(), StoreError> {
    sqlx::query!(
        "WITH hidden AS (UPDATE announcements SET listed = false WHERE listed) \
         UPDATE announcement_settings SET etag = NULL WHERE id = 1 AND etag IS NOT NULL"
    )
    .execute(db)
    .await?;
    Ok(())
}

/// With their pictures and with who saw them.
pub async fn delete_ended(db: impl PgExecutor<'_>, now: OffsetDateTime) -> Result<u64, StoreError> {
    Ok(
        sqlx::query!("DELETE FROM announcements WHERE ends_at <= $1", now)
            .execute(db)
            .await?
            .rows_affected(),
    )
}

/// An account that is deleted keeps its row, so nothing cascades from it.
pub async fn forget_user(db: impl PgExecutor<'_>, user: Uuid) -> Result<(), StoreError> {
    sqlx::query!("DELETE FROM announcement_seen WHERE user_id = $1", user)
        .execute(db)
        .await?;
    Ok(())
}

#[derive(Clone, Debug)]
pub struct Unseen {
    pub id: Uuid,
    pub starts_at: OffsetDateTime,
    pub from_version: String,
    pub picture: Option<String>,
    pub words: serde_json::Value,
}

/// What is out and this person has not seen, newest first. Whose account is younger than an
/// announcement never sees it.
pub async fn unseen(
    db: impl PgExecutor<'_>,
    user: Uuid,
    now: OffsetDateTime,
) -> Result<Vec<Unseen>, StoreError> {
    Ok(sqlx::query_as!(
        Unseen,
        r#"SELECT a.id, a.starts_at AS "starts_at!", a.from_version AS "from_version!", a.picture,
                  a.words AS "words!"
           FROM announcements a JOIN users u ON u.id = $1
           WHERE a.listed AND NOT a.withdrawn AND a.starts_at <= $2 AND a.ends_at > $2
             AND u.created_at < a.starts_at
             AND NOT EXISTS (SELECT 1 FROM announcement_seen s
                             WHERE s.user_id = u.id AND s.announcement_id = a.id)
           ORDER BY a.starts_at DESC, a.id"#,
        user,
        now,
    )
    .fetch_all(db)
    .await?)
}

/// From which version on each of them shows, for the session that only asks whether there is one.
pub async fn unseen_versions(
    db: impl PgExecutor<'_>,
    user: Uuid,
    now: OffsetDateTime,
) -> Result<Vec<String>, StoreError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT a.from_version AS "from_version!"
           FROM announcements a JOIN users u ON u.id = $1
           WHERE a.listed AND NOT a.withdrawn AND a.starts_at <= $2 AND a.ends_at > $2
             AND u.created_at < a.starts_at
             AND NOT EXISTS (SELECT 1 FROM announcement_seen s
                             WHERE s.user_id = u.id AND s.announcement_id = a.id)"#,
        user,
        now,
    )
    .fetch_all(db)
    .await?)
}

/// Marks it seen, on every device of theirs. An id nobody knows changes nothing.
pub async fn see(db: impl PgExecutor<'_>, user: Uuid, id: Uuid) -> Result<(), StoreError> {
    sqlx::query!(
        "INSERT INTO announcement_seen (user_id, announcement_id) \
         SELECT $1, id FROM announcements WHERE id = $2 ON CONFLICT DO NOTHING",
        user,
        id,
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn picture(
    db: impl PgExecutor<'_>,
    hash: &str,
    now: OffsetDateTime,
) -> Result<Option<Picture>, StoreError> {
    Ok(sqlx::query_as!(
        Picture,
        "SELECT p.hash, p.content_type, p.data FROM announcement_pictures p \
         JOIN announcements a ON a.id = p.announcement_id \
         WHERE p.hash = $1 AND a.listed AND a.starts_at <= $2 AND a.ends_at > $2 LIMIT 1",
        hash,
        now,
    )
    .fetch_optional(db)
    .await?)
}
