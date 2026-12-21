use sqlx::PgExecutor;
use uuid::Uuid;

use crate::StoreError;

pub async fn project(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    project_id: Uuid,
) -> Result<Option<i16>, StoreError> {
    Ok(sqlx::query_scalar!(
        "SELECT search_cap FROM projects WHERE org_id = $1 AND id = $2",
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
) -> Result<Option<i16>, StoreError> {
    Ok(sqlx::query_scalar!(
        "SELECT search_cap FROM projects WHERE org_id = $1 AND id = $2 FOR UPDATE",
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
    searches: i16,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE projects SET search_cap = $3 WHERE org_id = $1 AND id = $2",
        org_id,
        project_id,
        searches
    )
    .execute(db)
    .await?;
    Ok(())
}
