use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use kaeso_core::id::{ApiKeyId, CatalogueModelId, OrgId, ProjectId, ServiceAccountId, UserId};
use kaeso_core::keys::KeyKind;
use kaeso_core::rights::{ProjectRight, ProjectRights, Right, effective_project_rights};
use kaeso_store::pg::key_lifecycle::Whose;
use kaeso_store::pg::keys::{self, KeyFilter, NewKey};
use kaeso_store::pg::service_accounts;
use secrecy::ExposeSecret;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::{KEYS_ARCHIVED, ensure_active};
use crate::platform::access::{Caller, Ctx, denied, refused};
use crate::platform::audit::Action;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::grants::{org_from_store, project_from_store};
use crate::platform::json::Body;
use crate::platform::keys::{
    CreatedKey, ExpiryRequest, KeyAccess, KeyRotate, KeyView, creator_of, new_secret, project_max,
    validate_name,
};
use crate::platform::networks::{self, Parent};
use crate::platform::pagination::{List, ShortRowsParams};
use crate::platform::params::{Path, Query};
use crate::services::keys::{Archived, By};
use crate::state::AppState;

#[derive(Debug, Deserialize, Serialize, ToSchema)]
#[schema(description = "A new key.")]
pub struct KeyCreate {
    #[doc = "A name to recognise it by."]
    #[schema(example = "support-bot")]
    pub name: String,
    #[doc = "What it may call; default `inference`."]
    #[serde(default)]
    pub access: KeyAccess,
    #[doc = "Whether it may also call the project's tools through its MCP portal; default `false`."]
    #[serde(default)]
    pub tools: bool,
    #[doc = "When it expires."]
    #[serde(flatten)]
    pub expiry: ExpiryRequest,
    #[doc = "The catalogue models it may call, within its member's; every model its\n\
        member may use when absent."]
    pub models: Option<Vec<kaeso_core::id::CatalogueModelId>>,
    #[doc = "Limits on the key, only tighter than its member's and the project's."]
    pub limits: Option<Vec<super::limits::KeyLimit>>,
    #[doc = "The networks it may be used from, in CIDR notation: at most 50; absent or\n\
        empty for no list of its own."]
    #[serde(default)]
    pub allowed_networks: Vec<String>,
    #[serde(flatten, skip_serializing)]
    #[schema(ignore)]
    pub other: crate::platform::json::NoOtherFields,
}

pub const BEYOND_THE_CALLING_KEY: &str =
    "A key can only create or rotate keys within its own limits; use a console session.";

fn parents(ctx: &Ctx) -> ApiResult<[(Parent, &[ipnet::IpNet]); 2]> {
    Ok([
        (Parent::Org, &ctx.org()?.org.allowed_networks),
        (Parent::Project, &ctx.project()?.project.allowed_networks),
    ])
}

// A key that sets a key's networks, its own included, stays inside its own: otherwise a leaked key
// used from an allowed address could widen where it, or a key it created, works. Org platform keys
// count too; the organization's list holds both kinds already.
fn within_calling_key(ctx: &Ctx, nets: &[ipnet::IpNet]) -> bool {
    match &ctx.caller {
        Caller::ProjectKey(k) => networks::within(nets, &k.allowed_networks),
        Caller::OrgKey(k) => networks::within(nets, &k.allowed_networks),
        _ => true,
    }
}

// A key's own restrictions contain it if it leaks, so a key it creates, or another key it rotates
// and so receives the secret of, may reach no further: no later expiry, no Tools it lacks, only
// its models, only inside its networks, and none at all while limits of its own hold it.
async fn within_caller(
    state: &AppState,
    caller: &kaeso_store::pg::keys::KeyAuth,
    expires_at: Option<time::OffsetDateTime>,
    tools: bool,
    models: Option<&std::collections::BTreeSet<uuid::Uuid>>,
    nets: &[ipnet::IpNet],
) -> ApiResult<()> {
    let beyond = || ApiError::PermissionDenied(BEYOND_THE_CALLING_KEY.into());
    if !networks::within(nets, &caller.allowed_networks) {
        return Err(beyond());
    }
    if tools && !caller.tools {
        return Err(beyond());
    }
    if let Some(own) = caller.expires_at
        && expires_at.is_none_or(|e| e > own)
    {
        return Err(beyond());
    }
    let mut conn = state.pg.acquire().await?;
    if let Some(own) = kaeso_store::pg::catalogue::access(
        &mut conn,
        caller.project_id,
        kaeso_store::pg::catalogue::Subject::Key(caller.id),
    )
    .await?
        && !models.is_some_and(|m| m.is_subset(&own))
    {
        return Err(beyond());
    }
    if kaeso_store::pg::limits::list(&mut *conn, caller.project_id)
        .await?
        .iter()
        .any(|l| l.api_key_id == Some(caller.id))
    {
        return Err(beyond());
    }
    Ok(())
}

struct Rotation<'a> {
    old: &'a keys::KeyRow,
    stops_at: time::OffsetDateTime,
}

pub(crate) const MEMBER_KEYS_CALL_MODELS: &str =
    "A key for another member calls models only; leave `access` and `tools` out.";
