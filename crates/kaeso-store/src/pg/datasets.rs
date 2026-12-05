use serde_json::Value;
use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::StoreError;

#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Dataset {
    pub id: Uuid,
    pub org_id: Uuid,
    pub project_id: Uuid,
    pub name: String,
    pub description: String,
    pub item_count: i32,
    pub created_by: Option<Uuid>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub archived_at: Option<OffsetDateTime>,
}

#[derive(Clone, Debug, PartialEq, sqlx::FromRow)]
pub struct Item {
    pub id: Uuid,
    pub dataset_id: Uuid,
    pub input: Value,
    pub expected: Option<Value>,
    pub variables: Value,
    pub metadata: Value,
    pub source_request_id: Option<Uuid>,
    pub bytes: i32,
    pub created_by: Option<Uuid>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

#[derive(Clone, Debug)]
pub struct NewDataset<'a> {
    pub id: Uuid,
    pub org_id: Uuid,
    pub project_id: Uuid,
    pub name: &'a str,
    pub description: &'a str,
    pub created_by: Option<Uuid>,
    pub at: OffsetDateTime,
}

pub async fn insert(db: impl PgExecutor<'_>, d: &NewDataset<'_>) -> Result<(), StoreError> {
    sqlx::query!(
        "INSERT INTO datasets (id, org_id, project_id, name, description, created_by, created_at, updated_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $7)",
        d.id,
        d.org_id,
        d.project_id,
        d.name,
        d.description,
        d.created_by,
        d.at
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn count_active(db: impl PgExecutor<'_>, project: Uuid) -> Result<i64, StoreError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM datasets WHERE project_id = $1 AND archived_at IS NULL"#,
        project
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
) -> Result<Vec<Dataset>, StoreError> {
    Ok(sqlx::query_as!(
        Dataset,
        "SELECT id, org_id, project_id, name, description, item_count, created_by, created_at, updated_at, \
           archived_at \
         FROM datasets WHERE project_id = $1 AND ($2 OR archived_at IS NULL) \
           AND ($3::uuid IS NULL OR id < $3) \
         ORDER BY id DESC LIMIT $4",
        project,
        include_archived,
        after,
        limit
    )
    .fetch_all(db)
    .await?)
}

pub async fn get(
    db: impl PgExecutor<'_>,
    project: Uuid,
    id: Uuid,
) -> Result<Option<Dataset>, StoreError> {
    Ok(sqlx::query_as!(
        Dataset,
        "SELECT id, org_id, project_id, name, description, item_count, created_by, created_at, updated_at, \
           archived_at \
         FROM datasets WHERE project_id = $1 AND id = $2",
        project,
        id
    )
    .fetch_optional(db)
    .await?)
}

/// Locks a dataset for a change to its items.
pub async fn lock(
    db: impl PgExecutor<'_>,
    project: Uuid,
    id: Uuid,
) -> Result<Option<Dataset>, StoreError> {
    Ok(sqlx::query_as!(
        Dataset,
        "SELECT id, org_id, project_id, name, description, item_count, created_by, created_at, updated_at, \
           archived_at \
         FROM datasets WHERE project_id = $1 AND id = $2 FOR UPDATE",
        project,
        id
    )
    .fetch_optional(db)
    .await?)
}

pub async fn update(
    db: impl PgExecutor<'_>,
    id: Uuid,
    name: &str,
    description: &str,
    at: OffsetDateTime,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE datasets SET name = $2, description = $3, updated_at = $4 WHERE id = $1",
        id,
        name,
        description,
        at
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn archive(
    db: impl PgExecutor<'_>,
    id: Uuid,
    at: OffsetDateTime,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE datasets SET archived_at = $2, updated_at = $2 WHERE id = $1",
        id,
        at
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Moves a dataset's item count by `by` and marks it changed.
pub async fn count_items(
    db: impl PgExecutor<'_>,
    id: Uuid,
    by: i32,
    at: OffsetDateTime,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE datasets SET item_count = item_count + $2, updated_at = $3 WHERE id = $1",
        id,
        by,
        at
    )
    .execute(db)
    .await?;
    Ok(())
}

#[derive(Clone, Debug)]
pub struct NewItem {
    pub id: Uuid,
    pub input: Value,
    pub expected: Option<Value>,
    pub variables: Value,
    pub metadata: Value,
    pub source_request_id: Option<Uuid>,
    pub bytes: i32,
}

/// Adds items to a locked dataset in one statement.
pub async fn insert_items(
    db: impl PgExecutor<'_>,
    dataset: &Dataset,
    items: &[NewItem],
    by: Option<Uuid>,
    at: OffsetDateTime,
) -> Result<(), StoreError> {
    if items.is_empty() {
        return Ok(());
    }
    let ids: Vec<Uuid> = items.iter().map(|i| i.id).collect();
    let inputs: Vec<Value> = items.iter().map(|i| i.input.clone()).collect();
    let expected: Vec<Option<Value>> = items.iter().map(|i| i.expected.clone()).collect();
    let variables: Vec<Value> = items.iter().map(|i| i.variables.clone()).collect();
    let metadata: Vec<Value> = items.iter().map(|i| i.metadata.clone()).collect();
    let sources: Vec<Option<Uuid>> = items.iter().map(|i| i.source_request_id).collect();
    let bytes: Vec<i32> = items.iter().map(|i| i.bytes).collect();
    sqlx::query!(
        "INSERT INTO dataset_items (id, org_id, project_id, dataset_id, input, expected, variables, metadata, \
           source_request_id, bytes, created_by, created_at, updated_at) \
         SELECT i.id, $1, $2, $3, i.input, i.expected, i.variables, i.metadata, i.source, i.bytes, $4, $5, $5 \
         FROM unnest($6::uuid[], $7::jsonb[], $8::jsonb[], $9::jsonb[], $10::jsonb[], $11::uuid[], $12::int[]) \
           AS i(id, input, expected, variables, metadata, source, bytes)",
        dataset.org_id,
        dataset.project_id,
        dataset.id,
        by,
        at,
        &ids,
        &inputs,
        &expected as &[Option<Value>],
        &variables,
        &metadata,
        &sources as &[Option<Uuid>],
        &bytes
    )
    .execute(db)
    .await?;
    Ok(())
}

/// A dataset's items, oldest first.
pub async fn items(
    db: impl PgExecutor<'_>,
    dataset: Uuid,
    after: Option<Uuid>,
    limit: i64,
) -> Result<Vec<Item>, StoreError> {
    Ok(sqlx::query_as!(
        Item,
        "SELECT id, dataset_id, input, expected, variables, metadata, source_request_id, bytes, created_by, \
           created_at, updated_at \
         FROM dataset_items WHERE dataset_id = $1 AND ($2::uuid IS NULL OR id > $2) \
         ORDER BY id LIMIT $3",
        dataset,
        after,
        limit
    )
    .fetch_all(db)
    .await?)
}

pub async fn item(
    db: impl PgExecutor<'_>,
    dataset: Uuid,
    id: Uuid,
) -> Result<Option<Item>, StoreError> {
    Ok(sqlx::query_as!(
        Item,
        "SELECT id, dataset_id, input, expected, variables, metadata, source_request_id, bytes, created_by, \
           created_at, updated_at \
         FROM dataset_items WHERE dataset_id = $1 AND id = $2",
        dataset,
        id
    )
    .fetch_optional(db)
    .await?)
}

pub async fn update_item(
    db: impl PgExecutor<'_>,
    item: &Item,
    at: OffsetDateTime,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE dataset_items SET input = $2, expected = $3, variables = $4, metadata = $5, bytes = $6, \
           updated_at = $7 WHERE id = $1",
        item.id,
        item.input,
        item.expected,
        item.variables,
        item.metadata,
        item.bytes,
        at
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn delete_item(
    db: impl PgExecutor<'_>,
    dataset: Uuid,
    id: Uuid,
) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "DELETE FROM dataset_items WHERE dataset_id = $1 AND id = $2",
        dataset,
        id
    )
    .execute(db)
    .await?
    .rows_affected()
        > 0)
}

/// Each item's size and the most output tokens its request asks for, for an eval's estimate.
pub async fn sizes(
    db: impl PgExecutor<'_>,
    dataset: Uuid,
) -> Result<Vec<(i32, Option<i64>)>, StoreError> {
    Ok(sqlx::query!(
        r#"SELECT bytes, COALESCE(
             CASE WHEN jsonb_typeof(input -> 'max_completion_tokens') = 'number'
               THEN (input ->> 'max_completion_tokens')::numeric END,
             CASE WHEN jsonb_typeof(input -> 'max_tokens') = 'number'
               THEN (input ->> 'max_tokens')::numeric END
           )::bigint AS max_out
           FROM dataset_items WHERE dataset_id = $1"#,
        dataset
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| (r.bytes, r.max_out))
    .collect())
}

pub async fn items_by_id(
    db: impl PgExecutor<'_>,
    dataset: Uuid,
    ids: &[Uuid],
) -> Result<Vec<Item>, StoreError> {
    Ok(sqlx::query_as!(
        Item,
        "SELECT id, dataset_id, input, expected, variables, metadata, source_request_id, bytes, created_by, \
           created_at, updated_at \
         FROM dataset_items WHERE dataset_id = $1 AND id = ANY($2)",
        dataset,
        ids
    )
    .fetch_all(db)
    .await?)
}
