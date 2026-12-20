use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::StoreError;

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub settings: serde_json::Value,
    pub updated_at: OffsetDateTime,
    pub revision: i64,
}

pub async fn get(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    project_id: Uuid,
) -> Result<Option<Row>, StoreError> {
    Ok(sqlx::query_as!(
        Row,
        "SELECT settings, updated_at, revision FROM agent_protection \
         WHERE org_id = $1 AND project_id = $2",
        org_id,
        project_id
    )
    .fetch_optional(db)
    .await?)
}

/// The project's settings for the request path, which knows the project only.
pub async fn of_project(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
) -> Result<Option<serde_json::Value>, StoreError> {
    Ok(sqlx::query_scalar!(
        "SELECT settings FROM agent_protection WHERE project_id = $1",
        project_id
    )
    .fetch_optional(db)
    .await?)
}

/// Sets the settings when `revision` is the one stored (none for a project without a row), and
/// answers the new row; `None` when someone changed them since.
pub async fn put(
    db: impl PgExecutor<'_>,
    (org_id, project_id): (Uuid, Uuid),
    settings: &serde_json::Value,
    revision: Option<i64>,
) -> Result<Option<Row>, StoreError> {
    Ok(sqlx::query_as!(
        Row,
        "INSERT INTO agent_protection (project_id, org_id, settings) VALUES ($2, $1, $3) \
         ON CONFLICT (project_id) DO UPDATE SET settings = EXCLUDED.settings, updated_at = now(), \
           revision = agent_protection.revision + 1 \
         WHERE agent_protection.org_id = $1 \
           AND ($4::bigint IS NULL OR agent_protection.revision = $4) \
         RETURNING settings, updated_at, revision",
        org_id,
        project_id,
        settings,
        revision
    )
    .fetch_optional(db)
    .await?)
}
