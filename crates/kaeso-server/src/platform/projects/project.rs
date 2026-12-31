use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use kaeso_core::id::{OrgId, ProjectId};
use kaeso_core::rights::{OrgRight, ProjectGrant, ProjectPreset, ProjectRight};
use kaeso_store::pg::key_lifecycle::Whose;
use kaeso_store::pg::{avatars, members, projects, service_accounts};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};

use crate::platform::access::Ctx;
use crate::platform::audit::Action;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::grants::project_to_store;
use crate::platform::json::Body;
use crate::platform::networks;
use crate::platform::orgs::security::validate_lifetime;
use crate::platform::pagination::{List, ShortRowsParams};
use crate::platform::params::{Path, Query};
use crate::platform::validate::validate_name;
use crate::services::keys::{self, By};
use crate::state::AppState;

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "A project.")]
pub struct ProjectView {
    #[doc = "Id."]
    pub id: ProjectId,
    #[doc = "The org."]
    pub org_id: OrgId,
    #[doc = "Name."]
    #[schema(example = "Support bot")]
    pub name: String,
    #[doc = "Whether bodies are logged (off when the org or the project turned it off)."]
    pub content_logging: bool,
    #[doc = "The longest lifetime of new keys in days; `null` for the org's limit."]
    pub max_key_lifetime_days: Option<i32>,
    #[doc = "The networks its API keys may be used from, in CIDR notation, within the\n\
        organization's; empty for no list of its own."]
    pub allowed_networks: Vec<String>,
    #[doc = "How many times a request that names a model, and an alias step that sets\n\
        no `retries`, tries the model again when it can't be reached, answers 5xx or\n\
        is overloaded: 0 to 3."]
    #[schema(minimum = 0, maximum = 3)]
    pub retries: u8,
    #[doc = "When archived."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub archived_at: Option<OffsetDateTime>,
    #[doc = "The picture's address, under `me/avatars`; `null` without one."]
    #[schema(
        example = "/platform/v1/me/avatars/9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08"
    )]
    pub avatar_url: Option<String>,
    #[doc = "Created."]
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

impl ProjectView {
    pub fn from_row(p: &projects::Project) -> ProjectView {
        ProjectView {
            id: ProjectId::from_uuid(p.id),
            org_id: OrgId::from_uuid(p.org_id),
            name: p.name.clone(),
            content_logging: p.content_logging,
            max_key_lifetime_days: p.max_key_lifetime_days,
            allowed_networks: networks::shown(&p.allowed_networks),
            retries: u8::try_from(p.retries).unwrap_or(0),
            archived_at: p.archived_at,
            avatar_url: crate::platform::views::avatar_url(p.avatar.as_deref()),
            created_at: p.created_at,
        }
    }
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ProjectFilter {
    #[doc = "Include archived projects (default false)."]
    pub include_archived: Option<bool>,
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects",
    summary = "The org's projects: every project with `projects.view.all` or an org\n\
    role that sees every project, otherwise the projects the caller is a\n\
    member of.",
    tag = "projects",
    params(("org" = OrgId, Path), ShortRowsParams, ProjectFilter),
    responses((status = 200, body = List<ProjectView>))
)]
pub async fn list(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
    Query(page): Query<ShortRowsParams>,
    Query(filter): Query<ProjectFilter>,
) -> ApiResult<Json<List<ProjectView>>> {
    let scope = ctx.org()?;
    let page = page.page()?;
    let see_all = scope.rights.contains(OrgRight::ProjectsViewAll)
        || scope.every_project.contains(ProjectRight::ProjectView);
    let member = if see_all {
        None
    } else {
        ctx.acting_user().map(|u| u.uuid())
    };
    let only = match ctx.agent().and_then(|a| a.grant.org(scope.org.id)) {
        Some(access) if !see_all => access.projects.only(),
        _ => None,
    };
    let rows = projects::list(
        &state.pg,
        scope.org.id,
        member,
        only.as_deref(),
        filter.include_archived.unwrap_or(false),
        page.after,
        page.fetch(),
    )
    .await?;
    Ok(Json(List::from_rows(
        &page,
        rows,
        |p| p.id,
        |p| ProjectView::from_row(&p),
    )))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A new project.")]
pub struct ProjectCreate {
    #[doc = "The name, 1 to 100 characters."]
    #[schema(example = "Support bot")]
    pub name: String,
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects",
    summary = "Creates a project. Its creator becomes its admin.",
    tag = "projects",
    params(("org" = OrgId, Path)),
    request_body = ProjectCreate,
    responses((status = 201, body = ProjectView))
)]
pub async fn create(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
    Body(req): Body<ProjectCreate>,
) -> ApiResult<(StatusCode, Json<ProjectView>)> {
    let scope = ctx.org()?;
    let name = validate_name("name", &req.name)?;
    let id = ProjectId::new();
    let mut tx = state.pg.begin().await?;
    projects::insert(&mut *tx, id.uuid(), scope.org.id, &name).await?;
    if let Some(user) = ctx.acting_user() {
        members::insert_project(
            &mut *tx,
            id.uuid(),
            user.uuid(),
            &project_to_store(&ProjectGrant::preset(ProjectPreset::Admin)),
        )
        .await?;
    }
    let row = projects::get(&mut *tx, scope.org.id, id.uuid())
        .await?
        .ok_or_else(|| ApiError::internal("new project vanished"))?;
    ctx.audit(Some(scope.id()), Action::ProjectCreate)
        .project(id)
        .target("project", id)
        .after(ProjectView::from_row(&row))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(ProjectView::from_row(&row))))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}",
    summary = "The project.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    responses((status = 200, body = ProjectView))
)]
pub async fn get(ctx: Ctx, Path(_p): Path<(String, String)>) -> ApiResult<Json<ProjectView>> {
    Ok(Json(ProjectView::from_row(&ctx.project()?.project)))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "Project changes.")]
