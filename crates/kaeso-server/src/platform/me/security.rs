use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use kaeso_core::id::{SessionId, UserId};
use kaeso_store::pg::tokens::{self, TokenKind};
use kaeso_store::pg::{Tx, agents, members, totp, users};
use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::auth::sessions::{self, Method, SignIn};
use crate::auth::totp::{Factor, SecondFactorError, aad, check_code, new_recovery_codes};
use crate::platform::access::Ctx;
use crate::platform::audit::Action;
use crate::platform::auth::password::{Attempts, CODES_BEFORE_LOCK, failed_code};
use crate::platform::auth::setup::hash_password;
use crate::platform::auth::start_session_until;
use crate::platform::error::{ApiError, ApiResult, SERVER_CLOCK_WRONG};
use crate::platform::json::Body;
use crate::state::AppState;

const ALREADY_ON: &str = "Two-factor authentication is already on; turn it off to set it up again.";

#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A second factor, needed while TOTP is on.")]
pub struct SecondFactor {
    #[doc = "A 6-digit code from the authenticator app."]
    #[schema(example = "123456")]
    pub code: Option<String>,
    #[doc = "Or one of the recovery codes (each works once)."]
    #[schema(example = "abcd-efgh-jkmn-pqrs")]
    pub recovery_code: Option<String>,
}

pub(crate) async fn require_second_factor(
    state: &AppState,
    ctx: &Ctx,
    user: UserId,
    given: &SecondFactor,
) -> ApiResult<()> {
    if !totp::is_enabled(&state.pg, user.uuid()).await? {
        return Ok(());
    }
    let factor = match (given.code.as_deref(), given.recovery_code.as_deref()) {
        (Some(code), None) => Factor::Code(code),
        (None, Some(code)) => Factor::Recovery(code),
        (None, None) => {
            return Err(ApiError::invalid(
                "code",
                "Enter a code from your authenticator app or a recovery code.",
            ));
        }
        (Some(_), Some(_)) => {
            return Err(ApiError::bad_request(
                "Send either `code` or `recovery_code`.",
            ));
        }
    };
    let attempts = Attempts::for_user(ctx, user);
    attempts.begin(state).await?;
    let app_code = matches!(factor, Factor::Code(_));
    if app_code && totp::failed_codes(&state.pg, user.uuid()).await? >= CODES_BEFORE_LOCK {
        failed_code(state, ctx, user).await?;
        return Err(app_codes_locked());
    }
    match crate::auth::totp::check(state, user, factor).await {
        Ok(()) => {
            totp::clear_failed_codes(&state.pg, user.uuid()).await?;
            attempts.succeeded(state).await;
            Ok(())
        }
        Err(SecondFactorError::Invalid) => {
            let failed = failed_code(state, ctx, user).await?;
            Err(if app_code && failed >= CODES_BEFORE_LOCK {
                app_codes_locked()
            } else if app_code && state.server_clock.off().is_some() {
                ApiError::invalid("code", SERVER_CLOCK_WRONG)
            } else {
                ApiError::invalid("code", "That code isn't valid or was already used.")
            })
        }
        Err(e) => Err(ApiError::internal(e)),
    }
}

fn app_codes_locked() -> ApiError {
    ApiError::invalid(
        "code",
        "Codes from your app are locked after too many wrong ones; use a recovery code.",
    )
}

fn method_of(name: &str) -> Method {
    match name {
        "magic_link" => Method::MagicLink,
        "oidc" => Method::Oidc,
        "setup" => Method::Setup,
        "signup" => Method::Signup,
        _ => Method::Password,
    }
}

