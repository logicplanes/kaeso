use axum::Json;
use axum::body::{Body as HttpBody, Bytes};
use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::Response;
use kaeso_core::id::{DatasetId, DatasetItemId, OrgId, ProjectId, RequestId, UserId};
use kaeso_store::clickhouse::logs as ch;
use kaeso_store::pg::datasets::{self as store, Dataset, Item, NewDataset, NewItem};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value, json};
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::{ARCHIVED, ensure_active};
use crate::platform::access::Ctx;
use crate::platform::audit::Action;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::json::Body;
use crate::platform::logs::{LogFilter, log_store, unavailable};
use crate::platform::pagination::{List, PageParams};
use crate::platform::params::{Path, Query, id_param};
use crate::platform::validate::validate_name;
use crate::services::datasets::{self as items, BadInput, Skip};
use crate::services::exchange_rates::Money;
use crate::state::AppState;

pub const DATASET_ARCHIVED: &str = "The dataset is archived and can't change.";

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(
    description = "A dataset: test cases an eval runs, each a request with what a good \
    reply holds."
)]
pub struct DatasetView {
    #[doc = "Id."]
    pub id: DatasetId,
    #[doc = "The project."]
    pub project_id: ProjectId,
    #[doc = "Name."]
    #[schema(example = "Support mail, December")]
    pub name: String,
    #[doc = "What it is for."]
    pub description: String,
    #[doc = "How many items it holds."]
    pub item_count: i32,
    #[doc = "Who added it."]
    pub created_by: Option<UserId>,
    #[doc = "Created."]
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[doc = "Last changed, its items included."]
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
    #[doc = "When archived; its items can no longer change."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub archived_at: Option<OffsetDateTime>,
}

