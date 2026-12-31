use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use kaeso_core::id::{ApiKeyId, OrgId, ProjectId};
use kaeso_core::rights::{ProjectRight, Right};
use kaeso_store::pg::key_lifecycle::Whose;
use kaeso_store::pg::{model_tokens as store, oidc, projects};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::{KEYS_ARCHIVED, ensure_active};
use crate::platform::access::{Caller, Ctx, SESSION_ONLY, refused};
use crate::platform::audit::Action;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::json::Body;
use crate::platform::keys::validate_name;
use crate::platform::networks::{self, Parent};
use crate::platform::params::Path;
use crate::services::keys::{self, Archived, By};
use crate::state::AppState;

#[derive(Serialize, ToSchema)]
#[schema(description = "An identity provider token entry for model requests.")]
pub struct ModelToken {
    #[doc = "Id. Request logs and usage name it where they name a key."]
    pub id: ApiKeyId,
    #[doc = "Name, shown in request logs and usage like a key's."]
    #[schema(example = "open-webui")]
    pub name: String,
    #[doc = "The issuer tokens must name in `iss`: the organization's OIDC connection when the entry was added."]
    #[schema(example = "https://id.example.com/realms/acme")]
    pub issuer: String,
    #[doc = "The value tokens must hold in `aud`."]
    #[schema(example = "https://kaeso.example.com")]
    pub audience: String,
    #[doc = "The client IDs of the apps whose tokens are accepted, compared with the token's `azp`,\n\
        `appid`, `client_id` or `cid`; empty accepts every app's token for the audience."]
    #[schema(example = json!(["open-webui"]))]
    pub clients: Vec<String>,
    #[doc = "The networks tokens are accepted from, in CIDR notation, within the organization's and\n\
        the project's; empty when the entry has no list of its own."]
    #[schema(example = json!(["203.0.113.7/32"]))]
    pub allowed_networks: Vec<String>,
    #[doc = "Whether tokens are accepted now."]
    pub enabled: bool,
    #[doc = "When it was archived; archived entries accept no tokens and keep their request history."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub archived_at: Option<OffsetDateTime>,
    #[doc = "When a token last called a model through it, to the minute."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_used_at: Option<OffsetDateTime>,
}

impl From<store::Entry> for ModelToken {
    fn from(entry: store::Entry) -> Self {
        Self {
            id: ApiKeyId::from_uuid(entry.id),
            name: entry.name,
            issuer: entry.issuer,
            audience: entry.audience,
            clients: entry.clients,
            allowed_networks: networks::shown(&entry.allowed_networks),
            enabled: entry.enabled,
            archived_at: entry.archived_at,
            last_used_at: entry.last_used_at,
        }
    }
}

#[derive(Serialize, ToSchema)]
#[schema(description = "Token entries and the issuer currently connected to the organization.")]
pub struct ModelTokens {
    #[doc = "The issuer of the organization's OIDC connection; none without one. Entries of another issuer accept no tokens."]
    pub issuer: Option<String>,
    #[doc = "The project's entries, archived ones included."]
    pub items: Vec<ModelToken>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A new identity provider token entry.")]
pub struct ModelTokenCreate {
    #[doc = "Name, at most 100 characters."]
    #[schema(example = "open-webui")]
    pub name: String,
    #[doc = "The exact audience of access tokens issued for Kaeso."]
    #[schema(example = "https://kaeso.example.com")]
    pub audience: String,
    #[doc = "The client IDs of the apps whose tokens to accept, as the identity provider writes them\n\
        in `azp`, `appid`, `client_id` or `cid`: at most 20; absent or empty for every app's."]
    #[serde(default)]
    #[schema(example = json!(["open-webui"]), max_items = 20)]
    pub clients: Vec<String>,
    #[doc = "The networks to accept tokens from, such as the address of the app's server: at most 50\n\
        IPv4 or IPv6 networks in CIDR notation, inside the organization's and the project's lists;\n\
        absent or empty for no list of its own."]
    #[serde(default)]
    #[schema(example = json!(["203.0.113.7/32"]), max_items = 50)]
    pub allowed_networks: Vec<String>,
    #[doc = "Whether to accept tokens at once."]
    pub enabled: bool,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "Changes to an identity provider token entry.")]
