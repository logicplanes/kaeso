use std::collections::BTreeSet;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use kaeso_core::google::{KeyProblem, ServiceAccountKey};
use kaeso_core::id::{CredentialId, OrgId, ProjectId};
use kaeso_core::provider::{
    AccountScope, AuthMethod, EndpointProblem, ProviderId, ServiceAccountSignIn,
};
use kaeso_core::providers::ProviderRef;
use kaeso_store::pg::catalogue;
use kaeso_store::pg::credentials::{self, AssignmentRow, CredentialRow, NewCredential};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::platform::access::Ctx;
use crate::platform::audit::Action;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::json::Body;
use crate::platform::keys::{Party, creator, creator_of, validate_name};
use crate::platform::pagination::List;
use crate::platform::params::{Path, id_param};
use crate::services::credentials as service;
use crate::state::AppState;

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "A project an org key is assigned to.")]
pub struct CredentialProject {
    #[doc = "The project."]
    pub id: ProjectId,
    #[doc = "Its name."]
    #[schema(example = "Support bot")]
    pub name: String,
    #[doc = "Its picture; `null` without one."]
    pub avatar_url: Option<String>,
    #[doc = "The key's priority in the project's pool for the provider, 1 to 100: keys with\n\
        a lower number are tried first, and the others when those can't answer, such\n\
        as while they are refused, out of credit or rate limited."]
    #[schema(example = 1)]
    pub priority: u8,
    #[doc = "The key's weight in the project's pool for the provider, 1 to 100: a caller\n\
        draws a key with a chance of its weight over the total of the keys with the\n\
        same priority."]
    #[schema(example = 1)]
    pub weight: u8,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "A provider key of the org, without its secret.")]