pub(crate) const MEMBER_KEY_FOR_ONESELF: &str =
    "Create your own keys through `keys`; this creates keys for other members.";
pub(crate) const MEMBER_DEACTIVATED: &str =
    "This member's account is deactivated; it can't get a key.";
pub(crate) const MEMBER_CALLS_NO_MODELS: &str =
    "This member lacks `api.request` in this project, so a key of theirs could call nothing.";
pub(crate) const ISSUER_LOST_RIGHT: &str =
    "Whoever provisioned this key may no longer create keys for members; ask for a new one.";

// The key acts as `recipient`; `issuer` is the person who holds `keys.all.create` and is recorded
// as its creator. A claim runs with the recipient's session, so the issuer is not the caller then.
pub(crate) struct Delegated<'a> {
    pub issuer: UserId,
    pub step: Step<'a>,
}

pub(crate) enum Step<'a> {
    Direct,
    Provision,
    Claim(&'a kaeso_store::pg::key_provisions::KeyProvision),
}

pub(crate) enum Made {
    Key(CreatedKey<KeyView>),
    Provision(kaeso_store::pg::key_provisions::KeyProvision),
}

async fn create_key(
    state: &AppState,
    ctx: &Ctx,
    req: KeyCreate,
    user: Option<UserId>,
    service_account: Option<uuid::Uuid>,
    rotation: Option<Rotation<'_>>,
) -> ApiResult<(StatusCode, Json<CreatedKey<KeyView>>)> {
    match make_key(state, ctx, req, user, service_account, rotation, None).await? {
        Made::Key(key) => Ok((StatusCode::CREATED, Json(key))),
        Made::Provision(_) => Err(ApiError::internal("a provision where a key was asked for")),
    }
}

pub(crate) async fn make_member_key(
    state: &AppState,
    ctx: &Ctx,
    req: KeyCreate,
    recipient: UserId,
    delegated: Delegated<'_>,
) -> ApiResult<Made> {
    make_key(
        state,
        ctx,
        req,
        Some(recipient),
        None,
        None,
        Some(delegated),
    )
    .await
}

