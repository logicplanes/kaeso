use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use kaeso_core::id::{OrgId, ProjectId, PromptId, PromptVersionId, UserId};
use kaeso_core::prompts::{self as core, Pick, Settings, Template, Turn, TurnRole, Variable};
use kaeso_store::pg::prompts::{self as store, NewPrompt, NewVersion, Prompt, Version};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::PgConnection;
use time::{Duration, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::{ARCHIVED, ensure_active};
use crate::platform::access::Ctx;
use crate::platform::audit::Action;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::json::Body;
use crate::platform::pagination::{List, PageParams};
use crate::platform::params::{Path, Query};
use crate::services::exchange_rates::Money;
use crate::services::prompts::{forget, stored_template};
use crate::state::AppState;

pub const PROMPT_ARCHIVED: &str = "The prompt is archived and can't change.";
const USAGE_DAYS: i64 = 30;
const USAGE_MAX_DAYS: i64 = 400;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(description = "Who speaks in a prompt's message.")]
pub enum PromptRole {
    System,
    User,
    Assistant,
}

impl From<TurnRole> for PromptRole {
    fn from(r: TurnRole) -> Self {
        match r {
            TurnRole::System => PromptRole::System,
            TurnRole::User => PromptRole::User,
            TurnRole::Assistant => PromptRole::Assistant,
        }
    }
}

