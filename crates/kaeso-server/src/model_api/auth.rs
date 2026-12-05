use std::net::IpAddr;
use std::sync::Arc;

use axum::http::HeaderMap;
use kaeso_core::rights::ProjectRight;
use kaeso_kpp::{ErrorKind, KppError};
use kaeso_store::pg::keys::KeyAuth;

use super::errors::error;
use crate::auth::keys::{self, Blocked, KeyCaller, LookupError, Refusal};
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
    identify(state, headers, client).await.map_err(|r| r.err)
}

pub async fn identify(
    state: &AppState,
    headers: &HeaderMap,
    client: Option<IpAddr>,
) -> Result<Arc<KeyAuth>, Refused> {
    let Some(secret) = presented(headers).filter(|s| !s.is_empty()) else {
        return Err(missing_key().into());
    };
    identify_secret(state, secret, client).await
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