// The caller's session gets a new id within the transaction of the change, which this commits.
async fn rotate(
    state: &AppState,
    ctx: &Ctx,
    tx: Tx<'_>,
    user: &users::User,
    second_factor: bool,
) -> ApiResult<Response> {
    let session = ctx.session()?;
    start_session_until(
        state,
        ctx,
        tx,
        user,
        session.expires_at,
        SignIn {
            user_id: UserId::from_uuid(user.id),
            method: method_of(&session.method),
            second_factor,
            oidc_org: session.oidc_org_id,
            signed_in_at: session.signed_in_at,
            ip: ctx.ip,
            user_agent: ctx.user_agent.clone(),
        },
    )
    .await
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A new password.")]
pub struct PasswordChange {
    #[doc = "The current password, required when one is set."]
    #[schema(value_type = Option<String>, format = Password, write_only)]
    pub current_password: Option<SecretString>,
    #[doc = "The new password, 12 to 128 characters."]
    #[schema(value_type = String, format = Password, write_only)]
    pub new_password: SecretString,
    #[doc = "Also revoke every agent the user authorized, for when someone else may\n\
        have connected one. Agents keep working when it is `false`, the default."]
    #[serde(default)]
    pub revoke_agents: bool,
}

#[utoipa::path(
    post,
    path = "/me/password",
    summary = "Sets or changes the password. Ends every session of the user; the\n\
    caller gets a new session (new cookie). Without a current password (a\n\
    user who signs in by sign-in link or SSO), a recent sign-in is needed.\n\
    With `revoke_agents`, the user's agents and portal connections are revoked too.",
    tag = "me",
    request_body = PasswordChange,
    responses((status = 200, description = "Changed; a new session cookie is set.", body = crate::platform::auth::SignedIn))
)]
pub async fn change_password(
    State(state): State<AppState>,
    ctx: Ctx,
    Body(req): Body<PasswordChange>,
) -> ApiResult<Response> {
    let user_id = ctx.user_id()?;
    let user = users::get(&state.pg, user_id.uuid())
        .await?
        .ok_or_else(|| ApiError::not_found("user"))?;
    match (&user.password_hash, req.current_password) {
        (Some(stored), Some(current)) => {
            let attempts = Attempts::for_user(&ctx, user_id);
            attempts.begin(&state).await?;
            let stored = stored.clone();
            let ok = crate::auth::passwords::verify(current, stored)
                .await
                .map_err(ApiError::internal)?;
            if !ok {
                return Err(ApiError::invalid(
                    "current_password",
                    "The current password is wrong.",
                ));
            }
            attempts.succeeded(&state).await;
        }
        (Some(_), None) => {
            return Err(ApiError::invalid(
                "current_password",
                "Enter your current password.",
            ));
        }
        (None, _) => ctx.require_recent_sign_in()?,
    }
    let hash = hash_password("new_password", req.new_password).await?;
    let mut tx = state.pg.begin().await?;
    // The password checked above may have been replaced while it was.
    let user = users::hold(&mut tx, user.id)
        .await?
        .filter(|now| now.password_hash == user.password_hash)
        .ok_or_else(|| ApiError::invalid("current_password", "The current password is wrong."))?;
    users::set_password(&mut *tx, user.id, &hash).await?;
    for kind in [
        TokenKind::PasswordReset,
        TokenKind::TotpChallenge,
        TokenKind::MagicLink,
    ] {
        tokens::retire_all(&mut *tx, kind, Some(user.id), ctx.now).await?;
    }
    let mut audit = ctx
        .audit(None, Action::UserPasswordChange)
        .target("user", user_id);
    let mut portal_grants = Vec::new();
    if req.revoke_agents {
        let revoked = agents::revoke_of_user(&mut *tx, user.id, ctx.now).await?;
        portal_grants =
            kaeso_store::pg::portal_grants::revoke_of_user(&mut *tx, user.id, ctx.now).await?;
        audit = audit.after(serde_json::json!({
            "agents_revoked": revoked,
            "portal_grants_revoked": portal_grants.len(),
        }));
    }
    audit.write(&mut tx).await?;
    let session = ctx.session()?;
    let keep = SessionId::from_uuid(session.id);
    let ended = sessions::revoke_all_in(&mut tx, user_id, Some(keep), ctx.now).await?;
    let signed_in = rotate(&state, &ctx, tx, &user, session.second_factor).await?;
    ended.forget(&state).await;
    for grant in portal_grants {
        crate::portal::auth::forget_grant(&state, grant).await;
    }
    if let Some(email) = &user.email {
        let lang =
            crate::services::mail_lang::of_user(&state.pg, user.id, ctx.accept_language.as_deref())
                .await;
        state
            .mailer
            .send(kaeso_mail::templates::password_changed(lang, email));
    }
    Ok(signed_in)
}

#[derive(Serialize, ToSchema)]
#[schema(description = "A TOTP secret waiting for its first code.")]
pub struct TotpSetup {
    #[doc = "The secret in base32, to type into an authenticator app."]
    #[schema(example = "JBSWY3DPEHPK3PXP")]
    pub secret: String,
    #[doc = "The `otpauth://` URI, for a QR code."]
    pub otpauth_uri: String,
}