pub struct CredentialView {
    #[doc = "Id."]
    pub id: CredentialId,
    #[doc = "The provider it authenticates to."]
    #[schema(example = "openai")]
    pub provider: String,
    #[doc = "A name to recognise it by."]
    #[schema(example = "Production OpenAI key")]
    pub name: String,
    #[doc = "Whether projects without an assigned key use it for its provider.\n\
        At most one key per provider is the default."]
    pub is_default: bool,
    #[doc = "The projects that use this key for its provider instead of the default."]
    pub projects: Vec<CredentialProject>,
    #[doc = "The last four characters of the secret, for recognising it; empty for\n\
        an account."]
    #[schema(example = "wxyz")]
    pub last4: String,
    #[doc = "How it authenticates: `api_key`, `chatgpt` for a ChatGPT account or\n\
        `grok` for a Grok account, both signed in with OAuth, whose tokens Kaeso\n\
        renews by itself, or `google_service_account` for a Google Cloud service\n\
        account's JSON key, with which Kaeso gets access tokens by itself."]
    pub auth_method: AuthMethodView,
    #[doc = "The signed-in account's email address, or a service account key's\n\
        `client_email`; `null` for an API key."]
    #[schema(example = "owner@example.com")]
    pub account: Option<String>,
    #[doc = "The Google Cloud project a service account key calls, from the key's\n\
        `project_id`; `null` for other keys."]
    #[schema(example = "kaeso-example")]
    pub project: Option<String>,
    #[doc = "The location a service account key calls, such as `global` or\n\
        `us-central1`, or the region an API key of a provider whose `regions` isn't\n\
        `null` calls, such as `eu-central-1`; `null` for other keys."]
    #[schema(example = "global")]
    pub location: Option<String>,
    #[doc = "The account a key of a provider whose API names the account calls,\n\
        such as a Cloudflare account id; `null` for other keys."]
    #[schema(example = "0123456789abcdef0123456789abcdef")]
    pub account_id: Option<String>,
    #[doc = "The gateway the key's requests go through, such as a Cloudflare AI\n\
        Gateway id; `null` for the account's default gateway and for other keys."]
    #[schema(example = "production")]
    pub gateway_id: Option<String>,
    #[doc = "The resource a key of a provider whose keys each belong to one resource\n\
        calls, such as an Azure resource's endpoint; `null` for other keys."]
    #[schema(example = "https://example.openai.azure.com")]
    pub endpoint: Option<String>,
    #[doc = "Why the account can't make requests until someone signs in again:\n\
        `signed_out` when the provider ended its session, `no_api_access` when its\n\
        plan doesn't include API access; `null` while it works."]
    pub auth_error: Option<AuthErrorView>,
    #[doc = "Since when the provider refuses the key as wrong or revoked; `null` while it\n\
        takes it. Replacing the key and a check it passes clear it at once, a request\n\
        that succeeds from a minute after the refusal."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub refused_at: Option<OffsetDateTime>,
    #[doc = "The id of the master key that wraps it (never the key)."]
    #[schema(example = "k1")]
    pub key_id: String,
    #[doc = "Who added it."]
    pub created_by: Party,
    #[doc = "Added."]
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[doc = "Last replaced."]
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
    #[doc = "Last used for a request."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_used_at: Option<OffsetDateTime>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(description = "How a provider key authenticates.")]
pub enum AuthMethodView {
    #[doc = "An API key."]
    ApiKey,
    #[doc = "A ChatGPT account, signed in with OAuth."]
    #[serde(rename = "chatgpt")]
    ChatGpt,
    #[doc = "A Grok account, signed in with OAuth."]
    Grok,
    #[doc = "A Google Cloud service account's JSON key, for Gemini Enterprise Agent\n\
        Platform; Kaeso signs in with it and renews the access token by itself."]
    GoogleServiceAccount,
    #[doc = "An AWS access key, for Amazon Bedrock: Kaeso signs each request with it\n\
        (Signature Version 4). `account` is the access key id."]
    AwsAccessKey,
    #[doc = "The gateway's own AWS identity, optionally assuming a role, for Amazon\n\
        Bedrock: Kaeso signs each request with its temporary credentials. `account` is\n\
        the role's name, or `gateway`."]
    AwsRole,
    #[doc = "A Microsoft Entra ID service principal, for Azure: Kaeso exchanges its\n\
        client secret for access tokens. `account` is the tenant, `last4` the end of\n\
        the client id."]
    AzureServicePrincipal,
}

impl From<AuthMethod> for AuthMethodView {
    fn from(m: AuthMethod) -> Self {
        match m {
            AuthMethod::ApiKey => AuthMethodView::ApiKey,
            AuthMethod::ChatGpt => AuthMethodView::ChatGpt,
            AuthMethod::Grok => AuthMethodView::Grok,
            AuthMethod::GoogleServiceAccount => AuthMethodView::GoogleServiceAccount,
            AuthMethod::AwsAccessKey => AuthMethodView::AwsAccessKey,
            AuthMethod::AwsRole => AuthMethodView::AwsRole,
            AuthMethod::AzureServicePrincipal => AuthMethodView::AzureServicePrincipal,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(description = "Why an account can't make requests.")]
pub enum AuthErrorView {
    #[doc = "The provider ended the account's session; sign in again."]
    SignedOut,
    #[doc = "The account's plan doesn't include API access; sign in with another\n\
        account or use an API key."]
    NoApiAccess,
}

impl CredentialView {
    pub(super) fn method(&self) -> AuthMethod {
        match self.auth_method {
            AuthMethodView::ApiKey => AuthMethod::ApiKey,
            AuthMethodView::ChatGpt => AuthMethod::ChatGpt,
            AuthMethodView::Grok => AuthMethod::Grok,
            AuthMethodView::GoogleServiceAccount => AuthMethod::GoogleServiceAccount,
            AuthMethodView::AwsAccessKey => AuthMethod::AwsAccessKey,
            AuthMethodView::AwsRole => AuthMethod::AwsRole,
            AuthMethodView::AzureServicePrincipal => AuthMethod::AzureServicePrincipal,
        }
    }

    fn new(r: &CredentialRow, assigned: &[AssignmentRow]) -> CredentialView {
        CredentialView {
            id: CredentialId::from_uuid(r.id),
            provider: r.provider.clone(),
            name: r.name.clone(),
            is_default: r.is_default,
            projects: assigned
                .iter()
                .filter(|a| a.credential_id == r.id)
                .map(|a| CredentialProject {
                    id: ProjectId::from_uuid(a.project_id),
                    name: a.project_name.clone(),
                    avatar_url: crate::platform::views::avatar_url(a.project_avatar.as_deref()),
                    priority: u8::try_from(a.priority).unwrap_or(1),
                    weight: u8::try_from(a.weight).unwrap_or(1),
                })
                .collect(),
            last4: r.last4.clone(),
            auth_method: AuthMethod::parse(&r.auth_method)
                .unwrap_or(AuthMethod::ApiKey)
                .into(),
            account: r.account_label.clone(),
            project: r.project.clone(),
            location: r.location.clone(),
            account_id: r.account_id.clone(),
            gateway_id: r.gateway_id.clone(),
            endpoint: r.endpoint.clone(),
            auth_error: r.auth_error.as_deref().map(|e| match e {
                service::NO_API_ACCESS => AuthErrorView::NoApiAccess,
                _ => AuthErrorView::SignedOut,
            }),
            refused_at: r.refused_at,
            key_id: r.key_id.clone(),
            created_by: creator(&r.created_by_kind, r.created_by_id),
            created_at: r.created_at,
            updated_at: r.updated_at,
            last_used_at: r.last_used_at,
        }
    }
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A new provider key.")]
pub struct CredentialCreate {
    #[doc = "The id of a provider Kaeso calls: `openai`, `anthropic`, `deepseek`, `xai`,\n\
        `togetherai`, `groq`, `openrouter`, `mistral`, `vercel`, `cohere`,\n\
        `ollama-cloud`, `moonshotai`, `alibaba`, `cerebras`, `zai`, `minimax`,\n\
        `elevenlabs`, `google`, `gemini-agent-platform`, `fireworks-ai`, `nebius`,\n\
        `sambanova`, `scaleway`, `huggingface`, `nvidia`, `baseten`, `siliconflow`,\n\
        `standardcompute`, `cloudflare-ai-gateway`, `perplexity`, `typesafe`,\n\
        `deepinfra`, `upstage`, `ionos`, `novita-ai`, `volcengine`, `ovhcloud`, `stepfun-ai`,\n\
        `tencent-tokenhub`, `venice`, `amazon-bedrock`, `azure`, `voyage`, `jina`, `fal`,\n\
        `replicate`, `deepgram`, `cartesia`, `qianfan`, `assemblyai`, `digitalocean`,\n\
        `hetzner`, `orcarouter`, or one of the organization's custom providers that\n\
        takes a key."]
    #[schema(value_type = ProviderId, example = "openai")]
    pub provider: String,
    #[doc = "A name to recognise it by."]
    #[schema(example = "Production OpenAI key")]
    pub name: String,
    #[doc = "The provider's API key; with `auth_method` `google_service_account` the\n\
        service account's whole JSON key file; with `aws_access_key` a JSON object with\n\
        `access_key_id`, `secret_access_key` and an optional `session_token`; with\n\
        `aws_role` a JSON object with an optional `role_arn` to assume and its\n\
        `external_id`, or `{}` for the gateway's own identity; with\n\
        `azure_service_principal` a JSON object with `tenant_id`, `client_id`,\n\
        `client_secret` and an optional `scope`, one of the provider's\n\
        `entra_id.scopes`. Stored encrypted and never shown again."]
    #[schema(example = "sk-proj-…")]
    pub secret: String,
    #[doc = "Make it the default for its provider. The first key of a provider\n\
        becomes the default either way."]
    #[serde(default)]
    pub make_default: bool,
    #[doc = "What `secret` is: `api_key` (the default), `google_service_account` for\n\
        a provider whose `service_account` isn't `null`, `azure_service_principal` for\n\
        a provider whose `entra_id` isn't `null`, or for `amazon-bedrock`\n\
        `aws_access_key` or `aws_role`. `aws_role` needs an instance admin and an install\n\
        that allows it (`aws.ambient_credentials`)."]
    #[serde(default)]
    pub auth_method: KeyMethod,
    #[doc = "The location a service account key calls, one of the provider's\n\
        `service_account.locations`; its `default_location` when absent. For an API\n\
        key of a provider whose `regions` isn't `null`, such as `amazon-bedrock`, the\n\
        region it calls, one of `regions.regions`: required for such a provider,\n\
        refused for other API keys."]
    #[schema(example = "global")]
    pub location: Option<String>,
    #[doc = "For a provider whose `account_scope` isn't `null`, such as\n\
        `cloudflare-ai-gateway`, the account the key calls: a Cloudflare account id\n\
        is 32 hexadecimal characters. Required for such a provider, refused for others."]
    #[schema(example = "0123456789abcdef0123456789abcdef")]
    pub account_id: Option<String>,
    #[doc = "For such a provider, the gateway the key's requests go through: 1 to 64\n\
        letters, digits, hyphens and underscores. The account's default gateway when\n\
        absent."]
    #[schema(example = "production")]
    pub gateway_id: Option<String>,
    #[doc = "For a provider whose `key_endpoint` isn't `null`, such as `azure`, the\n\
        endpoint of the resource the key belongs to, such as\n\
        `https://example.openai.azure.com`; a pasted `/openai/v1` is dropped.\n\
        Required for such a provider, refused for others."]
    #[schema(example = "https://example.openai.azure.com")]
    pub endpoint: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(description = "What a new provider key's secret is.")]
pub enum KeyMethod {
    #[doc = "An API key."]
    #[default]
    ApiKey,
    #[doc = "A Google Cloud service account's JSON key."]
    GoogleServiceAccount,
    #[doc = "An AWS access key, as JSON."]
    AwsAccessKey,
    #[doc = "The gateway's own AWS identity, with the role to assume as JSON."]
    AwsRole,
    #[doc = "A Microsoft Entra ID service principal, as JSON."]
    AzureServicePrincipal,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A replacement secret.")]
pub struct CredentialReplace {
    #[doc = "The new provider API key, or for a service account key the new JSON\n\
        key file. Stored encrypted and never shown again."]
    #[schema(example = "sk-proj-…")]
    pub secret: String,
    #[doc = "A new name; unchanged when absent."]
    pub name: Option<String>,
    #[doc = "For a service account key a new location, for a key that calls a region\n\
        a new region; unchanged when absent."]
    pub location: Option<String>,
    #[doc = "For a key that calls an account, a new account id; unchanged when absent."]
    pub account_id: Option<String>,
    #[doc = "For a key that calls an account, a new gateway, or an empty string for\n\
        the account's default gateway; unchanged when absent."]
    pub gateway_id: Option<String>,
    #[doc = "For a key that belongs to a resource, a new endpoint; unchanged when absent."]
    pub endpoint: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(
    description = "A new name, for a service account key a new location, for a key that\n\
    calls a region a new region, for a key that calls an account a new account or gateway,\n\
    and for a key that belongs to a resource a new endpoint."
)]
pub struct CredentialRename {
    #[doc = "A name to recognise the key by."]
    #[schema(example = "Production OpenAI key")]
    pub name: String,
    #[doc = "For a service account key the location it calls from now on, for a key\n\
        that calls a region the region; unchanged when absent."]
    pub location: Option<String>,
    #[doc = "For a key that calls an account, the account it calls from now on;\n\
        unchanged when absent."]
    pub account_id: Option<String>,
    #[doc = "For a key that calls an account, the gateway from now on, or an empty\n\
        string for the account's default gateway; unchanged when absent."]
    pub gateway_id: Option<String>,
    #[doc = "For a key that belongs to a resource, the endpoint it calls from now on;\n\
        unchanged when absent."]
    pub endpoint: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "The projects a key is assigned to.")]
pub struct CredentialAssign {
    #[doc = "Every project that draws from this key for its provider. A project keeps\n\
        the other keys assigned to it, so its requests draw from all of them; a\n\
        project with none uses the provider's default."]
    pub projects: Vec<ProjectId>,
    #[doc = "The key's priority in some of these projects' pools, 1 to 100, the lowest\n\
        number tried first; a project left out keeps the one it has, and starts with 1."]
    #[serde(default)]
    pub priorities: std::collections::BTreeMap<ProjectId, u8>,
    #[doc = "The key's weight in some of these projects' pools, 1 to 100; 1 for a project\n\
        left out."]
    #[serde(default)]
    pub weights: std::collections::BTreeMap<ProjectId, u8>,
}

impl std::fmt::Debug for CredentialCreate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CredentialCreate")
            .field("provider", &self.provider)
            .field("name", &self.name)
            .field("make_default", &self.make_default)
            .field("auth_method", &self.auth_method)
            .field("location", &self.location)
            .field("account_id", &self.account_id)
            .field("gateway_id", &self.gateway_id)
            .field("endpoint", &self.endpoint)
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for CredentialReplace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CredentialReplace")
            .field("name", &self.name)
            .field("location", &self.location)
            .field("account_id", &self.account_id)
            .field("gateway_id", &self.gateway_id)
            .field("endpoint", &self.endpoint)
            .finish_non_exhaustive()
    }
}

const MAX_SECRET: usize = 4096;
const MIN_SECRET: usize = 12;

fn validate_secret(secret: &str) -> ApiResult<(&str, String)> {
    let secret = secret.trim();
    let len = secret.chars().count();
    if !(MIN_SECRET..=MAX_SECRET).contains(&len) {
        return Err(ApiError::invalid(
            "secret",
            format!("The secret must be {MIN_SECRET} to {MAX_SECRET} characters."),
        ));
    }
    if secret.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(ApiError::invalid(
            "secret",
            "The secret must not contain spaces or control characters.",
        ));
    }
    let last4: String = secret.chars().skip(len - 4).collect();
    Ok((secret, last4))
}

pub(super) fn validate_provider(
    provider: &str,
) -> ApiResult<&'static kaeso_core::provider::Provider> {
    kaeso_core::provider::lookup(provider).map_err(|_| {
        ApiError::invalid(
            "provider",
            "This organization has no such provider; choose one under Providers.",
        )
    })
}

