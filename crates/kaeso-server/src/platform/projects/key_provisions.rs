use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use kaeso_core::id::{ApiKeyId, CatalogueModelId, KeyProvisionId, OrgId, ProjectId, UserId};
use kaeso_store::pg::key_provisions::{self, KeyProvision, NewKeyProvision};
use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};

use super::keys::{Delegated, KeyCreate, Made, PROVISION_GONE, Step, make_member_key};
use crate::platform::access::{Caller, Ctx};
use crate::platform::audit::Action;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::json::Body;
use crate::platform::keys::{CreatedKey, KeyView};
use crate::platform::pagination::{List, PageParams};
use crate::platform::params::{Path, Query, id_param};
use crate::platform::views::display_name;
use crate::state::AppState;

// Long enough to cover a weekend and a holiday, short enough that a forgotten one lapses.
pub const PROVISION_LIFETIME: Duration = Duration::days(7);

pub(crate) const PROVISIONED_BY_PEOPLE: &str =
    "Keys can't provision keys for members; use a console session or an agent.";

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "A person named on a key that waits to be claimed.")]
pub struct ProvisionPerson {
    #[doc = "The user."]
    pub id: UserId,
    #[doc = "Their name; `\"Deleted user\"` for a deleted user."]
    pub name: String,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(
    description = "A key provisioned for a member that has no secret yet: the member claims it,\n\
    and only then is the key made and its secret shown, to them alone."
)]
pub struct KeyProvisionView {
    #[doc = "Id."]
    pub id: KeyProvisionId,
    #[doc = "The organization."]
    pub org_id: OrgId,
    #[doc = "The project."]
    pub project_id: ProjectId,
    #[doc = "The project's name."]
    pub project_name: String,
    #[doc = "The key's name."]
    #[schema(example = "support-bot")]
    pub name: String,
    #[doc = "The member the key is for, whose rights it will act with."]
    pub user: ProvisionPerson,
    #[doc = "Who provisioned it."]
    pub provisioned_by: ProvisionPerson,
    #[doc = "`pending`, `claimed`, `revoked` or `expired`."]
    #[schema(example = "pending")]
    pub state: &'static str,
    #[doc = "The catalogue models the key may call; `null` for every model that both the member\n\
        and whoever provisioned it may use when it is claimed."]
    pub models: Option<Vec<CatalogueModelId>>,
    #[doc = "How many limits of its own the key gets."]
    pub limits: usize,
    #[doc = "The networks the key may be used from, in CIDR notation; empty for no list of its own."]
    pub allowed_networks: Vec<String>,
    #[doc = "How many days after the claim the key expires; `null` with `key_expires_on` or for never."]
    pub key_expires_in_days: Option<u32>,
    #[doc = "The date the key expires on; `null` with `key_expires_in_days` or for never."]
    #[schema(value_type = Option<String>, format = Date, example = "2026-12-31")]
    pub key_expires_on: Option<String>,
    #[doc = "Provisioned."]
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[doc = "Until when it can be claimed."]
    #[serde(with = "time::serde::rfc3339")]
    pub expires_at: OffsetDateTime,
    #[doc = "The key it became, once claimed."]
    pub key_id: Option<ApiKeyId>,
}

fn unreadable(e: &serde_json::Error) -> ApiError {
    ApiError::internal(format!("stored key provision can't be read: {e}"))
}

// Read whole or not at all: a restriction left out would make a key that may do more than whoever
// provisioned it allowed.
fn request_of(p: &KeyProvision) -> ApiResult<KeyCreate> {
    serde_json::from_value(p.request.clone()).map_err(|e| unreadable(&e))
}

impl KeyProvisionView {
    pub(crate) fn from_row(p: &KeyProvision, now: OffsetDateTime) -> ApiResult<KeyProvisionView> {
        let req: KeyCreate =
            kaeso_core::stored::read(p.request.clone()).map_err(|e| unreadable(&e))?;
        let state = if p.claimed_at.is_some() {
            "claimed"
        } else if p.revoked_at.is_some() {
            "revoked"
        } else if p.expires_at <= now {
            "expired"
        } else {
            "pending"
        };
        Ok(KeyProvisionView {
            id: KeyProvisionId::from_uuid(p.id),
            org_id: OrgId::from_uuid(p.org_id),
            project_id: ProjectId::from_uuid(p.project_id),
            project_name: p.project_name.clone(),
            name: p.name.clone(),
            user: ProvisionPerson {
                id: UserId::from_uuid(p.user_id),
                name: display_name(p.user_name.as_deref()),
            },
            provisioned_by: ProvisionPerson {
                id: UserId::from_uuid(p.issued_by),
                name: display_name(p.issuer_name.as_deref()),
            },
            state,
            models: req.models,
            limits: req.limits.map_or(0, |l| l.len()),
            allowed_networks: req.allowed_networks,
            key_expires_in_days: req.expiry.expires_in_days,
            key_expires_on: req.expiry.expires_on.map(|d| d.to_string()),
            created_at: p.created_at,
            expires_at: p.expires_at,
            key_id: p.key_id.map(ApiKeyId::from_uuid),
        })
    }
}

