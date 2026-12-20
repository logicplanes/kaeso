use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use kaeso_core::id::{GroupId, OrgId, UserId};
use kaeso_store::pg::groups::{self as store, Group, Taken};
use kaeso_store::pg::{members, sso_groups};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::platform::access::Ctx;
use crate::platform::audit::Action;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::json::Body;
use crate::platform::orgs::sso_groups::{GroupRule, rule_view};
use crate::platform::pagination::List;
use crate::platform::params::{Path, Query};
use crate::platform::validate::validate_label;
use crate::services::groups::{MAX_GROUPS, MAX_NAME};
use crate::state::AppState;

const SCIM_MANAGED: &str =
    "Your identity provider manages this group through SCIM; change it there.";
const NOT_MANUAL: &str =
    "Sign-ins set this group's members; add people to the group in your identity provider.";

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "A group of the organization's members.")]
pub struct GroupView {
    #[doc = "The group."]
    pub id: GroupId,
    #[doc = "Its name; SCIM keeps it as the identity provider names the group."]
    #[schema(example = "Platform-Team")]
    pub name: String,
    #[doc = "The identity provider's id for the group: the value a sign-in's group\n\
        claim carries, or SCIM's `externalId`; `null` when it has none."]
    #[schema(example = "6f1c2a8e-3b4d-4e5f-8a9b-0c1d2e3f4a5b")]
    pub external_id: Option<String>,
    #[doc = "How it arrived: `scim` (pushed by the identity provider), `sso` (named\n\
        by sign-ins' group claim) or `manual` (made in Kaeso)."]
    #[schema(example = "scim")]
    pub source: String,
    #[doc = "How many people are in it."]
    pub members: i64,
    #[doc = "The last SCIM change to it, or the last sign-in whose claim named it,\n\
        to ten minutes; `null` when neither has happened."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub synced_at: Option<OffsetDateTime>,
    #[doc = "When it was created."]
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[doc = "When its name, identity provider id or source last changed."]
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

impl GroupView {
    fn of(g: &Group, members: i64) -> GroupView {
        GroupView {
            id: GroupId::from_uuid(g.id),
            name: g.display_name.clone(),
            external_id: g.external_id.clone(),
            source: g.source.clone(),
            members,
            synced_at: g.synced_at,
            created_at: g.created_at,
            updated_at: g.updated_at,
        }
    }