pub(super) async fn provider_in_org(
    state: &AppState,
    db: impl sqlx::PgExecutor<'_>,
    org: Uuid,
    provider: &str,
) -> ApiResult<ProviderRef> {
    let providers = crate::services::custom_providers::of_org(state, db, org).await?;
    providers.get(provider).ok_or_else(|| {
        ApiError::invalid(
            "provider",
            "This organization has no such provider; choose one under Providers.",
        )
    })
}

pub(super) async fn view(
    db: &mut sqlx::PgConnection,
    org: Uuid,
    id: Uuid,
) -> ApiResult<CredentialView> {
    let row = credentials::get(&mut *db, org, id)
        .await?
        .ok_or_else(|| ApiError::not_found("credential"))?;
    let assigned = credentials::assignments(&mut *db, org, Some(id)).await?;
    Ok(CredentialView::new(&row, &assigned))
}

async fn reset_availability(
    tx: &mut sqlx::PgConnection,
    org: Uuid,
    provider: &str,
) -> ApiResult<Vec<Uuid>> {
    Ok(catalogue::clear_availability(&mut *tx, org, provider).await?)
}

pub(super) async fn forget(state: &AppState, org: Uuid, projects: Vec<Uuid>) {
    service::forget_org(state, org).await;
    for p in projects {
        crate::services::catalogue::forget(state, p).await;
    }
}

pub(super) fn parse_id(id: &str) -> ApiResult<Uuid> {
    Ok(id_param::<CredentialId>(id, "credential")?.uuid())
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/credentials",
    summary = "Adds a provider key to the org. The first key of a provider becomes its\n\
    default; later ones only with `make_default`.",
    tag = "orgs",
    params(("org" = OrgId, Path)),
    request_body = CredentialCreate,
    responses((status = 201, body = CredentialView))
)]
pub async fn create(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
    Body(req): Body<CredentialCreate>,
) -> ApiResult<(StatusCode, Json<CredentialView>)> {
    let org = ctx.org()?.org.id;
    let provider = provider_in_org(&state, &state.pg, org, &req.provider).await?;
    if provider.auth().is_none() {
        return Err(ApiError::invalid(
            "provider",
            format!(
                "The custom provider `{}` takes no key; Kaeso calls it without one.",
                provider.id()
            ),
        ));
    }
    let name = validate_name(&req.name)?;
    let view = match req.auth_method {
        KeyMethod::ApiKey => {
            let region = region(&provider, req.location.as_deref(), None)?;
            let scope = scope(
                &provider,
                req.account_id.as_deref(),
                req.gateway_id.as_deref(),
                None,
            )?;
            let endpoint = endpoint(&provider, req.endpoint.as_deref(), None)?;
            let (secret, last4) = validate_secret(&req.secret)?;
            add(
                &state,
                &ctx,
                org,
                Added {
                    id: CredentialId::new(),
                    provider: provider.id(),
                    name: &name,
                    make_default: req.make_default,
                    secret,
                    auth: Auth::key(&last4)
                        .scoped(scope.as_ref())
                        .in_region(region)
                        .at(endpoint.as_deref()),
                },
            )
            .await?
        }
        KeyMethod::GoogleServiceAccount => {
            if req.account_id.is_some() || req.gateway_id.is_some() {
                return Err(ApiError::invalid(
                    "account_id",
                    format!("A service account key {NO_SCOPE}"),
                ));
            }
            if req.endpoint.is_some() {
                return Err(ApiError::invalid(
                    "endpoint",
                    format!("A service account key {NO_ENDPOINT}"),
                ));
            }
            let sign_in = service_account_sign_in(&provider)?;
            let key = service_account_key(&req.secret)?;
            let location = location(sign_in, req.location.as_deref())?;
            let last4 = key.last4();
            add(
                &state,
                &ctx,
                org,
                Added {
                    id: CredentialId::new(),
                    provider: provider.id(),
                    name: &name,
                    make_default: req.make_default,
                    secret: req.secret.trim(),
                    auth: Auth::service_account(&key, &last4, location),
                },
            )
            .await?
        }
        KeyMethod::AwsAccessKey | KeyMethod::AwsRole => {
            if req.account_id.is_some() || req.gateway_id.is_some() {
                return Err(ApiError::invalid(
                    "account_id",
                    format!("An AWS key {NO_SCOPE}"),
                ));
            }
            if req.endpoint.is_some() {
                return Err(ApiError::invalid(
                    "endpoint",
                    format!("An AWS key {NO_ENDPOINT}"),
                ));
            }
            let region = aws_region(&provider, req.location.as_deref())?;
            let (method, secret, label, last4) =
                aws_secret(&state, &ctx, req.auth_method, &req.secret)?;
            add(
                &state,
                &ctx,
                org,
                Added {
                    id: CredentialId::new(),
                    provider: provider.id(),
                    name: &name,
                    make_default: req.make_default,
                    secret: &secret,
                    auth: Auth::aws(method, &last4, &label, region),
                },
            )
            .await?
        }
        KeyMethod::AzureServicePrincipal => {
            if provider
                .built_in()
                .is_none_or(|p| p.id != kaeso_core::azure::AZURE)
            {
                return Err(ApiError::invalid(
                    "auth_method",
                    format!(
                        "{} takes no Microsoft Entra ID service principal; add an API key.",
                        provider.name()
                    ),
                ));
            }
            region(&provider, req.location.as_deref(), None)?;
            scope(
                &provider,
                req.account_id.as_deref(),
                req.gateway_id.as_deref(),
                None,
            )?;
            let endpoint = endpoint(&provider, req.endpoint.as_deref(), None)?;
            let principal = service_principal(&req.secret)?;
            let (sealed, last4) = (principal.sealed_form(), principal.last4());
            add(
                &state,
                &ctx,
                org,
                Added {
                    id: CredentialId::new(),
                    provider: provider.id(),
                    name: &name,
                    make_default: req.make_default,
                    secret: &sealed,
                    auth: Auth::principal(&last4, principal.tenant_id(), endpoint.as_deref()),
                },
            )
            .await?
        }
    };
    Ok((StatusCode::CREATED, Json(view)))
}

