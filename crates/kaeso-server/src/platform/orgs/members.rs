use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use kaeso_core::id::{MembershipId, OrgId, UserId};
use kaeso_core::rights::OrgGrant;
use kaeso_store::pg::key_lifecycle::Whose;
use kaeso_store::pg::members::{self, OrgMember};
use kaeso_store::pg::users;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};

use crate::auth::sessions;
use crate::platform::access::{Ctx, OrgScope};
use crate::platform::audit::Action;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::grants::{
    GrantRequest, GrantView, RoleBook, RoleRef, check_org, check_org_peer, lock_roles,
    org_from_store, org_to_store, org_view, requested_role,
};
use crate::platform::json::Body;
use crate::platform::pagination::{List, ShortRowsParams};
use crate::platform::params::{Path, Query, id_param};
use crate::services::keys::{self, By};
use crate::services::managed::Domains;
use crate::state::AppState;

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "A user as listed among members.")]
pub struct MemberUser {
    #[doc = "The user."]
    pub id: UserId,
    #[doc = "Their address; `null` for a deleted user."]
    pub email: Option<String>,
    #[doc = "Their name; `\"Deleted user\"` for a deleted user."]
    pub name: String,
    #[doc = "`active`, `deactivated` or `deleted`."]
    pub state: String,
    #[doc = "The picture's address, under `me/avatars`; `null` without one."]
    #[schema(
        example = "/platform/v1/me/avatars/9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08"
    )]
    pub avatar_url: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "An org member.")]
pub struct MemberView {
    #[doc = "The membership."]
    pub id: MembershipId,
    #[doc = "The user."]
    pub user: MemberUser,
    #[doc = "Their org role and rights."]
    pub grant: GrantView,
    #[doc = "When they joined."]
    #[serde(with = "time::serde::rfc3339")]
    pub joined_at: OffsetDateTime,
    #[doc = "Whether the org manages their account: their address is at one of its\n\
        verified email domains and it has an SSO connection. Otherwise they are\n\
        a guest, who keeps their own way of signing in."]
    pub managed: bool,
}

impl MemberView {
    pub fn from_row(m: &OrgMember, grant: &OrgGrant, domains: &Domains) -> MemberView {
        let role = RoleRef::of_org(&m.grant());
        MemberView {
            managed: domains
                .manager(m.email.as_deref())
                .is_some_and(|(org, _)| org == m.org_id),
            id: MembershipId::from_uuid(m.id),
            user: MemberUser {
                id: UserId::from_uuid(m.user_id),
                email: m.email.clone(),
                name: crate::platform::views::display_name(m.name.as_deref()),
                state: m.user_state.clone(),
                avatar_url: crate::platform::views::avatar_url(m.avatar.as_deref()),
            },
            grant: org_view(grant, role),
            joined_at: m.created_at,
        }
    }
}

pub(crate) fn grant_of(m: &OrgMember) -> ApiResult<OrgGrant> {
    org_from_store(&m.grant())
}

pub(crate) fn view(m: &OrgMember, domains: &Domains) -> ApiResult<MemberView> {
    Ok(MemberView::from_row(m, &grant_of(m)?, domains))
}

