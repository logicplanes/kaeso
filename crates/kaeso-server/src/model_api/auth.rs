use std::net::IpAddr;
use std::sync::Arc;

use axum::http::HeaderMap;
use kaeso_core::rights::ProjectRight;
use kaeso_kpp::{ErrorKind, KppError};
use kaeso_store::pg::keys::KeyAuth;

use super::errors::error;
use crate::auth::key_failures::{Gate, Throttled};
use crate::auth::keys::{self, Blocked, KeyCaller, LookupError, Refusal};
use crate::auth::model_tokens;
use crate::state::AppState;

pub fn presented(headers: &HeaderMap) -> Option<&str> {
    for name in ["x-api-key", "x-goog-api-key", "xi-api-key"] {
        if let Some(v) = headers.get(name).and_then(|v| v.to_str().ok()) {
            return Some(v.trim());
        }
    }
    headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(keys::bearer)
}

pub struct Refused {
    pub err: KppError,
    /// The key whose allowlist left the caller's address out, so the refusal can be logged.
    pub blocked: Option<Blocked>,
}

impl From<KppError> for Refused {
    fn from(err: KppError) -> Self {
        Refused { err, blocked: None }
    }
}

pub async fn authenticate(
    state: &AppState,
    headers: &HeaderMap,
    client: Option<IpAddr>,
) -> Result<Arc<KeyAuth>, KppError> {
    identify(state, headers, client)
        .await
        .map(|(key, _)| key)
        .map_err(|r| r.err)
}

fn looks_like_token(value: &str) -> bool {
    !value.starts_with("sk-kso-") && value.matches('.').count() == 2
}

/// The headers an identity provider token may come in, as coding tools send a key: Claude Code's
/// key helper fills both `x-api-key` and `authorization`, Gemini CLI `x-goog-api-key`.
const TOKEN_HEADERS: [&str; 3] = ["authorization", "x-api-key", "x-goog-api-key"];

pub(crate) enum Carried<'a> {
    /// No token: a key, or nothing.
    None,
    Token(&'a str),
    /// A token, with one of its headers sent twice.
    Repeated,
}

/// The identity provider token a request carries in place of a key. Every header that carries a
/// value must carry the same token; empty ones are left out.
pub(crate) fn token_in(headers: &HeaderMap) -> Carried<'_> {
    let mut first: Option<&str> = None;
    let mut repeated = false;
    for name in TOKEN_HEADERS {
        let mut sent = headers.get_all(name).iter();
        let Some(value) = sent.next() else { continue };
        repeated |= sent.next().is_some();
        let Ok(value) = value.to_str() else {
            return Carried::None;
        };
        let value = if name == "authorization" {
            match keys::bearer(value) {
                Some(bearer) => bearer.trim(),
                None => return Carried::None,
            }
        } else {
            value.trim()
        };
        if value.is_empty() {
            continue;
        }
        match first {
            None => first = Some(value),
            Some(f) if f == value => {}
            Some(_) => return Carried::None,
        }
    }
    match first {
        Some(token) if looks_like_token(token) && repeated => Carried::Repeated,
        Some(token) if looks_like_token(token) => Carried::Token(token),
        _ => Carried::None,
    }
}

/// The caller of a model request: a Kaeso API key, or a member's identity provider token, and
/// whether it was a token.
pub async fn identify(
    state: &AppState,
    headers: &HeaderMap,
    client: Option<IpAddr>,
) -> Result<(Arc<KeyAuth>, bool), Refused> {
    let token = match token_in(headers) {
        Carried::Token(token) => token,
        Carried::Repeated => return Err(refused_token(model_tokens::Refused::Invalid)),
        Carried::None => {
            let Some(secret) = presented(headers).filter(|s| !s.is_empty()) else {
                return Err(missing_key().into());
            };
            return identify_secret(state, secret, client)
                .await
                .map(|key| (key, false));
        }
    };
    let mut projects = headers.get_all("x-kaeso-project").iter();
    let project = match (projects.next(), projects.next()) {
        (None, _) => None,
        (Some(one), None) => Some(
            one.to_str()
                .map_err(|_| refused_token(model_tokens::Refused::Invalid))?,
        ),
        (Some(_), Some(_)) => return Err(refused_token(model_tokens::Refused::Invalid)),
    };
    identify_token(state, project, token, client)
        .await
        .map(|key| (key, true))
}

/// Checks a member's identity provider token, for `project` or the one project that takes it.
/// Only tokens nobody signed count against the address: Open WebUI sends every member's token
/// from one address, so a member without access or an expired token never blocks everyone else.
async fn identify_token(
    state: &AppState,
    project: Option<&str>,
    token: &str,
    client: Option<IpAddr>,
) -> Result<Arc<KeyAuth>, Refused> {
    let refusal = |reason: model_tokens::Refused| {
        let label = match &reason {
            model_tokens::Refused::Invalid => "invalid",
            model_tokens::Refused::Ambiguous => "ambiguous",
            model_tokens::Refused::Expired => "expired",
            model_tokens::Refused::Member => "member",
            model_tokens::Refused::Client => "client",
            model_tokens::Refused::Address(_) => "address",
            model_tokens::Refused::Unavailable => "unavailable",
        };
        metrics::counter!(crate::metrics::AUTH_FAILURES, "method" => "identity_provider_token", "reason" => label)
            .increment(1);
        refused_token(reason)
    };
    let gate = Gate::new(state, client);
    if let Some(gate) = &gate
        && let Err(throttled) = gate.check().await
    {
        return Err(too_many_failures(throttled));
    }
    match model_tokens::authenticate(state, project, token, client).await {
        Ok(key) => Ok(Arc::new(key)),
        Err(reason) => {
            if matches!(reason, model_tokens::Refused::Invalid)
                && let Some(gate) = &gate
                && let Err(throttled) = gate.failed().await
            {
                return Err(too_many_failures(throttled));
            }
            Err(refusal(reason))
        }
    }
}