// The region an AWS key calls: Amazon Bedrock's alone take AWS keys.
fn aws_region(provider: &ProviderRef, wanted: Option<&str>) -> ApiResult<&'static str> {
    if provider
        .built_in()
        .is_none_or(|p| p.id != crate::platform::providers::AWS_SIGNED)
    {
        return Err(ApiError::invalid(
            "auth_method",
            format!("{} takes no AWS key; add an API key.", provider.name()),
        ));
    }
    region(provider, wanted, None)?.ok_or_else(|| {
        ApiError::invalid(
            "location",
            "Amazon Bedrock keys call one region; give it as `location`.",
        )
    })
}

// The sealed form of an AWS key's secret, with what it signs in as and the last four characters
// it shows.
fn aws_secret(
    state: &AppState,
    ctx: &Ctx,
    method: KeyMethod,
    secret: &str,
) -> ApiResult<(AuthMethod, String, String, String)> {
    use crate::services::aws_auth::{AccessKey, Problem, Role};
    let problem = |p: Problem| {
        let message = match p {
            Problem::NotJson => "Give the AWS key as a JSON object.".to_owned(),
            Problem::Missing(field) => format!("The AWS key has no `{field}`."),
            Problem::Malformed(field) => format!("The AWS key's `{field}` isn't valid."),
        };
        ApiError::invalid("secret", message)
    };
    if method == KeyMethod::AwsAccessKey {
        let key = AccessKey::parse(secret.trim()).map_err(problem)?;
        let last4 = key.last4();
        let label = key.access_key_id.clone();
        return Ok((
            AuthMethod::AwsAccessKey,
            secret.trim().to_owned(),
            label,
            last4,
        ));
    }
    if !state.config.aws.ambient_credentials {
        return Err(ApiError::invalid(
            "auth_method",
            "This install doesn't let keys sign in as the gateway's AWS identity.",
        ));
    }
    if !ctx.session().is_ok_and(|s| s.is_instance_admin) {
        return Err(ApiError::PermissionDenied(
            "Only instance admins can add a key that signs in as the gateway's AWS identity."
                .into(),
        ));
    }
    let role = Role::parse(secret).map_err(problem)?;
    let label = role.label();
    let sealed = serde_json::json!({ "role_arn": role.role_arn, "external_id": role.external_id })
        .to_string();
    let last4 = label
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    Ok((AuthMethod::AwsRole, sealed, label, last4))
}

// A Microsoft Entra ID service principal as JSON: `tenant_id`, `client_id`, `client_secret` and
// an optional `scope`.
fn service_principal(secret: &str) -> ApiResult<kaeso_core::azure::ServicePrincipal> {
    use kaeso_core::azure::{Problem, ServicePrincipal};
    ServicePrincipal::parse(secret.trim()).map_err(|p| {
        let message = match p {
            Problem::NotJson => "Give the service principal as a JSON object.".to_owned(),
            Problem::Missing(field) => format!("The service principal has no `{field}`."),
            Problem::Malformed(field) => format!("The service principal's `{field}` isn't valid."),
        };
        ApiError::invalid("secret", message)
    })
}

fn service_account_sign_in(provider: &ProviderRef) -> ApiResult<ServiceAccountSignIn> {
    provider
        .built_in()
        .and_then(|p| p.service_account)
        .ok_or_else(|| {
            ApiError::invalid(
                "auth_method",
                format!(
                    "{} takes no service account key; add an API key.",
                    provider.name()
                ),
            )
        })
}

pub(super) fn service_account_key(secret: &str) -> ApiResult<ServiceAccountKey> {
    let key = ServiceAccountKey::parse(secret).map_err(|p| {
        let message = match p {
            KeyProblem::NotJson => "Paste the service account's whole JSON key file.".to_owned(),
            KeyProblem::TooLong => {
                "The JSON key is longer than 16 KiB; paste the file Google Cloud made.".to_owned()
            }
            KeyProblem::NotServiceAccount => {
                "The JSON key isn't a service account key; its `type` must be `service_account`."
                    .to_owned()
            }
            KeyProblem::Missing(field) => {
                format!("The JSON key has no `{field}`; download a new key from Google Cloud.")
            }
            KeyProblem::Malformed(field) => {
                format!(
                    "The JSON key's `{field}` isn't valid; download a new key from Google Cloud."
                )
            }
            KeyProblem::TokenUri => {
                "The JSON key's `token_uri` must be `https://oauth2.googleapis.com/token`."
                    .to_owned()
            }
            KeyProblem::Universe => {
                "The JSON key belongs to another Google Cloud universe, which Kaeso can't call."
                    .to_owned()
            }
        };
        ApiError::invalid("secret", message)
    })?;
    kaeso_crypto::RsaSigner::from_pkcs8_pem(key.private_key_pem()).map_err(|_| {
        ApiError::invalid(
            "secret",
            "The JSON key's `private_key` isn't an RSA key; download a new key from Google Cloud.",
        )
    })?;
    Ok(key)
}

pub(super) fn location(
    sign_in: ServiceAccountSignIn,
    wanted: Option<&str>,
) -> ApiResult<&'static str> {
    let wanted = wanted.map(str::trim).unwrap_or(sign_in.default_location);
    sign_in
        .locations
        .iter()
        .copied()
        .find(|l| *l == wanted)
        .ok_or_else(|| {
            ApiError::invalid(
                "location",
                "Kaeso doesn't call that location for this provider; choose one from the list.",
            )
        })
}

const NO_LOCATION: &str = "This key calls no location; leave `location` out.";

/// The region an API key calls, or a replaced or edited one starting from `before`: one of the
/// provider's regions and required for a regional provider, refused for every other provider.
pub(super) fn region(
    provider: &ProviderRef,
    wanted: Option<&str>,
    before: Option<&str>,
) -> ApiResult<Option<&'static str>> {
    let Some(regional) = provider.built_in().and_then(|p| p.regional) else {
        if wanted.is_some() {
            return Err(ApiError::invalid("location", NO_LOCATION));
        }
        return Ok(None);
    };
    let Some(wanted) = wanted.map(str::trim).or(before) else {
        return Err(ApiError::invalid(
            "location",
            format!(
                "{} keys call one region; give it as `location`.",
                provider.name()
            ),
        ));
    };
    regional
        .regions
        .iter()
        .copied()
        .find(|r| *r == wanted)
        .map(Some)
        .ok_or_else(|| {
            ApiError::invalid(
                "location",
                "Kaeso doesn't call that region for this provider; choose one from the list.",
            )
        })
}

