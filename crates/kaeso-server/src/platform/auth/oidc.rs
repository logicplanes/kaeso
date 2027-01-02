use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use kaeso_core::id::{OrgId, SessionId, UserId};
use kaeso_core::secret;
use kaeso_crypto::{ExposeSecret, Sealed, random_token};
use kaeso_store::pg::sessions as sessions_store;
use kaeso_store::pg::tokens::{self, NewToken, TokenKind};
use kaeso_store::pg::{invites, members, oidc, orgs, sso_identities, users};
use serde::{Deserialize, Serialize};
use time::Duration;
use utoipa::{IntoParams, ToSchema};

use super::{next, throttle_ip};
use crate::auth::oidc::Provider;
use crate::auth::sessions::{self, ABSOLUTE_LIFETIME, Method, RECENT_SIGN_IN, SignIn};
use crate::auth::throttle::TOKENS_PER_IP;
use crate::platform::access::Ctx;
use crate::platform::audit::Action;
use crate::platform::cookies;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::json::Body;
use crate::platform::params::{Path, Query};
use crate::services::invites as invite_service;
use crate::state::AppState;

pub(super) const FLOW_LIFETIME: Duration = Duration::minutes(10);
// A provider writes its times in whole seconds, and its servers may differ by a moment.
const SLACK: Duration = Duration::seconds(5);
const CLOCK_SKEW: Duration = Duration::minutes(1);
const LINKED_PAGE: &str = "settings/account/security";
const BINDING_COOKIE: &str = "__Host-kaeso_oidc";
const DEV_BINDING_COOKIE: &str = "kaeso_oidc";
const SAML_BINDING_COOKIE: &str = "__Host-kaeso_saml";
const DEV_SAML_BINDING_COOKIE: &str = "kaeso_saml";

const FRAGMENT: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

pub fn secret_aad(org: OrgId) -> Vec<u8> {
    format!("oidc:{org}").into_bytes()
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "Which org to sign in to, and where to go afterwards.")]
pub struct StartRequest {
    #[doc = "The org, only from a signed-in member of it, such as on the page that\n\
        says the org requires single sign-on; otherwise send `email`."]
    pub org: Option<OrgId>,
    #[doc = "Or the user's email address, whose verified domain names the org."]
    #[schema(example = "ada@acme.example")]
    pub email: Option<String>,
    #[doc = "The console path to open once signed in, starting with one `/`; never\n\
        another site, the Platform API or the model API. Without it, the\n\
        console's start page."]
    #[schema(example = "/settings/account")]
    pub next: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "Where to send the browser.")]
pub struct StartResponse {
    #[doc = "The identity provider's authorization URL."]
    pub authorization_url: String,
}

fn binding_cookie_name(state: &AppState, kind: TokenKind) -> &'static str {
    match (kind, state.config.is_local_development()) {
        (TokenKind::SamlRequest, true) => DEV_SAML_BINDING_COOKIE,
        (TokenKind::SamlRequest, false) => SAML_BINDING_COOKIE,
        (_, true) => DEV_BINDING_COOKIE,
        (_, false) => BINDING_COOKIE,
    }
}

// A SAML answer is a POST from the identity provider's site, which carries no `SameSite=Lax`
// cookie, so that flow's cookie is `SameSite=None`, which browsers take only with `Secure`; they
// accept `Secure` from http://localhost too.
pub(super) fn binding_cookie(
    state: &AppState,
    kind: TokenKind,
    value: &str,
    max_age: i64,
) -> Result<HeaderValue, axum::http::header::InvalidHeaderValue> {
    let attributes = match (kind, state.config.is_local_development()) {
        (TokenKind::SamlRequest, _) => "; Secure; SameSite=None",
        (_, true) => "; SameSite=Lax",
        (_, false) => "; Secure; SameSite=Lax",
    };
    HeaderValue::from_str(&format!(
        "{}={value}; HttpOnly{attributes}; Path=/; Max-Age={max_age}",
        binding_cookie_name(state, kind)
    ))
}

const NO_SSO: &str = "No organization uses SSO for this sign-in; use another way to sign in.";
const ENTER_EMAIL: &str = "Enter your email to sign in with single sign-on.";
const PROVIDER_REFUSED: &str = "The identity provider refused the sign-in.";
const INCOMPLETE: &str = "The identity provider's answer is incomplete.";
const INVALID_EMAIL: &str = "The identity provider sent an invalid email address.";
const NO_ACCESS: &str = "You have no access to this organization yet; ask an admin to invite you.";
const EXPIRED: &str = "The SSO sign-in expired or began in another browser; start again.";
const LINK_REQUIRED: &str =
    "Your account isn't linked to this SSO; sign in another way and link it under Account.";
const LINKED_ELSEWHERE: &str = "This SSO identity is already linked to another Kaeso account.";
const OTHER_ACCOUNT: &str =
    "You signed in at the identity provider as someone else; sign in there as yourself.";
const CANNOT_CONFIRM: &str =
    "The identity provider can't confirm a recent sign-in; use your password or an email link.";
const NOT_ASKED_AGAIN: &str =
    "The identity provider didn't ask you again; sign out there or enter your address in Kaeso.";
const LINK_NEEDS_SIGN_IN: &str =
    "Linking needs a new sign-in at the identity provider; sign out there, then link again.";
const OTHER_ADDRESS: &str =
    "The identity provider answered for another address; sign out there, or enter that one.";
const DEACTIVATED: &str = "This account is deactivated.";
const SIGNED_IN_AS_OTHER: &str =
    "This browser is signed in to another account; sign out first, then sign in again.";
const NO_VERIFIED_DOMAIN: &str =
    "This organization's SSO has no verified email domain yet; ask an admin to verify one.";
const OTHER_DOMAIN: &str = "This organization's SSO only signs in addresses of ";
const ACCEPT_INVITE: &str = "; sign in to accept the invitation.";

const CODES: &[(&str, &str)] = &[
    (NO_SSO, "no_sso"),
    (PROVIDER_REFUSED, "provider_refused"),
    (INCOMPLETE, "incomplete"),
    (INVALID_EMAIL, "invalid_email"),
    (NO_ACCESS, "no_access"),
    (EXPIRED, "expired"),
    (LINK_REQUIRED, "link_required"),
    (LINKED_ELSEWHERE, "linked_elsewhere"),
    (OTHER_ACCOUNT, "other_account"),
    (CANNOT_CONFIRM, "cannot_confirm"),
    (NOT_ASKED_AGAIN, "not_asked_again"),
    (LINK_NEEDS_SIGN_IN, "link_needs_sign_in"),
    (OTHER_ADDRESS, "other_address"),
    (DEACTIVATED, "deactivated"),
    (SIGNED_IN_AS_OTHER, "signed_in_as_other"),
    (NO_VERIFIED_DOMAIN, "no_verified_domain"),
];

pub fn failure_code(e: &ApiError) -> &'static str {
    let message = e.to_string();
    if let Some((_, code)) = CODES.iter().find(|(m, _)| *m == message) {
        return code;
    }
    if message.starts_with(OTHER_DOMAIN) {
        return "domain_not_allowed";
    }
    if message.ends_with(ACCEPT_INVITE) {
        return "accept_invite";
    }
    if let Some(code) = crate::auth::oidc::OidcError::code_of_message(&message) {
        return code;
    }
    match e {
        ApiError::RateLimited { .. } => "throttled",
        ApiError::OrgScheduledForDeletion => "org_scheduled",
        ApiError::InvalidRequest { .. } | ApiError::NotFound(_) => "invalid_link",
        _ => "failed",
    }
}

fn no_sso() -> ApiError {
    ApiError::NotFound(NO_SSO.into())
}

pub(super) struct Begun {
    pub(super) authorization_url: String,
    pub(super) cookie: HeaderValue,
}

