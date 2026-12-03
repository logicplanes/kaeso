use serde_json::Value;
use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::StoreError;

#[derive(Clone, Debug, PartialEq, sqlx::FromRow)]
pub struct Prompt {
    pub id: Uuid,
    pub org_id: Uuid,
    pub project_id: Uuid,
    pub name: String,
    pub description: String,
    pub created_by: Option<Uuid>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub archived_at: Option<OffsetDateTime>,
    /// The highest version; 0 before the first one is added.
    pub latest: i32,
    /// `[{label, version}]`, by label.
    pub labels: Value,
}

#[derive(Clone, Debug, PartialEq, sqlx::FromRow)]
pub struct Version {
    pub id: Uuid,
    pub prompt_id: Uuid,
    pub version: i32,
    pub messages: Value,
    pub variables: Value,
    pub settings: Value,
    pub note: String,
    pub created_by: Option<Uuid>,
    pub created_at: OffsetDateTime,
}

#[derive(Clone, Debug)]
pub struct NewPrompt<'a> {
    pub id: Uuid,
    pub org_id: Uuid,
    pub project_id: Uuid,
    pub name: &'a str,
    pub description: &'a str,
    pub created_by: Option<Uuid>,
    pub at: OffsetDateTime,
}

pub async fn insert(db: impl PgExecutor<'_>, p: &NewPrompt<'_>) -> Result<(), StoreError> {
    sqlx::query!(
        "INSERT INTO prompts (id, org_id, project_id, name, description, created_by, created_at, updated_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $7)",
        p.id,
        p.org_id,
        p.project_id,
        p.name,
        p.description,
        p.created_by,
        p.at
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn count_active(db: impl PgExecutor<'_>, project: Uuid) -> Result<i64, StoreError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM prompts WHERE project_id = $1 AND archived_at IS NULL"#,
        project
    )
    .fetch_one(db)
    .await?)
}

/// Whether an unarchived prompt of the project has this name.
pub async fn name_taken(
    db: impl PgExecutor<'_>,
    project: Uuid,
    name: &str,
) -> Result<bool, StoreError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM prompts
             WHERE project_id = $1 AND name = $2 AND archived_at IS NULL) AS "taken!""#,
        project,
        name
    )
    .fetch_one(db)
    .await?)
}

pub async fn list(
    db: impl PgExecutor<'_>,
    project: Uuid,
    include_archived: bool,
    after: Option<Uuid>,
    limit: i64,
) -> Result<Vec<Prompt>, StoreError> {
    Ok(sqlx::query_as!(
        Prompt,
        r#"SELECT p.id, p.org_id, p.project_id, p.name, p.description, p.created_by, p.created_at,
             p.updated_at, p.archived_at,
             COALESCE((SELECT max(v.version) FROM prompt_versions v WHERE v.prompt_id = p.id), 0) AS "latest!",
             COALESCE((SELECT jsonb_agg(jsonb_build_object('label', l.label, 'version', v.version) ORDER BY l.label)
               FROM prompt_labels l JOIN prompt_versions v ON v.id = l.version_id
               WHERE l.prompt_id = p.id), '[]'::jsonb) AS "labels!"
           FROM prompts p
           WHERE p.project_id = $1 AND ($2 OR p.archived_at IS NULL)
             AND ($3::uuid IS NULL OR p.id < $3)
           ORDER BY p.id DESC LIMIT $4"#,
        project,
        include_archived,
        after,
        limit
    )
    .fetch_all(db)
    .await?)
}

/// A prompt of the project by id, archived or not.
pub async fn get(
    db: impl PgExecutor<'_>,
    project: Uuid,
    id: Uuid,
) -> Result<Option<Prompt>, StoreError> {
    Ok(sqlx::query_as!(
        Prompt,
        r#"SELECT p.id, p.org_id, p.project_id, p.name, p.description, p.created_by, p.created_at,
             p.updated_at, p.archived_at,
             COALESCE((SELECT max(v.version) FROM prompt_versions v WHERE v.prompt_id = p.id), 0) AS "latest!",
             COALESCE((SELECT jsonb_agg(jsonb_build_object('label', l.label, 'version', v.version) ORDER BY l.label)
               FROM prompt_labels l JOIN prompt_versions v ON v.id = l.version_id
               WHERE l.prompt_id = p.id), '[]'::jsonb) AS "labels!"
           FROM prompts p WHERE p.project_id = $1 AND p.id = $2"#,
        project,
        id
    )
    .fetch_optional(db)
    .await?)
}

/// The unarchived prompt of the project with this name.
pub async fn id_by_name(
    db: impl PgExecutor<'_>,
    project: Uuid,
    name: &str,
) -> Result<Option<Uuid>, StoreError> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM prompts WHERE project_id = $1 AND name = $2 AND archived_at IS NULL",
        project,
        name
    )
    .fetch_optional(db)
    .await?)
}

/// Locks a prompt for a change that depends on its versions or labels.
pub async fn lock(db: impl PgExecutor<'_>, project: Uuid, id: Uuid) -> Result<bool, StoreError> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM prompts WHERE project_id = $1 AND id = $2 FOR UPDATE",
        project,
        id
    )
    .fetch_optional(db)
    .await?
    .is_some())
}

