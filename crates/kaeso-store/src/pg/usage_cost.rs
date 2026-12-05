use sqlx::PgExecutor;
use uuid::Uuid;

use crate::StoreError;

pub async fn project(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    project_id: Uuid,
) -> Result<Option<bool>, StoreError> {
    Ok(sqlx::query_scalar!(
        "SELECT usage_cost FROM projects WHERE org_id = $1 AND id = $2",
        org_id,
        project_id
    )
    .fetch_optional(db)
    .await?)
}

pub async fn project_for_update(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    project_id: Uuid,
) -> Result<Option<bool>, StoreError> {
    Ok(sqlx::query_scalar!(
        "SELECT usage_cost FROM projects WHERE org_id = $1 AND id = $2 FOR UPDATE",
        org_id,
        project_id
    )
    .fetch_optional(db)
    .await?)
}

pub async fn set_project(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    project_id: Uuid,
    on: bool,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE projects SET usage_cost = $3 WHERE org_id = $1 AND id = $2",
        org_id,
        project_id,
        on
    )
    .execute(db)
    .await?;
    Ok(())
}