#[derive(Serialize)]
pub(crate) struct MemberKeyAudit<'a> {
    #[serde(flatten)]
    pub key: &'a KeyView,
    pub recipient: UserId,
    pub provisioned_by: UserId,
    pub provision: Option<KeyProvisionId>,
    pub delivery: &'static str,
}

pub(crate) async fn store(
    tx: &mut sqlx::PgConnection,
    ctx: &Ctx,
    req: &KeyCreate,
    recipient: UserId,
    issuer: UserId,
) -> ApiResult<KeyProvision> {
    let project = &ctx.project()?.project;
    let id = KeyProvisionId::new();
    let mut request =
        serde_json::to_value(req).map_err(|_| ApiError::internal("key request can't be stored"))?;
    // An absent `expires_on` reads back; a `null` one doesn't, through the flattened expiry.
    if let Some(fields) = request.as_object_mut() {
        fields.retain(|_, v| !v.is_null());
    }
    key_provisions::insert(
        &mut *tx,
        &NewKeyProvision {
            id: id.uuid(),
            org_id: project.org_id,
            project_id: project.id,
            user_id: recipient.uuid(),
            issued_by: issuer.uuid(),
            name: &req.name,
            request: &request,
            created_at: ctx.now,
            expires_at: ctx.now + PROVISION_LIFETIME,
        },
    )
    .await?;
    let row = key_provisions::get(&mut *tx, project.id, id.uuid())
        .await?
        .ok_or_else(|| ApiError::internal("new key provision vanished"))?;
    ctx.audit(Some(ctx.org()?.id()), Action::KeyProvisionCreate)
        .target("key_provision", id)
        .after(KeyProvisionView::from_row(&row, ctx.now)?)
        .write(tx)
        .await?;
    Ok(row)
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/members/{user}/keys",
    summary = "Creates a key for another member and answers with its secret.",
    description = "The key is the member's: it acts with their rights, and its requests, usage \
    and limits count as theirs; `created_by` names the caller. It calls models only (`access` \
    `inference`, no `tools`), and only models that both the caller and the member may use; \
    without `models` it gets exactly those. The member needs `api.request` in the project, not \
    `keys.own.create`; the caller needs `api.request` too, since the secret calls models. The secret is shown once, to the caller, who must have signed in within \
    the last 15 minutes; to let only the member see it, use `key-provisions` instead.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("user" = UserId, Path)),
    request_body = KeyCreate,
    responses((status = 201, body = CreatedKey<KeyView>))
)]
pub async fn create_for_member(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, user)): Path<(String, String, String)>,
    Body(req): Body<KeyCreate>,
) -> ApiResult<(StatusCode, Json<CreatedKey<KeyView>>)> {
    ctx.require_recent_sign_in()?;
    let recipient: UserId = id_param(&user, "member")?;
    let delegated = Delegated {
        issuer: ctx.user_id()?,
        step: Step::Direct,
    };
    match make_member_key(&state, &ctx, req, recipient, delegated).await? {
        Made::Key(key) => Ok((StatusCode::CREATED, Json(key))),
        Made::Provision(_) => Err(ApiError::internal("a provision where a key was asked for")),
    }
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/members/{user}/key-provisions",
    summary = "Provisions a key for another member to claim; answers without a secret.",
    description = "Checks the request as `members/{user}/keys` does and stores it for 7 days. \
    No key exists until the member claims it with `key-provisions/{provision}/claim`: the \
    request is checked again then, the key is made and its secret is shown to the member alone. \
    A person or an agent can provision; an agent never gets a member's secret.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("user" = UserId, Path)),
    request_body = KeyCreate,
    responses((status = 201, body = KeyProvisionView))
)]
pub async fn provision(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, user)): Path<(String, String, String)>,
    Body(req): Body<KeyCreate>,
) -> ApiResult<(StatusCode, Json<KeyProvisionView>)> {
    let issuer = match &ctx.caller {
        Caller::Session(_) | Caller::Agent(_) => ctx.user_id()?,
        _ => return Err(ApiError::PermissionDenied(PROVISIONED_BY_PEOPLE.into())),
    };
    let recipient: UserId = id_param(&user, "member")?;
    let delegated = Delegated {
        issuer,
        step: Step::Provision,
    };
    match make_member_key(&state, &ctx, req, recipient, delegated).await? {
        Made::Provision(p) => Ok((
            StatusCode::CREATED,
            Json(KeyProvisionView::from_row(&p, ctx.now)?),
        )),
        Made::Key(_) => Err(ApiError::internal("a key where a provision was asked for")),
    }
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct KeyProvisionFilter {
    #[doc = "Only keys waiting for this user."]
    pub user: Option<UserId>,
    #[doc = "Include claimed, revoked and expired ones (default false)."]
    pub include_closed: Option<bool>,
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/key-provisions",
    summary = "The keys provisioned for members; by default those that wait to be claimed.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), PageParams, KeyProvisionFilter),
    responses((status = 200, body = List<KeyProvisionView>))
)]
pub async fn list(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Query(page): Query<PageParams>,
    Query(f): Query<KeyProvisionFilter>,
) -> ApiResult<Json<List<KeyProvisionView>>> {
    let page = page.page()?;
    let rows = key_provisions::list(
        &state.pg,
        ctx.project()?.project.id,
        f.user.map(|u| u.uuid()),
        f.include_closed.unwrap_or(false),
        ctx.now,
        page.after,
        page.fetch(),
    )
    .await?;
    views(&page, rows, ctx.now)
}