#[derive(Default)]
pub(super) struct Back {
    pub(super) next: Option<String>,
    pub(super) to_page: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct Asked {
    /// The address entered on the sign-in page.
    pub(super) address: Option<String>,
    /// Whether the provider was asked to sign the person in again, not to reuse its session.
    pub(super) afresh: bool,
}

#[derive(Clone, Copy)]
enum Purpose {
    SignIn,
    Link(UserId),
    Confirm { user: UserId, session: SessionId },
    OwnRedirect { user: UserId, session: SessionId },
}

pub(crate) struct Linking {
    pub authorization_url: String,
    pub cookie: HeaderValue,
}

pub(crate) async fn begin_link(
    state: &AppState,
    ctx: &Ctx,
    org: OrgId,
    user: UserId,
    next: Option<String>,
) -> ApiResult<Linking> {
    throttle_ip(state, ctx, TOKENS_PER_IP).await?;
    // Whoever the provider names can sign in to this account from now on, so it must be the person
    // here now, not one who left a session open at the provider.
    let asked = Asked {
        address: None,
        afresh: true,
    };
    let begun = begin(state, ctx, org, Purpose::Link(user), asked, next).await?;
    Ok(Linking {
        authorization_url: begun.authorization_url,
        cookie: begun.cookie,
    })
}

// The answer only proves that the provider sends people back to the org's own redirect URL;
// nobody is signed in or linked by it.
pub(crate) async fn begin_own_redirect(
    state: &AppState,
    ctx: &Ctx,
    org: OrgId,
    user: UserId,
    session: SessionId,
    next: Option<String>,
) -> ApiResult<Linking> {
    throttle_ip(state, ctx, TOKENS_PER_IP).await?;
    let begun = begin(
        state,
        ctx,
        org,
        Purpose::OwnRedirect { user, session },
        Asked::default(),
        next,
    )
    .await?;
    Ok(Linking {
        authorization_url: begun.authorization_url,
        cookie: begun.cookie,
    })
}

pub(crate) async fn begin_confirm(
    state: &AppState,
    ctx: &Ctx,
    org: OrgId,
    user: UserId,
    session: SessionId,
    next: Option<String>,
) -> ApiResult<Linking> {
    throttle_ip(state, ctx, TOKENS_PER_IP).await?;
    let asked = Asked {
        address: None,
        afresh: true,
    };
    let purpose = Purpose::Confirm { user, session };
    let begun = begin(state, ctx, org, purpose, asked, next).await?;
    Ok(Linking {
        authorization_url: begun.authorization_url,
        cookie: begun.cookie,
    })
}

async fn begin(
    state: &AppState,
    ctx: &Ctx,
    org: OrgId,
    purpose: Purpose,
    asked: Asked,
    next: Option<String>,
) -> ApiResult<Begun> {
    let connection = oidc::get(&state.pg, org.uuid()).await?.ok_or_else(no_sso)?;
    let (link, confirm, own_redirect) = match purpose {
        Purpose::SignIn => (None, None, None),
        Purpose::Link(user) => (Some(user), None, None),
        Purpose::Confirm { user, session } => (None, Some((user, session)), None),
        Purpose::OwnRedirect { user, session } => (None, None, Some((user, session))),
    };
    if connection.protocol == oidc::SAML {
        if own_redirect.is_some() {
            return Err(no_sso());
        }
        return super::saml::begin(state, ctx, org, link, confirm, asked, next).await;
    }
    let redirect_uri = if connection.own_redirect || own_redirect.is_some() {
        crate::auth::oidc::org_redirect_url(state, org)
    } else {
        crate::auth::oidc::redirect_url(state)
    };
    let provider = provider(state, org, &connection, &redirect_uri).await?;
    let scopes = kaeso_store::pg::sso_groups::settings(&state.pg, org.uuid())
        .await?
        .map(|s| s.scopes)
        .unwrap_or_default();
    let started = provider.start(asked.afresh, asked.address.as_deref(), &scopes);
    let binding = random_token();
    tokens::insert(
        &state.pg,
        NewToken {
            kind: TokenKind::OidcState,
            hash: &secret::hash(&started.state),
            user_id: None,
            email: None,
            data: serde_json::json!({
                "org_id": org.to_string(),
                "nonce": started.nonce,
                "pkce_verifier": started.pkce_verifier,
                "binding": crate::cache::hex(&secret::hash(&binding)),
                "next": next,
                "asked": asked,
                "link_user": link.map(|u| u.to_string()),
                "confirm_user": confirm.map(|(u, _)| u.to_string()),
                "confirm_session": confirm.map(|(_, s)| s.to_string()),
                "own_redirect_user": own_redirect.map(|(u, _)| u.to_string()),
                "own_redirect_session": own_redirect.map(|(_, s)| s.to_string()),
                "redirect_uri": redirect_uri,
                "issuer": connection.issuer,
                "client_id": connection.client_id,
            }),
            expires_at: ctx.now + FLOW_LIFETIME,
        },
    )
    .await?;
    let cookie = binding_cookie(
        state,
        TokenKind::OidcState,
        &binding,
        FLOW_LIFETIME.whole_seconds(),
    )
    .map_err(ApiError::internal)?;
    Ok(Begun {
        authorization_url: started.url,
        cookie,
    })
}

#[utoipa::path(
    post,
    path = "/auth/oidc/start",
    summary = "Starts SSO for an org: answers with the provider's URL and sets a cookie\n\
    that binds the flow to this browser.",
    description = "With `email`, the org whose verified domain the address is at. With `org`, \
    only an org the signed-in user is a member of; without a session, or for another org, it \
    answers 400 and asks for `email`. After a sign-out in this browser the provider is asked to \
    sign the person in again (`prompt=login` and `max_age=0`, or `ForceAuthn` over SAML).",
    tag = "auth",
    request_body = StartRequest,
    responses((status = 200, body = StartResponse))
)]
pub async fn start(
    State(state): State<AppState>,
    ctx: Ctx,
    headers: HeaderMap,
    Body(req): Body<StartRequest>,
) -> ApiResult<Response> {
    throttle_ip(&state, &ctx, TOKENS_PER_IP).await?;
    let next = next::validate(&state.config.public_url, req.next.as_deref())?;
    let (org, address) = match (req.org, req.email) {
        (Some(org), None) => {
            member_org(&state, &ctx, org).await?;
            (org, None)
        }
        (None, Some(email)) => {
            let email = kaeso_core::email::normalize(&email)
                .map_err(|e| ApiError::invalid("email", format!("{e}.")))?;
            let org = oidc::org_for_domain(&state.pg, kaeso_core::email::domain(&email))
                .await?
                .map(OrgId::from_uuid)
                .ok_or_else(no_sso)?;
            (org, Some(email))
        }
        _ => return Err(ApiError::bad_request("Send either `org` or `email`.")),
    };
    // A session ended from elsewhere leaves its cookie here until a request is refused for it.
    let ended_unnoticed =
        ctx.session().is_err() && cookies::session_token(&state, &headers).is_some();
    let asked = Asked {
        address,
        afresh: ended_unnoticed || cookies::signed_out_at(&state, &headers).is_some(),
    };
    let begun = begin(&state, &ctx, org, Purpose::SignIn, asked, next).await?;
    let mut response = axum::Json(StartResponse {
        authorization_url: begun.authorization_url,
    })
    .into_response();
    let set = response.headers_mut();
    set.append(header::SET_COOKIE, begun.cookie);
    if ended_unnoticed {
        set.append(
            header::SET_COOKIE,
            cookies::remember_sign_out(&state, ctx.now),
        );
    }
    Ok(response)
}

// Single sign-on belongs to the org of the person's verified email domain. A named org would
// let a link from another site sign a signed-out browser in to that org's account, so only a
// signed-in member may name its own org.
async fn member_org(state: &AppState, ctx: &Ctx, org: OrgId) -> ApiResult<()> {
    let member = match ctx.session() {
        Ok(current) => members::get_org(&state.pg, org.uuid(), current.user_id)
            .await?
            .is_some(),
        Err(_) => false,
    };
    if !member {
        return Err(ApiError::invalid("email", ENTER_EMAIL));
    }
    oidc::get(&state.pg, org.uuid()).await?.ok_or_else(no_sso)?;
    Ok(())
}