#[utoipa::path(
    post,
    path = "/me/totp",
    summary = "Starts TOTP setup: a new secret, confirmed with `me/totp/confirm`.\n\
    Refused while TOTP is on. Needs a recent sign-in.",
    tag = "me",
    responses((status = 200, body = TotpSetup))
)]
pub async fn totp_begin(State(state): State<AppState>, ctx: Ctx) -> ApiResult<Json<TotpSetup>> {
    ctx.require_recent_sign_in()?;
    let user_id = ctx.user_id()?;
    let user = users::get(&state.pg, user_id.uuid())
        .await?
        .ok_or_else(|| ApiError::not_found("user"))?;
    let secret = kaeso_crypto::totp::new_secret();
    let sealed = kaeso_crypto::seal(
        &state.keyring,
        secrecy::ExposeSecret::expose_secret(&secret),
        &aad(user_id),
    )
    .map_err(ApiError::internal)?;
    let stored = totp::set_pending(
        &state.pg,
        user_id.uuid(),
        &sealed.ciphertext,
        &sealed.nonce,
        &sealed.wrapped_key,
        &sealed.key_id,
    )
    .await?;
    if !stored {
        return Err(ApiError::Conflict(ALREADY_ON.into()));
    }
    let account = user.email.unwrap_or_else(|| user_id.to_string());
    Ok(Json(TotpSetup {
        secret: kaeso_crypto::totp::base32(&secret),
        otpauth_uri: kaeso_crypto::totp::uri(&secret, &account).map_err(ApiError::internal)?,
    }))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "The first code from the authenticator app.")]
pub struct TotpConfirm {
    #[doc = "A 6-digit code."]
    #[schema(example = "123456")]
    pub code: String,
}

#[derive(Serialize, ToSchema)]
#[schema(description = "TOTP is on.")]
pub struct TotpEnabled {
    #[doc = "Ten one-time recovery codes. Shown once; store them safely."]
    pub recovery_codes: Vec<String>,
}

impl std::fmt::Debug for TotpSetup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TotpSetup").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for TotpEnabled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TotpEnabled")
            .field("recovery_codes", &self.recovery_codes.len())
            .finish()
    }
}

#[utoipa::path(
    post,
    path = "/me/totp/confirm",
    summary = "Confirms TOTP setup with a code and returns ten recovery codes. The\n\
    session gets a new id and counts as signed in with a second factor.",
    tag = "me",
    request_body = TotpConfirm,
    responses((status = 200, description = "On; a new session cookie is set.", body = TotpEnabled))
)]
pub async fn totp_confirm(
    State(state): State<AppState>,
    ctx: Ctx,
    Body(req): Body<TotpConfirm>,
) -> ApiResult<Response> {
    let user_id = ctx.user_id()?;
    if totp::is_enabled(&state.pg, user_id.uuid()).await? {
        return Err(ApiError::Conflict(ALREADY_ON.into()));
    }
    let attempts = Attempts::for_user(&ctx, user_id);
    attempts.begin(&state).await?;
    let mut tx = state.pg.begin().await?;
    let user = users::hold(&mut tx, user_id.uuid())
        .await?
        .ok_or_else(|| ApiError::not_found("user"))?;
    match check_code(&state, &mut tx, user_id, &req.code, true).await {
        Ok(()) => attempts.succeeded(&state).await,
        Err(SecondFactorError::Invalid) => {
            if state.server_clock.off().is_some() {
                return Err(ApiError::invalid("code", SERVER_CLOCK_WRONG));
            }
            return Err(ApiError::invalid(
                "code",
                "That code isn't valid; check your device's clock and try the next one.",
            ));
        }
        Err(e) => return Err(ApiError::internal(e)),
    }
    let (codes, hashes) = new_recovery_codes();
    totp::replace_recovery_codes(&mut tx, user_id.uuid(), &hashes).await?;
    ctx.audit(None, Action::UserTotpEnable)
        .target("user", user_id)
        .write(&mut tx)
        .await?;
    let signed_in = rotate(&state, &ctx, tx, &user, true).await?;
    if let Some(email) = &user.email {
        let lang =
            crate::services::mail_lang::of_user(&state.pg, user.id, ctx.accept_language.as_deref())
                .await;
        state
            .mailer
            .send(kaeso_mail::templates::two_factor_enabled(lang, email));
    }
    let (parts, _) = signed_in.into_parts();
    Ok((
        parts.headers,
        Json(TotpEnabled {
            recovery_codes: codes,
        }),
    )
        .into_response())
}