    fn of_listed(g: &store::Listed) -> GroupView {
        GroupView {
            id: GroupId::from_uuid(g.id),
            name: g.display_name.clone(),
            external_id: g.external_id.clone(),
            source: g.source.clone(),
            members: g.members,
            synced_at: g.synced_at,
            created_at: g.created_at,
            updated_at: g.updated_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "A person in a group.")]
pub struct GroupMemberView {
    #[doc = "The user."]
    pub user: UserId,
    #[doc = "Their address; `null` for a deleted user."]
    pub email: Option<String>,
    #[doc = "Their name."]
    pub name: String,
    #[doc = "The picture's address, under `me/avatars`; `null` without one."]
    pub avatar_url: Option<String>,
    #[doc = "Whether they are a member of the organization. SCIM keeps the people\n\
        its provider puts into a group while they are deprovisioned; a group\n\
        gives them nothing until they are members again."]
    pub member: bool,
    #[doc = "When they joined the group."]
    #[serde(with = "time::serde::rfc3339")]
    pub added_at: OffsetDateTime,
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "A group with its members and what it gives them.")]
pub struct GroupDetail {
    #[serde(flatten)]
    pub group: GroupView,
    #[doc = "The people in it."]
    pub people: Vec<GroupMemberView>,
    #[doc = "The single sign-on group rules whose value names this group: they set\n\
        roles and project memberships at each sign-in of its members."]
    pub rules: Vec<GroupRule>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct GroupFilter {
    #[doc = "Only the groups this user is in."]
    pub member: Option<UserId>,
}

fn not_found() -> ApiError {
    ApiError::not_found("group")
}

fn taken(t: Taken) -> ApiError {
    ApiError::Conflict(
        match t {
            Taken::ExternalId => "Another group has this identity provider id.",
            Taken::Name => "Another group has this name.",
        }
        .into(),
    )
}

fn external_id(raw: &str) -> ApiResult<String> {
    validate_label("external_id", raw, MAX_NAME)
}

fn shown(g: &Group) -> serde_json::Value {
    serde_json::json!({ "name": g.display_name, "external_id": g.external_id, "source": g.source })
}

async fn group_of(db: &mut sqlx::PgConnection, org: Uuid, id: &str) -> ApiResult<Group> {
    let id: GroupId = id.parse().map_err(|_| not_found())?;
    store::lock(db, org, id.uuid()).await?.ok_or_else(not_found)
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/groups",
    summary = "The organization's groups, by name: from SCIM, from sign-ins' group claim\n\
    and made in Kaeso.",
    tag = "orgs",
    params(("org" = OrgId, Path), GroupFilter),
    responses((status = 200, body = List<GroupView>))
)]
pub async fn list(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
    Query(filter): Query<GroupFilter>,
) -> ApiResult<Json<List<GroupView>>> {
    let org = ctx.org()?.org.id;
    let mut groups = store::list(&state.pg, org).await?;
    if let Some(user) = filter.member {
        let of = store::of_user(&state.pg, org, user.uuid()).await?;
        groups.retain(|g| of.iter().any(|o| o.id == g.id));
    }
    Ok(Json(List::complete(
        groups.iter().map(GroupView::of_listed).collect(),
    )))
}

async fn detail(state: &AppState, g: &Group) -> ApiResult<GroupDetail> {
    let people = store::members(&state.pg, g.org_id, g.id).await?;
    let claim_value = g.external_id.as_deref().unwrap_or(&g.display_name);
    let rules = if g.source == store::MANUAL {
        Vec::new()
    } else {
        sso_groups::rules(&state.pg, g.org_id)
            .await?
            .iter()
            .filter(|r| r.group_value == claim_value)
            .map(rule_view)
            .collect()
    };
    Ok(GroupDetail {
        group: GroupView::of(g, i64::try_from(people.len()).unwrap_or(i64::MAX)),
        people: people
            .into_iter()
            .map(|m| GroupMemberView {
                user: UserId::from_uuid(m.user_id),
                email: m.email,
                name: crate::platform::views::display_name(Some(&m.name)),
                avatar_url: crate::platform::views::avatar_url(m.avatar.as_deref()),
                member: m.member,
                added_at: m.added_at,
            })
            .collect(),
        rules,
    })
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/groups/{group}",
    summary = "One group, with the people in it and the single sign-on rules that name it.",
    tag = "orgs",
    params(("org" = OrgId, Path), ("group" = GroupId, Path)),
    responses((status = 200, body = GroupDetail))
)]
pub async fn get(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, group)): Path<(String, String)>,
) -> ApiResult<Json<GroupDetail>> {
    let org = ctx.org()?.org.id;
    let id: GroupId = group.parse().map_err(|_| not_found())?;
    let g = store::get(&state.pg, org, id.uuid())
        .await?
        .ok_or_else(not_found)?;
    Ok(Json(detail(&state, &g).await?))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A group to make in Kaeso.")]
pub struct GroupCreate {
    #[doc = "Its name, 1 to 256 characters."]
    #[schema(example = "Platform-Team")]
    pub name: String,
    #[doc = "The identity provider's id for the group, as sign-ins' group claim\n\
        carries it. With one, sign-ins set its members and SCIM can take it over;\n\
        without, you add its members here."]
    #[serde(default)]
    pub external_id: Option<String>,
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/groups",
    summary = "Makes a group: one whose members you choose, or, with `external_id`, one\n\
    for an identity provider group before anyone in it signs in.",
    tag = "orgs",
    params(("org" = OrgId, Path)),
    request_body = GroupCreate,
    responses((status = 201, body = GroupDetail))
)]
pub async fn create(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
    Body(req): Body<GroupCreate>,
) -> ApiResult<(StatusCode, Json<GroupDetail>)> {
    let scope = ctx.org()?;
    let name = validate_label("name", &req.name, MAX_NAME)?;
    let external = req.external_id.as_deref().map(external_id).transpose()?;
    let g = Group {
        id: Uuid::now_v7(),
        org_id: scope.org.id,
        display_name: name,
        source: if external.is_some() {
            store::SSO
        } else {
            store::MANUAL
        }
        .to_owned(),
        external_id: external,
        synced_at: None,
        created_at: ctx.now,
        updated_at: ctx.now,
    };
    let mut tx = state.pg.begin().await?;
    store::lock_org(&mut *tx, scope.org.id).await?;
    if store::count(&mut *tx, scope.org.id).await? >= MAX_GROUPS {
        return Err(ApiError::Conflict(format!(
            "An organization can have at most {MAX_GROUPS} groups."
        )));
    }
    store::insert(&mut *tx, &g).await?.map_err(taken)?;
    ctx.audit(Some(scope.id()), Action::GroupCreate)
        .target("group", GroupId::from_uuid(g.id))
        .after(shown(&g))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(detail(&state, &g).await?)))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "Changes to a group made in Kaeso or named by sign-ins.")]