pub(super) struct Auth<'a> {
    pub method: AuthMethod,
    pub last4: &'a str,
    pub expires_at: Option<OffsetDateTime>,
    pub account: Option<&'a str>,
    pub project: Option<&'a str>,
    pub location: Option<&'a str>,
    pub scope: Option<&'a Scope>,
    pub endpoint: Option<&'a str>,
}

impl<'a> Auth<'a> {
    fn key(last4: &'a str) -> Auth<'a> {
        Auth {
            method: AuthMethod::ApiKey,
            last4,
            expires_at: None,
            account: None,
            project: None,
            location: None,
            scope: None,
            endpoint: None,
        }
    }

    fn at(mut self, endpoint: Option<&'a str>) -> Auth<'a> {
        self.endpoint = endpoint;
        self
    }

    fn scoped(mut self, scope: Option<&'a Scope>) -> Auth<'a> {
        self.scope = scope;
        self
    }

    fn in_region(mut self, region: Option<&'a str>) -> Auth<'a> {
        self.location = region;
        self
    }

    fn aws(method: AuthMethod, last4: &'a str, label: &'a str, region: &'a str) -> Auth<'a> {
        Auth {
            method,
            last4,
            expires_at: None,
            account: Some(label),
            project: None,
            location: Some(region),
            scope: None,
            endpoint: None,
        }
    }

    fn principal(last4: &'a str, tenant: &'a str, endpoint: Option<&'a str>) -> Auth<'a> {
        Auth {
            method: AuthMethod::AzureServicePrincipal,
            last4,
            expires_at: None,
            account: Some(tenant),
            project: None,
            location: None,
            scope: None,
            endpoint,
        }
    }

    fn service_account(key: &'a ServiceAccountKey, last4: &'a str, location: &'a str) -> Auth<'a> {
        Auth {
            method: AuthMethod::GoogleServiceAccount,
            last4,
            expires_at: None,
            account: Some(key.client_email()),
            project: Some(key.project_id()),
            location: Some(location),
            scope: None,
            endpoint: None,
        }
    }
}

/// The account, and optionally the gateway, a key of a provider whose API path names the
/// account calls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Scope {
    pub account_id: String,
    pub gateway_id: Option<String>,
}

const NO_SCOPE: &str = "takes no account or gateway; leave `account_id` and `gateway_id` out.";

/// The scope a new key, or a replaced or edited one starting from `before`, calls: required for a
/// provider whose API names the account, refused for every other provider. An empty gateway goes
/// back to the account's default gateway.
pub(super) fn scope(
    provider: &ProviderRef,
    account_id: Option<&str>,
    gateway_id: Option<&str>,
    before: Option<&Scope>,
) -> ApiResult<Option<Scope>> {
    let Some(_) = provider.built_in().and_then(|p| p.account_scope) else {
        if account_id.is_some() || gateway_id.is_some() {
            let field = if account_id.is_some() {
                "account_id"
            } else {
                "gateway_id"
            };
            return Err(ApiError::invalid(
                field,
                format!("{} {NO_SCOPE}", provider.name()),
            ));
        }
        return Ok(None);
    };
    let account_id = match account_id.map(|a| a.trim().to_ascii_lowercase()) {
        Some(a) if AccountScope::is_account_id(&a) => a,
        Some(_) => {
            return Err(ApiError::invalid(
                "account_id",
                "The account id is 32 hexadecimal characters, as the dashboard shows it.",
            ));
        }
        None => match before {
            Some(b) => b.account_id.clone(),
            None => {
                return Err(ApiError::invalid(
                    "account_id",
                    format!(
                        "{} calls an account; give its `account_id`.",
                        provider.name()
                    ),
                ));
            }
        },
    };
    let gateway_id = match gateway_id.map(str::trim) {
        Some("") => None,
        Some(g) if AccountScope::is_gateway_id(g) => Some(g.to_owned()),
        Some(_) => {
            return Err(ApiError::invalid(
                "gateway_id",
                "The gateway id is 1 to 64 letters, digits, hyphens and underscores.",
            ));
        }
        None => before.and_then(|b| b.gateway_id.clone()),
    };
    Ok(Some(Scope {
        account_id,
        gateway_id,
    }))
}

const NO_ENDPOINT: &str = "takes no endpoint; leave `endpoint` out.";

/// The endpoint a new key, or a replaced or edited one starting from `before`, calls: required
/// for a provider whose keys each belong to a resource, refused for every other provider.
pub(super) fn endpoint(
    provider: &ProviderRef,
    wanted: Option<&str>,
    before: Option<&str>,
) -> ApiResult<Option<String>> {
    let Some(rule) = provider.built_in().and_then(|p| p.key_endpoint) else {
        if wanted.is_some() {
            return Err(ApiError::invalid(
                "endpoint",
                format!("{} {NO_ENDPOINT}", provider.name()),
            ));
        }
        return Ok(None);
    };
    let Some(wanted) = wanted else {
        return match before {
            Some(b) => Ok(Some(b.to_owned())),
            None => Err(ApiError::invalid(
                "endpoint",
                format!(
                    "{} keys belong to a resource; give its `endpoint`.",
                    provider.name()
                ),
            )),
        };
    };
    rule.parse(wanted).map(Some).map_err(|problem| {
        let message = match problem {
            EndpointProblem::NotUrl
            | EndpointProblem::NotHttps
            | EndpointProblem::UserInfo
            | EndpointProblem::Query => {
                "The endpoint must be an https URL without a user name, query or fragment."
                    .to_owned()
            }
            EndpointProblem::Host => format!(
                "The endpoint must be a resource's address, such as `{}`.",
                rule.example
            ),
            EndpointProblem::Path => {
                "The endpoint has a path Kaeso doesn't call; give the resource's address only."
                    .to_owned()
            }
        };
        ApiError::invalid("endpoint", message)
    })
}

impl CredentialView {
    fn scope(&self) -> Option<Scope> {
        self.account_id.clone().map(|account_id| Scope {
            account_id,
            gateway_id: self.gateway_id.clone(),
        })
    }
}

pub(super) struct Added<'a> {
    pub id: CredentialId,
    pub provider: &'a str,
    pub name: &'a str,
    pub make_default: bool,
    pub secret: &'a str,
    pub auth: Auth<'a>,
}

pub(super) async fn add(
    state: &AppState,
    ctx: &Ctx,
    org: Uuid,
    a: Added<'_>,
) -> ApiResult<CredentialView> {
    let sealed =
        service::seal(state, a.id, a.secret).map_err(|e| ApiError::internal(e.to_string()))?;
    let (kind, by) = creator_of(ctx);
    let mut tx = state.pg.begin().await?;
    credentials::lock_provider(&mut tx, org, a.provider).await?;
    credentials::insert(
        &mut *tx,
        &NewCredential {
            id: a.id.uuid(),
            org_id: org,
            provider: a.provider,
            name: a.name,
            ciphertext: &sealed.ciphertext,
            nonce: &sealed.nonce,
            wrapped_key: &sealed.wrapped_key,
            key_id: &sealed.key_id,
            last4: a.auth.last4,
            created_by_kind: kind,
            created_by_id: by,
            auth_method: a.auth.method.as_str(),
            expires_at: a.auth.expires_at,
            account_label: a.auth.account,
            project: a.auth.project,
            location: a.auth.location,
            account_id: a.auth.scope.map(|s| s.account_id.as_str()),
            gateway_id: a.auth.scope.and_then(|s| s.gateway_id.as_deref()),
            endpoint: a.auth.endpoint,
        },
    )
    .await?;
    if a.make_default || !credentials::has_default(&mut *tx, org, a.provider).await? {
        credentials::set_default(&mut tx, org, a.provider, a.id.uuid()).await?;
    }
    let view = view(&mut tx, org, a.id.uuid()).await?;
    ctx.audit(Some(ctx.org()?.id()), Action::CredentialCreate)
        .target("credential", a.id)
        .after(&view)
        .write(&mut tx)
        .await?;
    let projects = reset_availability(&mut tx, org, a.provider).await?;
    tx.commit().await?;
    forget(state, org, projects).await;
    Ok(view)
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/credentials",
    summary = "The org's provider keys (metadata only), by provider, each provider's\n\
    default first.",
    tag = "orgs",
    params(("org" = OrgId, Path)),
    responses((status = 200, body = List<CredentialView>))
)]
pub async fn list(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_org): Path<String>,
) -> ApiResult<Json<List<CredentialView>>> {
    let org = ctx.org()?.org.id;
    let rows = credentials::list(&state.pg, org).await?;
    let assigned = credentials::assignments(&state.pg, org, None).await?;
    Ok(Json(List::complete(
        rows.iter()
            .map(|r| CredentialView::new(r, &assigned))
            .collect(),
    )))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/credentials/{credential}",
    summary = "One provider key of the org (metadata only).",
    tag = "orgs",
    params(("org" = OrgId, Path), ("credential" = CredentialId, Path)),
    responses((status = 200, body = CredentialView))
)]
pub async fn get(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, id)): Path<(String, String)>,
) -> ApiResult<Json<CredentialView>> {
    let org = ctx.org()?.org.id;
    let mut db = state.pg.acquire().await?;
    Ok(Json(view(&mut db, org, parse_id(&id)?).await?))
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/credentials/{credential}/replace",
    summary = "Replaces a key's secret (and optionally its name). Requests use the new\n\
    one within seconds.",
    description = "An account isn't replaced with a secret: sign in again with\n\
    `POST /orgs/{org}/credentials/{credential}/oauth`.",
    tag = "orgs",
    params(("org" = OrgId, Path), ("credential" = CredentialId, Path)),
    request_body = CredentialReplace,
    responses((status = 200, body = CredentialView))
)]
pub async fn replace(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, id)): Path<(String, String)>,
    Body(req): Body<CredentialReplace>,
) -> ApiResult<Json<CredentialView>> {
    let org = ctx.org()?.org.id;
    let id = parse_id(&id)?;
    let mut tx = state.pg.begin().await?;
    let before = view(&mut tx, org, id).await?;
    if before.method().is_account() {
        return Err(ApiError::bad_request(REPLACE_ACCOUNT));
    }
    let name = match &req.name {
        Some(n) => validate_name(n)?,
        None => before.name.clone(),
    };
    if before.method().is_aws() {
        if req.account_id.is_some() || req.gateway_id.is_some() {
            return Err(ApiError::invalid(
                "account_id",
                format!("An AWS key {NO_SCOPE}"),
            ));
        }
        if req.endpoint.is_some() {
            return Err(ApiError::invalid(
                "endpoint",
                format!("An AWS key {NO_ENDPOINT}"),
            ));
        }
        let provider = provider_in_org(&state, &mut *tx, org, &before.provider).await?;
        let region = region(
            &provider,
            req.location.as_deref(),
            before.location.as_deref(),
        )?
        .unwrap_or_default();
        let kind = if before.method() == AuthMethod::AwsAccessKey {
            KeyMethod::AwsAccessKey
        } else {
            KeyMethod::AwsRole
        };
        let (method, secret, label, last4) = aws_secret(&state, &ctx, kind, &req.secret)?;
        let auth = Auth::aws(method, &last4, &label, region);
        let after = rewrite(&state, &ctx, tx, &before, &name, &secret, auth).await?;
        return Ok(Json(after));
    }
    if before.method() == AuthMethod::GoogleServiceAccount {
        if req.endpoint.is_some() {
            return Err(ApiError::invalid(
                "endpoint",
                format!("A service account key {NO_ENDPOINT}"),
            ));
        }
        let provider = provider_in_org(&state, &mut *tx, org, &before.provider).await?;
        let sign_in = service_account_sign_in(&provider)?;
        let key = service_account_key(&req.secret)?;
        let location = location(
            sign_in,
            req.location.as_deref().or(before.location.as_deref()),
        )?;
        let last4 = key.last4();
        let auth = Auth::service_account(&key, &last4, location);
        let after = rewrite(&state, &ctx, tx, &before, &name, req.secret.trim(), auth).await?;
        return Ok(Json(after));
    }
    let provider = provider_in_org(&state, &mut *tx, org, &before.provider).await?;
    if before.method() == AuthMethod::AzureServicePrincipal {
        region(&provider, req.location.as_deref(), None)?;
        scope(
            &provider,
            req.account_id.as_deref(),
            req.gateway_id.as_deref(),
            None,
        )?;
        let endpoint = endpoint(
            &provider,
            req.endpoint.as_deref(),
            before.endpoint.as_deref(),
        )?;
        let principal = service_principal(&req.secret)?;
        let (sealed, last4) = (principal.sealed_form(), principal.last4());
        let auth = Auth::principal(&last4, principal.tenant_id(), endpoint.as_deref());
        let after = rewrite(&state, &ctx, tx, &before, &name, &sealed, auth).await?;
        return Ok(Json(after));
    }
    let region = region(
        &provider,
        req.location.as_deref(),
        before.location.as_deref(),
    )?;
    let scope = scope(
        &provider,
        req.account_id.as_deref(),
        req.gateway_id.as_deref(),
        before.scope().as_ref(),
    )?;
    let endpoint = endpoint(
        &provider,
        req.endpoint.as_deref(),
        before.endpoint.as_deref(),
    )?;
    let (secret, last4) = validate_secret(&req.secret)?;
    let auth = Auth::key(&last4)
        .scoped(scope.as_ref())
        .in_region(region)
        .at(endpoint.as_deref());
    let after = rewrite(&state, &ctx, tx, &before, &name, secret, auth).await?;
    Ok(Json(after))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(description = "What the provider said about a key.")]