impl From<PromptRole> for TurnRole {
    fn from(r: PromptRole) -> Self {
        match r {
            PromptRole::System => TurnRole::System,
            PromptRole::User => TurnRole::User,
            PromptRole::Assistant => TurnRole::Assistant,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(
    description = "One message of a prompt. Its text may use variables written as \
    `{{name}}`, which a request fills in."
)]
pub struct PromptMessage {
    #[doc = "`system` messages come first; `user` and `assistant` turns follow."]
    pub role: PromptRole,
    #[doc = "The text."]
    #[schema(example = "You answer questions about {{product}} in a friendly tone.")]
    pub content: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A variable a version's messages use.")]
pub struct PromptVariable {
    #[doc = "The name inside the braces: a letter or `_`, then letters, digits or `_`."]
    #[schema(example = "product")]
    pub name: String,
    #[doc = "The value a request that gives none gets; without one, every request must give\n\
        a value."]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(
    description = "Settings a version gives the requests it fills in. A request's own \
    setting wins; the model counts only for an OpenAI Responses request that names none."
)]
pub struct PromptSettings {
    #[doc = "The model or alias to call when the request names none."]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(example = "claude-haiku-4-5")]
    pub model: Option<String>,
    #[doc = "Sampling temperature, 0 to 2."]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    #[doc = "Nucleus sampling, above 0 and at most 1."]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f64>,
    #[doc = "The most output tokens."]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_output_tokens: Option<u32>,
    #[doc = "`none`, `minimal`, `low`, `medium`, `high`, `xhigh` or `max`."]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schema(example = "low")]
    pub reasoning_effort: Option<String>,
}

impl From<PromptSettings> for Settings {
    fn from(s: PromptSettings) -> Self {
        Settings {
            model: s.model.map(|m| m.trim().to_owned()),
            temperature: s.temperature,
            top_p: s.top_p,
            max_output_tokens: s.max_output_tokens,
            reasoning_effort: s.reasoning_effort,
        }
    }
}

impl From<Settings> for PromptSettings {
    fn from(s: Settings) -> Self {
        PromptSettings {
            model: s.model,
            temperature: s.temperature,
            top_p: s.top_p,
            max_output_tokens: s.max_output_tokens,
            reasoning_effort: s.reasoning_effort,
        }
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "A label and the version it points to.")]
pub struct PromptLabelView {
    #[doc = "The label, such as `production`."]
    #[schema(example = "production")]
    pub label: String,
    #[doc = "The version."]
    #[schema(example = 3)]
    pub version: i32,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(
    description = "A prompt of the project's library: a name that model requests use, \
    numbered versions that never change, and labels that point at one version each."
)]
pub struct PromptView {
    #[doc = "Id."]
    pub id: PromptId,
    #[doc = "The project."]
    pub project_id: ProjectId,
    #[doc = "The name requests use: lowercase letters, digits and single hyphens."]
    #[schema(example = "support-reply")]
    pub name: String,
    #[doc = "What it is for."]
    pub description: String,
    #[doc = "The newest version, which `latest` means; 0 before the first."]
    #[schema(example = 3)]
    pub latest_version: i32,
    #[doc = "Its labels, by name. A request that names no version gets `production`."]
    pub labels: Vec<PromptLabelView>,
    #[doc = "Who added it."]
    pub created_by: Option<UserId>,
    #[doc = "Created."]
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[doc = "Last changed: a new version, a label or the description."]
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
    #[doc = "When archived; requests can no longer use it, and its name is free again."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub archived_at: Option<OffsetDateTime>,
}

#[derive(Deserialize)]
struct StoredLabel {
    label: String,
    version: i32,
}

fn labels(p: &Prompt) -> Vec<PromptLabelView> {
    serde_json::from_value::<Vec<StoredLabel>>(p.labels.clone())
        .unwrap_or_default()
        .into_iter()
        .map(|l| PromptLabelView {
            label: l.label,
            version: l.version,
        })
        .collect()
}

pub fn view(p: &Prompt) -> PromptView {
    PromptView {
        id: PromptId::from_uuid(p.id),
        project_id: ProjectId::from_uuid(p.project_id),
        name: p.name.clone(),
        description: p.description.clone(),
        latest_version: p.latest,
        labels: labels(p),
        created_by: p.created_by.map(UserId::from_uuid),
        created_at: p.created_at,
        updated_at: p.updated_at,
        archived_at: p.archived_at,
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(
    description = "One version of a prompt. Versions never change; a change is a new \
    version."
)]
pub struct PromptVersionView {
    #[doc = "Id."]
    pub id: PromptVersionId,
    #[doc = "The prompt."]
    pub prompt_id: PromptId,
    #[doc = "Its number: 1, 2, …"]
    #[schema(example = 3)]
    pub version: i32,
    #[doc = "The messages: system messages first, then the turns."]
    pub messages: Vec<PromptMessage>,
    #[doc = "The variables the messages use, in the order they first appear."]
    pub variables: Vec<PromptVariable>,
    #[doc = "Settings for the requests it fills in."]
    pub settings: PromptSettings,
    #[doc = "What changed, in a few words."]
    pub note: String,
    #[doc = "The labels that point to it."]
    pub labels: Vec<String>,
    #[doc = "Who added it."]
    pub created_by: Option<UserId>,
    #[doc = "Created."]
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

fn version_view(v: &Version, prompt: &Prompt) -> PromptVersionView {
    let t = stored_template(v);
    PromptVersionView {
        id: PromptVersionId::from_uuid(v.id),
        prompt_id: PromptId::from_uuid(v.prompt_id),
        version: v.version,
        messages: t
            .messages
            .into_iter()
            .map(|m| PromptMessage {
                role: m.role.into(),
                content: m.content,
            })
            .collect(),
        variables: t
            .variables
            .into_iter()
            .map(|v| PromptVariable {
                name: v.name,
                default: v.default,
            })
            .collect(),
        settings: t.settings.into(),
        note: v.note.clone(),
        labels: labels(prompt)
            .into_iter()
            .filter(|l| l.version == v.version)
            .map(|l| l.label)
            .collect(),
        created_by: v.created_by.map(UserId::from_uuid),
        created_at: v.created_at,
    }
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PromptFilter {
    #[doc = "Include archived prompts (default false)."]
    pub include_archived: Option<bool>,
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/prompts",
    summary = "The project's prompts, newest first.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), PageParams, PromptFilter),
    responses((status = 200, body = List<PromptView>))
)]
pub async fn list(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Query(page): Query<PageParams>,
    Query(f): Query<PromptFilter>,
) -> ApiResult<Json<List<PromptView>>> {
    let page = page.page()?;
    let rows = store::list(
        &state.pg,
        ctx.project()?.project.id,
        f.include_archived.unwrap_or(false),
        page.after,
        page.fetch(),
    )
    .await?;
    Ok(Json(List::from_rows(&page, rows, |p| p.id, |p| view(&p))))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A new version of a prompt.")]
pub struct PromptVersionCreate {
    #[doc = "The messages: system messages first, then `user` and `assistant` turns; 1 to 64,\n\
        at most 128 KiB of text together."]
    pub messages: Vec<PromptMessage>,
    #[doc = "Defaults for variables the messages use. Variables left out here need a value in\n\
        every request."]
    #[serde(default)]
    pub variables: Vec<PromptVariable>,
    #[doc = "Settings for the requests it fills in."]
    #[serde(default)]
    pub settings: PromptSettings,
    #[doc = "What changed, in a few words; up to 300 characters."]
    #[serde(default)]
    pub note: String,
    #[doc = "Labels to point at the new version, such as `production`, moved from the\n\
        version they point to now."]
    #[serde(default)]
    pub labels: Vec<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A new prompt, with its first version if given.")]
pub struct PromptCreate {
    #[doc = "The name requests use: lowercase letters, digits and single hyphens, up to 64\n\
        characters, unique among the project's prompts that aren't archived."]
    #[schema(example = "support-reply")]
    pub name: String,
    #[doc = "What it is for; up to 300 characters."]
    #[serde(default)]
    pub description: String,
    #[doc = "Its first version."]
    pub version: Option<PromptVersionCreate>,
}

fn check_text(param: &str, text: &str, max: usize) -> ApiResult<String> {
    let text = text.trim();
    if text.chars().count() > max {
        return Err(ApiError::invalid(
            param,
            format!("`{param}` holds at most {max} characters."),
        ));
    }
    Ok(text.to_owned())
}

fn check_label(param: &str, label: &str) -> ApiResult<()> {
    if label == core::LATEST {
        return Err(ApiError::invalid(
            param,
            "`latest` always means the newest version; choose another label.",
        ));
    }
    if !core::valid_label(label) {
        return Err(ApiError::invalid(
            param,
            "A label uses lowercase letters, digits and single hyphens, up to 36 characters.",
        ));
    }
    Ok(())
}

struct Checked {
    template: Template,
    note: String,
    labels: Vec<String>,
}

fn check_version(v: PromptVersionCreate, scope: &str) -> ApiResult<Checked> {
    let at = |p: &str| {
        if scope.is_empty() {
            p.to_owned()
        } else {
            format!("{scope}.{p}")
        }
    };
    let messages = v
        .messages
        .into_iter()
        .map(|m| Turn {
            role: m.role.into(),
            content: m.content,
        })
        .collect();
    let defaults: Vec<Variable> = v
        .variables
        .into_iter()
        .map(|d| Variable {
            name: d.name,
            default: d.default,
        })
        .collect();
    let template = Template::new(messages, &defaults, v.settings.into())
        .map_err(|e| ApiError::invalid(&at(&e.param), e.message))?;
    let note = check_text(&at("note"), &v.note, core::NOTE_MAX)?;
    let mut labels: Vec<String> = Vec::new();
    for (i, l) in v.labels.into_iter().enumerate() {
        check_label(&at(&format!("labels[{i}]")), &l)?;
        if !labels.contains(&l) {
            labels.push(l);
        }
    }
    Ok(Checked {
        template,
        note,
        labels,
    })
}

async fn add_version(
    tx: &mut PgConnection,
    ctx: &Ctx,
    prompt: &Prompt,
    v: Checked,
) -> ApiResult<Version> {
    if prompt.latest >= core::VERSIONS_MAX {
        return Err(ApiError::Conflict(
            "A prompt holds at most 1,000 versions; add a new prompt.".into(),
        ));
    }
    let existing = store::count_labels(&mut *tx, prompt.id).await?;
    let known = labels(prompt);
    let new = v
        .labels
        .iter()
        .filter(|l| !known.iter().any(|k| &&k.label == l))
        .count();
    if existing + i64::try_from(new).unwrap_or(i64::MAX) > core::LABELS_MAX {
        return Err(ApiError::Conflict(
            "A prompt has at most 20 labels; remove one first.".into(),
        ));
    }
    let t = &v.template;
    let id = PromptVersionId::new().uuid();
    let messages = serde_json::to_value(&t.messages).map_err(ApiError::internal)?;
    let variables = serde_json::to_value(&t.variables).map_err(ApiError::internal)?;
    let settings = serde_json::to_value(&t.settings).map_err(ApiError::internal)?;
    let by = ctx.acting_user().map(|u| u.uuid());
    store::insert_version(
        &mut *tx,
        &NewVersion {
            id,
            org_id: prompt.org_id,
            project_id: prompt.project_id,
            prompt_id: prompt.id,
            messages: &messages,
            variables: &variables,
            settings: &settings,
            note: &v.note,
            created_by: by,
            at: ctx.now,
        },
    )
    .await?;
    for label in &v.labels {
        store::set_label(&mut *tx, prompt.id, label, id, by, ctx.now).await?;
    }
    store::touch(&mut *tx, prompt.id, ctx.now).await?;
    store::version(&mut *tx, prompt.id, prompt.latest + 1)
        .await?
        .ok_or_else(|| ApiError::not_found("version"))
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/prompts",
    summary = "Adds a prompt, with its first version if given.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    request_body = PromptCreate,
    responses((status = 201, body = PromptView))
)]
pub async fn create(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Body(req): Body<PromptCreate>,
) -> ApiResult<(StatusCode, Json<PromptView>)> {
    let project = ensure_active(&ctx, ARCHIVED)?;
    let name = req.name.trim().to_owned();
    if !core::valid_name(&name) {
        return Err(ApiError::invalid(
            "name",
            "A name uses lowercase letters, digits and single hyphens, up to 64 characters.",
        ));
    }
    let description = check_text("description", &req.description, core::DESCRIPTION_MAX)?;
    let first = req
        .version
        .map(|v| check_version(v, "version"))
        .transpose()?;
    let org = ctx.org()?.org.id;
    let id = PromptId::new();
    let mut tx = state.pg.begin().await?;
    lock_names(&mut tx, project).await?;
    if store::count_active(&mut *tx, project).await? >= core::PROMPTS_MAX {
        return Err(ApiError::Conflict(
            "A project holds at most 500 prompts; archive one first.".into(),
        ));
    }
    if store::name_taken(&mut *tx, project, &name).await? {
        return Err(ApiError::Conflict(
            "Another prompt of this project has this name.".into(),
        ));
    }
    store::insert(
        &mut *tx,
        &NewPrompt {
            id: id.uuid(),
            org_id: org,
            project_id: project,
            name: &name,
            description: &description,
            created_by: ctx.acting_user().map(|u| u.uuid()),
            at: ctx.now,
        },
    )
    .await?;
    let mut row = get_row(&mut tx, project, id.uuid()).await?;
    let first = match first {
        Some(v) => {
            let version = add_version(&mut tx, &ctx, &row, v).await?;
            row = get_row(&mut tx, project, id.uuid()).await?;
            Some(version_view(&version, &row))
        }
        None => None,
    };
    let prompt = view(&row);
    ctx.audit(Some(ctx.org()?.id()), Action::PromptCreate)
        .target("prompt", id)
        .after(json!({ "prompt": &prompt, "version": first }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    forget(&state, project, row.id, &row.name).await;
    Ok((StatusCode::CREATED, Json(prompt)))
}

// Two creates with one name would both see it free; the partial unique index would refuse the
// second with a database error instead of the message above.
async fn lock_names(tx: &mut PgConnection, project: Uuid) -> ApiResult<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('prompt_names:' || $1::text))")
        .bind(project)
        .execute(&mut *tx)
        .await
        .map_err(kaeso_store::StoreError::from)?;
    Ok(())
}

async fn get_row(tx: &mut PgConnection, project: Uuid, id: Uuid) -> ApiResult<Prompt> {
    store::get(&mut *tx, project, id)
        .await?
        .ok_or_else(|| ApiError::not_found("prompt"))
}

/// A prompt by id, archived or not, or by the name of one that isn't archived.
async fn find(db: &mut PgConnection, ctx: &Ctx, key: &str) -> ApiResult<Prompt> {
    let project = ctx.project()?.project.id;
    let id = match key.parse::<PromptId>() {
        Ok(id) => Some(id.uuid()),
        Err(_) if core::valid_name(key) => store::id_by_name(&mut *db, project, key).await?,
        Err(_) => None,
    };
    match id {
        Some(id) => store::get(&mut *db, project, id).await?,
        None => None,
    }
    .ok_or_else(|| ApiError::not_found("prompt"))
}

/// Locks a prompt that isn't archived for a change.
async fn lock_active(tx: &mut PgConnection, ctx: &Ctx, key: &str) -> ApiResult<Prompt> {
    let found = find(tx, ctx, key).await?;
    store::lock(&mut *tx, found.project_id, found.id).await?;
    let row = get_row(tx, found.project_id, found.id).await?;
    if row.archived_at.is_some() {
        return Err(ApiError::Conflict(PROMPT_ARCHIVED.into()));
    }
    Ok(row)
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/prompts/{prompt}",
    summary = "One prompt, by id or by the name of one that isn't archived.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("prompt" = String, Path)),
    responses((status = 200, body = PromptView))
)]
pub async fn get(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, key)): Path<(String, String, String)>,
) -> ApiResult<Json<PromptView>> {
    let mut db = state.pg.acquire().await?;
    Ok(Json(view(&find(&mut db, &ctx, &key).await?)))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "Changes to a prompt.")]
pub struct PromptUpdate {
    #[doc = "What it is for; up to 300 characters."]
    pub description: Option<String>,
}

#[utoipa::path(
    patch,
    path = "/orgs/{org}/projects/{project}/prompts/{prompt}",
    summary = "Changes a prompt's description.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("prompt" = String, Path)),
    request_body = PromptUpdate,
    responses((status = 200, body = PromptView))
)]
pub async fn update(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, key)): Path<(String, String, String)>,
    Body(req): Body<PromptUpdate>,
) -> ApiResult<Json<PromptView>> {
    let project = ensure_active(&ctx, ARCHIVED)?;
    let mut tx = state.pg.begin().await?;
    let before = lock_active(&mut tx, &ctx, &key).await?;
    if let Some(d) = req.description {
        let d = check_text("description", &d, core::DESCRIPTION_MAX)?;
        store::set_description(&mut *tx, project, before.id, &d, ctx.now).await?;
    }
    let after = get_row(&mut tx, project, before.id).await?;
    ctx.audit(Some(ctx.org()?.id()), Action::PromptUpdate)
        .target("prompt", PromptId::from_uuid(after.id))
        .before(json!({ "description": before.description }))
        .after(json!({ "description": after.description }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok(Json(view(&after)))
}

#[utoipa::path(
    delete,
    path = "/orgs/{org}/projects/{project}/prompts/{prompt}",
    summary = "Archives a prompt: requests can no longer use it and its name is free again. Its \
    versions and their usage stay readable. Permanent.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("prompt" = String, Path)),
    responses((status = 200, body = PromptView))
)]
pub async fn archive(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, key)): Path<(String, String, String)>,
) -> ApiResult<Json<PromptView>> {
    let project = ensure_active(&ctx, ARCHIVED)?;
    let mut tx = state.pg.begin().await?;
    let row = lock_active(&mut tx, &ctx, &key).await?;
    store::archive(&mut *tx, project, row.id, ctx.now).await?;
    let after = get_row(&mut tx, project, row.id).await?;
    ctx.audit(Some(ctx.org()?.id()), Action::PromptArchive)
        .target("prompt", PromptId::from_uuid(row.id))
        .before(json!({ "name": row.name }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    forget(&state, project, row.id, &row.name).await;
    Ok(Json(view(&after)))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct VersionPage {
    #[doc = "How many versions to return, 1 to 100. Default 20."]
    #[param(minimum = 1, maximum = 100, example = 20)]
    pub limit: Option<u32>,
    #[doc = "The `next_cursor` of the previous page."]
    pub after: Option<String>,
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/prompts/{prompt}/versions",
    summary = "A prompt's versions, newest first.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("prompt" = String, Path), VersionPage),
    responses((status = 200, body = List<PromptVersionView>))
)]
pub async fn versions(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, key)): Path<(String, String, String)>,
    Query(q): Query<VersionPage>,
) -> ApiResult<Json<List<PromptVersionView>>> {
    let page = PageParams {
        limit: q.limit,
        after: q.after,
    }
    .page_by(|c| c.parse::<i32>().ok().filter(|v| *v > 0))?;
    let mut db = state.pg.acquire().await?;
    let prompt = find(&mut db, &ctx, &key).await?;
    let rows = store::versions(&mut *db, prompt.id, page.after, page.fetch()).await?;
    Ok(Json(List::from_page(
        &page,
        rows,
        |v| v.version.to_string(),
        |v| version_view(&v, &prompt),
    )))
}