pub struct GroupUpdate {
    #[doc = "Its new name."]
    pub name: Option<String>,
    #[doc = "The identity provider's id for a group sign-ins name; a group made in\n\
        Kaeso can't take one."]
    pub external_id: Option<String>,
}

#[utoipa::path(
    patch,
    path = "/orgs/{org}/groups/{group}",
    summary = "Renames a group, or changes the identity provider id of one sign-ins name.\n\
    SCIM's groups change only in the identity provider.",
    tag = "orgs",
    params(("org" = OrgId, Path), ("group" = GroupId, Path)),
    request_body = GroupUpdate,
    responses((status = 200, body = GroupDetail))
)]
pub async fn update(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, group)): Path<(String, String)>,
    Body(req): Body<GroupUpdate>,
) -> ApiResult<Json<GroupDetail>> {
    let scope = ctx.org()?;
    let mut tx = state.pg.begin().await?;
    store::lock_org(&mut *tx, scope.org.id).await?;
    let before = group_of(&mut tx, scope.org.id, &group).await?;
    if before.source == store::SCIM {
        return Err(ApiError::Conflict(SCIM_MANAGED.into()));
    }
    let mut g = before.clone();
    if let Some(name) = &req.name {
        g.display_name = validate_label("name", name, MAX_NAME)?;
    }
    if let Some(external) = &req.external_id {
        if g.source == store::MANUAL {
            return Err(ApiError::invalid(
                "external_id",
                "A group made in Kaeso takes no identity provider id.",
            ));
        }
        g.external_id = Some(external_id(external)?);
    }
    if g != before {
        g.updated_at = ctx.now;
        store::update(&mut *tx, &g).await?.map_err(taken)?;
        ctx.audit(Some(scope.id()), Action::GroupUpdate)
            .target("group", GroupId::from_uuid(g.id))
            .before(shown(&before))
            .after(shown(&g))
            .write(&mut tx)
            .await?;
    }
    tx.commit().await?;
    Ok(Json(detail(&state, &g).await?))
}