pub enum CredentialCheckResult {
    #[doc = "The provider answered with the key."]
    Ok,
    #[doc = "The provider refused the key; `detail` says why."]
    Refused,
    #[doc = "The provider couldn't be reached; try again later."]
    Unreachable,
    #[doc = "Only a model request can tell: the provider lists no models where the key\n\
        calls it."]
    Unknown,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "A key's check against its provider.")]
pub struct CredentialCheck {
    #[doc = "What the provider said."]
    pub result: CredentialCheckResult,
    #[doc = "With `ok`, how many models the provider lists for the key; `null` when its\n\
        listing names what it offers rather than what the key can call."]
    pub models: Option<usize>,
    #[doc = "With `refused` or `unreachable`, what the provider or the connection to it\n\
        answered, as it came and without any part of the key."]
    pub detail: Option<String>,
}

impl CredentialCheck {
    fn of(result: CredentialCheckResult, detail: Option<String>) -> Self {
        CredentialCheck {
            result,
            models: None,
            detail,
        }
    }
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/credentials/{credential}/check",
    summary = "Asks the provider whether it takes a key, without a model request.",
    description = "Kaeso reads the provider's model listing with the key, or what stands in\n\
    for one. Nothing is billed and no model's availability is recorded. A provider that\n\
    lists no models where the key calls it answers `unknown`: only a model request can\n\
    tell.",
    tag = "orgs",
    params(("org" = OrgId, Path), ("credential" = CredentialId, Path)),
    responses((status = 200, body = CredentialCheck))
)]
pub async fn check(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, id)): Path<(String, String)>,
) -> ApiResult<Json<CredentialCheck>> {
    use crate::services::availability::{self, KeyCheck};
    use service::ResolveError;
    let org = ctx.org()?.org.id;
    let id = parse_id(&id)?;
    let before = {
        let mut db = state.pg.acquire().await?;
        view(&mut db, org, id).await?
    };
    let provider = provider_in_org(&state, &state.pg, org, &before.provider).await?;
    let resolved = match service::by_id(
        &state,
        OrgId::from_uuid(org),
        CredentialId::from_uuid(id),
        provider.id(),
    )
    .await
    {
        Ok(Some(r)) => r,
        Ok(None) => return Err(ApiError::not_found("credential")),
        Err(e @ (ResolveError::SignedOut { .. } | ResolveError::NoApiAccess { .. })) => {
            return Ok(Json(CredentialCheck::of(
                CredentialCheckResult::Refused,
                Some(e.to_string()),
            )));
        }
        Err(e @ ResolveError::Unrenewed { .. }) => {
            return Ok(Json(CredentialCheck::of(
                CredentialCheckResult::Unreachable,
                Some(e.to_string()),
            )));
        }
        Err(ResolveError::Store(e)) => return Err(e.into()),
        Err(e) => return Err(ApiError::internal(e)),
    };
    let checked = availability::check_key(&state, &resolved, &provider).await;
    match &checked {
        KeyCheck::Works(_) => service::tested(&state, &resolved, true).await?,
        KeyCheck::Refused(e) if e.kind == kaeso_kpp::ErrorKind::Authentication => {
            service::tested(&state, &resolved, false).await?;
        }
        _ => {}
    }
    Ok(Json(match checked {
        KeyCheck::Works(models) => CredentialCheck {
            result: CredentialCheckResult::Ok,
            models,
            detail: None,
        },
        KeyCheck::Refused(e) => {
            CredentialCheck::of(CredentialCheckResult::Refused, Some(e.message))
        }
        KeyCheck::Unreached(e) => {
            CredentialCheck::of(CredentialCheckResult::Unreachable, Some(e.message))
        }
        KeyCheck::Unknown => CredentialCheck::of(CredentialCheckResult::Unknown, None),
    }))
}

