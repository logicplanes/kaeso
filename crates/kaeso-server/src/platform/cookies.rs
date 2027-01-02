use axum::http::{HeaderMap, HeaderValue, header};
use secrecy::{ExposeSecret, SecretString};
use time::{Duration, OffsetDateTime};

use crate::auth::sessions::ABSOLUTE_LIFETIME;
use crate::state::AppState;

pub const NAME: &str = "__Host-kaeso_session";
pub const DEV_NAME: &str = "kaeso_session";
const SIGNED_OUT_NAME: &str = "__Host-kaeso_signed_out";
const DEV_SIGNED_OUT_NAME: &str = "kaeso_signed_out";
// An identity provider's own session can outlast any of Kaeso's, and browsers keep no cookie
// longer (RFC 6265bis section 5.5).
const SIGNED_OUT_LIFETIME: Duration = Duration::days(400);

fn name(state: &AppState) -> &'static str {
    if state.config.is_local_development() {
        DEV_NAME
    } else {
        NAME
    }
}

fn value_of(headers: &HeaderMap, wanted: &str) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(k, _)| *k == wanted)
        .map(|(_, v)| v.to_owned())
        .filter(|v| !v.is_empty())
}

pub fn session_token(state: &AppState, headers: &HeaderMap) -> Option<String> {
    value_of(headers, name(state))
}

pub fn set(state: &AppState, token: &SecretString) -> Option<HeaderValue> {
    let secure = if state.config.is_local_development() {
        ""
    } else {
        "; Secure"
    };
    HeaderValue::from_str(&format!(
        "{}={}; HttpOnly{secure}; SameSite=Lax; Path=/; Max-Age={}",
        name(state),
        token.expose_secret(),
        ABSOLUTE_LIFETIME.whole_seconds()
    ))
    .ok()
}

fn clear(state: &AppState) -> HeaderValue {
    let secure = if state.config.is_local_development() {
        ""
    } else {
        "; Secure"
    };
    HeaderValue::from_str(&format!(
        "{}=; HttpOnly{secure}; SameSite=Lax; Path=/; Max-Age=0",
        name(state)
    ))
    .unwrap_or_else(|_| HeaderValue::from_static("kaeso_session=; Max-Age=0"))
}

fn signed_out(state: &AppState, value: &str, max_age: Duration) -> HeaderValue {
    let (name, secure) = if state.config.is_local_development() {
        (DEV_SIGNED_OUT_NAME, "")
    } else {
        (SIGNED_OUT_NAME, "; Secure")
    };
    HeaderValue::from_str(&format!(
        "{name}={value}; HttpOnly{secure}; SameSite=Lax; Path=/; Max-Age={}",
        max_age.whole_seconds()
    ))
    .unwrap_or_else(|_| HeaderValue::from_static("kaeso_signed_out=; Max-Age=0"))
}

/// Tells the browser's next single sign-on that somebody signed out here, and when.
pub fn remember_sign_out(state: &AppState, at: OffsetDateTime) -> HeaderValue {
    signed_out(state, &at.unix_timestamp().to_string(), SIGNED_OUT_LIFETIME)
}

pub fn forget_sign_out(state: &AppState) -> HeaderValue {
    signed_out(state, "", Duration::ZERO)
}

pub fn signed_out_at(state: &AppState, headers: &HeaderMap) -> Option<OffsetDateTime> {
    let name = if state.config.is_local_development() {
        DEV_SIGNED_OUT_NAME
    } else {
        SIGNED_OUT_NAME
    };
    value_of(headers, name)
        .and_then(|v| v.parse().ok())
        .and_then(|t| OffsetDateTime::from_unix_timestamp(t).ok())
}

pub fn end_session(state: &AppState, headers: &mut HeaderMap, at: OffsetDateTime) {
    headers.append(header::SET_COOKIE, clear(state));
    headers.append(header::SET_COOKIE, remember_sign_out(state, at));
}