pub struct ModelTokenUpdate {
    #[doc = "A new name."]
    pub name: Option<String>,
    #[doc = "A new audience."]
    pub audience: Option<String>,
    #[doc = "A new list of client IDs, at most 20; an empty list accepts every app's token again."]
    #[schema(max_items = 20)]
    pub clients: Option<Vec<String>>,
    #[doc = "A new list of networks, at most 50, inside the organization's and the project's lists;\n\
        an empty list removes the entry's own."]
    #[schema(max_items = 50)]
    pub allowed_networks: Option<Vec<String>>,
    #[doc = "Whether to accept tokens."]
    pub enabled: Option<bool>,
}

fn audience(value: &str) -> ApiResult<String> {
    let value = value.trim();
    if value.is_empty() {
        return Err(ApiError::invalid("audience", "`audience` is required."));
    }
    if value.chars().count() > 512 {
        return Err(ApiError::invalid(
            "audience",
            "`audience` holds at most 512 characters.",
        ));
    }
    if value.chars().any(char::is_control) {
        return Err(ApiError::invalid(
            "audience",
            "`audience` can't contain line breaks or invisible characters.",
        ));
    }
    Ok(value.to_owned())
}

const MAX_CLIENTS: usize = 20;

fn clients(values: &[String]) -> ApiResult<Vec<String>> {
    if values.len() > MAX_CLIENTS {
        return Err(ApiError::invalid(
            "clients",
            "`clients` takes at most 20 client IDs.",
        ));
    }
    let mut clients: Vec<String> = Vec::with_capacity(values.len());
    for value in values {
        let value = value.trim();
        if value.is_empty() || value.chars().count() > 255 || value.chars().any(char::is_control) {
            return Err(ApiError::invalid(
                "clients",
                "Every entry of `clients` must be a client ID of 1 to 255 visible characters.",
            ));
        }
        if !clients.iter().any(|client| client == value) {
            clients.push(value.to_owned());
        }
    }
    Ok(clients)
}

// Audiences an identity provider writes into the tokens of every app: Keycloak's `account`
// (https://www.keycloak.org/docs/latest/server_admin/#_audience_resolve), Okta's default
// authorization server (https://developer.okta.com/docs/concepts/auth-servers/) and the issuer
// itself. Alone they would let any app's token call models, so they need client apps beside them.
fn shared_by_every_app(audience: &str, issuer: &str) -> bool {
    let same = |a: &str, b: &str| {
        a.trim_end_matches('/')
            .eq_ignore_ascii_case(b.trim_end_matches('/'))
    };
    audience == "account" || audience == "api://default" || same(audience, issuer)
}

fn narrow_enough(audience: &str, issuer: &str, clients: &[String]) -> ApiResult<()> {
    if clients.is_empty() && shared_by_every_app(audience, issuer) {
        return Err(ApiError::invalid(
            "audience",
            "Tokens for every app hold this audience; use one of Kaeso's own or list the client apps.",
        ));
    }
    Ok(())
}

fn allowed_networks(ctx: &Ctx, values: &[String]) -> ApiResult<Vec<ipnet::IpNet>> {
    let nets = networks::parse(values)?;
    networks::inside(
        &nets,
        &[
            (Parent::Org, &ctx.org()?.org.allowed_networks),
            (Parent::Project, &ctx.project()?.project.allowed_networks),
        ],
    )?;
    Ok(nets)
}