pub(crate) async fn domains(state: &AppState, org: uuid::Uuid) -> ApiResult<Domains> {
    Ok(Domains::load(&state.pg, Some(org)).await?)
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct MemberFilter {
    #[doc = "Only members with this org role: a built-in role's name or a custom\n\
        role's id (`role_…`)."]
    #[serde(default, deserialize_with = "crate::platform::params::text")]
    pub role: Option<String>,
    #[doc = "Deprecated: only members with this built-in org role; use `role`. Removed in 0.13.0."]
    #[serde(default, deserialize_with = "crate::platform::params::text")]
    pub preset: Option<String>,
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
    path = "/orgs/{org}/members",
    summary = "The org's members.",
    tag = "orgs",
    params(("org" = OrgId, Path), ShortRowsParams, MemberFilter),
    responses((status = 200, body = List<MemberView>))
)]
pub async fn list(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
    Query(page): Query<ShortRowsParams>,
    Query(filter): Query<MemberFilter>,
) -> ApiResult<Json<List<MemberView>>> {
    let page = page.page_of(filter.ids.as_deref())?;
    let (preset, role) = match filter.role.as_deref().or(filter.preset.as_deref()) {
        None => (None, None),
        Some(r) if r.starts_with("role_") => {
            let id: kaeso_core::id::RoleId = r
                .parse()
                .map_err(|_| ApiError::invalid("role", "`role` is not a role id."))?;
            (None, Some(id.uuid()))
        }
        Some(r) => (Some(r), None),
    };
    let rows = members::list_org(
        &state.pg,
        ctx.org()?.org.id,
        page.after,
        page.fetch(),
        preset,
        role,
        filter.ids.as_deref(),
    )
    .await?;
    let list = List::from_rows(&page, rows, |m| m.id, |m| m);
    let domains = domains(&state, ctx.org()?.org.id).await?;
    Ok(Json(List {
        data: list
            .data
            .iter()
            .map(|m| view(m, &domains))
            .collect::<ApiResult<_>>()?,
        has_more: list.has_more,
        next_cursor: list.next_cursor,
    }))
}

async fn member(db: impl sqlx::PgExecutor<'_>, ctx: &Ctx, user: &str) -> ApiResult<OrgMember> {
    members::get_org(
        db,
        ctx.org()?.org.id,
        id_param::<UserId>(user, "member")?.uuid(),
    )
    .await?
    .ok_or_else(|| ApiError::not_found("member"))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/members/{user}",
    summary = "One member.",
    tag = "orgs",
    params(("org" = OrgId, Path), ("user" = UserId, Path)),
    responses((status = 200, body = MemberView))
)]
pub async fn get(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, user)): Path<(String, String)>,
) -> ApiResult<Json<MemberView>> {
    let domains = domains(&state, ctx.org()?.org.id).await?;
    Ok(Json(view(
        &member(&state.pg, &ctx, &user).await?,
        &domains,
    )?))
}

#[utoipa::path(
    patch,
    path = "/orgs/{org}/members/{user}",
    summary = "Changes a member's org role and individual rights. Only rights the\n\
    caller holds can be given, only to a member whose rights the caller all\n\
    holds; only owners change owners.",
    tag = "orgs",
    params(("org" = OrgId, Path), ("user" = UserId, Path)),
    request_body = GrantRequest,
    responses((status = 200, body = MemberView))
)]
pub async fn update(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, user)): Path<(String, String)>,
    Body(req): Body<GrantRequest>,
) -> ApiResult<Json<MemberView>> {
    let scope = ctx.org()?;
    let user_id = id_param::<UserId>(&user, "member")?.uuid();
    let mut tx = state.pg.begin().await?;
    kaeso_store::pg::groups::lock_org(&mut *tx, scope.org.id).await?;
    // The owner checks below hold only on a row read under the owner lock: a role read before it
    // can be one a transfer or a removal has changed meanwhile, which could leave no owner.
    members::lock_owners(&mut tx, scope.org.id).await?;
    let locked = members::lock_org(&mut *tx, scope.org.id, user_id)
        .await?
        .ok_or_else(|| ApiError::not_found("member"))?;
    lock_roles(
        &mut tx,
        scope.org.id,
        &[locked.role_id, requested_role(&req)],
    )
    .await?;
    let target = member(&mut *tx, &ctx, &user).await?;
    let before = grant_of(&target)?;
    let (after, role) = RoleBook::load(&mut *tx, scope.org.id)
        .await?
        .org_grant(&req)?;
    let after = OrgGrant {
        group: before.group,
        group_every_project: before.group_every_project,
        ..after
    };
    if (before.is_owner() || after.is_owner()) && !scope.is_owner() {
        return Err(ApiError::PermissionDenied(
            "Only owners can make someone an owner or change an owner's role.".into(),
        ));
    }
    check_org_peer(scope, &before)?;
    check_org(scope, Some(&before), &after)?;
    if before.is_owner()
        && !after.is_owner()
        && members::count_owners(&mut *tx, scope.org.id).await? <= 1
    {
        return Err(ApiError::Conflict(
            "This is the organization's last owner; make someone else an owner first.".into(),
        ));
    }
    if !members::update_org(
        &mut *tx,
        scope.org.id,
        target.user_id,
        &org_to_store(&after),
    )
    .await?
    {
        return Err(ApiError::not_found("member"));
    }
    ctx.audit(Some(scope.id()), Action::MemberRightsUpdate)
        .target("user", UserId::from_uuid(target.user_id))
        .before(org_view(&before, RoleRef::of_org(&target.grant())))
        .after(org_view(&after, role))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    crate::services::keys::forget_user_in_org(&state, scope.org.id, target.user_id).await;
    let domains = domains(&state, scope.org.id).await?;
    Ok(Json(view(
        &member(&state.pg, &ctx, &user).await?,
        &domains,
    )?))
}