async fn make_key(
    state: &AppState,
    ctx: &Ctx,
    mut req: KeyCreate,
    user: Option<UserId>,
    service_account: Option<uuid::Uuid>,
    rotation: Option<Rotation<'_>>,
    delegated: Option<Delegated<'_>>,
) -> ApiResult<Made> {
    ensure_active(ctx, KEYS_ARCHIVED)?;
    let name = validate_name(&req.name)?;
    let (inference, platform) = req.access.flags();
    if delegated.is_some() && (platform || req.tools) {
        return Err(ApiError::bad_request(MEMBER_KEYS_CALL_MODELS));
    }
    if let Some(d) = &delegated
        && user == Some(d.issuer)
    {
        return Err(ApiError::bad_request(MEMBER_KEY_FOR_ONESELF));
    }
    // A provisioned key's secret goes to its member, never to the agent, which so gains nothing.
    if inference
        && delegated.is_none()
        && ctx.agent().is_some()
        && !ctx.project()?.rights.contains(ProjectRight::ApiRequest)
    {
        return Err(ApiError::PermissionDenied(AGENT_CALLS_MODELS.into()));
    }
    if platform {
        if !matches!(ctx.caller, Caller::Session(_)) {
            return Err(ApiError::PermissionDenied(
                "Keys can't create keys with platform access; use a console session.".into(),
            ));
        }
        if !ctx
            .project()?
            .rights
            .contains(ProjectRight::KeysPlatformAccessGrant)
        {
            return Err(ApiError::PermissionDenied(
                "Giving a key platform access needs the right `keys.platform_access.grant` in this project.".into(),
            ));
        }
        ctx.require_recent_sign_in()?;
    }
    let expires_at = req
        .expiry
        .resolve(state, ctx.now, project_max(ctx)?)
        .await?;
    let nets = networks::parse(&req.allowed_networks)?;
    // A replacement keeps the old key's list as it is, even one a later change above left partly
    // outside; those networks let nobody in, and refusing would block the rotation.
    if rotation.is_none() {
        networks::inside(&nets, &parents(ctx)?)?;
    }
    let models: Option<std::collections::BTreeSet<uuid::Uuid>> = req
        .models
        .as_ref()
        .map(|m| m.iter().map(|id| id.uuid()).collect());
    match &ctx.caller {
        Caller::ProjectKey(caller) if rotation.as_ref().is_none_or(|r| r.old.id != caller.id) => {
            within_caller(state, caller, expires_at, req.tools, models.as_ref(), &nets).await?;
        }
        Caller::OrgKey(_) if !within_calling_key(ctx, &nets) => {
            return Err(ApiError::PermissionDenied(BEYOND_THE_CALLING_KEY.into()));
        }
        _ => {}
    }
    let models = match &delegated {
        None => {
            if let Some(list) = &models {
                let allowed = super::access::member_allowed_for(
                    state,
                    ctx.project()?.project.id,
                    user.map(|u| u.uuid()),
                    service_account,
                )
                .await?;
                super::access::check_key_list(list, &allowed)?;
            }
            models
        }
        // The key may call only what both people may: the issuer can't hand out a model they
        // lack, and a list is always stored so that the member's later access can't widen it.
        Some(d) => {
            let project = ctx.project()?.project.id;
            let theirs =
                super::access::member_allowed_for(state, project, user.map(|u| u.uuid()), None)
                    .await?;
            let issuers =
                super::access::member_allowed_for(state, project, Some(d.issuer.uuid()), None)
                    .await?;
            let both: std::collections::BTreeSet<uuid::Uuid> =
                theirs.intersection(&issuers).copied().collect();
            match models {
                Some(list) => {
                    super::access::check_member_key_list(&list, &both)?;
                    Some(list)
                }
                None => Some(both),
            }
        }
    };
    let secret = new_secret(KeyKind::Project);
    let id = ApiKeyId::new();
    let member = user
        .map(|u| kaeso_core::limits::Subject::User(u.uuid()))
        .or(service_account.map(kaeso_core::limits::Subject::ServiceAccount));
    let project = ctx.project()?;
    let (created_kind, created_id) = match &delegated {
        Some(d) => ("user", Some(d.issuer.uuid())),
        None => creator_of(ctx),
    };
    let mut tx = state.pg.begin().await?;
    if let Some(Delegated {
        step: Step::Claim(p),
        ..
    }) = &delegated
    {
        let held = kaeso_store::pg::key_provisions::hold(&mut *tx, p.project_id, p.id).await?;
        check_claimable(held.as_ref(), ctx.now)?;
    }
    hold_for_key(
        &mut tx,
        ctx,
        &project.project,
        user,
        service_account,
        delegated.as_ref(),
    )
    .await?;
    let key_limits = match &req.limits {
        Some(specs) => {
            super::limits::key_limits(
                state,
                &mut tx,
                (project.project.org_id, project.project.id),
                id.uuid(),
                member,
                (specs, rotation.is_some()),
                &ctx.org()?.org.currency,
            )
            .await?
        }
        None => Vec::new(),
    };
    if let (Some(d), Some(recipient)) = (&delegated, user)
        && matches!(d.step, Step::Provision)
    {
        req.name = name;
        let provision =
            super::key_provisions::store(&mut tx, ctx, &req, recipient, d.issuer).await?;
        tx.commit().await?;
        return Ok(Made::Provision(provision));
    }
    keys::insert(
        &mut *tx,
        &NewKey {
            id: id.uuid(),
            org_id: project.project.org_id,
            project_id: project.project.id,
            user_id: user.map(|u| u.uuid()),
            service_account_id: service_account,
            name: &name,
            secret_hash: &secret.hash,
            secret_prefix: &secret.prefix,
            secret_last4: &secret.last4,
            inference,
            platform,
            tools: req.tools,
            expires_at,
            created_by_kind: created_kind,
            created_by_id: created_id,
            rotated_from: rotation.as_ref().map(|r| r.old.id),
            allowed_networks: &nets,
        },
    )
    .await?;
    if let Some(list) = &models {
        kaeso_store::pg::catalogue::set_access(
            &mut tx,
            project.project.id,
            kaeso_store::pg::catalogue::Subject::Key(id.uuid()),
            Some(list),
        )
        .await?;
    }
    for l in &key_limits {
        kaeso_store::pg::limits::insert(
            &mut tx,
            project.project.org_id,
            Some(project.project.id),
            l,
        )
        .await?;
    }
    if let Some(r) = &rotation
        && !keys::retire(&mut *tx, r.old.project_id, r.old.id, id.uuid(), r.stops_at).await?
    {
        return Err(ApiError::Conflict(
            "The key changed meanwhile; reload and try again.".into(),
        ));
    }
    let row = keys::get(&mut *tx, project.project.id, id.uuid())
        .await?
        .ok_or_else(|| ApiError::internal("new key vanished"))?;
    // `retire` copied the old key's list under its lock, so a widening that committed after the
    // check above shows only here; a calling key must still contain what it receives the secret of.
    let receives_another = match &ctx.caller {
        Caller::ProjectKey(k) => rotation.as_ref().is_some_and(|r| r.old.id != k.id),
        Caller::OrgKey(_) => rotation.is_some(),
        _ => false,
    };
    if receives_another && !within_calling_key(ctx, &row.allowed_networks) {
        return Err(ApiError::PermissionDenied(BEYOND_THE_CALLING_KEY.into()));
    }
    let view = KeyView::from_row(&row, ctx.now);
    match (&rotation, &delegated) {
        (_, Some(d)) => {
            let (action, provision) = match d.step {
                Step::Claim(p) => {
                    if !kaeso_store::pg::key_provisions::claim(&mut *tx, p.id, id.uuid(), ctx.now)
                        .await?
                    {
                        return Err(ApiError::Conflict(PROVISION_GONE.into()));
                    }
                    (
                        Action::KeyProvisionClaim,
                        Some(kaeso_core::id::KeyProvisionId::from_uuid(p.id)),
                    )
                }
                _ => (Action::KeyCreateForMember, None),
            };
            ctx.audit(Some(ctx.org()?.id()), action)
                .target("key", id)
                .after(super::key_provisions::MemberKeyAudit {
                    key: &view,
                    recipient: UserId::from_uuid(row.user_id.unwrap_or_default()),
                    provisioned_by: d.issuer,
                    provision,
                    delivery: if provision.is_some() {
                        "claim"
                    } else {
                        "direct"
                    },
                })
                .write(&mut tx)
                .await?;
        }
        (None, None) => {
            ctx.audit(Some(ctx.org()?.id()), Action::KeyCreate)
                .target("key", id)
                .after(&view)
                .write(&mut tx)
                .await?;
        }
        (Some(r), None) => {
            let retired = keys::get(&mut *tx, r.old.project_id, r.old.id)
                .await?
                .ok_or_else(|| ApiError::not_found("key"))?;
            ctx.audit(Some(ctx.org()?.id()), Action::KeyRotate)
                .target("key", ApiKeyId::from_uuid(r.old.id))
                .before(KeyView::from_row(r.old, ctx.now))
                .after(KeyView::from_row(&retired, ctx.now))
                .write(&mut tx)
                .await?;
        }
    }
    tx.commit().await?;
    if let Some(r) = &rotation {
        crate::services::keys::forget(state, &[r.old.id]).await;
    }
    if models.is_some() {
        crate::services::catalogue::forget(state, project.project.id).await;
    }
    if !key_limits.is_empty() {
        crate::services::limits::forget(state, project.project.id).await;
    }
    // A portal snapshot loaded before this key gives it no tool; dropping it lets the key call
    // the project's tools at once instead of up to 30 seconds later.
    if row.tools {
        crate::portal::snapshot::forget(state, project.project.id).await;
    }
    Ok(Made::Key(CreatedKey {
        key: view,
        secret: secret.secret.expose_secret().to_owned(),
    }))
}

