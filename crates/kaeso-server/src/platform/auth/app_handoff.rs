use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use kaeso_core::id::UserId;
use kaeso_core::secret;
use kaeso_crypto::random_token;
use kaeso_store::pg::tokens::{self, NewToken, TokenKind};
use kaeso_store::pg::{sessions as sessions_store, users};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};
use utoipa::ToSchema;

use super::{SignedIn, refused, start_session_until, throttle_ip};
use crate::auth::sessions::{IDLE_LIFETIME, Method, SignIn};
use crate::auth::throttle::{self, APP_HANDOFFS_PER_USER, SIGN_IN_PER_IP};
use crate::mcp::oauth::pkce_matches;
use crate::platform::access::Ctx;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::json::Body;
use crate::state::AppState;

pub const LIFETIME: Duration = Duration::seconds(60);

const ENDED: &str = "This sign-in has expired or was already used; start again from the app.";

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "The app's PKCE challenge for a sign-in it hands over from the browser.")]
pub struct AppHandoffRequest {
    #[doc = "`base64url(SHA-256(code_verifier))` without padding: 43 characters\n\
        (RFC 7636). The app keeps the verifier."]
    #[schema(example = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM")]
    pub code_challenge: String,
    #[doc = "How the challenge was made; always `S256`."]
    pub code_challenge_method: ChallengeMethod,
    #[doc = "The app asks to confirm a recent sign-in before a sensitive action: the\n\
        code is made only from a sign-in in the last 15 minutes, which the app's\n\
        session then carries."]
    #[serde(default)]
    pub recent: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, ToSchema)]
#[schema(description = "A PKCE challenge method (RFC 7636).")]
pub enum ChallengeMethod {
    #[doc = "SHA-256 of the verifier, base64url-encoded without padding."]
    S256,
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(
    description = "A one-time code that signs the Kaeso app for Mac in as this session's user."
)]
pub struct AppHandoff {
    #[doc = "The code for `auth/app-handoff/exchange`. It works once, within 60\n\
        seconds, with the verifier of the challenge it was made for."]
    pub code: String,
    #[doc = "When the code expires."]
    #[serde(with = "time::serde::rfc3339")]
    pub expires_at: OffsetDateTime,
}

// RFC 7636 section 4.2: S256 gives 32 bytes, 43 base64url characters without padding.
fn challenge_valid(challenge: &str) -> bool {
    challenge.len() == 43
        && challenge
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

#[utoipa::path(
    post,
    path = "/auth/app-handoff",
    summary = "Makes a one-time code that signs the Kaeso app for Mac in as this\n\
    session's user, for the challenge the app opened the browser with.",
    description = "The app opens `/sign-in/app` in the person's browser with a PKCE challenge; \
    once they confirm there, the console calls this and hands the code to the app at \
    `kaeso://sign-in`. The code works once, for 60 seconds, and only with the challenge's \
    verifier. The app's session carries this session's sign-in: its method, second factor, \
    SSO organization and sign-in time, and it ends no later than this one. With `recent`, \
    this session must have signed in within the last 15 minutes (`recent_sign_in_required`). \
    Each user may make 10 codes in 15 minutes.",
    tag = "auth",
    request_body = AppHandoffRequest,
    responses((status = 201, description = "The code; hand it to the app.", body = AppHandoff))
)]
pub async fn create(
    State(state): State<AppState>,
    ctx: Ctx,
    Body(req): Body<AppHandoffRequest>,
) -> ApiResult<Response> {
    let session = ctx.session()?;
    if !challenge_valid(&req.code_challenge) {
        return Err(ApiError::invalid(
            "code_challenge",
            "`code_challenge` must be 43 base64url characters.",
        ));
    }
    let ChallengeMethod::S256 = req.code_challenge_method;
    if req.recent {
        ctx.require_recent_sign_in()?;
    }
    throttle::hit(
        &state,
        APP_HANDOFFS_PER_USER,
        &UserId::from_uuid(session.user_id).to_string(),
    )
    .await
    .map_err(|r| {
        refused(r, |retry_after| {
            format!(
                "Too many app sign-ins; try again in {}.",
                throttle::wait(retry_after)
            )
        })
    })?;
    let code = random_token();
    let expires_at = ctx.now + LIFETIME;
    tokens::insert(
        &state.pg,
        NewToken {
            kind: TokenKind::AppHandoff,
            hash: &secret::hash(&code),
            user_id: Some(session.user_id),
            email: None,
            data: serde_json::json!({
                "code_challenge": req.code_challenge,
                "session": session.id,
            }),
            expires_at,
        },
    )
    .await?;
    Ok((StatusCode::CREATED, Json(AppHandoff { code, expires_at })).into_response())
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "The code from the browser and the app's verifier.")]
pub struct AppHandoffExchange {
    #[doc = "The code from `kaeso://sign-in?code=…`."]
    #[schema(value_type = String, write_only)]
    pub code: SecretString,
    #[doc = "The verifier the challenge was made from: 43 to 128 characters\n\
        (RFC 7636)."]
    #[schema(value_type = String, write_only)]
    pub code_verifier: SecretString,
}