async fn provider(
    state: &AppState,
    org: OrgId,
    c: &oidc::Connection,
    redirect_uri: &str,
) -> ApiResult<Provider> {
    let sealed = Sealed {
        ciphertext: c.secret_ciphertext.clone(),
        nonce: c.secret_nonce.clone(),
        wrapped_key: c.wrapped_key.clone(),
        key_id: c.key_id.clone(),
    };
    let secret = kaeso_crypto::open(&state.keyring, &sealed, &secret_aad(org))
        .map_err(ApiError::internal)?;
    let secret = String::from_utf8(secret.expose_secret().clone()).map_err(ApiError::internal)?;
    Provider::discover(state, &c.issuer, &c.client_id, secret, redirect_uri)
        .await
        .map_err(|e| {
            tracing::info!(error = %e, "SSO provider unusable");
            ApiError::Unavailable(e.message().to_owned())
        })
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Callback {
    #[doc = "The authorization code."]
    pub code: Option<String>,
    #[doc = "The state from `auth/oidc/start`."]
    pub state: Option<String>,
    #[doc = "An error from the provider."]
    pub error: Option<String>,
    #[doc = "The provider's description of the error."]
    pub error_description: Option<String>,
    #[doc = "The issuer of the identity provider that answered (RFC 9207). An answer that names another issuer, or none when the provider's metadata promises one, is refused with `answer_unverified`."]
    pub iss: Option<String>,
}

pub(super) fn redirect(location: &str) -> Response {
    let mut response = StatusCode::SEE_OTHER.into_response();
    let headers = response.headers_mut();
    if let Ok(v) = HeaderValue::from_str(location) {
        headers.insert(header::LOCATION, v);
    }
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn signed_in_location(state: &AppState, next: Option<&str>) -> String {
    next.and_then(|n| next::target(&state.config.public_url, n))
        .map_or_else(|| state.config.public_url.to_string(), |u| u.to_string())
}

fn failed_location(state: &AppState, reason: &str, back: &Back) -> String {
    if back.to_page {
        let mut page = back
            .next
            .as_deref()
            .and_then(|n| next::target(&state.config.public_url, n))
            .or_else(|| state.config.public_url.join(LINKED_PAGE).ok())
            .unwrap_or_else(|| state.config.public_url.clone());
        page.set_fragment(Some(&format!("sso_error={reason}")));
        return page.to_string();
    }
    format!(
        "{}#sso_error={reason}",
        sign_in_location(state, back.next.as_deref())
    )
}

fn sign_in_location(state: &AppState, next: Option<&str>) -> String {
    let query = next
        .filter(|n| next::target(&state.config.public_url, n).is_some())
        .map(|n| {
            format!(
                "?next={}",
                percent_encoding::utf8_percent_encode(n, FRAGMENT)
            )
        })
        .unwrap_or_default();
    format!("{}sign-in{query}", state.config.public_url)
}

pub(super) fn refused(state: &AppState, kind: TokenKind, e: &ApiError, back: &Back) -> Response {
    let method = if kind == TokenKind::SamlRequest {
        oidc::SAML
    } else {
        oidc::OIDC
    };
    metrics::counter!(crate::metrics::AUTH_FAILURES, "method" => method, "reason" => e.kind())
        .increment(1);
    tracing::info!(error = %e, "SSO sign-in failed");
    let mut response = redirect(&failed_location(state, failure_code(e), back));
    if let Ok(v) = binding_cookie(state, kind, "", 0) {
        response.headers_mut().append(header::SET_COOKIE, v);
    }
    response
}

pub(super) fn binding_from(
    state: &AppState,
    kind: TokenKind,
    headers: &HeaderMap,
) -> Option<String> {
    let wanted = binding_cookie_name(state, kind);
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|p| p.trim().split_once('='))
        .find(|(k, _)| *k == wanted)
        .map(|(_, v)| v.to_owned())
}

#[utoipa::path(
    get,
    path = "/auth/oidc/callback",
    summary = "The identity provider of a connection on the redirect URL every organization\n\
    shares returns here. On success the session cookie is set and the browser goes to the\n\
    console; on failure to the sign-in page with an error code in `#sso_error=`.",
    description = "The codes: `no_sso`, `invalid_link`, `expired`, \
    `incomplete`, `provider_refused`, `provider_unreachable`, `answer_unverified`, \
    `provider_incompatible`, `email_unverified`, `invalid_email`, `domain_not_allowed`, \
    `no_verified_domain`, `deactivated`, `no_access`, `accept_invite`, `link_required`, \
    `linked_elsewhere`, `link_needs_sign_in`, `signed_in_as_other`, `not_asked_again`, \
    `other_address`, `org_scheduled`, `throttled` and `failed`. An answer for another person than \
    the address that was entered, or from before the last sign-out in this browser, signs nobody \
    in: the browser goes to the provider once more, which is asked to sign the person in again. \
    Some providers never do. Their answer then counts for the address entered; for another one \
    the code is `other_address`, and `not_asked_again` when nobody entered an address. \
    `signed_in_as_other` means the browser is signed in to another account, which stays signed \
    in; an answer for the same account replaces its session. Show your own message for each; \
    new codes may appear, so show a general one for a code you don't know. An answer to a \
    sign-in started with an organization's own redirect URL is refused here with \
    `answer_unverified`.",
    tag = "auth",
    params(Callback),
    responses((status = 303, description = "Redirect to the console (signed in) or to the sign-in page with `#sso_error=`."))
)]
pub async fn callback(
    State(state): State<AppState>,
    ctx: Ctx,
    headers: HeaderMap,
    cb: Result<Query<Callback>, ApiError>,
) -> Response {
    let arrived = crate::auth::oidc::redirect_url(&state);
    callback_at(&state, &ctx, &headers, cb, Some(&arrived)).await
}

#[utoipa::path(
    get,
    path = "/auth/oidc/{org}/callback",
    summary = "The identity provider of a connection on the organization's own redirect URL\n\
    returns here, as to `auth/oidc/callback`.",
    description = "Only an answer to a sign-in this organization started with this address is \
    taken; any other is refused with `answer_unverified` before Kaeso reads the provider's \
    discovery document or redeems the code. The codes are those of `auth/oidc/callback`.",
    tag = "auth",
    params(("org" = OrgId, Path), Callback),
    responses((status = 303, description = "Redirect to the console (signed in) or to the sign-in page with `#sso_error=`."))
)]
pub async fn org_callback(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(org): Path<String>,
    headers: HeaderMap,
    cb: Result<Query<Callback>, ApiError>,
) -> Response {
    let arrived = org
        .parse::<OrgId>()
        .ok()
        .map(|org| crate::auth::oidc::org_redirect_url(&state, org));
    callback_at(&state, &ctx, &headers, cb, arrived.as_deref()).await
}

async fn callback_at(
    state: &AppState,
    ctx: &Ctx,
    headers: &HeaderMap,
    cb: Result<Query<Callback>, ApiError>,
    arrived: Option<&str>,
) -> Response {
    let (back, outcome) = match cb {
        Ok(Query(cb)) => answer(state, ctx, headers, cb, arrived).await,
        Err(e) => (Back::default(), Err(e)),
    };
    outcome.unwrap_or_else(|e| refused(state, TokenKind::OidcState, &e, &back))
}