pub(crate) const PROVISION_GONE: &str =
    "This key is no longer waiting: it was claimed, revoked or has expired.";

fn check_claimable(
    p: Option<&kaeso_store::pg::key_provisions::KeyProvision>,
    now: time::OffsetDateTime,
) -> ApiResult<()> {
    match p {
        None => Err(ApiError::not_found("key provision")),
        Some(p) if p.claimed_at.is_some() || p.revoked_at.is_some() || p.expires_at <= now => {
            Err(ApiError::Conflict(PROVISION_GONE.into()))
        }
        Some(_) => Ok(()),
    }
}

// The request's view of these rows can be stale: an archive or removal that commits first refuses
// the key here, and one that comes later waits for it and archives it with the others.
async fn hold_for_key(
    tx: &mut sqlx::PgConnection,
    ctx: &Ctx,
    project: &kaeso_store::pg::projects::Project,
    user: Option<UserId>,
    service_account: Option<uuid::Uuid>,
    delegated: Option<&Delegated<'_>>,
) -> ApiResult<()> {
    if !kaeso_store::pg::projects::hold_active(&mut *tx, project.org_id, project.id).await? {
        return Err(ApiError::Conflict(KEYS_ARCHIVED.into()));
    }
    if let (Some(user), Some(d)) = (user, delegated) {
        return hold_for_member_key(tx, ctx, project, user, d).await;
    }
    if let Some(user) = user {
        let org = kaeso_store::pg::members::hold_org(&mut *tx, project.org_id, user.uuid())
            .await?
            .ok_or_else(|| ApiError::not_found("organization"))?;
        let own = kaeso_store::pg::members::hold_project(&mut *tx, project.id, user.uuid())
            .await?
            .map(|m| project_from_store(&m.grant()))
            .transpose()?;
        let rights = effective_project_rights(Some(&org_from_store(&org.grant())?), own.as_ref());
        if rights.is_empty() {
            return Err(ApiError::not_found("project"));
        }
        if !rights.contains(ProjectRight::KeysOwnCreate) {
            return Err(refused(
                &ctx.caller,
                Right::Project(ProjectRight::KeysOwnCreate),
                "project",
            ));
        }
    }
    if let Some(account) = service_account
        && !service_accounts::hold_active(&mut *tx, project.id, account).await?
    {
        return Err(ApiError::not_found("active service account"));
    }
    Ok(())
}

async fn held_rights(
    tx: &mut sqlx::PgConnection,
    project: &kaeso_store::pg::projects::Project,
    user: UserId,
) -> ApiResult<Option<(ProjectRights, bool)>> {
    let Some(org) =
        kaeso_store::pg::members::hold_org(&mut *tx, project.org_id, user.uuid()).await?
    else {
        return Ok(None);
    };
    let own = kaeso_store::pg::members::hold_project(&mut *tx, project.id, user.uuid())
        .await?
        .map(|m| project_from_store(&m.grant()))
        .transpose()?;
    let rights = effective_project_rights(Some(&org_from_store(&org.grant())?), own.as_ref());
    Ok(Some((rights, org.user_state == "active")))
}