#[utoipa::path(
    delete,
    path = "/orgs/{org}/groups/{group}",
    summary = "Deletes a group made in Kaeso or named by sign-ins; a sign-in whose claim\n\
    names it again brings it back with no members but that person.",
    tag = "orgs",
    params(("org" = OrgId, Path), ("group" = GroupId, Path)),
    responses((status = 204))
)]
pub async fn delete(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, group)): Path<(String, String)>,
) -> ApiResult<StatusCode> {
    let scope = ctx.org()?;
    let mut tx = state.pg.begin().await?;
    store::lock_org(&mut *tx, scope.org.id).await?;
    let g = group_of(&mut tx, scope.org.id, &group).await?;
    if g.source == store::SCIM {
        return Err(ApiError::Conflict(SCIM_MANAGED.into()));
    }
    let people = store::member_ids(&mut *tx, scope.org.id, g.id).await?;
    store::delete(&mut *tx, scope.org.id, g.id).await?;
    let mut before = shown(&g);
    if let Some(o) = before.as_object_mut() {
        o.insert("members".into(), people.len().into());
    }
    ctx.audit(Some(scope.id()), Action::GroupDelete)
        .target("group", GroupId::from_uuid(g.id))
        .before(before)
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn manual_group(tx: &mut sqlx::PgConnection, org: Uuid, group: &str) -> ApiResult<Group> {
    let g = group_of(tx, org, group).await?;
    match g.source.as_str() {
        store::MANUAL => Ok(g),
        store::SCIM => Err(ApiError::Conflict(SCIM_MANAGED.into())),
        _ => Err(ApiError::Conflict(NOT_MANUAL.into())),
    }
}

#[utoipa::path(
    put,
    path = "/orgs/{org}/groups/{group}/members/{user}",
    summary = "Adds a member of the organization to a group made in Kaeso.",
    tag = "orgs",
    params(("org" = OrgId, Path), ("group" = GroupId, Path), ("user" = UserId, Path)),
    responses((status = 200, body = GroupDetail))
)]
pub async fn add_member(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, group, user)): Path<(String, String, String)>,
) -> ApiResult<Json<GroupDetail>> {
    let scope = ctx.org()?;
    let user: UserId = user.parse().map_err(|_| ApiError::not_found("member"))?;
    let mut tx = state.pg.begin().await?;
    store::lock_org(&mut *tx, scope.org.id).await?;
    let g = manual_group(&mut tx, scope.org.id, &group).await?;
    if members::get_org(&mut *tx, scope.org.id, user.uuid())
        .await?
        .is_none()
    {
        return Err(ApiError::not_found("member"));
    }
    let added = store::add_members(&mut *tx, scope.org.id, g.id, &[user.uuid()], ctx.now).await?;
    if !added.is_empty() {
        ctx.audit(Some(scope.id()), Action::GroupMemberAdd)
            .target("user", user)
            .after(serde_json::json!({ "group": GroupId::from_uuid(g.id).to_string(), "name": g.display_name }))
            .write(&mut tx)
            .await?;
    }
    tx.commit().await?;
    Ok(Json(detail(&state, &g).await?))
}

#[utoipa::path(
    delete,
    path = "/orgs/{org}/groups/{group}/members/{user}",
    summary = "Takes a person out of a group made in Kaeso.",
    tag = "orgs",
    params(("org" = OrgId, Path), ("group" = GroupId, Path), ("user" = UserId, Path)),
    responses((status = 200, body = GroupDetail))
)]
pub async fn remove_member(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, group, user)): Path<(String, String, String)>,
) -> ApiResult<Json<GroupDetail>> {
    let scope = ctx.org()?;
    let user: UserId = user.parse().map_err(|_| ApiError::not_found("member"))?;
    let mut tx = state.pg.begin().await?;
    store::lock_org(&mut *tx, scope.org.id).await?;
    let g = manual_group(&mut tx, scope.org.id, &group).await?;
    let removed = store::remove_members(&mut *tx, scope.org.id, g.id, &[user.uuid()]).await?;
    if removed.is_empty() {
        return Err(ApiError::not_found("member"));
    }
    ctx.audit(Some(scope.id()), Action::GroupMemberRemove)
        .target("user", user)
        .before(serde_json::json!({ "group": GroupId::from_uuid(g.id).to_string(), "name": g.display_name }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok(Json(detail(&state, &g).await?))
}
