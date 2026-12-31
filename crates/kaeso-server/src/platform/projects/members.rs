use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use kaeso_core::id::{MembershipId, OrgId, ProjectId, UserId};
use kaeso_core::rights::{OrgGrant, ProjectGrant};
use kaeso_store::pg::key_lifecycle::Whose;
use kaeso_store::pg::members::{self, ProjectMember};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};

use super::{ARCHIVED, ensure_active};
use crate::platform::access::Ctx;
use crate::platform::audit::Action;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::grants::{
    GrantRequest, GrantView, RoleBook, RoleRef, check_project, check_project_peer, has_own_role,
    lock_roles, org_from_store, project_from_store, project_to_store, project_view, requested_role,
};
use crate::platform::json::Body;
use crate::platform::orgs::members::MemberUser;
use crate::platform::pagination::{List, ShortRowsParams};
use crate::platform::params::{Path, Query, id_param};
use crate::services::keys::{self, By};
use crate::state::AppState;

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "A project member.")]
pub struct ProjectMemberView {
    #[doc = "The membership."]
    pub id: MembershipId,
    #[doc = "The user."]
    pub user: MemberUser,
    #[doc = "Their project role and rights."]
    pub grant: GrantView,
    #[doc = "Whether they have a role of their own here; `false` when only their\n\
        groups make them a member."]
    pub own_role: bool,
    #[doc = "When they joined the project."]
    #[serde(with = "time::serde::rfc3339")]
    pub joined_at: OffsetDateTime,
}

pub(crate) fn grant_of(m: &ProjectMember) -> ApiResult<ProjectGrant> {
    project_from_store(&m.grant())
}

fn view(m: &ProjectMember) -> ApiResult<ProjectMemberView> {
    Ok(ProjectMemberView {
        id: MembershipId::from_uuid(m.id),
        user: MemberUser {
            id: UserId::from_uuid(m.user_id),
            email: m.email.clone(),
            name: crate::platform::views::display_name(m.name.as_deref()),
            state: if m.email.is_some() {
                "active".into()
            } else {
                "deleted".into()
            },
            avatar_url: crate::platform::views::avatar_url(m.avatar.as_deref()),
        },
        grant: project_view(&grant_of(m)?, RoleRef::of_project(&m.grant())),
        own_role: has_own_role(&m.grant()),
        joined_at: m.created_at,
    })
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ProjectMemberFilter {
    #[doc = "Only these people: 1 to 100 ids separated by commas. Ids that aren't in\n\
        this list are left out; `limit` is then 100 by default, and every other filter\n\
        still applies."]
    #[serde(
        default,
        deserialize_with = "crate::platform::params::ids::<UserId, _>"
    )]
    #[param(value_type = Option<String>, example = "usr_01k7a3f8m2xq4v9c5r6t8w0yz1,usr_01k7a3f8m2xq4v9c5r6t8w0yz2")]
    pub ids: Option<Vec<uuid::Uuid>>,
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/members",
    summary = "The project's members.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ShortRowsParams, ProjectMemberFilter),
    responses((status = 200, body = List<ProjectMemberView>))
)]
pub async fn list(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Query(page): Query<ShortRowsParams>,
    Query(f): Query<ProjectMemberFilter>,
) -> ApiResult<Json<List<ProjectMemberView>>> {
    let page = page.page_of(f.ids.as_deref())?;
    let rows = members::list_project(
        &state.pg,
        ctx.project()?.project.id,
        f.ids.as_deref(),
        page.after,
        page.fetch(),
    )
    .await?;
    let list = List::from_rows(&page, rows, |m| m.id, |m| m);
    Ok(Json(List {
        data: list.data.iter().map(view).collect::<ApiResult<_>>()?,
        has_more: list.has_more,
        next_cursor: list.next_cursor,
    }))
}