// Both people are read under the same locks a removal or a rights change takes: the member must
// still be able to use the key, and the issuer must still hold the right when the key is made,
// which for a claim is later than when it was provisioned.
async fn hold_for_member_key(
    tx: &mut sqlx::PgConnection,
    ctx: &Ctx,
    project: &kaeso_store::pg::projects::Project,
    recipient: UserId,
    d: &Delegated<'_>,
) -> ApiResult<()> {
    let claim = matches!(d.step, Step::Claim(_));
    let issuer = held_rights(&mut *tx, project, d.issuer)
        .await?
        .filter(|(rights, active)| *active && rights.contains(ProjectRight::KeysAllCreate));
    if issuer.is_none() {
        return Err(if claim {
            ApiError::Conflict(ISSUER_LOST_RIGHT.into())
        } else {
            refused(
                &ctx.caller,
                Right::Project(ProjectRight::KeysAllCreate),
                "project",
            )
        });
    }
    // The secret of a key that calls models goes to the issuer, who could then call them.
    if matches!(d.step, Step::Direct)
        && !issuer
            .as_ref()
            .is_some_and(|(rights, _)| rights.contains(ProjectRight::ApiRequest))
    {
        return Err(refused(
            &ctx.caller,
            Right::Project(ProjectRight::ApiRequest),
            "project",
        ));
    }
    let (rights, active) = held_rights(&mut *tx, project, recipient)
        .await?
        .filter(|(rights, _)| !rights.is_empty())
        .ok_or_else(|| ApiError::not_found(if claim { "project" } else { "member" }))?;
    if !active {
        return Err(ApiError::Conflict(MEMBER_DEACTIVATED.into()));
    }
    if !rights.contains(ProjectRight::ApiRequest) {
        return Err(ApiError::Conflict(MEMBER_CALLS_NO_MODELS.into()));
    }
    Ok(())
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/keys",
    summary = "Creates a key for the caller (a user key). Its rights are the user's in\n\
    this project.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    request_body = KeyCreate,
    responses((status = 201, body = CreatedKey<KeyView>))
)]
pub async fn create(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Body(req): Body<KeyCreate>,
) -> ApiResult<(StatusCode, Json<CreatedKey<KeyView>>)> {
    let user = ctx.acting_user().ok_or_else(|| {
        ApiError::PermissionDenied(
            "Service accounts get keys through service-accounts/{account}/keys.".into(),
        )
    })?;
    create_key(&state, &ctx, req, Some(user), None, None).await
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/service-accounts/{account}/keys",
    summary = "Creates a key for a service account. It survives its creator.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("account" = ServiceAccountId, Path)),
    request_body = KeyCreate,
    responses((status = 201, body = CreatedKey<KeyView>))
)]
pub async fn create_for_service_account(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, account)): Path<(String, String, String)>,
    Body(req): Body<KeyCreate>,
) -> ApiResult<(StatusCode, Json<CreatedKey<KeyView>>)> {
    let svc = keyed_service_account(&state, &ctx, &account).await?;
    create_key(&state, &ctx, req, None, Some(svc), None).await
}

async fn keyed_service_account(
    state: &AppState,
    ctx: &Ctx,
    account: &str,
) -> ApiResult<uuid::Uuid> {
    let account: ServiceAccountId = account
        .parse()
        .map_err(|_| ApiError::not_found("service account"))?;
    let svc = service_accounts::get(&state.pg, ctx.project()?.project.id, account.uuid())
        .await?
        .filter(|s| s.archived_at.is_none())
        .ok_or_else(|| ApiError::not_found("active service account"))?;
    let rights = super::service_accounts::grant_of(&svc)?.effective();
    kaeso_core::rights::check_project_grant(ctx.project()?.rights, ProjectRights::EMPTY, rights)?;
    Ok(svc.id)
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct KeyFilterParams {
    #[doc = "Only this user's keys."]
    pub user: Option<UserId>,
    #[doc = "Only this service account's keys."]
    pub service_account: Option<ServiceAccountId>,
    #[doc = "Include archived keys (default false)."]
    pub include_archived: Option<bool>,
    #[doc = "Part of the name, or of the start and the last four characters that\n\
        `redacted` shows. At most 100 characters; never send a whole key."]
    #[serde(default, deserialize_with = "search")]
    #[param(example = "checkout")]
    pub search: Option<String>,
    #[doc = "Only these keys: 1 to 100 ids separated by commas. Ids that aren't in\n\
        this list are left out; `limit` is then 100 by default, and every other filter\n\
        still applies."]
    #[serde(
        default,
        deserialize_with = "crate::platform::params::ids::<ApiKeyId, _>"
    )]
    #[param(value_type = Option<String>, example = "key_01k7a3f8m2xq4v9c5r6t8w0yz1,key_01k7a3f8m2xq4v9c5r6t8w0yz2")]
    pub ids: Option<Vec<uuid::Uuid>>,
}

const MAX_SEARCH: usize = 100;