// Every provider that answers at an address can send a code there, so an answer only counts at
// the address its sign-in was started with: an org's own address names that org's provider alone.
async fn answer(
    state: &AppState,
    ctx: &Ctx,
    headers: &HeaderMap,
    cb: Callback,
    arrived: Option<&str>,
) -> (Back, ApiResult<Response>) {
    let flow = match cb.state.as_deref() {
        Some(flow_state) => take_flow(state, ctx, TokenKind::OidcState, headers, flow_state).await,
        None => Err(incomplete()),
    };
    if let Some(error) = cb.error {
        tracing::info!(
            error = %error,
            description = cb.error_description.as_deref().unwrap_or_default(),
            "identity provider refused the sign-in"
        );
        let back = flow
            .map_err(|e| tracing::info!(error = %e, "refused SSO answer matched no flow"))
            .map(|f| f.back)
            .unwrap_or_default();
        return (back, Err(ApiError::Authentication(PROVIDER_REFUSED.into())));
    }
    let flow = match flow {
        Ok(flow) => flow,
        Err(e) => return (Back::default(), Err(e)),
    };
    if flow.redirect_uri.is_none() || flow.redirect_uri.as_deref() != arrived {
        tracing::info!(
            started_with = flow.redirect_uri.as_deref().unwrap_or_default(),
            arrived = arrived.unwrap_or_default(),
            "SSO answer refused: it arrived at another redirect URL than its sign-in started with"
        );
        return (flow.back, Err(unverified()));
    }
    let outcome = match cb.code.as_deref() {
        Some(code) => complete(state, ctx, headers, &flow, code, cb.iss.as_deref()).await,
        None => Err(incomplete()),
    };
    (flow.back, outcome)
}

pub(super) fn incomplete() -> ApiError {
    ApiError::Authentication(INCOMPLETE.into())
}

fn unverified() -> ApiError {
    let unverifiable = crate::auth::oidc::OidcError::Token(String::new());
    ApiError::Authentication(unverifiable.message().to_owned())
}

fn no_access() -> ApiError {
    ApiError::PermissionDenied(NO_ACCESS.into())
}

pub(super) struct Flow {
    pub(super) kind: TokenKind,
    pub(super) org: OrgId,
    nonce: String,
    verifier: String,
    pub(super) request_id: Option<String>,
    pub(super) link_user: Option<UserId>,
    pub(super) confirm: Option<(UserId, SessionId)>,
    own_redirect: Option<(UserId, SessionId)>,
    redirect_uri: Option<String>,
    started_with: Option<(String, String)>,
    pub(super) asked: Asked,
    pub(super) started_at: time::OffsetDateTime,
    pub(super) back: Back,
}

impl Flow {
    /// A SAML answer already checked against its request, finished in the browser that posted it.
    pub(super) fn answered(
        org: OrgId,
        link_user: Option<UserId>,
        confirm: Option<(UserId, SessionId)>,
        asked: Asked,
        started_at: time::OffsetDateTime,
        back: Back,
    ) -> Flow {
        Flow {
            kind: TokenKind::SamlRequest,
            org,
            nonce: String::new(),
            verifier: String::new(),
            request_id: None,
            link_user,
            confirm,
            own_redirect: None,
            redirect_uri: None,
            started_with: None,
            asked,
            started_at,
            back,
        }
    }

    /// An answer nobody asked for, which only a SAML connection that allows it takes.
    pub(super) fn unsolicited(org: OrgId, now: time::OffsetDateTime) -> Flow {
        Flow {
            kind: TokenKind::SamlRequest,
            org,
            nonce: String::new(),
            verifier: String::new(),
            request_id: None,
            link_user: None,
            confirm: None,
            own_redirect: None,
            redirect_uri: None,
            started_with: None,
            asked: Asked::default(),
            started_at: now,
            back: Back::default(),
        }
    }
}

pub(super) fn expired() -> ApiError {
    ApiError::Authentication(EXPIRED.into())
}

pub(super) async fn take_flow(
    state: &AppState,
    ctx: &Ctx,
    kind: TokenKind,
    headers: &HeaderMap,
    flow_state: &str,
) -> ApiResult<Flow> {
    let state_hash = secret::hash(flow_state);
    let binding = binding_from(state, kind, headers).ok_or_else(expired)?;
    let bound = |data: &serde_json::Value| {
        data.get("binding").and_then(|v| v.as_str())
            == Some(crate::cache::hex(&secret::hash(&binding)).as_str())
    };
    let pending = tokens::peek(&state.pg, kind, &state_hash, ctx.now)
        .await?
        .ok_or_else(expired)?;
    if !bound(&pending.data) {
        return Err(expired());
    }
    let flow = tokens::consume(&state.pg, kind, &state_hash, ctx.now)
        .await?
        .filter(|f| bound(&f.data))
        .ok_or_else(expired)?;
    let field = |k: &str| flow.data.get(k).and_then(|v| v.as_str()).map(str::to_owned);
    let org: OrgId = field("org_id")
        .and_then(|o| o.parse().ok())
        .ok_or_else(expired)?;
    let request_id = field("request_id");
    let (nonce, verifier) = match (kind, field("nonce"), field("pkce_verifier")) {
        (TokenKind::SamlRequest, _, _) if request_id.is_some() => (String::new(), String::new()),
        (TokenKind::OidcState, Some(nonce), Some(verifier)) => (nonce, verifier),
        _ => return Err(expired()),
    };
    // Sign-ins started before flows named their redirect URL all used the shared one.
    let redirect_uri = (kind == TokenKind::OidcState)
        .then(|| field("redirect_uri").unwrap_or_else(|| crate::auth::oidc::redirect_url(state)));
    let started_with = field("issuer").zip(field("client_id"));
    let asked = flow
        .data
        .get("asked")
        .and_then(|a| Asked::deserialize(a).ok())
        .unwrap_or_default();
    let link_user = match field("link_user") {
        Some(u) => Some(u.parse::<UserId>().map_err(|_| expired())?),
        None => None,
    };
    let confirm = match (field("confirm_user"), field("confirm_session")) {
        (Some(u), Some(s)) => Some((
            u.parse::<UserId>().map_err(|_| expired())?,
            s.parse::<SessionId>().map_err(|_| expired())?,
        )),
        _ => None,
    };
    let own_redirect = match (field("own_redirect_user"), field("own_redirect_session")) {
        (Some(u), Some(s)) => Some((
            u.parse::<UserId>().map_err(|_| expired())?,
            s.parse::<SessionId>().map_err(|_| expired())?,
        )),
        _ => None,
    };
    Ok(Flow {
        kind,
        org,
        nonce,
        verifier,
        request_id,
        link_user,
        confirm,
        own_redirect,
        redirect_uri,
        started_with,
        asked,
        started_at: flow.expires_at - FLOW_LIFETIME,
        back: Back {
            next: field("next"),
            to_page: link_user.is_some() || confirm.is_some() || own_redirect.is_some(),
        },
    })
}

fn link_required() -> ApiError {
    ApiError::PermissionDenied(LINK_REQUIRED.into())
}

fn linked_elsewhere() -> ApiError {
    ApiError::Conflict(LINKED_ELSEWHERE.into())
}

fn other_account() -> ApiError {
    ApiError::PermissionDenied(OTHER_ACCOUNT.into())
}

fn deactivated() -> ApiError {
    ApiError::PermissionDenied(DEACTIVATED.into())
}

fn check_domain(connection: &oidc::Connection, email: &str) -> ApiResult<()> {
    let domain = kaeso_core::email::domain(email);
    let verified = &connection.verified_domains;
    if verified.iter().any(|d| d.eq_ignore_ascii_case(domain)) {
        return Ok(());
    }
    if verified.is_empty() {
        return Err(ApiError::PermissionDenied(NO_VERIFIED_DOMAIN.into()));
    }
    Err(ApiError::PermissionDenied(format!(
        "{OTHER_DOMAIN}{}.",
        verified
            .iter()
            .map(|d| kaeso_core::email::display_domain(d))
            .collect::<Vec<_>>()
            .join(", ")
    )))
}

// Removing or repointing the connection takes this row's lock before it ends the org's SSO
// sessions, so a callback that read the connection before the change either sees the change
// here or holds the lock until its session is committed and then ended with the others. A SAML
// answer also needs the certificate that verified it to be stored still, so an admin who removes
// a certificate stops the answers it signed that are still in flight.
async fn still_connected(
    tx: &mut sqlx::PgConnection,
    connection: &oidc::Connection,
    signed_by: Option<&str>,
) -> ApiResult<()> {
    match oidc::lock_pointer(&mut *tx, connection.org_id).await? {
        Some(now)
            if now.protocol == connection.protocol
                && now.issuer == connection.issuer
                && now.client_id == connection.client_id => {}
        _ => return Err(expired()),
    }
    if connection.protocol == oidc::SAML {
        let settings = kaeso_store::pg::saml::get(&mut *tx, connection.org_id)
            .await?
            .ok_or_else(expired)?;
        let stored = super::saml::certificates(&settings)?;
        if !signed_by.is_some_and(|fingerprint| stored.iter().any(|c| c.sha256 == fingerprint)) {
            return Err(expired());
        }
    }
    Ok(())
}