pub fn view(d: &Dataset) -> DatasetView {
    DatasetView {
        id: DatasetId::from_uuid(d.id),
        project_id: ProjectId::from_uuid(d.project_id),
        name: d.name.clone(),
        description: d.description.clone(),
        item_count: d.item_count,
        created_by: d.created_by.map(UserId::from_uuid),
        created_at: d.created_at,
        updated_at: d.updated_at,
        archived_at: d.archived_at,
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "One item of a dataset.")]
pub struct DatasetItemView {
    #[doc = "Id."]
    pub id: DatasetItemId,
    #[doc = "The dataset."]
    pub dataset_id: DatasetId,
    #[doc = "The request: an OpenAI Chat Completions body without `model`, as Kaeso writes it."]
    #[schema(value_type = std::collections::HashMap<String, serde_json::Value>)]
    pub input: Value,
    #[doc = "What a good reply holds, for the eval's scorers: text, or any JSON; `null` for none."]
    #[schema(value_type = serde_json::Value)]
    pub expected: Value,
    #[doc = "Values for the variables of a prompt an eval fills in, by name."]
    #[schema(value_type = std::collections::HashMap<String, String>)]
    pub variables: Value,
    #[doc = "Anything else to keep with it, such as where it came from."]
    #[schema(value_type = std::collections::HashMap<String, serde_json::Value>)]
    pub metadata: Value,
    #[doc = "The logged request it was copied from."]
    pub source_request_id: Option<RequestId>,
    #[doc = "Its size in bytes, as JSON."]
    pub bytes: i32,
    #[doc = "Who added it."]
    pub created_by: Option<UserId>,
    #[doc = "Created."]
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[doc = "Last changed."]
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

pub fn item_view(i: &Item) -> DatasetItemView {
    DatasetItemView {
        id: DatasetItemId::from_uuid(i.id),
        dataset_id: DatasetId::from_uuid(i.dataset_id),
        input: i.input.clone(),
        expected: i.expected.clone().unwrap_or(Value::Null),
        variables: i.variables.clone(),
        metadata: i.metadata.clone(),
        source_request_id: i.source_request_id.map(RequestId::from_uuid),
        bytes: i.bytes,
        created_by: i.created_by.map(UserId::from_uuid),
        created_at: i.created_at,
        updated_at: i.updated_at,
    }
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct DatasetFilter {
    #[doc = "Include archived datasets (default false)."]
    pub include_archived: Option<bool>,
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/datasets",
    summary = "The project's datasets, newest first.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), PageParams, DatasetFilter),
    responses((status = 200, body = List<DatasetView>))
)]
pub async fn list(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Query(page): Query<PageParams>,
    Query(f): Query<DatasetFilter>,
) -> ApiResult<Json<List<DatasetView>>> {
    let page = page.page()?;
    let rows = store::list(
        &state.pg,
        ctx.project()?.project.id,
        f.include_archived.unwrap_or(false),
        page.after,
        page.fetch(),
    )
    .await?;
    Ok(Json(List::from_rows(&page, rows, |d| d.id, |d| view(&d))))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A new dataset.")]
pub struct DatasetCreate {
    #[doc = "A name, 1 to 100 characters."]
    #[schema(example = "Support mail, December")]
    pub name: String,
    #[doc = "What it is for; up to 300 characters."]
    #[serde(default)]
    pub description: String,
}

fn description(d: &str) -> ApiResult<String> {
    let d = d.trim();
    if d.chars().count() > 300 {
        return Err(ApiError::invalid(
            "description",
            "`description` holds at most 300 characters.",
        ));
    }
    Ok(d.to_owned())
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/datasets",
    summary = "Adds an empty dataset.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    request_body = DatasetCreate,
    responses((status = 201, body = DatasetView))
)]
pub async fn create(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Body(req): Body<DatasetCreate>,
) -> ApiResult<(StatusCode, Json<DatasetView>)> {
    let project = ensure_active(&ctx, ARCHIVED)?;
    let name = validate_name("name", &req.name)?;
    let description = description(&req.description)?;
    let id = DatasetId::new();
    let mut tx = state.pg.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('datasets:' || $1::text))")
        .bind(project)
        .execute(&mut *tx)
        .await
        .map_err(kaeso_store::StoreError::from)?;
    if store::count_active(&mut *tx, project).await? >= items::DATASETS_MAX {
        return Err(ApiError::Conflict(
            "A project holds at most 100 datasets; archive one first.".into(),
        ));
    }
    store::insert(
        &mut *tx,
        &NewDataset {
            id: id.uuid(),
            org_id: ctx.org()?.org.id,
            project_id: project,
            name: &name,
            description: &description,
            created_by: ctx.acting_user().map(|u| u.uuid()),
            at: ctx.now,
        },
    )
    .await?;
    let row = store::get(&mut *tx, project, id.uuid())
        .await?
        .ok_or_else(|| ApiError::not_found("dataset"))?;
    let v = view(&row);
    ctx.audit(Some(ctx.org()?.id()), Action::DatasetCreate)
        .target("dataset", id)
        .after(&v)
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(v)))
}

async fn find(db: &mut PgConnection, ctx: &Ctx, id: &str) -> ApiResult<Dataset> {
    store::get(
        &mut *db,
        ctx.project()?.project.id,
        id_param::<DatasetId>(id, "dataset")?.uuid(),
    )
    .await?
    .ok_or_else(|| ApiError::not_found("dataset"))
}

/// Locks a dataset that isn't archived for a change.
async fn lock_active(tx: &mut PgConnection, ctx: &Ctx, id: &str) -> ApiResult<Dataset> {
    let row = store::lock(
        &mut *tx,
        ctx.project()?.project.id,
        id_param::<DatasetId>(id, "dataset")?.uuid(),
    )
    .await?
    .ok_or_else(|| ApiError::not_found("dataset"))?;
    if row.archived_at.is_some() {
        return Err(ApiError::Conflict(DATASET_ARCHIVED.into()));
    }
    Ok(row)
}

/// Locks a dataset whose items are about to change: active, and with no eval running on it.
async fn lock_items(tx: &mut PgConnection, ctx: &Ctx, id: &str) -> ApiResult<Dataset> {
    let row = lock_active(&mut *tx, ctx, id).await?;
    super::evals::ensure_not_in_use(&mut *tx, row.id).await?;
    Ok(row)
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/datasets/{dataset}",
    summary = "One dataset.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("dataset" = DatasetId, Path)),
    responses((status = 200, body = DatasetView))
)]
pub async fn get(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
) -> ApiResult<Json<DatasetView>> {
    let mut db = state.pg.acquire().await?;
    Ok(Json(view(&find(&mut db, &ctx, &id).await?)))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "Changes to a dataset.")]
