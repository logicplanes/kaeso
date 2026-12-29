use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use kaeso_core::id::{CatalogueModelId, GroupId, OrgId, ProjectId, RoleId, UserId};
use kaeso_store::pg::groups::{self as store, Group, Taken};
use kaeso_store::pg::{members, sso_groups};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::platform::access::{Ctx, OrgScope};
use crate::platform::audit::Action;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::grants::{RoleBook, check_org, check_project, org_to_store, project_to_store};
use crate::platform::json::Body;
use crate::platform::orgs::sso_groups::{GroupRule, rule_view};
use crate::platform::pagination::List;
use crate::platform::params::{Path, Query};
use crate::platform::validate::validate_label;
use crate::services::groups::{MAX_GROUPS, MAX_NAME, regrant};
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
    #[doc = "What it gives its members, beside their own roles."]
    pub grants: GroupGrants,
    #[doc = "The single sign-on group rules whose value names this group: they set\n\
        roles and project memberships at each sign-in of its members."]
    pub rules: Vec<GroupRule>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(
    description = "What a group gives its members: an organization role and a role in\n\
    projects. Members hold what their groups and their own roles give together."
)]
pub struct GroupGrants {
    #[doc = "The organization role: a built-in role other than `owner`, or a custom\n\
        role's id; `null` for none."]
    #[schema(example = "developer")]
    #[serde(default)]
    pub role: Option<String>,
    #[doc = "Open projects with the role the group's members get there, at most 500."]
    #[serde(default)]
    pub projects: Vec<GroupProject>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A project a group gives a role in.")]
pub struct GroupProject {
    #[doc = "The project."]
    pub project: ProjectId,
    #[doc = "The project role: `admin`, `developer`, `viewer` or a custom project role's id."]
    #[schema(example = "developer")]
    pub role: String,
    #[doc = "The catalogue models of the project the group's members may use there, at most\n\
        1000; `null` or left out for every model, `[]` for none (what is left once every model\n\
        it listed left the catalogue). It narrows only members the group alone\n\
        makes members of the project: the union of their groups' lists applies, and a role\n\
        of their own reaches every model. Their own model list narrows it further."]
    #[serde(default)]
    pub models: Option<Vec<CatalogueModelId>>,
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
    let grants = grants_view(&store::roles(&state.pg, g.org_id, g.id).await?);
    Ok(GroupDetail {
        grants,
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
    // A new identity provider id hands what the group gives to whoever carries that claim value.
    check_group(&mut tx, scope, &before).await?;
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
    check_group(&mut tx, scope, &g).await?;
    let people = store::member_ids(&mut *tx, scope.org.id, g.id).await?;
    let limits = crate::services::groups::limits_of(&mut tx, scope.org.id, g.id).await?;
    store::delete(&mut *tx, scope.org.id, g.id).await?;
    let regranted = regrant(&mut tx, scope.org.id, &people, ctx.now).await?;
    let mut before = shown(&g);
    if let Some(o) = before.as_object_mut() {
        o.insert("members".into(), people.len().into());
        // Its limits go with it.
        if !limits.is_empty() {
            o.insert("limits".into(), limits.clone().into());
        }
    }
    ctx.audit(Some(scope.id()), Action::GroupDelete)
        .target("group", GroupId::from_uuid(g.id))
        .before(before)
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    regranted.forget(&state).await;
    if !limits.is_empty() {
        crate::services::limits::forget_org(&state, scope.org.id).await;
    }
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
    check_group(&mut tx, scope, &g).await?;
    if members::get_org(&mut *tx, scope.org.id, user.uuid())
        .await?
        .is_none()
    {
        return Err(ApiError::not_found("member"));
    }
    let added = store::add_members(&mut *tx, scope.org.id, g.id, &[user.uuid()], ctx.now).await?;
    let regranted = regrant(&mut tx, scope.org.id, &added, ctx.now).await?;
    if !added.is_empty() {
        ctx.audit(Some(scope.id()), Action::GroupMemberAdd)
            .target("user", user)
            .after(serde_json::json!({ "group": GroupId::from_uuid(g.id).to_string(), "name": g.display_name }))
            .write(&mut tx)
            .await?;
    }
    tx.commit().await?;
    regranted.forget(&state).await;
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
    check_group(&mut tx, scope, &g).await?;
    let removed = store::remove_members(&mut *tx, scope.org.id, g.id, &[user.uuid()]).await?;
    if removed.is_empty() {
        return Err(ApiError::not_found("member"));
    }
    let regranted = regrant(&mut tx, scope.org.id, &removed, ctx.now).await?;
    ctx.audit(Some(scope.id()), Action::GroupMemberRemove)
        .target("user", user)
        .before(serde_json::json!({ "group": GroupId::from_uuid(g.id).to_string(), "name": g.display_name }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    regranted.forget(&state).await;
    Ok(Json(detail(&state, &g).await?))
}

/// The most projects one group gives a role in.
const MAX_GROUP_PROJECTS: usize = 500;
const MAX_GROUP_MODELS: usize = 1000;

/// A group's model list in a project, sorted, once checked against the project's catalogue.
async fn models_in(
    tx: &mut sqlx::PgConnection,
    project: Uuid,
    list: &[CatalogueModelId],
) -> ApiResult<Vec<Uuid>> {
    if list.len() > MAX_GROUP_MODELS {
        return Err(ApiError::invalid(
            "projects",
            format!("A group lists at most {MAX_GROUP_MODELS} models in a project."),
        ));
    }
    let wanted: std::collections::BTreeSet<Uuid> = list.iter().map(|m| m.uuid()).collect();
    let catalogue: std::collections::BTreeSet<Uuid> =
        kaeso_store::pg::catalogue::list(&mut *tx, project)
            .await?
            .into_iter()
            .map(|e| e.id)
            .collect();
    if let Some(missing) = wanted.iter().find(|m| !catalogue.contains(m)) {
        return Err(ApiError::invalid(
            "projects",
            format!(
                "`{model}` isn't in the catalogue of `{project}`.",
                model = CatalogueModelId::from_uuid(*missing),
                project = ProjectId::from_uuid(project)
            ),
        ));
    }
    Ok(wanted.into_iter().collect())
}

fn role_string(preset: &str, role_id: Option<Uuid>) -> String {
    match role_id {
        Some(id) => RoleId::from_uuid(id).to_string(),
        None => preset.to_owned(),
    }
}

fn grants_view(roles: &[store::Role]) -> GroupGrants {
    GroupGrants {
        role: roles
            .iter()
            .find(|r| r.project_id.is_none())
            .map(|r| role_string(&r.preset, r.role_id)),
        projects: roles
            .iter()
            .filter_map(|r| {
                r.project_id.map(|p| GroupProject {
                    project: ProjectId::from_uuid(p),
                    role: role_string(&r.preset, r.role_id),
                    models: r
                        .models
                        .as_ref()
                        .map(|m| m.iter().copied().map(CatalogueModelId::from_uuid).collect()),
                })
            })
            .collect(),
    }
}

/// Refuses a caller who doesn't hold every right `roles` give, in the organization and in every
/// project: what a group gives is changed, and its members are changed, only by someone who could
/// give it themselves.
fn check_gives(scope: &OrgScope, book: &RoleBook, roles: &[store::Role]) -> ApiResult<()> {
    for r in roles {
        let role = role_string(&r.preset, r.role_id);
        match r.project_id {
            None => {
                let (grant, _) = book.org_role(&role, "role")?;
                check_org(scope, None, &grant)?;
            }
            Some(_) => {
                let (grant, _) = book.project_role(&role, "projects")?;
                check_project(scope.every_project, None, &grant)?;
            }
        }
    }
    Ok(())
}

async fn check_group(tx: &mut sqlx::PgConnection, scope: &OrgScope, g: &Group) -> ApiResult<()> {
    let roles = store::roles(&mut *tx, g.org_id, g.id).await?;
    if roles.is_empty() {
        return Ok(());
    }
    let book = RoleBook::load(&mut *tx, g.org_id).await?;
    check_gives(scope, &book, &roles)
}

#[utoipa::path(
    put,
    path = "/orgs/{org}/groups/{group}/grants",
    summary = "Sets what a group gives its members: an organization role and roles in\n\
    projects. It applies at once to everyone in the group; you give only roles whose\n\
    rights you hold, and never Owner.",
    tag = "orgs",
    params(("org" = OrgId, Path), ("group" = GroupId, Path)),
    request_body = GroupGrants,
    responses((status = 200, body = GroupDetail))
)]
pub async fn set_grants(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, group)): Path<(String, String)>,
    Body(req): Body<GroupGrants>,
) -> ApiResult<Json<GroupDetail>> {
    let scope = ctx.org()?;
    let org = scope.org.id;
    if req.projects.len() > MAX_GROUP_PROJECTS {
        return Err(ApiError::invalid(
            "projects",
            format!("A group gives a role in at most {MAX_GROUP_PROJECTS} projects."),
        ));
    }
    let mut tx = state.pg.begin().await?;
    // The roles are read under the lock a role change takes, so the rights checked here are the
    // ones the group gives.
    store::lock_org(&mut *tx, org).await?;
    let book = RoleBook::load(&mut *tx, org).await?;
    let open = sso_groups::active_projects(&mut *tx, org).await?;
    let mut roles = Vec::with_capacity(req.projects.len() + 1);
    if let Some(role) = req.role.as_deref() {
        let (grant, _) = book.org_role(role, "role")?;
        if grant.is_owner() {
            return Err(ApiError::invalid(
                "role",
                "A group can't make owners; choose another role.",
            ));
        }
        check_org(scope, None, &grant)?;
        let stored = org_to_store(&grant);
        roles.push(store::Role {
            project_id: None,
            preset: stored.preset,
            role_id: stored.role_id,
            models: None,
        });
    }
    let mut seen = std::collections::BTreeSet::new();
    for p in &req.projects {
        let id = p.project.uuid();
        if !open.contains(&id) || !seen.insert(id) {
            return Err(ApiError::invalid(
                "projects",
                format!(
                    "`{project}` isn't an open project of the organization, or is named twice.",
                    project = p.project
                ),
            ));
        }
        let (grant, _) = book.project_role(&p.role, "projects")?;
        check_project(scope.every_project, None, &grant)?;
        let stored = project_to_store(&grant);
        let models = match &p.models {
            None => None,
            Some(list) => Some(models_in(&mut tx, id, list).await?),
        };
        roles.push(store::Role {
            project_id: Some(id),
            preset: stored.preset,
            role_id: stored.role_id,
            models,
        });
    }
    roles.sort_by_key(|r| r.project_id);
    let g = group_of(&mut tx, org, &group).await?;
    let before = store::roles(&mut *tx, org, g.id).await?;
    check_gives(scope, &book, &before)?;
    if before != roles {
        store::set_roles(&mut tx, org, g.id, &roles, ctx.now).await?;
        ctx.audit(Some(scope.id()), Action::GroupUpdate)
            .target("group", GroupId::from_uuid(g.id))
            .before(serde_json::json!({ "name": g.display_name, "grants": grants_view(&before) }))
            .after(serde_json::json!({ "name": g.display_name, "grants": grants_view(&roles) }))
            .write(&mut tx)
            .await?;
    }
    let people = store::member_ids(&mut *tx, org, g.id).await?;
    let regranted = regrant(&mut tx, org, &people, ctx.now).await?;
    tx.commit().await?;
    regranted.forget(&state).await;
    Ok(Json(detail(&state, &g).await?))
}