/// The refusal of a token that isn't valid, or not for the project.
pub(crate) fn invalid_token() -> KppError {
    refused_token(model_tokens::Refused::Invalid).err
}

fn too_many_failures(throttled: Throttled) -> Refused {
    metrics::counter!(crate::metrics::AUTH_FAILURES, "method" => "identity_provider_token", "reason" => "throttled")
        .increment(1);
    error(ErrorKind::RateLimited, 429, throttled.message())
        .with_retry_after(throttled.duration())
        .into()
}

fn refused_token(reason: model_tokens::Refused) -> Refused {
    match reason {
        model_tokens::Refused::Address(blocked) => Refused {
            err: error(
                ErrorKind::PermissionDenied,
                403,
                keys::not_allowed_from(blocked.address),
            ),
            blocked: Some(blocked),
        },
        model_tokens::Refused::Invalid | model_tokens::Refused::Expired => error(
            ErrorKind::Authentication,
            401,
            "The identity provider token or project is invalid.",
        )
        .into(),
        model_tokens::Refused::Ambiguous => error(
            ErrorKind::Authentication,
            401,
            "Several projects take this token; name one in `x-kaeso-project`.",
        )
        .into(),
        model_tokens::Refused::Member => error(
            ErrorKind::Authentication,
            401,
            "Sign in to Kaeso through SSO and ask a project admin for model access.",
        )
        .into(),
        model_tokens::Refused::Client => error(
            ErrorKind::Authentication,
            401,
            "This app may not use identity provider tokens here; ask a project admin to add its client ID.",
        )
        .into(),
        model_tokens::Refused::Unavailable => error(
            ErrorKind::Overloaded,
            503,
            "Kaeso cannot check identity provider tokens right now. Try again shortly.",
        )
        .into(),
    }
}

pub fn missing_key() -> KppError {
    metrics::counter!(crate::metrics::AUTH_FAILURES, "method" => "api_key", "reason" => "missing")
        .increment(1);
    error(
        ErrorKind::Authentication,
        401,
        "Send a Kaeso API key as `Authorization: Bearer <key>`, `x-api-key`, `x-goog-api-key` or `xi-api-key`.",
    )
}

/// Checks what an OpenAI Realtime socket was opened with, a key or a member's token for
/// `project`, when it opens and again while it runs: a token that expires ends the session as a
/// disabled key does.
pub async fn authenticate_socket(
    state: &AppState,
    secret: &str,
    project: Option<&str>,
    client: Option<IpAddr>,
) -> Result<Arc<KeyAuth>, KppError> {
    if !looks_like_token(secret) {
        return authenticate_secret(state, secret, client).await;
    }
    identify_token(state, project, secret, client)
        .await
        .map_err(|r| r.err)
}

/// Checks a key an app sent some other way than in a header, such as in the first message of
/// an ElevenLabs socket.
pub async fn authenticate_secret(
    state: &AppState,
    secret: &str,
    client: Option<IpAddr>,
) -> Result<Arc<KeyAuth>, KppError> {
    identify_secret(state, secret, client)
        .await
        .map_err(|r| r.err)
}

async fn identify_secret(
    state: &AppState,
    secret: &str,
    client: Option<IpAddr>,
) -> Result<Arc<KeyAuth>, Refused> {
    let found = match keys::authenticate(state, secret, client).await {
        Ok(found) => found,
        Err(LookupError::Throttled(t)) => {
            metrics::counter!(crate::metrics::AUTH_FAILURES, "method" => "api_key", "reason" => "throttled").increment(1);
            return Err(error(ErrorKind::RateLimited, 429, t.message())
                .with_retry_after(t.duration())
                .into());
        }
        Err(LookupError::Store(e)) => {
            tracing::error!(error = %e, "key lookup failed");
            return Err(error(
                ErrorKind::ProviderError,
                503,
                "Kaeso cannot check API keys right now. Try again shortly.",
            )
            .into());
        }
    };
    let key = match found {
        Ok(KeyCaller::Project(k)) => k,
        Ok(KeyCaller::Org(_)) => {
            return Err(error(
                ErrorKind::PermissionDenied,
                403,
                "Org platform keys manage Kaeso through the Platform API and cannot call models. Use a project API key.",
            )
            .into());
        }
        Err(refusal @ Refusal::Address(blocked)) => {
            return Err(Refused {
                err: error(ErrorKind::PermissionDenied, 403, refusal.message()),
                blocked: Some(blocked),
            });
        }
        Err(refusal) => {
            metrics::counter!(crate::metrics::AUTH_FAILURES, "method" => "api_key", "reason" => "refused").increment(1);
            return Err(error(ErrorKind::Authentication, 401, refusal.message()).into());
        }
    };
    if !key.inference {
        return Err(error(
            ErrorKind::PermissionDenied,
            403,
            "This API key has Platform API access only. Create a key with inference access to call models.",
        )
        .into());
    }
    if !keys::project_rights(&key).contains(ProjectRight::ApiRequest) {
        return Err(error(
            ErrorKind::PermissionDenied,
            403,
            "The owner of this API key may not call models in its project (the right `api.request` is missing).",
        )
        .into());
    }
    Ok(key)
}