pub struct DatasetUpdate {
    #[doc = "A new name."]
    pub name: Option<String>,
    #[doc = "A new description."]
    pub description: Option<String>,
}

#[utoipa::path(
    patch,
    path = "/orgs/{org}/projects/{project}/datasets/{dataset}",
    summary = "Renames a dataset or changes its description.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("dataset" = DatasetId, Path)),
    request_body = DatasetUpdate,
    responses((status = 200, body = DatasetView))
)]
pub async fn update(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
    Body(req): Body<DatasetUpdate>,
) -> ApiResult<Json<DatasetView>> {
    let project = ensure_active(&ctx, ARCHIVED)?;
    let mut tx = state.pg.begin().await?;
    let before = lock_active(&mut tx, &ctx, &id).await?;
    let name = match &req.name {
        Some(n) => validate_name("name", n)?,
        None => before.name.clone(),
    };
    let description = match &req.description {
        Some(d) => description(d)?,
        None => before.description.clone(),
    };
    store::update(&mut *tx, before.id, &name, &description, ctx.now).await?;
    let after = store::get(&mut *tx, project, before.id)
        .await?
        .ok_or_else(|| ApiError::not_found("dataset"))?;
    ctx.audit(Some(ctx.org()?.id()), Action::DatasetUpdate)
        .target("dataset", DatasetId::from_uuid(after.id))
        .before(json!({ "name": before.name, "description": before.description }))
        .after(json!({ "name": after.name, "description": after.description }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok(Json(view(&after)))
}

#[utoipa::path(
    delete,
    path = "/orgs/{org}/projects/{project}/datasets/{dataset}",
    summary = "Archives a dataset: its items stay for the evals that ran on it but can no longer \
    change. Permanent.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("dataset" = DatasetId, Path)),
    responses((status = 200, body = DatasetView))
)]
pub async fn archive(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
) -> ApiResult<Json<DatasetView>> {
    let project = ensure_active(&ctx, ARCHIVED)?;
    let mut tx = state.pg.begin().await?;
    let row = lock_active(&mut tx, &ctx, &id).await?;
    store::archive(&mut *tx, row.id, ctx.now).await?;
    let after = store::get(&mut *tx, project, row.id)
        .await?
        .ok_or_else(|| ApiError::not_found("dataset"))?;
    ctx.audit(Some(ctx.org()?.id()), Action::DatasetArchive)
        .target("dataset", DatasetId::from_uuid(row.id))
        .before(json!({ "name": row.name }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok(Json(view(&after)))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/datasets/{dataset}/items",
    summary = "A dataset's items, oldest first.",
    tag = "projects",
    params(
        ("org" = OrgId, Path),
        ("project" = ProjectId, Path),
        ("dataset" = DatasetId, Path),
        PageParams
    ),
    responses((status = 200, body = List<DatasetItemView>))
)]
pub async fn list_items(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
    Query(page): Query<PageParams>,
) -> ApiResult<Json<List<DatasetItemView>>> {
    let page = page.page()?;
    let mut db = state.pg.acquire().await?;
    let dataset = find(&mut db, &ctx, &id).await?;
    let rows = store::items(&mut *db, dataset.id, page.after, page.fetch()).await?;
    Ok(Json(List::from_rows(
        &page,
        rows,
        |i| i.id,
        |i| item_view(&i),
    )))
}

/// Accepts JSON `null` as a value, where `Option` would read it as left out.
fn present<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(d).map(Some)
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A new item, or a line of a JSON Lines upload.")]
pub struct DatasetItemCreate {
    #[doc = "The request: an OpenAI Chat Completions body without `model`, such as\n\
        `{\"messages\": [{\"role\": \"user\", \"content\": \"Where is my parcel?\"}]}`. Tools,\n\
        images and settings such as `temperature` are kept; `stream` is left out."]
    #[schema(value_type = std::collections::HashMap<String, serde_json::Value>)]
    pub input: Value,
    #[doc = "What a good reply holds: text, or any JSON."]
    #[serde(default)]
    #[schema(value_type = serde_json::Value)]
    pub expected: Option<Value>,
    #[doc = "Values for the variables of a prompt an eval fills in, by name; strings only."]
    #[serde(default)]
    #[schema(value_type = Option<std::collections::HashMap<String, String>>)]
    pub variables: Option<Value>,
    #[doc = "Anything else to keep with it, as a JSON object of up to 32 keys."]
    #[serde(default)]
    #[schema(value_type = Option<std::collections::HashMap<String, serde_json::Value>>)]
    pub metadata: Option<Value>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "Changes to an item; `expected: null` removes what it expects.")]
