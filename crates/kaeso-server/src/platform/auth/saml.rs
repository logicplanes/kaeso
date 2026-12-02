use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Response};
use base64::Engine as _;
use kaeso_core::id::{OrgId, SessionId, UserId};
use kaeso_core::secret;
use kaeso_crypto::random_token;
use kaeso_store::pg::tokens::{self, NewToken, TokenKind};
use kaeso_store::pg::{oidc, saml as store};
use time::Duration;

use super::oidc::{
    Back, Begun, Flow, binding_cookie, expired, finish, incomplete, refused, take_flow,
};
use crate::auth::saml::{self, Certificate, Expected, NameIdFormat, Request, SamlError};
use crate::platform::access::Ctx;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::params::Path;
use crate::state::AppState;

const FLOW_LIFETIME: Duration = Duration::minutes(10);
// A browser posts the answer as one form field; a megabyte is far beyond any assertion.
const MAX_ANSWER: usize = 1 << 20;

pub fn acs_url(state: &AppState, org: OrgId) -> String {
    format!("{}platform/v1/auth/saml/{org}/acs", state.config.public_url)
}

pub fn entity_id(state: &AppState, org: OrgId) -> String {
    format!(
        "{}platform/v1/auth/saml/{org}/metadata",
        state.config.public_url
    )
}

fn misconfigured(e: impl std::fmt::Display) -> ApiError {
    ApiError::internal(format!("stored SAML connection: {e}"))
}

pub(crate) fn certificates(settings: &store::Settings) -> ApiResult<Vec<Certificate>> {
    settings
        .certificates
        .iter()
        .map(|c| Certificate::parse(c).map_err(misconfigured))
        .collect()
}

pub(super) async fn begin(
    state: &AppState,
    ctx: &Ctx,
    org: OrgId,
    link: Option<UserId>,
    confirm: Option<(UserId, SessionId)>,
    next: Option<String>,
) -> ApiResult<Begun> {
    let settings = store::get(&state.pg, org.uuid())
        .await?
        .ok_or_else(|| misconfigured("no settings"))?;
    let request_id = format!("_{}", random_token());
    let relay_state = random_token();
    let binding = random_token();
    tokens::insert(
        &state.pg,
        NewToken {
            kind: TokenKind::SamlRequest,
            hash: &secret::hash(&relay_state),
            user_id: None,
            email: None,
            data: serde_json::json!({
                "org_id": org.to_string(),
                "request_id": request_id,
                "binding": crate::cache::hex(&secret::hash(&binding)),
                "next": next,
                "link_user": link.map(|u| u.to_string()),
                "confirm_user": confirm.map(|(u, _)| u.to_string()),
                "confirm_session": confirm.map(|(_, s)| s.to_string()),
            }),
            expires_at: ctx.now + FLOW_LIFETIME,
        },
    )
    .await?;
    let authorization_url = Request {
        id: &request_id,
        issued_at: ctx.now,
        sso_url: &settings.sso_url,
        acs_url: &acs_url(state, org),
        sp_entity_id: &entity_id(state, org),
        name_id_format: NameIdFormat::parse(&settings.name_id_format)
            .ok_or_else(|| misconfigured("name-id format"))?,
        force_authn: confirm.is_some(),
    }
    .redirect_url(&relay_state)
    .map_err(ApiError::internal)?;
    let cookie = binding_cookie(
        state,
        TokenKind::SamlRequest,
        &binding,
        FLOW_LIFETIME.whole_seconds(),
    )
    .map_err(ApiError::internal)?;
    Ok(Begun {
        authorization_url,
        cookie,
    })
}

#[utoipa::path(
    get,
    path = "/auth/saml/{org}/metadata",
    summary = "The org's SAML service provider metadata, to give to the identity provider.",
    description = "Its `entityID` is this address, and its assertion consumer service takes the \
    answer by HTTP-POST. It is the same before and after a connection exists.",
    tag = "auth",
    params(("org" = OrgId, Path)),
    responses((status = 200, description = "The metadata.", content_type = "application/samlmetadata+xml", body = String))
)]
pub async fn metadata(
    State(state): State<AppState>,
    Path(org): Path<String>,
) -> ApiResult<Response> {
    let org: OrgId = org
        .parse()
        .map_err(|_| ApiError::NotFound("No such organization.".into()))?;
    Ok((
        [(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/samlmetadata+xml"),
        )],
        saml::sp_metadata(&entity_id(&state, org), &acs_url(&state, org)),
    )
        .into_response())
}

#[utoipa::path(
    post,
    path = "/auth/saml/{org}/acs",
    summary = "The identity provider posts its SAML answer here. On success the session\n\
    cookie is set and the browser goes to the console; on failure to the sign-in\n\
    page with an error code in `#sso_error=`.",
    description = "The form fields are `SAMLResponse` and, for a sign-in Kaeso started, the \
    `RelayState` it sent. The assertion, or the answer around it, must be signed with one of the \
    connection's certificates. An answer nobody asked for is refused unless the connection allows \
    sign-in started at the identity provider. The codes are those of `auth/oidc/callback`.",
    tag = "auth",
    params(("org" = OrgId, Path)),
    request_body(content = String, content_type = "application/x-www-form-urlencoded"),
    responses((status = 303, description = "Redirect to the console (signed in) or to the sign-in page with `#sso_error=`."))
)]
pub async fn acs(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(org): Path<String>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let (back, outcome) = answer(&state, &ctx, &org, &headers, &body).await;
    outcome.unwrap_or_else(|e| refused(&state, TokenKind::SamlRequest, &e, &back))
}