async fn version_of(db: &mut PgConnection, prompt: &Prompt, pick: &str) -> ApiResult<Version> {
    let pick = Pick::parse(pick).ok_or_else(|| ApiError::not_found("version"))?;
    match pick {
        Pick::Version(n) => store::version(&mut *db, prompt.id, n).await?,
        Pick::Label(l) => store::labelled(&mut *db, prompt.id, &l).await?,
        Pick::Latest => store::latest(&mut *db, prompt.id).await?,
    }
    .ok_or_else(|| ApiError::not_found("version"))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/prompts/{prompt}/versions/{version}",
    summary = "One version of a prompt, by its number, a label or `latest`.",
    tag = "projects",
    params(
        ("org" = OrgId, Path),
        ("project" = ProjectId, Path),
        ("prompt" = String, Path),
        ("version" = String, Path, description = "A version number, a label or `latest`.")
    ),
    responses((status = 200, body = PromptVersionView))
)]
pub async fn version(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, key, pick)): Path<(String, String, String, String)>,
) -> ApiResult<Json<PromptVersionView>> {
    let mut db = state.pg.acquire().await?;
    let prompt = find(&mut db, &ctx, &key).await?;
    let v = version_of(&mut db, &prompt, &pick).await?;
    Ok(Json(version_view(&v, &prompt)))
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/prompts/{prompt}/versions",
    summary = "Adds the next version of a prompt.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("prompt" = String, Path)),
    request_body = PromptVersionCreate,
    responses((status = 201, body = PromptVersionView))
)]
pub async fn create_version(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, key)): Path<(String, String, String)>,
    Body(req): Body<PromptVersionCreate>,
) -> ApiResult<(StatusCode, Json<PromptVersionView>)> {
    let project = ensure_active(&ctx, ARCHIVED)?;
    let checked = check_version(req, "")?;
    let mut tx = state.pg.begin().await?;
    let prompt = lock_active(&mut tx, &ctx, &key).await?;
    let moved: Vec<serde_json::Value> = labels(&prompt)
        .into_iter()
        .filter(|l| checked.labels.contains(&l.label))
        .map(|l| json!({ "label": l.label, "version": l.version }))
        .collect();
    let version = add_version(&mut tx, &ctx, &prompt, checked).await?;
    let after = get_row(&mut tx, project, prompt.id).await?;
    let v = version_view(&version, &after);
    ctx.audit(Some(ctx.org()?.id()), Action::PromptVersionCreate)
        .target("prompt", PromptId::from_uuid(prompt.id))
        .before(json!({ "labels": moved }))
        .after(&v)
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    forget(&state, project, prompt.id, &prompt.name).await;
    Ok((StatusCode::CREATED, Json(v)))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "The version a label points to.")]