#[utoipa::path(
    delete,
    path = "/orgs/{org}/members/{user}",
    summary = "Removes a member from the org and its projects and archives their user\n\
    keys in the org. Owners are removed only by owners; the last owner never.",
    tag = "orgs",
    params(("org" = OrgId, Path), ("user" = UserId, Path)),
    responses((status = 204, description = "Removed."))
)]
pub async fn remove(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, user)): Path<(String, String)>,
) -> ApiResult<StatusCode> {
    let scope = ctx.org()?;
    let user = id_param::<UserId>(&user, "member")?;
    remove_member(&state, &ctx, scope.id(), user, Removal::By(scope)).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) enum Removal<'a> {
    By(&'a OrgScope),
    Leaving,
}

pub(crate) async fn remove_member(
    state: &AppState,
    ctx: &Ctx,
    org: OrgId,
    user: UserId,
    removal: Removal<'_>,
) -> ApiResult<()> {
    let mut tx = state.pg.begin().await?;
    kaeso_store::pg::groups::lock_org(&mut *tx, org.uuid()).await?;
    // Read the member under the owner lock, so a role change that committed while this waited
    // counts for the owner checks.
    members::lock_owners(&mut tx, org.uuid()).await?;
    users::hold(&mut tx, user.uuid()).await?;
    let target = members::lock_org(&mut *tx, org.uuid(), user.uuid())
        .await?
        .ok_or_else(|| {
            ApiError::not_found(match removal {
                Removal::By(_) => "member",
                Removal::Leaving => "membership",
            })
        })?;
    let owner = target.preset == "owner";
    match removal {
        Removal::By(scope) => {
            if owner && !scope.is_owner() {
                return Err(ApiError::PermissionDenied(
                    "Only owners can remove an owner.".into(),
                ));
            }
            check_org_peer(scope, &grant_of(&target)?)?;
            if owner && members::count_owners(&mut *tx, org.uuid()).await? <= 1 {
                return Err(ApiError::Conflict(
                    "This is the organization's last owner; transfer ownership first.".into(),
                ));
            }
        }
        Removal::Leaving => {
            crate::services::users::ensure_can_leave(&mut tx, org.uuid(), user).await?;
        }
    }
    members::delete_org(&mut tx, org.uuid(), target.user_id).await?;
    let theirs = Whose::MemberOfOrg {
        org: org.uuid(),
        user: target.user_id,
    };
    let archived = keys::archive(&mut tx, theirs, By::Caller(ctx)).await?;
    let limited =
        kaeso_store::pg::limits::delete_of_user(&mut *tx, org.uuid(), None, target.user_id).await?;
    let ended = if members::org_count_of_user(&mut *tx, target.user_id).await? == 0 {
        sessions::revoke_all_in(&mut tx, UserId::from_uuid(target.user_id), None, ctx.now).await?
    } else {
        sessions::Ended::default()
    };
    ctx.audit(Some(org), Action::MemberRemove)
        .target("user", UserId::from_uuid(target.user_id))
        .before(serde_json::json!({ "role": RoleRef::of_org(&target.grant()) }))
        .after(serde_json::json!({ "archived_keys": archived.keys.len() }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    archived.forget(state).await;
    for project in limited {
        crate::services::limits::forget(state, project).await;
    }
    ended.forget(state).await;
    Ok(())
}
