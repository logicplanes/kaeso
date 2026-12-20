use serde_json::Value;
use sqlx::PgExecutor;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::StoreError;

#[derive(Clone, Debug, PartialEq)]
pub struct FileRow {
    pub id: Uuid,
    pub org_id: Uuid,
    pub project_id: Uuid,
    pub api_key_id: Option<Uuid>,
    pub user_id: Option<Uuid>,
    pub service_account_id: Option<Uuid>,
    pub credential_id: Uuid,
    pub provider: String,
    pub upstream_id: String,
    pub purpose: String,
    pub filename: String,
    pub bytes: i64,
    pub lines: i32,
    pub endpoint: Option<String>,
    pub catalogue_model_id: Option<Uuid>,
    pub model: Option<String>,
    pub upstream_model: Option<String>,
    /// The model id its catalogue entry called, which limits match; the provider may know it as
    /// `upstream_model`.
    pub called_model: Option<String>,
    pub demand: Option<Value>,
    pub created_at: OffsetDateTime,
    pub expires_at: Option<OffsetDateTime>,
    /// The project's guardrails that checked the lines on upload; `None` when none noted it.
    pub guarded_by: Option<Vec<Uuid>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BatchRow {
    pub id: Uuid,
    pub org_id: Uuid,
    pub project_id: Uuid,
    pub api_key_id: Option<Uuid>,
    pub user_id: Option<Uuid>,
    pub service_account_id: Option<Uuid>,
    pub credential_id: Uuid,
    pub provider: String,
    pub upstream_id: String,
    pub input_file_id: Option<Uuid>,
    pub output_file_id: Option<Uuid>,
    pub error_file_id: Option<Uuid>,
    pub endpoint: String,
    pub catalogue_model_id: Uuid,
    pub model: String,
    pub upstream_model: String,
    /// See [`FileRow::called_model`].
    pub called_model: Option<String>,
    pub prices: Option<Value>,
    /// Where `prices` come from, the project's own price or the catalogue's.
    pub price_origin: Option<Value>,
    pub metadata: Option<Value>,
    pub status: String,
    pub view: Value,
    pub created_at: OffsetDateTime,
    /// When every result of the batch was recorded; `None` while a gateway still records them.
    pub accounted_at: Option<OffsetDateTime>,
}

pub async fn insert_file(db: impl PgExecutor<'_>, f: &FileRow) -> Result<(), StoreError> {
    sqlx::query!(
        "INSERT INTO batch_files (id, org_id, project_id, api_key_id, user_id, service_account_id, \
         credential_id, provider, upstream_id, purpose, filename, bytes, lines, endpoint, \
         catalogue_model_id, model, upstream_model, demand, created_at, expires_at, called_model, \
         guarded_by) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, \
         $21, $22) \
         ON CONFLICT (provider, upstream_id) DO NOTHING",
        f.id,
        f.org_id,
        f.project_id,
        f.api_key_id,
        f.user_id,
        f.service_account_id,
        f.credential_id,
        f.provider,
        f.upstream_id,
        f.purpose,
        f.filename,
        f.bytes,
        f.lines,
        f.endpoint,
        f.catalogue_model_id,
        f.model,
        f.upstream_model,
        f.demand,
        f.created_at,
        f.expires_at,
        f.called_model,
        f.guarded_by.as_deref()
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn file(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    project_id: Uuid,
    id: Uuid,
) -> Result<Option<FileRow>, StoreError> {
    Ok(sqlx::query_as!(
        FileRow,
        "SELECT id, org_id, project_id, api_key_id, user_id, service_account_id, credential_id, \
         provider, upstream_id, purpose, filename, bytes, lines, endpoint, catalogue_model_id, \
         model, upstream_model, called_model, demand, created_at, expires_at, guarded_by \
         FROM batch_files WHERE org_id = $1 AND project_id = $2 AND id = $3",
        org_id,
        project_id,
        id
    )
    .fetch_optional(db)
    .await?)
}

/// The Kaeso id of a provider's file the project already knows, such as a batch's output.
pub async fn file_by_upstream(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    provider: &str,
    upstream_id: &str,
) -> Result<Option<Uuid>, StoreError> {
    Ok(sqlx::query_scalar!(
        "SELECT id FROM batch_files WHERE project_id = $1 AND provider = $2 AND upstream_id = $3",
        project_id,
        provider,
        upstream_id
    )
    .fetch_optional(db)
    .await?)
}

pub async fn delete_file(
    db: impl PgExecutor<'_>,
    project_id: Uuid,
    id: Uuid,
) -> Result<(), StoreError> {
    sqlx::query!(
        "DELETE FROM batch_files WHERE project_id = $1 AND id = $2",
        project_id,
        id
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn insert(db: impl PgExecutor<'_>, b: &BatchRow) -> Result<(), StoreError> {
    sqlx::query!(
        "INSERT INTO batches (id, org_id, project_id, api_key_id, user_id, service_account_id, \
         credential_id, provider, upstream_id, input_file_id, output_file_id, error_file_id, \
         endpoint, catalogue_model_id, model, upstream_model, prices, metadata, status, view, \
         created_at, called_model, price_origin) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, \
         $19, $20, $21, $22, $23)",
        b.id,
        b.org_id,
        b.project_id,
        b.api_key_id,
        b.user_id,
        b.service_account_id,
        b.credential_id,
        b.provider,
        b.upstream_id,
        b.input_file_id,
        b.output_file_id,
        b.error_file_id,
        b.endpoint,
        b.catalogue_model_id,
        b.model,
        b.upstream_model,
        b.prices,
        b.metadata,
        b.status,
        b.view,
        b.created_at,
        b.called_model,
        b.price_origin
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn get(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    project_id: Uuid,
    id: Uuid,
) -> Result<Option<BatchRow>, StoreError> {
    Ok(sqlx::query_as!(
        BatchRow,
        "SELECT id, org_id, project_id, api_key_id, user_id, service_account_id, credential_id, \
         provider, upstream_id, input_file_id, output_file_id, error_file_id, endpoint, \
         catalogue_model_id, model, upstream_model, called_model, prices, price_origin, metadata, status, view, \
         created_at, CASE WHEN settling_until IS NULL THEN accounted_at END AS accounted_at \
         FROM batches WHERE org_id = $1 AND project_id = $2 AND id = $3",
        org_id,
        project_id,
        id
    )
    .fetch_optional(db)
    .await?)
}

/// The endpoint a Message Batch's requests ask for; every other batch is one of OpenAI's format.
pub const MESSAGES_ENDPOINT: &str = "/v1/messages";

/// Where a page of batches starts. A batch is created with its time-ordered id, so a cursor whose
/// batch was deleted still marks a place: batches before or after its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
    /// The newest batches.
    Newest,
    /// The batches created before this one.
    After(Uuid),
    /// The batches created after this one, the closest first in the page's order.
    Before(Uuid),
}

/// A page of the project's batches, newest first: its Message Batches when `messages`, its
/// batches in OpenAI's format when not.
pub async fn list(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    project_id: Uuid,
    messages: bool,
    cursor: Cursor,
    limit: i64,
) -> Result<Vec<BatchRow>, StoreError> {
    let Cursor::Before(before) = cursor else {
        let after = match cursor {
            Cursor::After(id) => Some(id),
            _ => None,
        };
        return Ok(sqlx::query_as!(
            BatchRow,
            "SELECT b.id, b.org_id, b.project_id, b.api_key_id, b.user_id, b.service_account_id, \
             b.credential_id, b.provider, b.upstream_id, b.input_file_id, b.output_file_id, \
             b.error_file_id, b.endpoint, b.catalogue_model_id, b.model, b.upstream_model, b.called_model, \
             b.prices, b.price_origin, b.metadata, b.status, b.view, b.created_at, \
             CASE WHEN b.settling_until IS NULL THEN b.accounted_at END AS accounted_at FROM batches b \
             WHERE b.org_id = $1 AND b.project_id = $2 \
             AND (b.endpoint = '/v1/messages') = $5 AND ($3::uuid IS NULL OR COALESCE((b.created_at, b.id) < ( \
                 SELECT a.created_at, a.id FROM batches a WHERE a.project_id = $2 AND a.id = $3), b.id < $3)) \
             ORDER BY b.created_at DESC, b.id DESC LIMIT $4",
            org_id,
            project_id,
            after,
            limit,
            messages
        )
        .fetch_all(db)
        .await?);
    };
    let mut rows = sqlx::query_as!(
        BatchRow,
        "SELECT b.id, b.org_id, b.project_id, b.api_key_id, b.user_id, b.service_account_id, \
         b.credential_id, b.provider, b.upstream_id, b.input_file_id, b.output_file_id, \
         b.error_file_id, b.endpoint, b.catalogue_model_id, b.model, b.upstream_model, b.called_model, \
         b.prices, b.price_origin, b.metadata, b.status, b.view, b.created_at, \
             CASE WHEN b.settling_until IS NULL THEN b.accounted_at END AS accounted_at FROM batches b \
         WHERE b.org_id = $1 AND b.project_id = $2 \
         AND (b.endpoint = '/v1/messages') = $5 AND COALESCE((b.created_at, b.id) > ( \
             SELECT a.created_at, a.id FROM batches a WHERE a.project_id = $2 AND a.id = $3), b.id > $3) \
         ORDER BY b.created_at, b.id LIMIT $4",
        org_id,
        project_id,
        before,
        limit,
        messages
    )
    .fetch_all(db)
    .await?;
    rows.reverse();
    Ok(rows)
}

/// Deletes a batch of the project; `false` when it has none of that id.
pub async fn delete(
    db: impl PgExecutor<'_>,
    org_id: Uuid,
    project_id: Uuid,
    id: Uuid,
) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "DELETE FROM batches WHERE org_id = $1 AND project_id = $2 AND id = $3",
        org_id,
        project_id,
        id
    )
    .execute(db)
    .await?
    .rows_affected()
        == 1)
}

/// Batches whose usage isn't recorded yet, oldest first.
pub async fn open(db: impl PgExecutor<'_>, limit: i64) -> Result<Vec<BatchRow>, StoreError> {
    Ok(sqlx::query_as!(
        BatchRow,
        "SELECT id, org_id, project_id, api_key_id, user_id, service_account_id, credential_id, \
         provider, upstream_id, input_file_id, output_file_id, error_file_id, endpoint, \
         catalogue_model_id, model, upstream_model, called_model, prices, price_origin, metadata, status, view, \
         created_at, CASE WHEN settling_until IS NULL THEN accounted_at END AS accounted_at \
         FROM batches WHERE accounted_at IS NULL OR settling_until IS NOT NULL ORDER BY created_at LIMIT $1",
        limit
    )
    .fetch_all(db)
    .await?)
}

/// Takes the provider's answer about a batch; `false` when the batch has ended and the answer
/// says it hasn't, as an answer read before it ended and written after would.
pub async fn update(
    db: impl PgExecutor<'_>,
    id: Uuid,
    (status, ended): (&str, &[&str]),
    view: &Value,
    output_file_id: Option<Uuid>,
    error_file_id: Option<Uuid>,
) -> Result<bool, StoreError> {
    let ended: Vec<String> = ended.iter().map(|s| (*s).to_owned()).collect();
    Ok(sqlx::query!(
        "UPDATE batches SET status = $2, view = $3, output_file_id = $4, error_file_id = $5 \
         WHERE id = $1 AND (status <> ALL($6::text[]) OR $2 = ANY($6::text[]))",
        id,
        status,
        view,
        output_file_id,
        error_file_id,
        &ended[..]
    )
    .execute(db)
    .await?
    .rows_affected()
        == 1)
}

/// Marks a batch settled once this gateway recorded every result under its lease; `false` when
/// another gateway already did.
pub async fn mark_accounted(
    db: impl PgExecutor<'_>,
    id: Uuid,
    at: OffsetDateTime,
) -> Result<bool, StoreError> {
    Ok(sqlx::query!(
        "UPDATE batches SET accounted_at = $2, settling_until = NULL \
         WHERE id = $1 AND settling_until IS NOT NULL",
        id,
        at
    )
    .execute(db)
    .await?
    .rows_affected()
        == 1)
}

/// Lets this gateway record an ended batch's results until `until`; `false` while another
/// gateway does, or once they are recorded.
pub async fn lease_settling(
    db: impl PgExecutor<'_>,
    id: Uuid,
    now: OffsetDateTime,
    until: OffsetDateTime,
) -> Result<bool, StoreError> {
    // `accounted_at` is set with the lease because gateways before the lease record a whole batch
    // right after they set it where it is NULL; set, it keeps them from recording this one too.
    Ok(sqlx::query!(
        "UPDATE batches SET accounted_at = COALESCE(accounted_at, $2), settling_until = $3 \
         WHERE id = $1 AND (accounted_at IS NULL OR settling_until IS NOT NULL) \
         AND (settling_until IS NULL OR settling_until <= $2)",
        id,
        now,
        until
    )
    .execute(db)
    .await?
    .rows_affected()
        == 1)
}

/// Keeps this gateway's lease on recording a batch's results until `until`, or gives it up with
/// a time already past.
pub async fn hold_settling(
    db: impl PgExecutor<'_>,
    id: Uuid,
    until: OffsetDateTime,
) -> Result<(), StoreError> {
    sqlx::query!(
        "UPDATE batches SET settling_until = $2 WHERE id = $1 AND settling_until IS NOT NULL",
        id,
        until
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Notes results of a batch as recorded and gives back the `custom_id`s that weren't before,
/// the only ones to record now; none once the batch is settled.
pub async fn note_recorded(
    db: impl PgExecutor<'_>,
    batch_id: Uuid,
    custom_ids: &[String],
) -> Result<Vec<String>, StoreError> {
    Ok(sqlx::query_scalar!(
        "INSERT INTO batch_results_recorded (batch_id, custom_id) \
         SELECT $1, id FROM unnest($2::text[]) AS id \
         WHERE EXISTS (SELECT 1 FROM batches WHERE id = $1 AND settling_until IS NOT NULL) \
         ON CONFLICT DO NOTHING RETURNING custom_id",
        batch_id,
        custom_ids
    )
    .fetch_all(db)
    .await?)
}

/// Forgets which results of settled batches were recorded: no more are noted for them.
pub async fn prune_recorded(db: impl PgExecutor<'_>) -> Result<u64, StoreError> {
    Ok(sqlx::query!(
        "DELETE FROM batch_results_recorded r USING batches b \
         WHERE r.batch_id = b.id AND b.accounted_at IS NOT NULL AND b.settling_until IS NULL"
    )
    .execute(db)
    .await?
    .rows_affected())
}