fn refusal(e: &SamlError) -> ApiError {
    tracing::info!(error = %e, "SAML answer refused");
    ApiError::Authentication(e.message().to_owned())
}

async fn answer(
    state: &AppState,
    ctx: &Ctx,
    org: &str,
    headers: &HeaderMap,
    body: &[u8],
) -> (Back, ApiResult<Response>) {
    let Ok(org) = org.parse::<OrgId>() else {
        return (Back::default(), Err(expired()));
    };
    if body.len() > MAX_ANSWER {
        return (Back::default(), Err(incomplete()));
    }
    let mut response = None;
    let mut relay_state = None;
    for (key, value) in url::form_urlencoded::parse(body) {
        match key.as_ref() {
            "SAMLResponse" => response = Some(value.into_owned()),
            "RelayState" if !value.is_empty() => relay_state = Some(value.into_owned()),
            _ => {}
        }
    }
    let flow = match relay_state {
        Some(relay) => take_flow(state, ctx, TokenKind::SamlRequest, headers, &relay)
            .await
            .ok()
            .filter(|f| f.org == org),
        None => None,
    };
    let solicited = flow.is_some();
    let flow = flow.unwrap_or_else(|| Flow::unsolicited(org));
    let outcome = match response {
        Some(response) => complete(state, ctx, &flow, solicited, &response).await,
        None => Err(incomplete()),
    };
    (flow.back, outcome)
}

async fn complete(
    state: &AppState,
    ctx: &Ctx,
    flow: &Flow,
    solicited: bool,
    response: &str,
) -> ApiResult<Response> {
    let org = flow.org;
    let connection = oidc::get(&state.pg, org.uuid())
        .await?
        .filter(|c| c.protocol == oidc::SAML)
        .ok_or_else(expired)?;
    let settings = store::get(&state.pg, org.uuid())
        .await?
        .ok_or_else(expired)?;
    if !solicited && !settings.idp_initiated {
        return Err(expired());
    }
    let compact: String = response.chars().filter(|c| !c.is_whitespace()).collect();
    let xml = base64::engine::general_purpose::STANDARD
        .decode(compact)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .ok_or_else(incomplete)?;
    let certificates = certificates(&settings)?;
    let verified = saml::verify(
        &xml,
        &Expected {
            idp_entity_id: &connection.issuer,
            sp_entity_id: &entity_id(state, org),
            acs_url: &acs_url(state, org),
            certificates: &certificates,
            request_id: flow.request_id.as_deref(),
            now: ctx.now,
        },
    )
    .map_err(|e| refusal(&e))?;
    let email = verified
        .email(settings.email_attribute.as_deref())
        .map_err(|e| refusal(&e))?
        .to_owned();
    accept_once(state, org, &verified, ctx.now).await?;
    let mut claims: serde_json::Map<String, serde_json::Value> = verified
        .attributes
        .iter()
        .map(|(name, values)| (name.clone(), serde_json::json!(values)))
        .collect();
    if let Some(attribute) = settings.groups_attribute.as_deref()
        && let Some(groups) = kaeso_store::pg::sso_groups::settings(&state.pg, org.uuid()).await?
    {
        match verified.attributes.get(attribute) {
            Some(values) => claims.insert(groups.claim, serde_json::json!(values)),
            None => claims.remove(&groups.claim),
        };
    }
    let identity = crate::auth::oidc::Identity {
        subject: verified.name_id.clone(),
        email,
        name: settings
            .name_attribute
            .as_deref()
            .and_then(|a| verified.attribute(a))
            .map(str::to_owned),
        auth_time: verified.authenticated_at,
        issued_at: verified.issued_at,
        claims: serde_json::Value::Object(claims),
        access_token: String::new().into(),
    };
    finish(state, ctx, flow, connection, identity).await
}

// SAML profiles 4.1.4.5: a bearer assertion is taken once. Its id is remembered until it has
// expired, with the clock skew a later check would still allow it.
async fn accept_once(
    state: &AppState,
    org: OrgId,
    verified: &saml::Verified,
    now: time::OffsetDateTime,
) -> ApiResult<()> {
    let key = state.valkey.key(&format!(
        "saml:assertion:{org}:{}",
        crate::cache::hex(&secret::hash(&verified.assertion_id))
    ));
    let ttl = (verified.expires_at - now + saml::CLOCK_SKEW)
        .whole_seconds()
        .max(1);
    let mut conn = state.valkey.conn();
    let stored: Option<String> = redis::cmd("SET")
        .arg(&key)
        .arg(1)
        .arg("EX")
        .arg(ttl)
        .arg("NX")
        .query_async(&mut conn)
        .await
        .map_err(ApiError::internal)?;
    if stored.is_none() {
        return Err(refusal(&SamlError::Answer(
            "the assertion was used before".into(),
        )));
    }
    Ok(())
}