pub async fn set_description(
    db: impl PgExecutor<'_>,
    project: Uuid,
    id: Uuid,
    description: &str,
    at: OffsetDateTime,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE prompts SET description = $3, updated_at = $4 WHERE project_id = $1 AND id = $2",
        project,
        id,
        description,
        at
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn archive(
    db: impl PgExecutor<'_>,
    project: Uuid,
    id: Uuid,
    at: OffsetDateTime,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE prompts SET archived_at = $3, updated_at = $3 WHERE project_id = $1 AND id = $2",
        project,
        id,
        at
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn touch(
    db: impl PgExecutor<'_>,
    id: Uuid,
    at: OffsetDateTime,
) -> Result<(), StoreError> {
    sqlx::query!("UPDATE prompts SET updated_at = $2 WHERE id = $1", id, at)
        .execute(db)
        .await?;
    Ok(())
}

#[derive(Clone, Debug)]
pub struct NewVersion<'a> {
    pub id: Uuid,
    pub org_id: Uuid,
    pub project_id: Uuid,
    pub prompt_id: Uuid,
    pub messages: &'a Value,
    pub variables: &'a Value,
    pub settings: &'a Value,
    pub note: &'a str,
    pub created_by: Option<Uuid>,
    pub at: OffsetDateTime,
}

/// Adds the next version; call with the prompt locked.
pub async fn insert_version(
    db: impl PgExecutor<'_>,
    v: &NewVersion<'_>,
) -> Result<i32, StoreError> {
    Ok(sqlx::query_scalar!(
        "INSERT INTO prompt_versions (id, org_id, project_id, prompt_id, version, messages, variables, \
           settings, note, created_by, created_at) \
         SELECT $1, $2, $3, $4, COALESCE(max(version), 0) + 1, $5, $6, $7, $8, $9, $10 \
           FROM prompt_versions WHERE prompt_id = $4 \
         RETURNING version",
        v.id,
        v.org_id,
        v.project_id,
        v.prompt_id,
        v.messages,
        v.variables,
        v.settings,
        v.note,
        v.created_by,
        v.at
    )
    .fetch_one(db)
    .await?)
}

/// A prompt's versions, newest first.
pub async fn versions(
    db: impl PgExecutor<'_>,
    prompt: Uuid,
    before: Option<i32>,
    limit: i64,
) -> Result<Vec<Version>, StoreError> {
    Ok(sqlx::query_as!(
        Version,
        "SELECT id, prompt_id, version, messages, variables, settings, note, created_by, created_at \
         FROM prompt_versions WHERE prompt_id = $1 AND ($2::int IS NULL OR version < $2) \
         ORDER BY version DESC LIMIT $3",
        prompt,
        before,
        limit
    )
    .fetch_all(db)
    .await?)
}

pub async fn version(
    db: impl PgExecutor<'_>,
    prompt: Uuid,
    version: i32,
) -> Result<Option<Version>, StoreError> {
    Ok(sqlx::query_as!(
        Version,
        "SELECT id, prompt_id, version, messages, variables, settings, note, created_by, created_at \
         FROM prompt_versions WHERE prompt_id = $1 AND version = $2",
        prompt,
        version
    )
    .fetch_optional(db)
    .await?)
}

/// The version a label points to.
pub async fn labelled(
    db: impl PgExecutor<'_>,
    prompt: Uuid,
    label: &str,
) -> Result<Option<Version>, StoreError> {
    Ok(sqlx::query_as!(
        Version,
        "SELECT v.id, v.prompt_id, v.version, v.messages, v.variables, v.settings, v.note, v.created_by, \
           v.created_at \
         FROM prompt_labels l JOIN prompt_versions v ON v.id = l.version_id \
         WHERE l.prompt_id = $1 AND l.label = $2",
        prompt,
        label
    )
    .fetch_optional(db)
    .await?)
}

pub async fn latest(db: impl PgExecutor<'_>, prompt: Uuid) -> Result<Option<Version>, StoreError> {
    Ok(sqlx::query_as!(
        Version,
        "SELECT id, prompt_id, version, messages, variables, settings, note, created_by, created_at \
         FROM prompt_versions WHERE prompt_id = $1 ORDER BY version DESC LIMIT 1",
        prompt
    )
    .fetch_optional(db)
    .await?)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Label {
    pub label: String,
    pub version: i32,
}

pub async fn count_labels(db: impl PgExecutor<'_>, prompt: Uuid) -> Result<i64, StoreError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM prompt_labels WHERE prompt_id = $1"#,
        prompt
    )
    .fetch_one(db)
    .await?)
}

/// Points a label at a version; the version it pointed at before, if any.
pub async fn set_label(
    db: impl PgExecutor<'_>,
    prompt: Uuid,
    label: &str,
    version_id: Uuid,
    by: Option<Uuid>,
    at: OffsetDateTime,
) -> Result<(), StoreError> {
    sqlx::query!(
        "INSERT INTO prompt_labels (prompt_id, label, version_id, updated_by, updated_at) \
         VALUES ($1, $2, $3, $4, $5) \
         ON CONFLICT (prompt_id, label) DO UPDATE \
           SET version_id = EXCLUDED.version_id, updated_by = EXCLUDED.updated_by, \
               updated_at = EXCLUDED.updated_at",
        prompt,
        label,
        version_id,
        by,
        at
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Removes a label; the version it pointed at, if it existed.
pub async fn remove_label(
    db: impl PgExecutor<'_>,
    prompt: Uuid,
    label: &str,
) -> Result<Option<i32>, StoreError> {
    Ok(sqlx::query_scalar!(
        "WITH gone AS (DELETE FROM prompt_labels WHERE prompt_id = $1 AND label = $2 RETURNING version_id) \
         SELECT v.version FROM gone JOIN prompt_versions v ON v.id = gone.version_id",
        prompt,
        label
    )
    .fetch_optional(db)
    .await?)
}