pub struct DatasetItemUpdate {
    #[doc = "A new request."]
    #[serde(default)]
    #[schema(value_type = Option<std::collections::HashMap<String, serde_json::Value>>)]
    pub input: Option<Value>,
    #[doc = "What a good reply holds; `null` for nothing."]
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = serde_json::Value)]
    pub expected: Option<Value>,
    #[doc = "New values for a prompt's variables."]
    #[serde(default)]
    #[schema(value_type = Option<std::collections::HashMap<String, String>>)]
    pub variables: Option<Value>,
    #[doc = "New metadata."]
    #[serde(default)]
    #[schema(value_type = Option<std::collections::HashMap<String, serde_json::Value>>)]
    pub metadata: Option<Value>,
}

/// An item's parts, checked; `at` is where the errors point, such as `items[3]`.
struct Checked {
    input: Map<String, Value>,
    expected: Option<Value>,
    variables: Map<String, Value>,
    metadata: Map<String, Value>,
}

fn param(at: &str, field: &str) -> String {
    if at.is_empty() {
        field.to_owned()
    } else {
        format!("{at}.{field}")
    }
}

fn check_input(at: &str, input: &Value) -> ApiResult<Map<String, Value>> {
    items::input(input).map_err(|bad| match bad {
        BadInput::NotAnObject => ApiError::invalid(
            &param(at, "input"),
            "`input` is a Chat Completions request body: a JSON object with `messages`.",
        ),
        BadInput::HasModel => ApiError::invalid(
            &param(at, "input.model"),
            "Leave `model` out of `input`; each candidate of an eval names its own.",
        ),
        BadInput::NoMessages => ApiError::invalid(
            &param(at, "input.messages"),
            "`input` needs a user or assistant message.",
        ),
        BadInput::Unreadable(field) => ApiError::invalid(
            &param(
                at,
                &field.map_or_else(|| "input".to_owned(), |f| format!("input.{f}")),
            ),
            "Kaeso can't read this as a Chat Completions request; check the field it names.",
        ),
    })
}

fn check_variables(at: &str, v: Option<&Value>) -> ApiResult<Map<String, Value>> {
    let refused = || {
        ApiError::invalid(
            &param(at, "variables"),
            "`variables` is a JSON object of strings, up to 64 of them.",
        )
    };
    match v {
        None | Some(Value::Null) => Ok(Map::new()),
        Some(Value::Object(m))
            if m.len() <= items::VARIABLES_MAX && m.values().all(Value::is_string) =>
        {
            Ok(m.clone())
        }
        Some(_) => Err(refused()),
    }
}

fn check_metadata(at: &str, v: Option<&Value>) -> ApiResult<Map<String, Value>> {
    match v {
        None | Some(Value::Null) => Ok(Map::new()),
        Some(Value::Object(m)) if m.len() <= items::METADATA_KEYS_MAX => Ok(m.clone()),
        Some(_) => Err(ApiError::invalid(
            &param(at, "metadata"),
            "`metadata` is a JSON object of up to 32 keys.",
        )),
    }
}

fn check_size(at: &str, c: &Checked) -> ApiResult<i32> {
    let bytes = items::bytes(&c.input, c.expected.as_ref(), &c.variables, &c.metadata);
    if bytes > items::ITEM_BYTES_MAX {
        let field = if at.is_empty() { "input" } else { at };
        return Err(ApiError::invalid(
            field,
            "An item holds at most 256 KiB, its request and what it expects together.",
        ));
    }
    Ok(i32::try_from(bytes).unwrap_or(i32::MAX))
}

fn check_item(at: &str, req: &DatasetItemCreate) -> ApiResult<(Checked, i32)> {
    let c = Checked {
        input: check_input(at, &req.input)?,
        expected: req.expected.clone().filter(|e| !e.is_null()),
        variables: check_variables(at, req.variables.as_ref())?,
        metadata: check_metadata(at, req.metadata.as_ref())?,
    };
    let bytes = check_size(at, &c)?;
    Ok((c, bytes))
}