// The audience may be the SSO client's own ID: Microsoft Entra ID gives an access token the
// subject Kaeso's sign-in knows only for an API exposed on that same app registration. Kaeso's
// own ID tokens still never call models, because only access tokens are accepted.
fn validate_connection(connection: Option<&oidc::Pointer>, issuer: &str) -> ApiResult<()> {
    connection
        .filter(|c| c.protocol == oidc::OIDC && c.issuer == issuer)
        .map(|_| ())
        .ok_or_else(|| {
            ApiError::Conflict(
                "Connect your organization's OIDC identity provider first; token entries use its issuer."
                    .into(),
            )
        })
}

fn store_error(error: kaeso_store::StoreError) -> ApiError {
    match &error {
        kaeso_store::StoreError::Postgres(sqlx::Error::Database(db))
            if db.constraint() == Some("api_keys_oidc_audience") =>
        {
            ApiError::invalid(
                "audience",
                "This audience already has a token entry in the project.",
            )
        }
        _ => error.into(),
    }
}

pub(super) fn may_change_policy(ctx: &Ctx) -> ApiResult<()> {
    if !ctx.project()?.rights.contains(ProjectRight::KeysAllManage) {
        return Err(refused(
            &ctx.caller,
            Right::Project(ProjectRight::KeysAllManage),
            "project",
        ));
    }
    if !matches!(ctx.caller, Caller::Session(_)) {
        return Err(ApiError::PermissionDenied(SESSION_ONLY.into()));
    }
    Ok(())
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/identity-provider-tokens",
    summary = "Lists the project's identity provider token entries.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    responses((status = 200, body = ModelTokens))
)]
pub async fn list(State(state): State<AppState>, ctx: Ctx) -> ApiResult<Json<ModelTokens>> {
    let project = &ctx.project()?.project;
    let issuer = oidc::get(&state.pg, project.org_id)
        .await?
        .filter(|c| c.protocol == oidc::OIDC)
        .map(|c| c.issuer);
    let items = store::list(&state.pg, project.id)
        .await?
        .into_iter()
        .map(ModelToken::from)
        .collect();
    Ok(Json(ModelTokens { issuer, items }))
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/identity-provider-tokens",
    summary = "Adds an inference-only token entry bound to the organization's OIDC issuer.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    request_body = ModelTokenCreate,
    responses((status = 201, body = ModelToken))
)]
pub async fn create(
    State(state): State<AppState>,
    ctx: Ctx,
    Body(req): Body<ModelTokenCreate>,
) -> ApiResult<(StatusCode, Json<ModelToken>)> {
    let project = ensure_active(&ctx, KEYS_ARCHIVED)?;
    let org = ctx.org()?.id();
    let actor = ctx
        .acting_user()
        .ok_or_else(|| ApiError::internal("model token has no session actor"))?;
    let name = validate_name(&req.name)?;
    let audience = audience(&req.audience)?;
    let clients = clients(&req.clients)?;
    let allowed_networks = allowed_networks(&ctx, &req.allowed_networks)?;
    let mut tx = state.pg.begin().await?;
    let connection = oidc::lock_pointer(&mut *tx, org.uuid()).await?;
    let issuer = connection.as_ref().map_or("", |c| c.issuer.as_str());
    validate_connection(connection.as_ref(), issuer)?;
    narrow_enough(&audience, issuer, &clients)?;
    if !projects::hold_active(&mut *tx, org.uuid(), project).await? {
        return Err(ApiError::Conflict(KEYS_ARCHIVED.into()));
    }
    let entry = store::Entry {
        id: ApiKeyId::new().uuid(),
        name,
        issuer: issuer.to_owned(),
        audience,
        clients,
        allowed_networks,
        enabled: req.enabled,
        archived_at: None,
        last_used_at: None,
    };
    store::insert(
        &mut *tx,
        store::NewEntry {
            org: org.uuid(),
            project,
            actor: actor.uuid(),
            entry: &entry,
        },
    )
    .await
    .map_err(store_error)?;
    let view = ModelToken::from(entry);
    ctx.audit(Some(org), Action::ModelTokenCreate)
        .target("key", view.id)
        .after(&view)
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(view)))
}