fn ended() -> ApiError {
    metrics::counter!(crate::metrics::AUTH_FAILURES, "method" => "app_handoff", "reason" => "invalid")
        .increment(1);
    ApiError::bad_request(ENDED)
}

fn signed_in_as_other(name: &str) -> ApiError {
    metrics::counter!(crate::metrics::AUTH_FAILURES, "method" => "app_handoff", "reason" => "other_account")
        .increment(1);
    ApiError::bad_request(format!(
        "Your browser is signed in to another account; sign in there as {name} and try again."
    ))
}

#[utoipa::path(
    post,
    path = "/auth/app-handoff/exchange",
    summary = "Signs the Kaeso app for Mac in with a code from `auth/app-handoff` and\n\
    the verifier of its challenge.",
    description = "Every refusal of a code is the same `400`, whether it is unknown, used or \
    expired, the verifier doesn't match, or the browser's session or the account has ended \
    since. A refused code is used up. A request with a session replaces that session, so \
    confirming a recent sign-in leaves no session behind; when that session is another \
    account's, the exchange refuses with a `400` of its own, uses up the code and signs \
    nobody in.",
    tag = "auth",
    request_body = AppHandoffExchange,
    responses((status = 200, description = "Signed in; the session cookie is set.", body = SignedIn))
)]
pub async fn exchange(
    State(state): State<AppState>,
    ctx: Ctx,
    Body(req): Body<AppHandoffExchange>,
) -> ApiResult<Response> {
    throttle_ip(&state, &ctx, SIGN_IN_PER_IP).await?;
    // Used up before the verifier is checked, so a code gets one try whatever the verifier.
    let token = tokens::consume(
        &state.pg,
        TokenKind::AppHandoff,
        &secret::hash(req.code.expose_secret()),
        ctx.now,
    )
    .await?
    .ok_or_else(ended)?;
    let challenge = token
        .data
        .get("code_challenge")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    if !pkce_matches(req.code_verifier.expose_secret(), challenge) {
        return Err(ended());
    }
    let user_id = token.user_id.ok_or_else(ended)?;
    let from = token
        .data
        .get("session")
        .and_then(|v| v.as_str())
        .and_then(|s| s.parse::<uuid::Uuid>().ok())
        .ok_or_else(ended)?;
    let mut tx = state.pg.begin().await?;
    // Held first, so a session that is ended meanwhile hands nothing on.
    let user = users::hold(&mut tx, user_id)
        .await?
        .filter(|u| u.state == "active")
        .ok_or_else(ended)?;
    let source = sessions_store::list_for_user(
        &mut *tx,
        user_id,
        Some(from),
        ctx.now,
        ctx.now - IDLE_LIFETIME,
    )
    .await?
    .into_iter()
    .next()
    .ok_or_else(ended)?;
    let method = Method::parse(&source.method).ok_or_else(ended)?;
    // The code was confirmed in a browser signed in as someone else; replacing the caller's
    // session would switch accounts under a page that asked to confirm its own.
    if let Ok(current) = ctx.session()
        && current.user_id != user.id
    {
        let holder = users::get(&mut *tx, current.user_id).await?;
        let name = holder.and_then(|u| u.name.or(u.email)).unwrap_or_default();
        return Err(signed_in_as_other(&name));
    }
    start_session_until(
        &state,
        &ctx,
        tx,
        &user,
        source.expires_at,
        SignIn {
            user_id: UserId::from_uuid(user.id),
            method,
            second_factor: source.second_factor,
            oidc_org: source.oidc_org_id,
            signed_in_at: source.signed_in_at,
            ip: ctx.ip,
            user_agent: ctx.user_agent.clone(),
        },
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::challenge_valid;

    #[test]
    fn a_challenge_is_43_base64url_characters() {
        assert!(challenge_valid(
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        ));
        assert!(!challenge_valid(
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-c"
        ));
        assert!(!challenge_valid(
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw+cM"
        ));
        assert!(!challenge_valid(
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM="
        ));
    }
}