#[utoipa::path(
    delete,
    path = "/me/totp",
    summary = "Turns TOTP off with a current code or a recovery code. Refused while an\n\
    org of the user requires 2FA. Needs a recent sign-in.",
    tag = "me",
    request_body = SecondFactor,
    responses((status = 204, description = "Off."))
)]
pub async fn totp_disable(
    State(state): State<AppState>,
    ctx: Ctx,
    Body(req): Body<SecondFactor>,
) -> ApiResult<Response> {
    ctx.require_recent_sign_in()?;
    let user_id = ctx.user_id()?;
    let orgs = members::orgs_of_user(&state.pg, user_id.uuid()).await?;
    if let Some(org) = orgs.iter().find(|o| o.require_2fa) {
        return Err(ApiError::Conflict(format!(
            "The organization {} requires two-factor authentication, so it cannot be turned off.",
            org.org_name
        )));
    }
    if !totp::is_enabled(&state.pg, user_id.uuid()).await? {
        return Err(ApiError::not_found("TOTP setup"));
    }
    require_second_factor(&state, &ctx, user_id, &req).await?;
    let mut tx = state.pg.begin().await?;
    let user = users::hold(&mut tx, user_id.uuid())
        .await?
        .ok_or_else(|| ApiError::not_found("user"))?;
    if !totp::remove(&mut tx, user_id.uuid()).await? {
        return Err(ApiError::not_found("TOTP setup"));
    }
    ctx.audit(None, Action::UserTotpDisable)
        .target("user", user_id)
        .write(&mut tx)
        .await?;
    let signed_in = rotate(&state, &ctx, tx, &user, false).await?;
    if let Some(email) = &user.email {
        let lang =
            crate::services::mail_lang::of_user(&state.pg, user.id, ctx.accept_language.as_deref())
                .await;
        state
            .mailer
            .send(kaeso_mail::templates::two_factor_disabled(lang, email));
    }
    let (parts, _) = signed_in.into_parts();
    Ok((StatusCode::NO_CONTENT, parts.headers).into_response())
}

#[utoipa::path(
    post,
    path = "/me/recovery-codes",
    summary = "Replaces the recovery codes with ten new ones. Needs TOTP on, a recent\n\
    sign-in and a current code or one of the recovery codes.",
    tag = "me",
    request_body = SecondFactor,
    responses((status = 200, body = TotpEnabled))
)]
pub async fn recovery_codes(
    State(state): State<AppState>,
    ctx: Ctx,
    Body(req): Body<SecondFactor>,
) -> ApiResult<Json<TotpEnabled>> {
    ctx.require_recent_sign_in()?;
    let user_id = ctx.user_id()?;
    if !totp::is_enabled(&state.pg, user_id.uuid()).await? {
        return Err(ApiError::Conflict(
            "Turn on two-factor authentication first.".into(),
        ));
    }
    require_second_factor(&state, &ctx, user_id, &req).await?;
    let (codes, hashes) = new_recovery_codes();
    let mut tx = state.pg.begin().await?;
    totp::replace_recovery_codes(&mut tx, user_id.uuid(), &hashes).await?;
    ctx.audit(None, Action::UserRecoveryCodesRegenerate)
        .target("user", user_id)
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok(Json(TotpEnabled {
        recovery_codes: codes,
    }))
}

#[cfg(test)]
mod tests {
    use super::{TotpEnabled, TotpSetup};

    #[test]
    fn totp_secrets_and_recovery_codes_never_print() {
        let setup = format!(
            "{:?}",
            TotpSetup {
                secret: "JBSWY3DPEHPK3PXP".to_owned(),
                otpauth_uri: "otpauth://totp/Kaeso:a?secret=JBSWY3DPEHPK3PXP".to_owned(),
            }
        );
        assert!(!setup.contains("JBSWY3DPEHPK3PXP"), "{setup}");
        let enabled = format!(
            "{:?}",
            TotpEnabled {
                recovery_codes: vec!["abcd-efgh-jkmn-pqrs".to_owned()],
            }
        );
        assert!(!enabled.contains("abcd-efgh"), "{enabled}");
    }
}