pub struct PromptLabelSet {
    #[doc = "The version number."]
    #[schema(example = 3)]
    pub version: i32,
}

#[utoipa::path(
    put,
    path = "/orgs/{org}/projects/{project}/prompts/{prompt}/labels/{label}",
    summary = "Points a label at a version, adding the label or moving it. Requests that name the \
    label get that version from then on.",
    tag = "projects",
    params(
        ("org" = OrgId, Path),
        ("project" = ProjectId, Path),
        ("prompt" = String, Path),
        ("label" = String, Path, description = "The label, such as `production`.")
    ),
    request_body = PromptLabelSet,
    responses((status = 200, body = PromptView))
)]
pub async fn set_label(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, key, label)): Path<(String, String, String, String)>,
    Body(req): Body<PromptLabelSet>,
) -> ApiResult<Json<PromptView>> {
    let project = ensure_active(&ctx, ARCHIVED)?;
    check_label("label", &label)?;
    let mut tx = state.pg.begin().await?;
    let prompt = lock_active(&mut tx, &ctx, &key).await?;
    let version = store::version(&mut *tx, prompt.id, req.version)
        .await?
        .ok_or_else(|| ApiError::invalid("version", "The prompt has no such version."))?;
    let before = labels(&prompt).into_iter().find(|l| l.label == label);
    if before.is_none() && store::count_labels(&mut *tx, prompt.id).await? >= core::LABELS_MAX {
        return Err(ApiError::Conflict(
            "A prompt has at most 20 labels; remove one first.".into(),
        ));
    }
    let by = ctx.acting_user().map(|u| u.uuid());
    store::set_label(&mut *tx, prompt.id, &label, version.id, by, ctx.now).await?;
    store::touch(&mut *tx, prompt.id, ctx.now).await?;
    let after = get_row(&mut tx, project, prompt.id).await?;
    ctx.audit(Some(ctx.org()?.id()), Action::PromptLabelMove)
        .target("prompt", PromptId::from_uuid(prompt.id))
        .before(json!({ "label": label, "version": before.map(|b| b.version) }))
        .after(json!({ "label": label, "version": version.version }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    forget(&state, project, prompt.id, &prompt.name).await;
    Ok(Json(view(&after)))
}

#[utoipa::path(
    delete,
    path = "/orgs/{org}/projects/{project}/prompts/{prompt}/labels/{label}",
    summary = "Removes a label. Requests that name it are refused from then on.",
    tag = "projects",
    params(
        ("org" = OrgId, Path),
        ("project" = ProjectId, Path),
        ("prompt" = String, Path),
        ("label" = String, Path, description = "The label.")
    ),
    responses((status = 200, body = PromptView))
)]
pub async fn remove_label(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, key, label)): Path<(String, String, String, String)>,
) -> ApiResult<Json<PromptView>> {
    let project = ensure_active(&ctx, ARCHIVED)?;
    let mut tx = state.pg.begin().await?;
    let prompt = lock_active(&mut tx, &ctx, &key).await?;
    let version = store::remove_label(&mut *tx, prompt.id, &label)
        .await?
        .ok_or_else(|| ApiError::not_found("label"))?;
    store::touch(&mut *tx, prompt.id, ctx.now).await?;
    let after = get_row(&mut tx, project, prompt.id).await?;
    ctx.audit(Some(ctx.org()?.id()), Action::PromptLabelRemove)
        .target("prompt", PromptId::from_uuid(prompt.id))
        .before(json!({ "label": label, "version": version }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    forget(&state, project, prompt.id, &prompt.name).await;
    Ok(Json(view(&after)))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct UsageRange {
    #[doc = "From (inclusive), RFC 3339; default 30 days before `to`."]
    pub from: Option<String>,
    #[doc = "To (exclusive), RFC 3339; default now. At most 400 days after `from`."]
    pub to: Option<String>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "The feedback scores one version's requests got under one name.")]
pub struct PromptScoreView {
    #[doc = "The score's name."]
    #[schema(example = "helpful")]
    pub name: String,
    #[doc = "How many requests have it."]
    pub count: u64,
    #[doc = "Their mean, from 0 to 1."]
    pub mean: f64,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "What one version of a prompt served in a range.")]
pub struct PromptVersionUsage {
    #[doc = "The version."]
    pub version: u32,
    #[doc = "Requests filled in from it."]
    pub requests: u64,
    #[doc = "Of those, the ones that failed."]
    pub failed: u64,
    #[doc = "Input tokens."]
    pub input_tokens: u64,
    #[doc = "Output tokens."]
    pub output_tokens: u64,
    #[doc = "Cost in USD, as a decimal string."]
    #[schema(example = "0.0421")]
    pub cost: String,
    #[doc = "The cost in the organization's currency, at each day's rate; `null` when a\n\
        day's rate is missing."]
    pub converted_cost: Option<String>,
    #[doc = "The organization's currency."]
    #[schema(example = "USD")]
    pub currency: String,
    #[doc = "The mean duration in milliseconds; `null` without a measured request."]
    pub mean_duration_ms: Option<u64>,
    #[doc = "Its latest request in the range."]
    #[serde(with = "time::serde::rfc3339")]
    pub last_used_at: OffsetDateTime,
    #[doc = "The feedback scores of its requests, by name."]
    pub feedback: Vec<PromptScoreView>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "What a prompt's versions served in a range, from the request log.")]