pub struct ProjectUpdate {
    #[doc = "A new name, 1 to 100 characters."]
    pub name: Option<String>,
    #[doc = "How many times a request that names a model, and an alias step that sets\n\
        no `retries`, tries the model again after a short-lived failure: 0 to 3."]
    #[schema(minimum = 0, maximum = 3)]
    pub retries: Option<u8>,
}

fn archived() -> ApiError {
    ApiError::Conflict(super::ARCHIVED.into())
}

async fn lock_active(tx: &mut PgConnection, ctx: &Ctx) -> ApiResult<projects::Project> {
    let p = &ctx.project()?.project;
    let row = projects::get_for_update(&mut *tx, p.org_id, p.id)
        .await?
        .ok_or_else(|| ApiError::not_found("project"))?;
    if row.archived_at.is_some() {
        return Err(archived());
    }
    Ok(row)
}

async fn save(
    tx: &mut PgConnection,
    ctx: &Ctx,
    action: Action,
    before: &projects::Project,
    after: &projects::Project,
) -> ApiResult<()> {
    projects::update(&mut *tx, after).await?;
    ctx.audit(Some(ctx.org()?.id()), action)
        .target("project", ProjectId::from_uuid(after.id))
        .before(ProjectView::from_row(before))
        .after(ProjectView::from_row(after))
        .write(tx)
        .await
}

async fn change(
    state: &AppState,
    ctx: &Ctx,
    action: Action,
    change: impl FnOnce(&mut projects::Project) -> ApiResult<()>,
) -> ApiResult<projects::Project> {
    let mut tx = state.pg.begin().await?;
    let before = lock_active(&mut tx, ctx).await?;
    let mut after = before.clone();
    change(&mut after)?;
    save(&mut tx, ctx, action, &before, &after).await?;
    tx.commit().await?;
    Ok(after)
}

#[utoipa::path(
    patch,
    path = "/orgs/{org}/projects/{project}",
    summary = "Renames the project or sets its retries.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    request_body = ProjectUpdate,
    responses((status = 200, body = ProjectView))
)]
pub async fn update(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Body(req): Body<ProjectUpdate>,
) -> ApiResult<Json<ProjectView>> {
    let after = change(&state, &ctx, Action::ProjectUpdate, |p| {
        if let Some(name) = &req.name {
            p.name = validate_name("name", name)?;
        }
        if let Some(retries) = req.retries {
            if retries > kaeso_core::catalogue::route::MAX_RETRIES {
                return Err(ApiError::invalid("retries", "`retries` must be 0 to 3."));
            }
            p.retries = i16::from(retries);
        }
        Ok(())
    })
    .await?;
    if req.retries.is_some() {
        crate::services::catalogue::forget(&state, after.id).await;
    }
    Ok(Json(ProjectView::from_row(&after)))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A project key lifetime policy.")]
pub struct ProjectKeyPolicy {
    #[doc = "The longest lifetime of new keys in days; never above the org's\n\
        maximum; `null` for the org's limit."]
    #[schema(example = 30)]
    pub max_key_lifetime_days: Option<i32>,
}

#[utoipa::path(
    put,
    path = "/orgs/{org}/projects/{project}/key-policy",
    summary = "Sets the project's maximum key lifetime.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    request_body = ProjectKeyPolicy,
    responses((status = 200, body = ProjectView))
)]
pub async fn key_policy(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Body(req): Body<ProjectKeyPolicy>,
) -> ApiResult<Json<ProjectView>> {
    let org_max = ctx.org()?.org.max_key_lifetime_days;
    let after = change(&state, &ctx, Action::ProjectKeyPolicy, |p| {
        let days = validate_lifetime(req.max_key_lifetime_days)?;
        if let (Some(d), Some(org_max)) = (days, org_max)
            && d > org_max
        {
            return Err(ApiError::invalid(
                "max_key_lifetime_days",
                format!("The organization allows at most {org_max} days."),
            ));
        }
        p.max_key_lifetime_days = days;
        Ok(())
    })
    .await?;
    Ok(Json(ProjectView::from_row(&after)))
}