const REPLACE_ACCOUNT: &str =
    "This key signs in with an account; sign in again instead of replacing it.";

pub(super) async fn rewrite(
    state: &AppState,
    ctx: &Ctx,
    mut tx: sqlx::Transaction<'_, sqlx::Postgres>,
    before: &CredentialView,
    name: &str,
    secret: &str,
    auth: Auth<'_>,
) -> ApiResult<CredentialView> {
    let org = ctx.org()?.org.id;
    let id = before.id.uuid();
    let sealed =
        service::seal(state, before.id, secret).map_err(|e| ApiError::internal(e.to_string()))?;
    let (kind, by) = creator_of(ctx);
    credentials::lock_provider(&mut tx, org, &before.provider).await?;
    let done = credentials::replace(
        &mut *tx,
        &NewCredential {
            id,
            org_id: org,
            provider: &before.provider,
            name,
            ciphertext: &sealed.ciphertext,
            nonce: &sealed.nonce,
            wrapped_key: &sealed.wrapped_key,
            key_id: &sealed.key_id,
            last4: auth.last4,
            created_by_kind: kind,
            created_by_id: by,
            auth_method: auth.method.as_str(),
            expires_at: auth.expires_at,
            account_label: auth.account,
            project: auth.project,
            location: auth.location,
            account_id: auth.scope.map(|s| s.account_id.as_str()),
            gateway_id: auth.scope.and_then(|s| s.gateway_id.as_deref()),
            endpoint: auth.endpoint,
        },
    )
    .await?;
    if !done {
        return Err(ApiError::not_found("credential"));
    }
    let after = view(&mut tx, org, id).await?;
    ctx.audit(Some(ctx.org()?.id()), Action::CredentialReplace)
        .target("credential", before.id)
        .before(before)
        .after(&after)
        .write(&mut tx)
        .await?;
    let projects = reset_availability(&mut tx, org, &before.provider).await?;
    tx.commit().await?;
    forget(state, org, projects).await;
    Ok(after)
}

#[utoipa::path(
    patch,
    path = "/orgs/{org}/credentials/{credential}",
    summary = "Renames a provider key, and moves a service account key to another location, a\n\
    key that calls a region to another region, a key that calls an account to another account\n\
    or gateway, or a key that belongs to a resource to another endpoint.",
    tag = "orgs",
    params(("org" = OrgId, Path), ("credential" = CredentialId, Path)),
    request_body = CredentialRename,
    responses((status = 200, body = CredentialView))
)]
pub async fn rename(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, id)): Path<(String, String)>,
    Body(req): Body<CredentialRename>,
) -> ApiResult<Json<CredentialView>> {
    let org = ctx.org()?.org.id;
    let id = parse_id(&id)?;
    let name = validate_name(&req.name)?;
    let mut tx = state.pg.begin().await?;
    let before = view(&mut tx, org, id).await?;
    if !credentials::rename(&mut *tx, org, id, &name).await? {
        return Err(ApiError::not_found("credential"));
    }
    let moved = match req.location.as_deref() {
        Some(wanted) if before.method() == AuthMethod::GoogleServiceAccount => {
            let provider = provider_in_org(&state, &mut *tx, org, &before.provider).await?;
            let location = location(service_account_sign_in(&provider)?, Some(wanted))?;
            Some(location).filter(|l| before.location.as_deref() != Some(*l))
        }
        Some(wanted) if before.method() == AuthMethod::ApiKey || before.method().is_aws() => {
            let provider = provider_in_org(&state, &mut *tx, org, &before.provider).await?;
            region(&provider, Some(wanted), None)?
                .filter(|r| before.location.as_deref() != Some(*r))
        }
        Some(_) => return Err(ApiError::invalid("location", NO_LOCATION)),
        None => None,
    };
    if let Some(location) = moved {
        credentials::set_location(&mut *tx, org, id, location).await?;
    }
    let rescoped = if req.account_id.is_some() || req.gateway_id.is_some() {
        let provider = provider_in_org(&state, &mut *tx, org, &before.provider).await?;
        let wanted = scope(
            &provider,
            req.account_id.as_deref(),
            req.gateway_id.as_deref(),
            before.scope().as_ref(),
        )?;
        wanted.filter(|w| before.scope().as_ref() != Some(w))
    } else {
        None
    };
    if let Some(s) = &rescoped {
        credentials::set_scope(&mut *tx, org, id, &s.account_id, s.gateway_id.as_deref()).await?;
    }
    let readdressed = match req.endpoint.as_deref() {
        Some(wanted) => {
            let provider = provider_in_org(&state, &mut *tx, org, &before.provider).await?;
            endpoint(&provider, Some(wanted), before.endpoint.as_deref())?
                .filter(|e| before.endpoint.as_deref() != Some(e.as_str()))
        }
        None => None,
    };
    if let Some(e) = &readdressed {
        credentials::set_endpoint(&mut *tx, org, id, e).await?;
    }
    let moved = moved.is_some() || rescoped.is_some() || readdressed.is_some();
    let after = view(&mut tx, org, id).await?;
    ctx.audit(Some(ctx.org()?.id()), Action::CredentialRename)
        .target("credential", before.id)
        .before(&before)
        .after(&after)
        .write(&mut tx)
        .await?;
    let projects = if moved {
        reset_availability(&mut tx, org, &before.provider).await?
    } else {
        Vec::new()
    };
    tx.commit().await?;
    if moved {
        forget(&state, org, projects).await;
    }
    Ok(Json(after))
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/credentials/{credential}/default",
    summary = "Makes a key the default for its provider: every project without an\n\
    assigned key for the provider uses it from now on.",
    tag = "orgs",
    params(("org" = OrgId, Path), ("credential" = CredentialId, Path)),
    responses((status = 200, body = CredentialView))
)]
pub async fn make_default(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, id)): Path<(String, String)>,
) -> ApiResult<Json<CredentialView>> {
    let org = ctx.org()?.org.id;
    let id = parse_id(&id)?;
    let mut tx = state.pg.begin().await?;
    let before = view(&mut tx, org, id).await?;
    if before.is_default {
        return Ok(Json(before));
    }
    credentials::lock_provider(&mut tx, org, &before.provider).await?;
    if !credentials::set_default(&mut tx, org, &before.provider, id).await? {
        return Err(ApiError::not_found("credential"));
    }
    let after = view(&mut tx, org, id).await?;
    ctx.audit(Some(ctx.org()?.id()), Action::CredentialDefault)
        .target("credential", before.id)
        .before(&before)
        .after(&after)
        .write(&mut tx)
        .await?;
    let projects = reset_availability(&mut tx, org, &before.provider).await?;
    tx.commit().await?;
    forget(&state, org, projects).await;
    Ok(Json(after))
}