fn search<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    let search = crate::platform::params::text(d)?;
    if search
        .as_ref()
        .is_some_and(|s| !(1..=MAX_SEARCH).contains(&s.chars().count()))
    {
        return Err(serde::de::Error::custom(format!(
            "expected 1 to {MAX_SEARCH} characters"
        )));
    }
    Ok(search)
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/keys",
    summary = "The project's keys.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ShortRowsParams, KeyFilterParams),
    responses((status = 200, body = List<KeyView>))
)]
pub async fn list(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Query(page): Query<ShortRowsParams>,
    Query(f): Query<KeyFilterParams>,
) -> ApiResult<Json<List<KeyView>>> {
    let page = page.page_of(f.ids.as_deref())?;
    let filter = KeyFilter {
        ids: f.ids.as_deref(),
        search: f.search.as_deref(),
        user_id: f.user.map(|u| u.uuid()),
        service_account_id: f.service_account.map(|s| s.uuid()),
        include_archived: f.include_archived.unwrap_or(false),
    };
    let rows = keys::list(
        &state.pg,
        ctx.project()?.project.id,
        filter,
        page.after,
        page.fetch(),
    )
    .await?;
    let now = ctx.now;
    Ok(Json(List::from_rows(
        &page,
        rows,
        |k| k.id,
        |k| KeyView::from_row(&k, now),
    )))
}

async fn key(state: &AppState, ctx: &Ctx, id: &str) -> ApiResult<keys::KeyRow> {
    let id: ApiKeyId = id.parse().map_err(|_| ApiError::not_found("key"))?;
    keys::get(&state.pg, ctx.project()?.project.id, id.uuid())
        .await?
        .ok_or_else(|| ApiError::not_found("key"))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/keys/{key}",
    summary = "One key.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("key" = ApiKeyId, Path)),
    responses((status = 200, body = KeyView))
)]
pub async fn get(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
) -> ApiResult<Json<KeyView>> {
    Ok(Json(KeyView::from_row(
        &key(&state, &ctx, &id).await?,
        ctx.now,
    )))
}