async fn change(
    state: &AppState,
    ctx: &Ctx,
    raw: &str,
    req: ModelTokenUpdate,
    archive: bool,
) -> ApiResult<ModelToken> {
    let project = ensure_active(ctx, KEYS_ARCHIVED)?;
    let org = ctx.org()?.id();
    let id: ApiKeyId = raw.parse().map_err(|_| ApiError::not_found("key"))?;
    let mut tx = state.pg.begin().await?;
    let connection = oidc::lock_pointer(&mut *tx, org.uuid()).await?;
    if !projects::hold_active(&mut *tx, org.uuid(), project).await? {
        return Err(ApiError::Conflict(KEYS_ARCHIVED.into()));
    }
    let stored = store::lock(&mut *tx, project, id.uuid())
        .await?
        .ok_or_else(|| ApiError::not_found("key"))?;
    let networks = match req.allowed_networks.as_deref() {
        Some(values) => allowed_networks(ctx, values)?,
        None => stored.allowed_networks.clone(),
    };
    let before = ModelToken::from(stored);
    let entry = store::Entry {
        id: id.uuid(),
        name: req
            .name
            .as_deref()
            .map(validate_name)
            .transpose()?
            .unwrap_or_else(|| before.name.clone()),
        issuer: before.issuer.clone(),
        audience: req
            .audience
            .as_deref()
            .map(audience)
            .transpose()?
            .unwrap_or_else(|| before.audience.clone()),
        clients: req
            .clients
            .as_deref()
            .map(clients)
            .transpose()?
            .unwrap_or_else(|| before.clients.clone()),
        allowed_networks: networks,
        enabled: !archive && req.enabled.unwrap_or(before.enabled),
        archived_at: archive.then_some(ctx.now),
        last_used_at: before.last_used_at,
    };
    if entry.enabled || entry.audience != before.audience {
        validate_connection(connection.as_ref(), &entry.issuer)?;
    }
    // Entries from before this check keep working and can be renamed, disabled or archived.
    if entry.audience != before.audience || entry.clients != before.clients {
        narrow_enough(&entry.audience, &entry.issuer, &entry.clients)?;
    }
    store::update(&mut *tx, project, &entry)
        .await
        .map_err(store_error)?;
    let archived = if archive {
        let entry = Whose::Key {
            project,
            id: id.uuid(),
        };
        keys::archive(&mut tx, entry, By::Caller(ctx)).await?
    } else {
        Archived::default()
    };
    let view = ModelToken::from(entry);
    ctx.audit(
        Some(org),
        if archive {
            Action::ModelTokenArchive
        } else {
            Action::ModelTokenUpdate
        },
    )
    .target("key", id)
    .before(before)
    .after(&view)
    .write(&mut tx)
    .await?;
    tx.commit().await?;
    archived.forget(state).await;
    Ok(view)
}

#[utoipa::path(
    patch,
    path = "/orgs/{org}/projects/{project}/identity-provider-tokens/{token}",
    summary = "Renames, changes the audience, the client apps or the networks of, or enables or disables\n\
    a token entry.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("token" = ApiKeyId, Path)),
    request_body = ModelTokenUpdate,
    responses((status = 200, body = ModelToken))
)]
pub async fn update(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, _project, id)): Path<(String, String, String)>,
    Body(req): Body<ModelTokenUpdate>,
) -> ApiResult<Json<ModelToken>> {
    Ok(Json(change(&state, &ctx, &id, req, false).await?))
}

#[utoipa::path(
    delete,
    path = "/orgs/{org}/projects/{project}/identity-provider-tokens/{token}",
    summary = "Archives a token entry with its own limits and keeps its request history.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("token" = ApiKeyId, Path)),
    responses((status = 204))
)]
pub async fn archive(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, _project, id)): Path<(String, String, String)>,
) -> ApiResult<StatusCode> {
    change(
        &state,
        &ctx,
        &id,
        ModelTokenUpdate {
            name: None,
            audience: None,
            clients: None,
            allowed_networks: None,
            enabled: None,
        },
        true,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