fn new_item(c: Checked, bytes: i32, source: Option<Uuid>) -> NewItem {
    NewItem {
        id: DatasetItemId::new().uuid(),
        input: Value::Object(c.input),
        expected: c.expected,
        variables: Value::Object(c.variables),
        metadata: Value::Object(c.metadata),
        source_request_id: source,
        bytes,
    }
}

/// Adds items to a dataset under its lock, within the item limit.
async fn add(
    tx: &mut PgConnection,
    ctx: &Ctx,
    dataset: &Dataset,
    new: &[NewItem],
) -> ApiResult<()> {
    let n = i32::try_from(new.len()).unwrap_or(i32::MAX);
    if dataset.item_count.saturating_add(n) > items::ITEMS_MAX {
        return Err(ApiError::Conflict(
            "A dataset holds at most 10,000 items; start another dataset.".into(),
        ));
    }
    for chunk in new.chunks(500) {
        store::insert_items(
            &mut *tx,
            dataset,
            chunk,
            ctx.acting_user().map(|u| u.uuid()),
            ctx.now,
        )
        .await?;
    }
    store::count_items(&mut *tx, dataset.id, n, ctx.now).await?;
    Ok(())
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/datasets/{dataset}/items",
    summary = "Adds an item to a dataset.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("dataset" = DatasetId, Path)),
    request_body = DatasetItemCreate,
    responses((status = 201, body = DatasetItemView))
)]
pub async fn create_item(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
    Body(req): Body<DatasetItemCreate>,
) -> ApiResult<(StatusCode, Json<DatasetItemView>)> {
    ensure_active(&ctx, ARCHIVED)?;
    let (checked, bytes) = check_item("", &req)?;
    let mut tx = state.pg.begin().await?;
    let dataset = lock_items(&mut tx, &ctx, &id).await?;
    let new = new_item(checked, bytes, None);
    add(&mut tx, &ctx, &dataset, std::slice::from_ref(&new)).await?;
    let row = store::item(&mut *tx, dataset.id, new.id)
        .await?
        .ok_or_else(|| ApiError::not_found("item"))?;
    ctx.audit(Some(ctx.org()?.id()), Action::DatasetItemsAdd)
        .target("dataset", DatasetId::from_uuid(dataset.id))
        .after(json!({ "count": 1, "from": "item", "item": DatasetItemId::from_uuid(row.id) }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(item_view(&row))))
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "How many items a call added.")]
pub struct ItemsAdded {
    #[doc = "Items added."]
    pub added: usize,
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/datasets/{dataset}/items/upload",
    summary = "Adds items from JSON Lines: one item per line, as `POST …/items` takes it and \
    the export writes it. All or nothing: one bad line adds none.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("dataset" = DatasetId, Path)),
    request_body(content = String, content_type = "application/x-ndjson"),
    responses((status = 200, body = ItemsAdded))
)]
pub async fn upload(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
    body: HttpBody,
) -> ApiResult<Json<ItemsAdded>> {
    ensure_active(&ctx, ARCHIVED)?;
    let bytes: Bytes = crate::http::body::read(body, items::UPLOAD_BYTES_MAX)
        .await
        .map_err(|e| {
            super::playground::body_error(&e, "An upload holds at most 32 MiB; split the file.")
        })?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| ApiError::invalid("body", "The upload is JSON Lines in UTF-8."))?;
    let mut new = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let at = format!("lines[{n}]");
        let req: DatasetItemCreate = serde_json::from_str(line).map_err(|_| {
            ApiError::invalid(
                &at,
                "Each line is a JSON object with `input`, and maybe `expected`, `variables` and `metadata`.",
            )
        })?;
        let (checked, bytes) = check_item(&at, &req)?;
        new.push(new_item(checked, bytes, None));
        if new.len() > usize::try_from(items::ITEMS_MAX).unwrap_or(usize::MAX) {
            break;
        }
    }
    if new.is_empty() {
        return Err(ApiError::invalid("body", "The upload holds no items."));
    }
    let mut tx = state.pg.begin().await?;
    let dataset = lock_items(&mut tx, &ctx, &id).await?;
    add(&mut tx, &ctx, &dataset, &new).await?;
    ctx.audit(Some(ctx.org()?.id()), Action::DatasetItemsAdd)
        .target("dataset", DatasetId::from_uuid(dataset.id))
        .after(json!({ "count": new.len(), "from": "upload" }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok(Json(ItemsAdded { added: new.len() }))
}

async fn lock_item(tx: &mut PgConnection, dataset: &Dataset, id: &str) -> ApiResult<Item> {
    store::item(
        &mut *tx,
        dataset.id,
        id_param::<DatasetItemId>(id, "item")?.uuid(),
    )
    .await?
    .ok_or_else(|| ApiError::not_found("item"))
}

#[utoipa::path(
    patch,
    path = "/orgs/{org}/projects/{project}/datasets/{dataset}/items/{item}",
    summary = "Changes an item.",
    tag = "projects",
    params(
        ("org" = OrgId, Path),
        ("project" = ProjectId, Path),
        ("dataset" = DatasetId, Path),
        ("item" = DatasetItemId, Path)
    ),
    request_body = DatasetItemUpdate,
    responses((status = 200, body = DatasetItemView))
)]
pub async fn update_item(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id, item)): Path<(String, String, String, String)>,
    Body(req): Body<DatasetItemUpdate>,
) -> ApiResult<Json<DatasetItemView>> {
    ensure_active(&ctx, ARCHIVED)?;
    let mut tx = state.pg.begin().await?;
    let dataset = lock_items(&mut tx, &ctx, &id).await?;
    let mut row = lock_item(&mut tx, &dataset, &item).await?;
    let mut c = Checked {
        input: match &row.input {
            Value::Object(m) => m.clone(),
            _ => Map::new(),
        },
        expected: row.expected.clone(),
        variables: match &row.variables {
            Value::Object(m) => m.clone(),
            _ => Map::new(),
        },
        metadata: match &row.metadata {
            Value::Object(m) => m.clone(),
            _ => Map::new(),
        },
    };
    if let Some(input) = &req.input {
        c.input = check_input("", input)?;
    }
    if let Some(e) = req.expected {
        c.expected = Some(e).filter(|e| !e.is_null());
    }
    if req.variables.is_some() {
        c.variables = check_variables("", req.variables.as_ref())?;
    }
    if req.metadata.is_some() {
        c.metadata = check_metadata("", req.metadata.as_ref())?;
    }
    row.bytes = check_size("", &c)?;
    row.input = Value::Object(c.input);
    row.expected = c.expected;
    row.variables = Value::Object(c.variables);
    row.metadata = Value::Object(c.metadata);
    store::update_item(&mut *tx, &row, ctx.now).await?;
    store::count_items(&mut *tx, dataset.id, 0, ctx.now).await?;
    let after = store::item(&mut *tx, dataset.id, row.id)
        .await?
        .ok_or_else(|| ApiError::not_found("item"))?;
    ctx.audit(Some(ctx.org()?.id()), Action::DatasetItemUpdate)
        .target("dataset", DatasetId::from_uuid(dataset.id))
        .after(json!({ "item": DatasetItemId::from_uuid(row.id) }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok(Json(item_view(&after)))
}

#[utoipa::path(
    delete,
    path = "/orgs/{org}/projects/{project}/datasets/{dataset}/items/{item}",
    summary = "Removes an item. Results of evals that ran on it keep its reply and scores.",
    tag = "projects",
    params(
        ("org" = OrgId, Path),
        ("project" = ProjectId, Path),
        ("dataset" = DatasetId, Path),
        ("item" = DatasetItemId, Path)
    ),
    responses((status = 204))
)]
pub async fn delete_item(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id, item)): Path<(String, String, String, String)>,
) -> ApiResult<StatusCode> {
    ensure_active(&ctx, ARCHIVED)?;
    let mut tx = state.pg.begin().await?;
    let dataset = lock_items(&mut tx, &ctx, &id).await?;
    let row = lock_item(&mut tx, &dataset, &item).await?;
    store::delete_item(&mut *tx, dataset.id, row.id).await?;
    store::count_items(&mut *tx, dataset.id, -1, ctx.now).await?;
    ctx.audit(Some(ctx.org()?.id()), Action::DatasetItemDelete)
        .target("dataset", DatasetId::from_uuid(dataset.id))
        .before(json!({ "item": DatasetItemId::from_uuid(row.id) }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(
    description = "The logged requests to copy; without `request_ids`, the newest 1,000 \
    that the query's log filters keep."
)]
pub struct FromLogs {
    #[doc = "Up to 1,000 request ids, `req_…`."]
    #[serde(default)]
    pub request_ids: Option<Vec<RequestId>>,
}

#[derive(Clone, Debug, Default, Serialize, ToSchema)]
#[schema(description = "What copying logged requests did.")]
pub struct FromLogsAdded {
    #[doc = "Items added."]
    pub added: usize,
    #[doc = "Requests left out because their content wasn't kept, or has expired."]
    pub no_content: usize,
    #[doc = "Requests left out because they generate no text, such as embeddings."]
    pub not_text: usize,
    #[doc = "Requests left out because Chat Completions can't hold what they sent."]
    pub unwritable: usize,
    #[doc = "Requests left out because their item would be larger than 256 KiB."]
    pub too_large: usize,
    #[doc = "Request ids the project's log doesn't hold."]
    pub not_found: usize,
    #[doc = "Whether the filters kept more than 1,000 requests, of which the newest 1,000 were\n\
        copied."]
    pub capped: bool,
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/datasets/{dataset}/items/from-logs",
    summary = "Copies logged requests into a dataset: each request in Chat Completions form, its \
    reply's text as what it expects, and the values of a prompt's variables.",
    description = "Takes the requests named in `request_ids`, or else the newest 1,000 that the \
    query's filters keep, the same filters as listing the request log. Requests without logged \
    content are left out and counted; masked values stay masked.",
    tag = "projects",
    params(
        ("org" = OrgId, Path),
        ("project" = ProjectId, Path),
        ("dataset" = DatasetId, Path),
        LogFilter
    ),
    request_body = FromLogs,
    responses((status = 200, body = FromLogsAdded))
)]
pub async fn from_logs(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
    Query(filter): Query<LogFilter>,
    Body(req): Body<FromLogs>,
) -> ApiResult<Json<FromLogsAdded>> {
    let project = ensure_active(&ctx, ARCHIVED)?;
    let org = ctx.org()?.org.id;
    let clickhouse = log_store(&state)?;
    {
        let mut db = state.pg.acquire().await?;
        let dataset = find(&mut db, &ctx, &id).await?;
        if dataset.archived_at.is_some() {
            return Err(ApiError::Conflict(DATASET_ARCHIVED.into()));
        }
    }
    let mut out = FromLogsAdded::default();
    let rows = match &req.request_ids {
        Some(ids) => {
            if ids.is_empty() || ids.len() > items::FROM_LOGS_MAX {
                return Err(ApiError::invalid(
                    "request_ids",
                    "`request_ids` names 1 to 1,000 requests.",
                ));
            }
            let mut rows = Vec::new();
            for rid in ids {
                match ch::get(clickhouse, org, project, rid.uuid())
                    .await
                    .map_err(unavailable)?
                {
                    Some(r) => rows.push(r),
                    None => out.not_found += 1,
                }
            }
            rows
        }
        None => {
            let money = Money::of(&state, &ctx.org()?.org.currency);
            let mut rows = ch::search(
                clickhouse,
                org,
                project,
                &filter.filter(&state, project, &money).await?,
                None,
                i64::try_from(items::FROM_LOGS_MAX).unwrap_or(i64::MAX) + 1,
            )
            .await
            .map_err(unavailable)?;
            out.capped = rows.len() > items::FROM_LOGS_MAX;
            rows.truncate(items::FROM_LOGS_MAX);
            rows
        }
    };
    let logged: Vec<(Uuid, OffsetDateTime)> = rows
        .iter()
        .filter(|r| r.has_content)
        .map(|r| (r.request_id, r.started_at))
        .collect();
    let mut contents = Vec::new();
    for chunk in logged.chunks(100) {
        contents.extend(
            ch::contents(clickhouse, org, project, chunk)
                .await
                .map_err(unavailable)?,
        );
    }
    let mut new = Vec::new();
    for r in &rows {
        let Some(c) = contents.iter().find(|c| c.request_id == r.request_id) else {
            out.no_content += 1;
            continue;
        };
        let item = match items::from_log(
            &r.ingress_dialect,
            &r.endpoint,
            &r.requested_model,
            &c.request_body,
            &c.reply,
            &c.prompt_variables,
        ) {
            Ok(item) => item,
            Err(Skip::NoContent) => {
                out.no_content += 1;
                continue;
            }
            Err(Skip::NotText) => {
                out.not_text += 1;
                continue;
            }
            Err(Skip::Unwritable) => {
                out.unwritable += 1;
                continue;
            }
            Err(Skip::TooLarge) => {
                out.too_large += 1;
                continue;
            }
        };
        let mut metadata = Map::new();
        metadata.insert(
            "request_id".into(),
            Value::String(RequestId::from_uuid(r.request_id).to_string()),
        );
        if !r.resolved_model.is_empty() {
            metadata.insert(
                "model".into(),
                Value::String(format!("{}/{}", r.provider, r.resolved_model)),
            );
        }
        if !r.prompt_name.is_empty() {
            metadata.insert("prompt".into(), Value::String(r.prompt_name.clone()));
            metadata.insert("prompt_version".into(), json!(r.prompt_version));
        }
        let c = Checked {
            input: item.input,
            expected: item.expected,
            variables: item.variables,
            metadata,
        };
        let size = items::bytes(&c.input, c.expected.as_ref(), &c.variables, &c.metadata);
        if size > items::ITEM_BYTES_MAX {
            out.too_large += 1;
            continue;
        }
        new.push(new_item(
            c,
            i32::try_from(size).unwrap_or(i32::MAX),
            Some(r.request_id),
        ));
    }
    let mut tx = state.pg.begin().await?;
    let dataset = lock_items(&mut tx, &ctx, &id).await?;
    if !new.is_empty() {
        add(&mut tx, &ctx, &dataset, &new).await?;
    }
    out.added = new.len();
    ctx.audit(Some(ctx.org()?.id()), Action::DatasetItemsAdd)
        .target("dataset", DatasetId::from_uuid(dataset.id))
        .after(json!({ "count": out.added, "from": "logs" }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok(Json(out))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/datasets/{dataset}/export",
    summary = "A dataset's items as JSON Lines, one item per line as an upload takes it.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("dataset" = DatasetId, Path)),
    responses((status = 200, content_type = "application/x-ndjson", body = String))
)]
pub async fn export(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
) -> ApiResult<Response> {
    let dataset = {
        let mut db = state.pg.acquire().await?;
        find(&mut db, &ctx, &id).await?
    };
    ctx.audit(Some(ctx.org()?.id()), Action::DatasetExport)
        .target("dataset", DatasetId::from_uuid(dataset.id))
        .write(&mut *state.pg.acquire().await?)
        .await?;
    let pg = state.pg.clone();
    let start: (Option<Uuid>, bool) = (None, false);
    let stream = futures::stream::unfold(start, move |(after, done)| {
        let pg = pg.clone();
        async move {
            if done {
                return None;
            }
            let rows = match store::items(&pg, dataset.id, after, 200).await {
                Ok(rows) => rows,
                Err(e) => {
                    tracing::warn!(error = %e, "a dataset export stopped");
                    return Some((Err(std::io::Error::other("export stopped")), (after, true)));
                }
            };
            if rows.is_empty() {
                return None;
            }
            let last = rows.last().map(|r| r.id);
            let mut chunk = Vec::new();
            for r in &rows {
                let line = json!({
                    "input": r.input,
                    "expected": r.expected,
                    "variables": r.variables,
                    "metadata": r.metadata,
                });
                let _ = serde_json::to_writer(&mut chunk, &line);
                chunk.push(b'\n');
            }
            Some((
                Ok::<_, std::io::Error>(Bytes::from(chunk)),
                (last, rows.len() < 200),
            ))
        }
    });
    let mut resp = Response::new(HttpBody::from_stream(stream));
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/x-ndjson"),
    );
    if let Ok(v) = HeaderValue::from_str(&format!(
        "attachment; filename=\"kaeso-dataset-{}.jsonl\"",
        DatasetId::from_uuid(dataset.id)
    )) {
        resp.headers_mut().insert(header::CONTENT_DISPOSITION, v);
    }
    Ok(resp)
}