async fn complete(
    state: &AppState,
    ctx: &Ctx,
    headers: &HeaderMap,
    flow: &Flow,
    code: &str,
    iss: Option<&str>,
) -> ApiResult<Response> {
    let org = flow.org;
    let connection = oidc::get(&state.pg, org.uuid())
        .await?
        .filter(|c| c.protocol == oidc::OIDC)
        .ok_or_else(expired)?;
    // A connection repointed since the sign-in started names another provider, which must never
    // get a code the earlier one issued.
    if flow.started_with.as_ref().is_some_and(|(issuer, client)| {
        *issuer != connection.issuer || *client != connection.client_id
    }) {
        return Err(expired());
    }
    if let Some((user, session)) = flow.own_redirect {
        may_switch(state, ctx, org, user, session).await?;
    }
    let redirect_uri = flow.redirect_uri.as_deref().ok_or_else(expired)?;
    let identity = provider(state, org, &connection, redirect_uri)
        .await?
        .finish(
            code,
            iss,
            &flow.verifier,
            &flow.nonce,
            connection.require_email_verified,
        )
        .await
        .map_err(|e| {
            tracing::info!(error = %e, "SSO answer refused");
            ApiError::Authentication(e.message().to_owned())
        })?;
    if let Some((user, _)) = flow.own_redirect {
        return own_redirect_confirmed(state, ctx, flow, &connection, user).await;
    }
    finish(state, ctx, headers, flow, connection, identity).await
}

// Only the person who started the switch, in the same session and still allowed to manage single
// sign-on, finishes it; anyone else could otherwise change the org's connection with a link.
async fn may_switch(
    state: &AppState,
    ctx: &Ctx,
    org: OrgId,
    user: UserId,
    session: SessionId,
) -> ApiResult<()> {
    let current = ctx.session().map_err(|_| expired())?;
    if current.id != session.uuid()
        || current.user_id != user.uuid()
        || !manages_sso(state, org, user).await?
    {
        tracing::info!(org = %org, "switch to the org's own redirect URL refused: another session or no longer allowed");
        return Err(expired());
    }
    Ok(())
}

async fn own_redirect_confirmed(
    state: &AppState,
    ctx: &Ctx,
    flow: &Flow,
    connection: &oidc::Connection,
    user: UserId,
) -> ApiResult<Response> {
    let org = flow.org;
    let mut tx = state.pg.begin().await?;
    still_connected(&mut tx, connection, None).await?;
    if oidc::set_own_redirect(&mut *tx, org.uuid()).await? {
        ctx.audit(Some(org), Action::SecuritySsoUpdate)
            .by(user)
            .target("org", org)
            .after(serde_json::json!({ "own_redirect": true, "redirect_url": flow.redirect_uri }))
            .write(&mut tx)
            .await?;
    }
    tx.commit().await?;
    let mut page = url::Url::parse(&signed_in_location(state, flow.back.next.as_deref()))
        .map_err(ApiError::internal)?;
    page.set_fragment(Some("sso_redirect=own"));
    let mut response = redirect(page.as_str());
    if let Ok(v) = binding_cookie(state, flow.kind, "", 0) {
        response.headers_mut().append(header::SET_COOKIE, v);
    }
    Ok(response)
}

async fn manages_sso(state: &AppState, org: OrgId, user: UserId) -> ApiResult<bool> {
    let found = members::access_context(&state.pg, org.uuid(), Some(user.uuid()), None).await?;
    let Some((org, grant)) = found.and_then(|f| Some((f.org, f.org_grant?))) else {
        return Ok(false);
    };
    if org.state == "scheduled_for_deletion" {
        return Ok(false);
    }
    Ok(crate::platform::grants::org_from_store(&grant)
        .map_err(ApiError::internal)?
        .effective()
        .contains(kaeso_core::rights::OrgRight::SecuritySsoManage))
}