#[derive(Debug, Deserialize, ToSchema)]
#[schema(description = "An org member to add.")]
pub struct AddMember {
    #[doc = "A member of the org."]
    pub user_id: UserId,
    #[doc = "Their project role and rights."]
    #[serde(flatten)]
    pub grant: GrantRequest,
    #[serde(flatten)]
    #[schema(ignore)]
    pub other: crate::platform::json::NoOtherFields,
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/members",
    summary = "Adds an org member to the project.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    request_body = AddMember,
    responses((status = 201, body = ProjectMemberView))
)]
pub async fn add(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Body(req): Body<AddMember>,
) -> ApiResult<(StatusCode, Json<ProjectMemberView>)> {
    let project = ensure_active(&ctx, ARCHIVED)?;
    let org = ctx.org()?.org.id;
    let mut tx = state.pg.begin().await?;
    kaeso_store::pg::groups::lock_org(&mut *tx, org).await?;
    lock_roles(&mut tx, org, &[requested_role(&req.grant)]).await?;
    let (grant, role) = RoleBook::load(&mut *tx, org)
        .await?
        .project_grant(&req.grant)?;
    check_project(ctx.project()?.rights, None, &grant)?;
    members::get_org(&mut *tx, org, req.user_id.uuid())
        .await?
        .filter(|m| m.user_state == "active")
        .ok_or_else(|| {
            ApiError::invalid(
                "user_id",
                "Only active members of the organization can join its projects.",
            )
        })?;
    if !members::insert_project(
        &mut *tx,
        project,
        req.user_id.uuid(),
        &project_to_store(&grant),
    )
    .await?
    {
        return Err(ApiError::Conflict(
            "The user is already a member of this project.".into(),
        ));
    }
    ctx.audit(Some(ctx.org()?.id()), Action::ProjectMemberAdd)
        .target("user", req.user_id)
        .after(serde_json::json!({ "project": ProjectId::from_uuid(project).to_string(), "grant": project_view(&grant, role) }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    crate::services::keys::forget_user_in_org(&state, ctx.org()?.org.id, req.user_id.uuid()).await;
    // A role of their own lifts the model lists their groups gave them here.
    crate::services::catalogue::forget(&state, project).await;
    let row = members::get_project(&state.pg, project, req.user_id.uuid())
        .await?
        .ok_or_else(|| ApiError::not_found("member"))?;
    Ok((StatusCode::CREATED, Json(view(&row)?)))
}

async fn check_peer(db: impl sqlx::PgExecutor<'_>, ctx: &Ctx, m: &ProjectMember) -> ApiResult<()> {
    let org_grant: Option<OrgGrant> = members::get_org(db, ctx.org()?.org.id, m.user_id)
        .await?
        .map(|o| org_from_store(&o.grant()))
        .transpose()?;
    check_project_peer(
        ctx.org()?,
        ctx.project()?.rights,
        org_grant.as_ref(),
        &grant_of(m)?,
    )
}

async fn member(db: impl sqlx::PgExecutor<'_>, ctx: &Ctx, user: &str) -> ApiResult<ProjectMember> {
    let user: UserId = id_param(user, "member")?;
    members::get_project(db, ctx.project()?.project.id, user.uuid())
        .await?
        .ok_or_else(|| ApiError::not_found("member"))
}

#[utoipa::path(
    patch,
    path = "/orgs/{org}/projects/{project}/members/{user}",
    summary = "Changes a project member's role and individual rights.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("user" = UserId, Path)),
    request_body = GrantRequest,
    responses((status = 200, body = ProjectMemberView))
)]
pub async fn update(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, user)): Path<(String, String, String)>,
    Body(req): Body<GrantRequest>,
) -> ApiResult<Json<ProjectMemberView>> {
    let project = ensure_active(&ctx, ARCHIVED)?;
    let org = ctx.org()?.org.id;
    let mut tx = state.pg.begin().await?;
    kaeso_store::pg::groups::lock_org(&mut *tx, org).await?;
    let current = member(&mut *tx, &ctx, &user).await?;
    lock_roles(&mut tx, org, &[current.role_id, requested_role(&req)]).await?;
    let target = member(&mut *tx, &ctx, &user).await?;
    let before = grant_of(&target)?;
    let (after, role) = RoleBook::load(&mut *tx, org).await?.project_grant(&req)?;
    let after = ProjectGrant {
        group: before.group,
        ..after
    };
    check_peer(&mut *tx, &ctx, &target).await?;
    check_project(ctx.project()?.rights, Some(&before), &after)?;
    if !members::update_project(&mut *tx, project, target.user_id, &project_to_store(&after))
        .await?
    {
        return Err(ApiError::not_found("member"));
    }
    ctx.audit(Some(ctx.org()?.id()), Action::ProjectMemberRightsUpdate)
        .target("user", UserId::from_uuid(target.user_id))
        .before(project_view(&before, RoleRef::of_project(&target.grant())))
        .after(project_view(&after, role))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    crate::services::keys::forget_user_in_org(&state, ctx.org()?.org.id, target.user_id).await;
    // A role of their own lifts the model lists their groups gave them here.
    crate::services::catalogue::forget(&state, project).await;
    Ok(Json(view(&member(&state.pg, &ctx, &user).await?)?))
}