pub struct PromptUsage {
    #[doc = "From."]
    #[serde(with = "time::serde::rfc3339")]
    pub from: OffsetDateTime,
    #[doc = "To."]
    #[serde(with = "time::serde::rfc3339")]
    pub to: OffsetDateTime,
    #[doc = "Each version that served a request in the range, newest first."]
    pub versions: Vec<PromptVersionUsage>,
}

fn instant(param: &str, s: &str) -> ApiResult<OffsetDateTime> {
    OffsetDateTime::parse(s, &time::format_description::well_known::Rfc3339)
        .map_err(|_| ApiError::invalid(param, format!("`{param}` must be an RFC 3339 time.")))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/prompts/{prompt}/usage",
    summary = "What each version of a prompt served: requests, failures, tokens, cost, duration \
    and feedback scores.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("prompt" = String, Path), UsageRange),
    responses((status = 200, body = PromptUsage))
)]
pub async fn usage(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, key)): Path<(String, String, String)>,
    Query(range): Query<UsageRange>,
) -> ApiResult<Json<PromptUsage>> {
    let to = range
        .to
        .as_deref()
        .map(|t| instant("to", t))
        .transpose()?
        .unwrap_or(ctx.now);
    let from = range
        .from
        .as_deref()
        .map(|t| instant("from", t))
        .transpose()?
        .unwrap_or(to - Duration::days(USAGE_DAYS));
    if from >= to || to - from > Duration::days(USAGE_MAX_DAYS) {
        return Err(ApiError::invalid(
            "from",
            "`from` must come before `to`, at most 400 days earlier.",
        ));
    }
    let prompt = {
        let mut db = state.pg.acquire().await?;
        find(&mut db, &ctx, &key).await?
    };
    let org = ctx.org()?.org.id;
    let ch = crate::platform::logs::log_store(&state)?;
    let (days, scores) = tokio::try_join!(
        kaeso_store::clickhouse::prompts::usage(ch, org, prompt.project_id, prompt.id, from, to),
        kaeso_store::clickhouse::prompts::scores(ch, org, prompt.project_id, prompt.id, from, to),
    )
    .map_err(crate::platform::logs::unavailable)?;
    let money = Money::of(&state, &ctx.org()?.org.currency);
    let mut sums: Vec<Sum> = Vec::new();
    for d in days {
        let cost = kaeso_core::cost::cost_from_raw(d.cost);
        let day = OffsetDateTime::from_unix_timestamp(d.day_unix).map_or(to.date(), |t| t.date());
        let converted = money.on(cost, day);
        let i = match sums.iter().position(|s| s.version == d.version) {
            Some(i) => i,
            None => {
                sums.push(Sum {
                    version: d.version,
                    requests: 0,
                    failed: 0,
                    input_tokens: 0,
                    output_tokens: 0,
                    cost: Decimal::ZERO,
                    converted: Some(Decimal::ZERO),
                    duration_ms: 0,
                    timed: 0,
                    last_at: d.last_at,
                });
                sums.len() - 1
            }
        };
        let s = &mut sums[i];
        s.requests += d.requests;
        s.failed += d.failed;
        s.input_tokens += d.input_tokens;
        s.output_tokens += d.output_tokens;
        s.cost += cost;
        s.converted = s.converted.zip(converted).map(|(a, b)| a + b);
        s.duration_ms += d.duration_ms;
        s.timed += d.timed;
        s.last_at = s.last_at.max(d.last_at);
    }
    let mut versions: Vec<PromptVersionUsage> = sums
        .into_iter()
        .map(|s| PromptVersionUsage {
            version: s.version,
            requests: s.requests,
            failed: s.failed,
            input_tokens: s.input_tokens,
            output_tokens: s.output_tokens,
            cost: s.cost.normalize().to_string(),
            converted_cost: s.converted.map(|c| money.text(c)),
            currency: money.code.clone(),
            mean_duration_ms: s.duration_ms.checked_div(s.timed),
            last_used_at: s.last_at,
            feedback: scores
                .iter()
                .filter(|f| f.version == s.version)
                .map(|f| PromptScoreView {
                    name: f.name.clone(),
                    count: f.count,
                    mean: f.mean,
                })
                .collect(),
        })
        .collect();
    versions.sort_by(|a, b| b.version.cmp(&a.version));
    Ok(Json(PromptUsage { from, to, versions }))
}

struct Sum {
    version: u32,
    requests: u64,
    failed: u64,
    input_tokens: u64,
    output_tokens: u64,
    cost: Decimal,
    converted: Option<Decimal>,
    duration_ms: u64,
    timed: u64,
    last_at: OffsetDateTime,
}