#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    SignIn,
    AskAgain,
    Refuse(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AnswerFor {
    /// The address entered, or without one the account signed in to in this browser.
    Expected,
    Another,
    /// Nobody said who they are.
    Anybody,
}

// A provider keeps a session of its own, so its answer can be for whoever used this browser
// before. After a sign-out here only a later sign-in there counts; otherwise the provider is asked
// once more, to sign the person in again. Some never do that, and some don't say when somebody
// signed in: refusing their second answer would lock everybody there out, so it counts for the
// person expected, and only for them. Another address than the one entered is fine when that
// person signed in there just now.
fn judge(
    asked_afresh: bool,
    started_at: time::OffsetDateTime,
    signed_out_at: Option<time::OffsetDateTime>,
    authenticated_at: Option<time::OffsetDateTime>,
    answer_for: AnswerFor,
) -> Verdict {
    let since =
        |at: time::OffsetDateTime| authenticated_at.map(|signed_in| signed_in + SLACK >= at);
    let after_sign_out = match signed_out_at {
        // The sign-out came before this sign-in, whatever a clock set back since makes of it.
        Some(at) if asked_afresh => since(at.min(started_at)),
        Some(at) => since(at),
        None => Some(true),
    };
    let signs_in = match answer_for {
        AnswerFor::Expected => asked_afresh || after_sign_out == Some(true),
        AnswerFor::Anybody => after_sign_out.unwrap_or(asked_afresh),
        AnswerFor::Another => after_sign_out == Some(true) && since(started_at) == Some(true),
    };
    if signs_in {
        Verdict::SignIn
    } else if !asked_afresh {
        Verdict::AskAgain
    } else if answer_for == AnswerFor::Another {
        Verdict::Refuse(OTHER_ADDRESS)
    } else {
        Verdict::Refuse(NOT_ASKED_AGAIN)
    }
}

async fn address_of(state: &AppState, user: uuid::Uuid) -> ApiResult<Option<String>> {
    Ok(users::get(&state.pg, user).await?.and_then(|u| u.email))
}

// The account the answer signs in may go by another address than its provider sends.
async fn answer_for(
    state: &AppState,
    ctx: &Ctx,
    flow: &Flow,
    connection: &oidc::Connection,
    identity: &crate::auth::oidc::Identity,
) -> ApiResult<AnswerFor> {
    let entered = flow.asked.address.clone();
    let (expected, otherwise) = match (entered, ctx.session()) {
        (Some(address), _) => (Some(address), AnswerFor::Another),
        (None, Ok(here)) => (address_of(state, here.user_id).await?, AnswerFor::Anybody),
        (None, Err(_)) => (None, AnswerFor::Anybody),
    };
    let Some(expected) = expected else {
        return Ok(otherwise);
    };
    if identity.goes_by(&expected) {
        return Ok(AnswerFor::Expected);
    }
    let linked = sso_identities::user_of(
        &state.pg,
        flow.org.uuid(),
        &connection.issuer,
        &identity.subject,
    )
    .await?;
    let stored = match linked {
        Some(user) => address_of(state, user).await?,
        None => None,
    };
    Ok(match stored {
        Some(stored) if kaeso_core::email::same_address(&stored, &expected) => AnswerFor::Expected,
        _ => otherwise,
    })
}

async fn ask_again(state: &AppState, ctx: &Ctx, flow: &Flow) -> ApiResult<Response> {
    tracing::info!(
        "SSO answer for another person, or from before the last sign-out; asking the identity provider to sign the person in again"
    );
    let asked = Asked {
        address: flow.asked.address.clone(),
        afresh: true,
    };
    let next = flow.back.next.clone();
    let begun = begin(state, ctx, flow.org, Purpose::SignIn, asked, next).await?;
    let mut response = redirect(&begun.authorization_url);
    response
        .headers_mut()
        .append(header::SET_COOKIE, begun.cookie);
    Ok(response)
}

// Everything after the identity is known, the same for an OpenID Connect and a SAML answer.
pub(super) async fn finish(
    state: &AppState,
    ctx: &Ctx,
    headers: &HeaderMap,
    flow: &Flow,
    connection: oidc::Connection,
    identity: crate::auth::oidc::Identity,
) -> ApiResult<Response> {
    let org = flow.org;
    let signed_out_at = cookies::signed_out_at(state, headers);
    if flow.link_user.is_none() && flow.confirm.is_none() {
        let verdict = judge(
            flow.asked.afresh,
            flow.started_at,
            signed_out_at,
            authenticated_at(&identity, ctx.now),
            answer_for(state, ctx, flow, &connection, &identity).await?,
        );
        match verdict {
            Verdict::SignIn => {}
            Verdict::AskAgain => return ask_again(state, ctx, flow).await,
            Verdict::Refuse(why) => return Err(ApiError::PermissionDenied(why.into())),
        }
    }
    let email = kaeso_core::email::normalize(&identity.email)
        .map_err(|_| ApiError::Authentication(INVALID_EMAIL.into()))?;
    check_domain(&connection, &email)?;
    if let Some(user) = flow.link_user {
        return link(state, ctx, flow, &connection, &identity, user).await;
    }
    if let Some(signed_in) = flow.confirm {
        return confirm(state, ctx, flow, &connection, &identity, &email, signed_in).await;
    }
    let org_row = orgs::get(&state.pg, org.uuid())
        .await?
        .ok_or_else(expired)?;
    let scheduled = org_row.state != "active";
    let groups =
        crate::services::sso_groups::read(state, org.uuid(), &connection.issuer, &identity).await?;

    let mut tx = state.pg.begin().await?;
    still_connected(&mut tx, &connection, identity.signed_by.as_deref()).await?;
    // Before the account and its membership, as everywhere (see `users::hold`).
    kaeso_store::pg::groups::lock_org(&mut *tx, org.uuid()).await?;
    let linked =
        sso_identities::user_of(&mut *tx, org.uuid(), &connection.issuer, &identity.subject)
            .await?;
    let (user, new_account) = match linked {
        Some(id) => (
            users::hold(&mut tx, id)
                .await?
                .ok_or_else(|| ApiError::internal("linked user vanished"))?,
            false,
        ),
        None => match users::get_by_email(&mut *tx, &email).await? {
            Some(u) => {
                let u = users::hold(&mut tx, u.id)
                    .await?
                    .filter(|u| u.state == "active")
                    .ok_or_else(deactivated)?;
                if !sso_identities::bind_pending(
                    &mut *tx,
                    org.uuid(),
                    u.id,
                    &connection.issuer,
                    &identity.subject,
                    ctx.now,
                )
                .await?
                {
                    return Err(link_required());
                }
                ctx.audit(Some(org), Action::UserSsoLink)
                    .by(UserId::from_uuid(u.id))
                    .target("user", UserId::from_uuid(u.id))
                    .after(serde_json::json!({ "issuer": connection.issuer, "email": email }))
                    .write(&mut tx)
                    .await?;
                (u, false)
            }
            None if scheduled => return Err(ApiError::OrgScheduledForDeletion),
            None => {
                let user = create_account(&mut tx, ctx, org, &email, &identity).await?;
                sso_identities::link(
                    &mut *tx,
                    org.uuid(),
                    user.id,
                    &connection.issuer,
                    &identity.subject,
                    ctx.now,
                )
                .await?;
                (user, true)
            }
        },
    };
    if user.state != "active" {
        return Err(deactivated());
    }
    // A link from another site can carry a browser through someone else's identity provider,
    // so an SSO answer never replaces the session of another account in this browser.
    if let Ok(current) = ctx.session()
        && current.user_id != user.id
    {
        return Err(ApiError::PermissionDenied(SIGNED_IN_AS_OTHER.into()));
    }
    let user_id = UserId::from_uuid(user.id);
    if linked.is_some() {
        follow_address(&mut tx, ctx, org, &connection.issuer, &user, &email).await?;
    }
    follow_name(&mut tx, ctx, org, &user, &identity).await?;
    if members::get_org(&mut *tx, org.uuid(), user.id)
        .await?
        .is_none()
    {
        if scheduled {
            return Err(ApiError::OrgScheduledForDeletion);
        }
        let invite = invites::pending_for(&mut *tx, org.uuid(), &email, ctx.now).await?;
        if !new_account {
            return Err(match invite {
                Some(_) => ApiError::PermissionDenied(format!(
                    "An account with {email} exists{ACCEPT_INVITE}"
                )),
                None => no_access(),
            });
        }
        if let Some(invite) = invite {
            let invite_service::Accepted::Joined { revoked_others, .. } =
                invite_service::accept(&mut tx, &invite, user_id, ctx.now).await?
            else {
                return Err(no_access());
            };
            ctx.audit(Some(org), Action::InviteAccept)
                .by(user_id)
                .target("invite", invite.id)
                .after(serde_json::json!({ "revoked_invites": revoked_others }))
                .write(&mut tx)
                .await?;
        } else if let Some(preset) = org_row.sso_default_preset.clone() {
            let grant = members::Grant {
                preset,
                role_id: org_row.sso_default_role_id,
                ..Default::default()
            };
            members::insert_org(&mut *tx, org.uuid(), user_id.uuid(), &grant).await?;
            ctx.audit(Some(org), Action::MemberJoinBySso)
                .by(user_id)
                .target("user", user_id)
                .after(serde_json::json!({ "preset": grant.preset, "role_id": grant.role_id.map(|r| kaeso_core::id::RoleId::from_uuid(r).to_string()) }))
                .write(&mut tx)
                .await?;
        } else {
            return Err(no_access());
        }
    }
    let default = org_row
        .sso_default_preset
        .clone()
        .map(|preset| members::Grant {
            preset,
            role_id: org_row.sso_default_role_id,
            ..Default::default()
        });
    let regrouped = crate::services::sso_groups::apply(
        &mut tx,
        org.uuid(),
        user.id,
        groups.as_ref(),
        default,
        ctx.now,
    )
    .await?;
    if user
        .email
        .as_deref()
        .is_some_and(|stored| kaeso_core::email::same_address(stored, &email))
    {
        users::mark_verified(&mut *tx, user.id, ctx.now).await?;
    }
    let created = sessions::create(
        &mut tx,
        ctx.now,
        &SignIn {
            user_id,
            method: Method::Oidc,
            second_factor: false,
            oidc_org: Some(org.uuid()),
            signed_in_at: signed_in_at(&identity, ctx.now),
            ip: ctx.ip,
            user_agent: ctx.user_agent.clone(),
        },
    )
    .await?;
    let previous = super::end_previous(&mut tx, ctx, user_id).await?;
    tx.commit().await?;
    regrouped.forget(state).await;
    sessions::forget(state, previous.as_slice()).await;
    let mut response = redirect(&signed_in_location(state, flow.back.next.as_deref()));
    if let Ok(v) = binding_cookie(state, flow.kind, "", 0) {
        response.headers_mut().append(header::SET_COOKIE, v);
    }
    let cookie =
        cookies::set(state, &created.token).ok_or_else(|| ApiError::internal("session cookie"))?;
    response.headers_mut().append(header::SET_COOKIE, cookie);
    if signed_out_at.is_some() {
        response
            .headers_mut()
            .append(header::SET_COOKIE, cookies::forget_sign_out(state));
    }
    Ok(response)
}

// The issuer and subject link the account, not the address, so the provider of the org that
// manages the address may move it within that org's verified domains; another org's provider,
// or an address another account holds, never changes it.
async fn follow_address(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ctx: &Ctx,
    org: OrgId,
    issuer: &str,
    user: &users::User,
    email: &str,
) -> ApiResult<()> {
    let Some(stored) = user.email.as_deref() else {
        return Ok(());
    };
    if kaeso_core::email::same_address(stored, email) {
        return Ok(());
    }
    let domain = crate::services::managed::domain_of(stored);
    let managed_here = oidc::manager_of_domain(&mut **tx, &domain)
        .await?
        .is_some_and(|m| m.org_id == org.uuid());
    if !managed_here {
        return Ok(());
    }
    if !users::set_email(&mut **tx, user.id, email, ctx.now).await? {
        tracing::warn!(user = %user.id, "the identity provider sent an address another account holds");
        return Ok(());
    }
    for kind in [TokenKind::MagicLink, TokenKind::PasswordReset] {
        tokens::retire_all(&mut **tx, kind, Some(user.id), ctx.now).await?;
    }
    let id = UserId::from_uuid(user.id);
    ctx.audit(Some(org), Action::UserEmailChange)
        .by(id)
        .target("user", id)
        .before(serde_json::json!({ "email": stored }))
        .after(serde_json::json!({ "email": email, "by": "identity_provider", "issuer": issuer }))
        .write(tx)
        .await?;
    Ok(())
}

// As with the address, only the org that manages the account names it. Its directory goes first:
// where the two differ, each sign-in and each push would otherwise rename the account.
async fn follow_name(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ctx: &Ctx,
    org: OrgId,
    user: &users::User,
    identity: &crate::auth::oidc::Identity,
) -> ApiResult<()> {
    let Some(email) = user.email.as_deref() else {
        return Ok(());
    };
    let managed_here = crate::services::managed::of_address(&mut **tx, email)
        .await?
        .is_some_and(|m| m.org_id == org.uuid());
    if !managed_here || kaeso_store::pg::scim::supplies_name(&mut **tx, org.uuid(), user.id).await?
    {
        return Ok(());
    }
    let name = identity
        .name
        .as_deref()
        .and_then(crate::platform::validate::supplied_name);
    if !users::supply_name(tx, user.id, org.uuid(), name.as_deref()).await? {
        return Ok(());
    }
    let id = UserId::from_uuid(user.id);
    ctx.audit(Some(org), Action::UserUpdate)
        .by(id)
        .target("user", id)
        .before(serde_json::json!({ "name": user.name }))
        .after(serde_json::json!({ "name": name, "by": "identity_provider" }))
        .write(tx)
        .await?;
    Ok(())
}

// The provider may reuse its own older sign-in, so the age comes from its auth_time against the
// token's iat: both from one clock, which needn't agree with Kaeso's.
fn authenticated_at(
    identity: &crate::auth::oidc::Identity,
    now: time::OffsetDateTime,
) -> Option<time::OffsetDateTime> {
    let (signed_in, issued) = identity.auth_time.zip(identity.issued_at)?;
    now.checked_sub((issued - signed_in).max(Duration::ZERO))
}

// Without auth_time the age is unknown and must not count as recent.
fn signed_in_at(
    identity: &crate::auth::oidc::Identity,
    now: time::OffsetDateTime,
) -> time::OffsetDateTime {
    authenticated_at(identity, now)
        .unwrap_or(now - RECENT_SIGN_IN - Duration::SECOND)
        .max(now - ABSOLUTE_LIFETIME)
}

// max_age=0 makes auth_time required in the answer (OpenID Connect Core 1.0 §2 and §3.1.2.1);
// a provider that leaves it out, or ignores max_age and reuses its own older sign-in, can't
// confirm. Both times come from the provider's clock, so a clock difference between it and Kaeso
// can't make a fresh sign-in look stale.
fn signed_in_afresh(identity: &crate::auth::oidc::Identity) -> bool {
    matches!(
        (identity.auth_time, identity.issued_at),
        (Some(signed_in), Some(issued)) if issued - signed_in <= FLOW_LIFETIME + CLOCK_SKEW
    )
}

// A confirmation proves the signed-in person is at the keyboard, so it must come back as the
// same account and from a fresh sign-in at the provider; it never creates or switches accounts.
async fn confirm(
    state: &AppState,
    ctx: &Ctx,
    flow: &Flow,
    connection: &oidc::Connection,
    identity: &crate::auth::oidc::Identity,
    email: &str,
    (user, session): (UserId, SessionId),
) -> ApiResult<Response> {
    let afresh = signed_in_afresh(identity);
    if connection.confirms_sign_in != Some(afresh) {
        oidc::record_confirms_sign_in(&state.pg, connection.org_id, &connection.issuer, afresh)
            .await?;
    }
    if !afresh {
        return Err(ApiError::PermissionDenied(CANNOT_CONFIRM.into()));
    }
    let org = flow.org;
    let mut tx = state.pg.begin().await?;
    still_connected(&mut tx, connection, identity.signed_by.as_deref()).await?;
    let account = users::hold(&mut tx, user.uuid())
        .await?
        .filter(|u| u.state == "active")
        .ok_or_else(deactivated)?;
    match sso_identities::user_of(&mut *tx, org.uuid(), &connection.issuer, &identity.subject)
        .await?
    {
        Some(id) if id == account.id => {}
        Some(_) => return Err(other_account()),
        None if !account
            .email
            .as_deref()
            .is_some_and(|stored| kaeso_core::email::same_address(stored, email)) =>
        {
            return Err(other_account());
        }
        None => {
            if !sso_identities::bind_pending(
                &mut *tx,
                org.uuid(),
                account.id,
                &connection.issuer,
                &identity.subject,
                ctx.now,
            )
            .await?
            {
                return Err(link_required());
            }
            ctx.audit(Some(org), Action::UserSsoLink)
                .by(user)
                .target("user", user)
                .after(serde_json::json!({ "issuer": connection.issuer, "email": email }))
                .write(&mut tx)
                .await?;
        }
    }
    if members::get_org(&mut *tx, org.uuid(), account.id)
        .await?
        .is_none()
    {
        return Err(no_access());
    }
    if !sessions_store::is_live(&mut *tx, session.uuid(), ctx.now).await? {
        return Err(expired());
    }
    let created = sessions::create(
        &mut tx,
        ctx.now,
        &SignIn {
            user_id: user,
            method: Method::Oidc,
            second_factor: false,
            oidc_org: Some(org.uuid()),
            signed_in_at: signed_in_at(identity, ctx.now),
            ip: ctx.ip,
            user_agent: ctx.user_agent.clone(),
        },
    )
    .await?;
    ctx.audit(Some(org), Action::UserSignInConfirm)
        .by(user)
        .target("user", user)
        .after(serde_json::json!({ "method": connection.protocol, "issuer": connection.issuer }))
        .write(&mut tx)
        .await?;
    let replaced = sessions_store::replace(&mut *tx, account.id, session.uuid(), ctx.now).await?;
    tx.commit().await?;
    sessions::forget(state, replaced.as_slice()).await;
    let mut response = redirect(&signed_in_location(state, flow.back.next.as_deref()));
    if let Ok(v) = binding_cookie(state, flow.kind, "", 0) {
        response.headers_mut().append(header::SET_COOKIE, v);
    }
    let cookie =
        cookies::set(state, &created.token).ok_or_else(|| ApiError::internal("session cookie"))?;
    response.headers_mut().append(header::SET_COOKIE, cookie);
    Ok(response)
}

async fn create_account(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    ctx: &Ctx,
    org: OrgId,
    email: &str,
    identity: &crate::auth::oidc::Identity,
) -> ApiResult<users::User> {
    let id = UserId::new();
    let name = identity
        .name
        .as_deref()
        .and_then(crate::platform::validate::display_name)
        .unwrap_or_else(|| email.split('@').next().unwrap_or(email).to_owned());
    let created = users::insert(
        &mut **tx,
        &users::NewUser {
            id: id.uuid(),
            email,
            name: &name,
            password_hash: None,
            email_verified_at: Some(ctx.now),
            is_instance_admin: false,
        },
    )
    .await?;
    if !created {
        return Err(link_required());
    }
    ctx.audit(None, Action::UserCreateBySso)
        .by(id)
        .target("user", id)
        .after(serde_json::json!({ "email": email, "org": org.to_string() }))
        .write(tx)
        .await?;
    users::get(&mut **tx, id.uuid())
        .await?
        .ok_or_else(|| ApiError::internal("new user vanished"))
}

async fn link(
    state: &AppState,
    ctx: &Ctx,
    flow: &Flow,
    connection: &oidc::Connection,
    identity: &crate::auth::oidc::Identity,
    user: UserId,
) -> ApiResult<Response> {
    let org = flow.org;
    let mut tx = state.pg.begin().await?;
    still_connected(&mut tx, connection, identity.signed_by.as_deref()).await?;
    let account = users::hold(&mut tx, user.uuid())
        .await?
        .filter(|u| u.state == "active")
        .ok_or_else(deactivated)?;
    // Some providers never sign a person in again. Their older sign-in will do when it is for this
    // account's own address, but not when it may be somebody else's.
    let reused = flow.asked.afresh
        && authenticated_at(identity, ctx.now).is_some_and(|at| at + SLACK < flow.started_at);
    let own = account
        .email
        .as_deref()
        .is_some_and(|own| identity.goes_by(own));
    if reused && !own {
        return Err(ApiError::PermissionDenied(LINK_NEEDS_SIGN_IN.into()));
    }
    if members::get_org(&mut *tx, org.uuid(), account.id)
        .await?
        .is_none()
    {
        return Err(no_access());
    }
    match sso_identities::user_of(&mut *tx, org.uuid(), &connection.issuer, &identity.subject)
        .await?
    {
        Some(other) if other != account.id => return Err(linked_elsewhere()),
        _ => {}
    }
    sso_identities::link(
        &mut *tx,
        org.uuid(),
        account.id,
        &connection.issuer,
        &identity.subject,
        ctx.now,
    )
    .await?;
    ctx.audit(Some(org), Action::UserSsoLink)
        .by(user)
        .target("user", user)
        .after(serde_json::json!({ "issuer": connection.issuer, "email": identity.email }))
        .write(&mut tx)
        .await?;
    follow_name(&mut tx, ctx, org, &account, identity).await?;
    tx.commit().await?;
    let to = flow
        .back
        .next
        .as_deref()
        .and_then(|n| next::target(&state.config.public_url, n))
        .or_else(|| state.config.public_url.join(LINKED_PAGE).ok())
        .map_or_else(|| state.config.public_url.to_string(), |u| u.to_string());
    let mut response = redirect(&to);
    if let Ok(v) = binding_cookie(state, flow.kind, "", 0) {
        response.headers_mut().append(header::SET_COOKIE, v);
    }
    Ok(response)
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    fn identity(auth_time: Option<time::OffsetDateTime>) -> crate::auth::oidc::Identity {
        crate::auth::oidc::Identity {
            subject: "sub".into(),
            email: "ada@acme.example".into(),
            name: None,
            auth_time,
            issued_at: Some(datetime!(2026-10-21 12:00 UTC)),
            claims: serde_json::Value::Null,
            access_token: secrecy::SecretString::from("token"),
            signed_by: None,
        }
    }

    fn signed_in(auth_time: Option<time::OffsetDateTime>) -> time::OffsetDateTime {
        signed_in_at(&identity(auth_time), datetime!(2026-10-21 18:30 UTC))
    }

    #[test]
    fn only_a_sign_in_during_the_confirmation_confirms() {
        assert!(signed_in_afresh(&identity(Some(
            datetime!(2026-10-21 11:49 UTC)
        ))));
        assert!(
            !signed_in_afresh(&identity(Some(datetime!(2026-10-21 11:48:59 UTC)))),
            "a sign-in from before the confirmation began is the provider's own, reused"
        );
        assert!(!signed_in_afresh(&identity(None)));
        let mut unissued = identity(Some(datetime!(2026-10-21 12:00 UTC)));
        unissued.issued_at = None;
        assert!(!signed_in_afresh(&unissued));
    }

    const START: time::OffsetDateTime = datetime!(2026-10-21 12:00 UTC);

    fn minutes(n: i64) -> Option<time::OffsetDateTime> {
        Some(START + Duration::minutes(n))
    }

    #[test]
    fn without_a_sign_out_the_providers_session_is_enough() {
        for authenticated_at in [minutes(-600), minutes(1), None] {
            for afresh in [false, true] {
                for who in [AnswerFor::Expected, AnswerFor::Anybody] {
                    assert_eq!(
                        judge(afresh, START, None, authenticated_at, who),
                        Verdict::SignIn
                    );
                }
            }
        }
    }

    #[test]
    fn another_address_than_the_one_entered_needs_a_sign_in_made_just_now() {
        for out in [None, minutes(-10)] {
            let other = |afresh, at| judge(afresh, START, out, at, AnswerFor::Another);
            for reused in [minutes(-600), minutes(-5), None] {
                assert_eq!(other(false, reused), Verdict::AskAgain);
                assert_eq!(
                    other(true, reused),
                    Verdict::Refuse(OTHER_ADDRESS),
                    "asked once more, never a third time"
                );
            }
            assert_eq!(other(false, minutes(1)), Verdict::SignIn);
            assert_eq!(other(true, minutes(1)), Verdict::SignIn);
        }
    }

    #[test]
    fn after_a_sign_out_the_provider_is_asked_to_sign_in_whoever_is_expected() {
        let after = |afresh, at| judge(afresh, START, minutes(-10), at, AnswerFor::Expected);
        assert_eq!(after(false, minutes(-60)), Verdict::AskAgain);
        assert_eq!(after(false, None), Verdict::AskAgain);
        assert_eq!(
            after(false, minutes(-5)),
            Verdict::SignIn,
            "signed in at the provider itself since"
        );
        for answered in [minutes(1), minutes(-60), None] {
            assert_eq!(
                after(true, answered),
                Verdict::SignIn,
                "a provider that never asks again locks nobody out"
            );
        }
    }

    #[test]
    fn after_a_sign_out_a_reused_sign_in_counts_for_nobody_who_didnt_say_who_they_are() {
        let after = |afresh, at| judge(afresh, START, minutes(-10), at, AnswerFor::Anybody);
        assert_eq!(after(false, minutes(-60)), Verdict::AskAgain);
        assert_eq!(after(false, None), Verdict::AskAgain);
        assert_eq!(after(true, minutes(-60)), Verdict::Refuse(NOT_ASKED_AGAIN));
        assert_eq!(after(true, minutes(-5)), Verdict::SignIn);
        assert_eq!(after(true, minutes(1)), Verdict::SignIn);
        assert_eq!(after(true, None), Verdict::SignIn);
    }

    #[test]
    fn a_sign_out_during_the_sign_in_counts_and_a_clock_set_back_locks_nobody_out() {
        for who in [AnswerFor::Expected, AnswerFor::Anybody, AnswerFor::Another] {
            assert_eq!(
                judge(false, START, minutes(2), minutes(1), who),
                Verdict::AskAgain
            );
            assert_eq!(
                judge(true, START, minutes(30), minutes(1), who),
                Verdict::SignIn
            );
        }
    }

    #[test]
    fn an_sso_session_dates_from_the_providers_sign_in() {
        assert_eq!(
            signed_in(Some(datetime!(2026-10-21 11:00 UTC))),
            datetime!(2026-10-21 17:30 UTC),
            "an hour before the token on the provider's clock is an hour before now"
        );
        assert_eq!(
            signed_in(Some(datetime!(2026-10-21 12:05 UTC))),
            datetime!(2026-10-21 18:30 UTC),
            "a sign-in after the token can't be in the future"
        );
        assert_eq!(
            signed_in(Some(datetime!(2026-07-01 12:00 UTC))),
            datetime!(2026-09-21 18:30 UTC),
            "no older than a session lives"
        );
        assert_eq!(
            signed_in(None),
            datetime!(2026-10-21 18:14:59 UTC),
            "without auth_time it isn't recent"
        );
    }
}