#[utoipa::path(
    put,
    path = "/orgs/{org}/credentials/{credential}/projects",
    summary = "Sets the projects that draw from a key for its provider instead of the\n\
    default, with the key's priority and weight in each project's pool.",
    tag = "orgs",
    params(("org" = OrgId, Path), ("credential" = CredentialId, Path)),
    request_body = CredentialAssign,
    responses((status = 200, body = CredentialView))
)]
pub async fn assign(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, id)): Path<(String, String)>,
    Body(req): Body<CredentialAssign>,
) -> ApiResult<Json<CredentialView>> {
    let org = ctx.org()?.org.id;
    let id = parse_id(&id)?;
    let wanted: BTreeSet<Uuid> = req.projects.iter().map(|p| p.uuid()).collect();
    let mut tx = state.pg.begin().await?;
    let before = view(&mut tx, org, id).await?;
    let current: BTreeSet<Uuid> = before.projects.iter().map(|p| p.id.uuid()).collect();
    let added: Vec<Uuid> = wanted.difference(&current).copied().collect();
    let active: BTreeSet<Uuid> = credentials::active_projects(&mut *tx, org, &added)
        .await?
        .into_iter()
        .collect();
    if let Some(missing) = added.iter().find(|p| !active.contains(p)) {
        return Err(ApiError::invalid(
            "projects",
            format!(
                "`{}` is not an active project of this organization.",
                ProjectId::from_uuid(*missing)
            ),
        ));
    }
    for (param, given) in [("priorities", &req.priorities), ("weights", &req.weights)] {
        if let Some(project) = given.keys().find(|p| !wanted.contains(&p.uuid())) {
            return Err(ApiError::invalid(
                param,
                format!("`{project}` is not one of the key's `projects`."),
            ));
        }
    }
    if req.priorities.values().any(|p| !(1..=100).contains(p)) {
        return Err(ApiError::invalid("priorities", "A priority is 1 to 100."));
    }
    if req.weights.values().any(|w| !(1..=100).contains(w)) {
        return Err(ApiError::invalid("weights", "A weight is 1 to 100."));
    }
    credentials::lock_provider(&mut tx, org, &before.provider).await?;
    let held = credentials::assignments(&mut *tx, org, Some(id)).await?;
    let projects: Vec<credentials::Assignment> = wanted
        .into_iter()
        .map(|p| {
            let project = ProjectId::from_uuid(p);
            let kept = held.iter().find(|a| a.project_id == p);
            let given = req.priorities.get(&project).copied().map(i16::from);
            credentials::Assignment {
                project_id: p,
                priority: given.or(kept.map(|a| a.priority)).unwrap_or(1),
                weight: i16::from(req.weights.get(&project).copied().unwrap_or(1)),
            }
        })
        .collect();
    credentials::set_assignments(&mut tx, org, &before.provider, id, &projects).await?;
    let after = view(&mut tx, org, id).await?;
    ctx.audit(Some(ctx.org()?.id()), Action::CredentialAssign)
        .target("credential", before.id)
        .before(&before)
        .after(&after)
        .write(&mut tx)
        .await?;
    let projects = reset_availability(&mut tx, org, &before.provider).await?;
    tx.commit().await?;
    forget(&state, org, projects).await;
    Ok(Json(after))
}

#[utoipa::path(
    delete,
    path = "/orgs/{org}/credentials/{credential}",
    summary = "Deletes a provider key. Its projects use the default again; when it was\n\
    the default, the most recently added remaining key of its provider\n\
    becomes the default, and without one, projects can no longer call that\n\
    provider's models.",
    description = "For an account, Kaeso also asks the provider to end the account's\n\
    session once the key is deleted. The key is deleted even when the\n\
    provider can't be reached.",
    tag = "orgs",
    params(("org" = OrgId, Path), ("credential" = CredentialId, Path)),
    responses((status = 204))
)]
pub async fn delete(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_org, id)): Path<(String, String)>,
) -> ApiResult<StatusCode> {
    let org = ctx.org()?.org.id;
    let id = parse_id(&id)?;
    let mut tx = state.pg.begin().await?;
    let before = view(&mut tx, org, id).await?;
    credentials::lock_provider(&mut tx, org, &before.provider).await?;
    credentials::lock_refresh(&mut tx, id).await?;
    let revocable = super::credential_accounts::revocable(&state, &mut tx, org, &before).await;
    if !credentials::delete(&mut *tx, org, id).await? {
        return Err(ApiError::not_found("credential"));
    }
    ctx.audit(Some(ctx.org()?.id()), Action::CredentialDelete)
        .target("credential", before.id)
        .before(&before)
        .write(&mut tx)
        .await?;
    if before.is_default
        && let Some(promoted) = credentials::promote_newest(&mut *tx, org, &before.provider).await?
    {
        let after = view(&mut tx, org, promoted).await?;
        let was = CredentialView {
            is_default: false,
            ..after.clone()
        };
        ctx.audit(Some(ctx.org()?.id()), Action::CredentialDefault)
            .target("credential", after.id)
            .before(&was)
            .after(&after)
            .write(&mut tx)
            .await?;
    }
    let projects = reset_availability(&mut tx, org, &before.provider).await?;
    tx.commit().await?;
    forget(&state, org, projects).await;
    if let Some(revocable) = revocable {
        revocable.revoke().await;
    }
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_checked_and_trimmed() {
        let (s, last4) =
            validate_secret("  sk-test-0123456789abcd \n").unwrap_or_else(|_| ("", String::new()));
        assert_eq!(s, "sk-test-0123456789abcd");
        assert_eq!(last4, "abcd");
        assert!(validate_secret("short").is_err());
        assert!(validate_secret("sk-test 0123456789").is_err());
        assert!(validate_secret(&"x".repeat(4097)).is_err());
    }
}