#[derive(Clone, Debug)]
pub(crate) enum Change {
    Disable,
    Enable,
    Archive,
    Rename(String),
    Networks(Vec<ipnet::IpNet>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Holder {
    Owner,
    Manager,
}

fn may_enable(ctx: &Ctx, disabler: Option<&keys::Disabler>, holder: Holder) -> ApiResult<()> {
    let by_person = disabler.is_some_and(|d| d.kind.as_deref() == Some("user"));
    match holder {
        Holder::Owner => {
            let me = ctx.acting_user().map(|u| u.uuid());
            if by_person && disabler.and_then(|d| d.id) == me && me.is_some() {
                Ok(())
            } else {
                Err(ApiError::PermissionDenied(
                    "Someone else disabled this key; ask a holder of `keys.all.manage` to enable it."
                        .into(),
                ))
            }
        }
        Holder::Manager if by_person && !matches!(ctx.caller, Caller::Session(_)) => {
            Err(ApiError::PermissionDenied(PERSON_DISABLED.into()))
        }
        Holder::Manager => Ok(()),
    }
}

// A key calls models with its holder's rights, so an agent without `api.request` could otherwise
// mint itself access to models it may not call.
const AGENT_CALLS_MODELS: &str =
    "An agent needs `api.request` in this project to create keys that call models.";

// The replacement would start enabled, which would undo the disable without `may_enable`'s checks.
pub(crate) const ROTATE_DISABLED: &str = "This key is disabled; enable it before you rotate it.";

pub(crate) const PERSON_DISABLED: &str =
    "A person disabled this key, so only a person can enable it; use a console session.";

pub(crate) async fn change(
    state: &AppState,
    ctx: &Ctx,
    org: OrgId,
    row: &keys::KeyRow,
    change: Change,
    holder: Holder,
) -> ApiResult<KeyView> {
    if row.archived_at.is_some() {
        return Err(ApiError::Conflict(
            "The key is archived and cannot change.".into(),
        ));
    }
    let (kind, by) = creator_of(ctx);
    let actor = keys::Actor { kind, id: by };
    let renamed_from = match &change {
        Change::Rename(_) | Change::Networks(_) => Some(KeyView::from_row(row, ctx.now)),
        _ => None,
    };
    let mut tx = state.pg.begin().await?;
    let mut archived = Archived::default();
    let (action, done) = match change {
        Change::Disable => (
            Action::KeyDisable,
            keys::set_disabled(&mut *tx, row.project_id, row.id, Some(ctx.now), actor).await?,
        ),
        Change::Enable => {
            let disabler = keys::disabled_by(&mut *tx, row.project_id, row.id).await?;
            may_enable(ctx, disabler.as_ref(), holder)?;
            (
                Action::KeyEnable,
                keys::set_disabled(&mut *tx, row.project_id, row.id, None, actor).await?,
            )
        }
        Change::Archive => (Action::KeyArchive, {
            archived = crate::services::keys::archive(
                &mut tx,
                Whose::Key {
                    project: row.project_id,
                    id: row.id,
                },
                By::Caller(ctx),
            )
            .await?;
            !archived.keys.is_empty()
        }),
        Change::Rename(name) => (
            Action::KeyRename,
            keys::rename(&mut *tx, row.project_id, row.id, &name).await?,
        ),
        Change::Networks(nets) => (
            Action::KeyAllowedNetworks,
            keys::set_allowed_networks(&mut *tx, row.project_id, row.id, &nets).await?,
        ),
    };
    if !done {
        return Err(ApiError::Conflict(
            "The key changed meanwhile; reload and try again.".into(),
        ));
    }
    let mut event = ctx
        .audit(Some(org), action)
        .project(ProjectId::from_uuid(row.project_id))
        .target("key", ApiKeyId::from_uuid(row.id));
    let after = match renamed_from {
        Some(before) => {
            let after = keys::get(&mut *tx, row.project_id, row.id)
                .await?
                .ok_or_else(|| ApiError::not_found("key"))?;
            event = event
                .before(before)
                .after(KeyView::from_row(&after, ctx.now));
            Some(after)
        }
        None => None,
    };
    event.write(&mut tx).await?;
    tx.commit().await?;
    crate::services::keys::forget(state, &[row.id]).await;
    archived.forget(state).await;
    let after = match after {
        Some(after) => after,
        None => keys::get(&state.pg, row.project_id, row.id)
            .await?
            .ok_or_else(|| ApiError::not_found("key"))?,
    };
    Ok(KeyView::from_row(&after, ctx.now))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A key's new name.")]
pub struct KeyRename {
    #[doc = "A name to recognise it by."]
    #[schema(example = "support-bot")]
    pub name: String,
}

#[utoipa::path(
    patch,
    path = "/orgs/{org}/projects/{project}/keys/{key}",
    summary = "Renames a key; its secret keeps working.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("key" = ApiKeyId, Path)),
    request_body = KeyRename,
    responses((status = 200, body = KeyView))
)]
pub async fn rename(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
    Body(req): Body<KeyRename>,
) -> ApiResult<Json<KeyView>> {
    let row = key(&state, &ctx, &id).await?;
    let name = validate_name(&req.name)?;
    Ok(Json(
        change(
            &state,
            &ctx,
            ctx.org()?.id(),
            &row,
            Change::Rename(name),
            Holder::Manager,
        )
        .await?,
    ))
}

#[utoipa::path(
    put,
    path = "/orgs/{org}/projects/{project}/keys/{key}/allowed-networks",
    summary = "Sets the networks a key may be used from, within the organization's and\n\
    the project's; an empty list removes the key's own.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("key" = ApiKeyId, Path)),
    request_body = networks::AllowedNetworks,
    responses((status = 200, body = KeyView))
)]
pub async fn allowed_networks(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
    Body(req): Body<networks::AllowedNetworks>,
) -> ApiResult<Json<KeyView>> {
    let row = key(&state, &ctx, &id).await?;
    let nets = networks::parse(&req.allowed_networks)?;
    networks::inside(&nets, &parents(&ctx)?)?;
    if !within_calling_key(&ctx, &nets) {
        return Err(super::bounds::widens(networks::FIELD));
    }
    Ok(Json(
        change(
            &state,
            &ctx,
            ctx.org()?.id(),
            &row,
            Change::Networks(nets),
            Holder::Manager,
        )
        .await?,
    ))
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/keys/{key}/disable",
    summary = "Disables a key; it stops working on every instance within seconds and\n\
    can be enabled again.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("key" = ApiKeyId, Path)),
    responses((status = 200, body = KeyView))
)]
pub async fn disable(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
) -> ApiResult<Json<KeyView>> {
    let row = key(&state, &ctx, &id).await?;
    Ok(Json(
        change(
            &state,
            &ctx,
            ctx.org()?.id(),
            &row,
            Change::Disable,
            Holder::Manager,
        )
        .await?,
    ))
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/keys/{key}/enable",
    summary = "Enables a disabled key again.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("key" = ApiKeyId, Path)),
    responses((status = 200, body = KeyView))
)]
pub async fn enable(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
) -> ApiResult<Json<KeyView>> {
    let row = key(&state, &ctx, &id).await?;
    Ok(Json(
        change(
            &state,
            &ctx,
            ctx.org()?.id(),
            &row,
            Change::Enable,
            Holder::Manager,
        )
        .await?,
    ))
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/keys/{key}/archive",
    summary = "Archives a key with its own limits. Permanent; its history is kept.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("key" = ApiKeyId, Path)),
    responses((status = 200, body = KeyView))
)]
pub async fn archive(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
) -> ApiResult<Json<KeyView>> {
    let row = key(&state, &ctx, &id).await?;
    Ok(Json(
        change(
            &state,
            &ctx,
            ctx.org()?.id(),
            &row,
            Change::Archive,
            Holder::Manager,
        )
        .await?,
    ))
}