#[utoipa::path(
    delete,
    path = "/orgs/{org}/projects/{project}/members/{user}",
    summary = "Removes a member from the project and archives their keys in it. Their\n\
    model access and limits in the project go with the membership. While a group still\n\
    gives them a role here, only their own role goes and they stay a member.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("user" = UserId, Path)),
    responses((status = 204, description = "Removed."))
)]
pub async fn remove(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, user)): Path<(String, String, String)>,
) -> ApiResult<StatusCode> {
    let project = ensure_active(&ctx, ARCHIVED)?;
    let mut tx = state.pg.begin().await?;
    // Under the group lock, so what groups give here can't change between reading and removing.
    kaeso_store::pg::groups::lock_org(&mut *tx, ctx.org()?.org.id).await?;
    let target = member(&mut *tx, &ctx, &user).await?;
    check_peer(&mut *tx, &ctx, &target).await?;
    if !has_own_role(&target.grant()) {
        return Err(ApiError::Conflict(
            "Only their groups make them a member here; change the groups instead.".into(),
        ));
    }
    if !target.group_presets.is_empty() || !target.group_rights.is_empty() {
        members::keep_project_from_groups(&mut *tx, project, target.user_id).await?;
        ctx.audit(Some(ctx.org()?.id()), Action::ProjectMemberRightsUpdate)
            .target("user", UserId::from_uuid(target.user_id))
            .before(project_view(&grant_of(&target)?, RoleRef::of_project(&target.grant())))
            .after(serde_json::json!({ "project": ProjectId::from_uuid(project).to_string(), "own_role": null, "kept": "groups" }))
            .write(&mut tx)
            .await?;
        tx.commit().await?;
        crate::services::keys::forget_user_in_org(&state, ctx.org()?.org.id, target.user_id).await;
        crate::services::catalogue::forget(&state, project).await;
        return Ok(StatusCode::NO_CONTENT);
    }
    members::delete_project(&mut *tx, project, target.user_id).await?;
    let theirs = Whose::MemberOfProject {
        project,
        user: target.user_id,
    };
    let archived = keys::archive(&mut tx, theirs, By::Caller(&ctx)).await?;
    let limits = kaeso_store::pg::limits::delete_of_user(
        &mut *tx,
        ctx.org()?.org.id,
        Some(project),
        target.user_id,
    )
    .await?;
    ctx.audit(Some(ctx.org()?.id()), Action::ProjectMemberRemove)
        .target("user", UserId::from_uuid(target.user_id))
        .after(serde_json::json!({ "project": ProjectId::from_uuid(project).to_string(), "archived_keys": archived.keys.len() }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    archived.forget(&state).await;
    crate::services::catalogue::forget(&state, project).await;
    if !limits.is_empty() {
        crate::services::limits::forget(&state, project).await;
    }
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/members/{user}",
    summary = "One project member.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("user" = UserId, Path)),
    responses((status = 200, body = ProjectMemberView))
)]
pub async fn get(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, user)): Path<(String, String, String)>,
) -> ApiResult<Json<ProjectMemberView>> {
    Ok(Json(view(&member(&state.pg, &ctx, &user).await?)?))
}