#[utoipa::path(
    put,
    path = "/orgs/{org}/projects/{project}/allowed-networks",
    summary = "Sets the networks the project's API keys may be used from, within the\n\
    organization's; an empty list leaves the organization's alone. Only with a console session.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    request_body = networks::AllowedNetworks,
    responses((status = 200, body = ProjectView))
)]
pub async fn allowed_networks(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Body(req): Body<networks::AllowedNetworks>,
) -> ApiResult<Json<ProjectView>> {
    let nets = networks::parse(&req.allowed_networks)?;
    networks::inside(
        &nets,
        &[(networks::Parent::Org, &ctx.org()?.org.allowed_networks)],
    )?;
    let after = change(&state, &ctx, Action::ProjectAllowedNetworks, |p| {
        p.allowed_networks = nets;
        Ok(())
    })
    .await?;
    crate::services::keys::forget_project(&state, after.id).await;
    crate::portal::auth::forget_in(&state, after.org_id, Some(after.id)).await;
    Ok(Json(ProjectView::from_row(&after)))
}

#[utoipa::path(
    put,
    path = "/orgs/{org}/projects/{project}/avatar",
    summary = "Sets the project's picture: a square PNG, JPEG or WebP image of at most 512 KiB.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    request_body = crate::platform::avatars::AvatarUpload,
    responses((status = 200, body = ProjectView))
)]
pub async fn set_avatar(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Body(req): Body<crate::platform::avatars::AvatarUpload>,
) -> ApiResult<Json<ProjectView>> {
    let mut tx = state.pg.begin().await?;
    let before = lock_active(&mut tx, &ctx).await?;
    let picture = crate::platform::avatars::check(&req)?;
    let mut after = before.clone();
    after.avatar = Some(picture.hash.clone());
    avatars::put(&mut *tx, &picture.hash, picture.content_type, &picture.data).await?;
    save(&mut tx, &ctx, Action::ProjectUpdate, &before, &after).await?;
    if let Some(old) = before.avatar.as_deref().filter(|old| *old != picture.hash) {
        avatars::delete_if_unused(&mut *tx, old).await?;
    }
    tx.commit().await?;
    Ok(Json(ProjectView::from_row(&after)))
}

#[utoipa::path(
    delete,
    path = "/orgs/{org}/projects/{project}/avatar",
    summary = "Removes the project's picture; its initials show again.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    responses((status = 200, body = ProjectView))
)]
pub async fn remove_avatar(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
) -> ApiResult<Json<ProjectView>> {
    let mut tx = state.pg.begin().await?;
    let before = lock_active(&mut tx, &ctx).await?;
    let Some(old) = before.avatar.clone() else {
        return Ok(Json(ProjectView::from_row(&before)));
    };
    let mut after = before.clone();
    after.avatar = None;
    save(&mut tx, &ctx, Action::ProjectUpdate, &before, &after).await?;
    avatars::delete_if_unused(&mut *tx, &old).await?;
    tx.commit().await?;
    Ok(Json(ProjectView::from_row(&after)))
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/archive",
    summary = "Archives the project with all its keys, their own limits and its service\n\
    accounts. Archiving is permanent.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    responses((status = 200, body = ProjectView))
)]
pub async fn archive(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
) -> ApiResult<Json<ProjectView>> {
    let mut tx = state.pg.begin().await?;
    let before = lock_active(&mut tx, &ctx).await?;
    let mut after = before.clone();
    after.archived_at = Some(ctx.now);
    projects::update(&mut *tx, &after).await?;
    let archived = keys::archive(&mut tx, Whose::Project(before.id), By::Caller(&ctx)).await?;
    let accounts = service_accounts::archive_all_in_project(&mut *tx, before.id, ctx.now).await?;
    ctx.audit(Some(ctx.org()?.id()), Action::ProjectArchive)
        .target("project", ProjectId::from_uuid(before.id))
        .after(serde_json::json!({ "archived_keys": archived.keys.len(), "archived_service_accounts": accounts }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    archived.forget(&state).await;
    Ok(Json(ProjectView::from_row(&after)))
}