async fn replacement(
    state: &AppState,
    old: &keys::KeyRow,
    req: &KeyRotate,
) -> ApiResult<KeyCreate> {
    if old.archived_at.is_some() {
        return Err(ApiError::Conflict(
            "The key is archived and cannot change.".into(),
        ));
    }
    if old.replaced_by.is_some() {
        return Err(ApiError::Conflict(
            "This key was rotated already; rotate the key that replaced it.".into(),
        ));
    }
    if old.disabled_at.is_some() {
        return Err(ApiError::Conflict(ROTATE_DISABLED.into()));
    }
    let mut conn = state.pg.acquire().await?;
    let models = kaeso_store::pg::catalogue::access(
        &mut conn,
        old.project_id,
        kaeso_store::pg::catalogue::Subject::Key(old.id),
    )
    .await?;
    let limits: Vec<super::limits::KeyLimit> =
        kaeso_store::pg::limits::list(&mut *conn, old.project_id)
            .await?
            .into_iter()
            .filter(|l| l.api_key_id == Some(old.id))
            .map(|l| super::limits::KeyLimit {
                kind: l.kind,
                model: None,
                models: (!l.models.is_empty()).then(|| {
                    l.models
                        .into_iter()
                        .map(CatalogueModelId::from_uuid)
                        .collect()
                }),
                providers: (!l.providers.is_empty()).then_some(l.providers),
                period: l.period,
                rolling: l.rolling.and_then(|n| u16::try_from(n).ok()),
                reset_hour: u8::try_from(l.reset_hour).ok(),
                week_starts_on: Some(l.week_starts_on),
                reset_day: u8::try_from(l.reset_day).ok(),
                measure: Some(l.measure),
                amount: Some(l.amount),
                hard: Some(l.hard),
                alert_thresholds: Some(
                    l.alert_thresholds
                        .iter()
                        .filter_map(|t| u8::try_from(*t).ok())
                        .collect(),
                ),
            })
            .collect();
    Ok(KeyCreate {
        name: old.name.clone(),
        access: KeyAccess::from_flags(old.inference, old.platform),
        tools: old.tools,
        expiry: req.expiry.clone(),
        models: models.map(|m| m.into_iter().map(CatalogueModelId::from_uuid).collect()),
        limits: (!limits.is_empty()).then_some(limits),
        allowed_networks: networks::shown(&old.allowed_networks),
        other: crate::platform::json::NoOtherFields,
    })
}

fn require_right(ctx: &Ctx, right: ProjectRight) -> ApiResult<()> {
    if ctx.project()?.rights.contains(right) {
        Ok(())
    } else {
        Err(denied(Right::Project(right), "project"))
    }
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/keys/{key}/rotate",
    summary = "Rotates one of the caller's keys: a new key with the same name, access,\n\
    models and limits, while the old key keeps working for the grace period.",
    description = "Answers with the new key and its secret, shown once. The old key stops at \
    the end of the grace period, or at its own expiry if that is sooner, and links to the new \
    key in `replaced_by`. Rotating also needs `keys.own.manage` (or `keys.all.manage`), and a \
    key with platform access needs what creating one needs. A disabled key is refused until it is \
    enabled.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("key" = ApiKeyId, Path)),
    request_body = KeyRotate,
    responses((status = 201, body = CreatedKey<KeyView>))
)]
pub async fn rotate(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
    Body(req): Body<KeyRotate>,
) -> ApiResult<(StatusCode, Json<CreatedKey<KeyView>>)> {
    let row = key(&state, &ctx, &id).await?;
    if row.service_account_id.is_some() {
        return Err(ApiError::bad_request(
            "Rotate a service account's key through service-accounts/{account}/keys/{key}/rotate.",
        ));
    }
    let user = ctx
        .acting_user()
        .filter(|u| Some(u.uuid()) == row.user_id)
        .ok_or_else(|| {
            ApiError::PermissionDenied(
                "Only a key's owner can rotate it; the new key acts with the owner's rights."
                    .into(),
            )
        })?;
    if !ctx.project()?.rights.contains(ProjectRight::KeysAllManage) {
        require_right(&ctx, ProjectRight::KeysOwnManage)?;
    }
    let stops_at = req.grace_ends_at(ctx.now)?;
    let create = replacement(&state, &row, &req).await?;
    create_key(
        &state,
        &ctx,
        create,
        Some(user),
        None,
        Some(Rotation {
            old: &row,
            stops_at,
        }),
    )
    .await
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/service-accounts/{account}/keys/{key}/rotate",
    summary = "Rotates a service account's key: a new key with the same name, access,\n\
    models and limits, while the old key keeps working for the grace period.",
    description = "Answers with the new key and its secret, shown once. The old key stops at \
    the end of the grace period, or at its own expiry if that is sooner, and links to the new \
    key in `replaced_by`. Rotating also needs `keys.all.manage`, and a key with platform access \
    needs what creating one needs. A disabled key is refused until it is enabled.",
    tag = "projects",
    params(
        ("org" = OrgId, Path),
        ("project" = ProjectId, Path),
        ("account" = ServiceAccountId, Path),
        ("key" = ApiKeyId, Path)
    ),
    request_body = KeyRotate,
    responses((status = 201, body = CreatedKey<KeyView>))
)]
pub async fn rotate_for_service_account(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, account, id)): Path<(String, String, String, String)>,
    Body(req): Body<KeyRotate>,
) -> ApiResult<(StatusCode, Json<CreatedKey<KeyView>>)> {
    let svc = keyed_service_account(&state, &ctx, &account).await?;
    let row = key(&state, &ctx, &id).await?;
    if row.service_account_id != Some(svc) {
        return Err(ApiError::not_found("key"));
    }
    require_right(&ctx, ProjectRight::KeysAllManage)?;
    let stops_at = req.grace_ends_at(ctx.now)?;
    let create = replacement(&state, &row, &req).await?;
    create_key(
        &state,
        &ctx,
        create,
        None,
        Some(svc),
        Some(Rotation {
            old: &row,
            stops_at,
        }),
    )
    .await
}