pub(crate) fn views(
    page: &crate::platform::pagination::Page,
    rows: Vec<KeyProvision>,
    now: OffsetDateTime,
) -> ApiResult<Json<List<KeyProvisionView>>> {
    let list = List::from_rows(page, rows, |p| p.id, |p| p);
    Ok(Json(List {
        data: list
            .data
            .iter()
            .map(|p| KeyProvisionView::from_row(p, now))
            .collect::<ApiResult<_>>()?,
        has_more: list.has_more,
        next_cursor: list.next_cursor,
    }))
}

fn provision_id(raw: &str) -> ApiResult<KeyProvisionId> {
    id_param(raw, "key provision")
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/key-provisions/{provision}/revoke",
    summary = "Revokes a key that waits to be claimed; it can no longer be claimed.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("provision" = KeyProvisionId, Path)),
    responses((status = 200, body = KeyProvisionView))
)]
pub async fn revoke(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
) -> ApiResult<Json<KeyProvisionView>> {
    let id = provision_id(&id)?;
    let project = ctx.project()?.project.id;
    let mut tx = state.pg.begin().await?;
    let before = key_provisions::hold(&mut *tx, project, id.uuid())
        .await?
        .ok_or_else(|| ApiError::not_found("key provision"))?;
    if !key_provisions::revoke(&mut *tx, before.id, ctx.now).await? {
        return Err(ApiError::Conflict(PROVISION_GONE.into()));
    }
    let after = key_provisions::get(&mut *tx, project, id.uuid())
        .await?
        .ok_or_else(|| ApiError::not_found("key provision"))?;
    let view = KeyProvisionView::from_row(&after, ctx.now)?;
    ctx.audit(Some(ctx.org()?.id()), Action::KeyProvisionRevoke)
        .target("key_provision", id)
        .before(KeyProvisionView::from_row(&before, ctx.now)?)
        .after(&view)
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok(Json(view))
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/key-provisions/{provision}/claim",
    summary = "Claims a key provisioned for the caller: makes the key and shows its secret.",
    description = "Only the member it was provisioned for can claim it, once, in a console \
    session. The request is checked again as when it was provisioned, and whoever provisioned \
    it must still hold `keys.all.create`; a claim that is refused leaves no key behind.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("provision" = KeyProvisionId, Path)),
    responses((status = 201, body = CreatedKey<KeyView>))
)]
pub async fn claim(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
) -> ApiResult<(StatusCode, Json<CreatedKey<KeyView>>)> {
    let id = provision_id(&id)?;
    let me = ctx.user_id()?;
    let row = key_provisions::get(&state.pg, ctx.project()?.project.id, id.uuid())
        .await?
        .filter(|p| p.user_id == me.uuid())
        .ok_or_else(|| ApiError::not_found("key provision"))?;
    let req = request_of(&row)?;
    let delegated = Delegated {
        issuer: UserId::from_uuid(row.issued_by),
        step: Step::Claim(&row),
    };
    match make_member_key(&state, &ctx, req, me, delegated).await? {
        Made::Key(key) => Ok((StatusCode::CREATED, Json(key))),
        Made::Provision(_) => Err(ApiError::internal("a provision where a key was asked for")),
    }
}
