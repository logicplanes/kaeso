use axum::Json;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use utoipa::ToSchema;

use crate::http::request_id;

const RECENT_SIGN_IN: &str = "This action needs a sign-in from the last 15 minutes; sign in again.";
const OTHER_SIGN_IN: &str =
    "You signed in with SSO; sign in with your password or a sign-in link to do this.";
const ORG_READ_ONLY: &str =
    "This organization is scheduled for deletion; nothing in it can be changed.";
const NOT_CARRIED: &str = "No request of this session goes through Kaeso, so it can't stop it.";

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("{message}")]
    InvalidRequest {
        message: String,
        param: Option<String>,
    },
    // Answered as `InvalidRequest`, with the host to enter in the address instead.
    #[error("{message}")]
    OtherHost {
        message: String,
        param: &'static str,
        host: &'static str,
    },
    #[error("{0}")]
    Authentication(String),
    #[error("{0}")]
    PermissionDenied(String),
    // Answered as `PermissionDenied`; its own variant so a caller that hides what an address
    // outside the allowed networks may not see tells it apart without reading the message.
    #[error("{0}")]
    AddressNotAllowed(String),
    #[error("{message}")]
    MissingRight {
        right: &'static str,
        message: String,
    },
    #[error("{RECENT_SIGN_IN}")]
    RecentSignInRequired,
    #[error("{OTHER_SIGN_IN}")]
    OtherSignInRequired,
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    MethodNotAllowed(String),
    #[error("{0}")]
    Conflict(String),
    #[error("{0}")]
    Stale(String),
    #[error("{ORG_READ_ONLY}")]
    OrgScheduledForDeletion,
    #[error("{NOT_CARRIED}")]
    SessionNotCarried,
    #[error("{message}")]
    RateLimited {
        message: String,
        retry_after: Option<u64>,
    },
    #[error("{0}")]
    TooLarge(String),
    #[error("{0}")]
    Unavailable(String),
    #[error("{message}")]
    Provider {
        status: StatusCode,
        message: String,
        retry_after: Option<u64>,
    },
    #[error("internal error: {0}")]
    Internal(String),
}

impl ApiError {
    pub fn invalid(param: &str, message: impl Into<String>) -> ApiError {
        ApiError::InvalidRequest {
            message: message.into(),
            param: Some(param.to_owned()),
        }
    }

    pub fn bad_request(message: impl Into<String>) -> ApiError {
        ApiError::InvalidRequest {
            message: message.into(),
            param: None,
        }
    }

    pub fn not_found(what: &str) -> ApiError {
        ApiError::NotFound(format!("No such {what}, or you cannot see it."))
    }

    pub fn internal(cause: impl std::fmt::Display) -> ApiError {
        ApiError::Internal(cause.to_string())
    }

    pub fn unavailable(message: &str, cause: impl std::fmt::Display) -> ApiError {
        tracing::warn!(error = %cause, "a backing service is unavailable");
        ApiError::Unavailable(message.to_owned())
    }

    pub fn kind(&self) -> &'static str {
        match self {
            ApiError::InvalidRequest { .. }
            | ApiError::OtherHost { .. }
            | ApiError::MethodNotAllowed(_) => "invalid_request",
            ApiError::Authentication(_) => "authentication",
            ApiError::PermissionDenied(_)
            | ApiError::AddressNotAllowed(_)
            | ApiError::MissingRight { .. } => "permission_denied",
            ApiError::RecentSignInRequired => "recent_sign_in_required",
            ApiError::OtherSignInRequired => "other_sign_in_required",
            ApiError::NotFound(_) => "not_found",
            ApiError::Conflict(_) | ApiError::Stale(_) => "conflict",
            ApiError::OrgScheduledForDeletion => "org_scheduled_for_deletion",
            ApiError::SessionNotCarried => "session_not_carried",
            ApiError::RateLimited { .. } => "rate_limited",
            ApiError::TooLarge(_) => "request_too_large",
            ApiError::Unavailable(_) => "unavailable",
            ApiError::Provider { .. } => "provider_error",
            ApiError::Internal(_) => "internal",
        }
    }

    pub fn status(&self) -> StatusCode {
        match self {
            ApiError::InvalidRequest { .. } | ApiError::OtherHost { .. } => StatusCode::BAD_REQUEST,
            ApiError::Authentication(_) => StatusCode::UNAUTHORIZED,
            ApiError::PermissionDenied(_)
            | ApiError::AddressNotAllowed(_)
            | ApiError::MissingRight { .. }
            | ApiError::RecentSignInRequired
            | ApiError::OtherSignInRequired => StatusCode::FORBIDDEN,
            ApiError::NotFound(_) => StatusCode::NOT_FOUND,
            ApiError::MethodNotAllowed(_) => StatusCode::METHOD_NOT_ALLOWED,
            ApiError::Conflict(_)
            | ApiError::OrgScheduledForDeletion
            | ApiError::SessionNotCarried => StatusCode::CONFLICT,
            ApiError::Stale(_) => StatusCode::PRECONDITION_FAILED,
            ApiError::RateLimited { .. } => StatusCode::TOO_MANY_REQUESTS,
            ApiError::TooLarge(_) => StatusCode::PAYLOAD_TOO_LARGE,
            ApiError::Unavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
            ApiError::Provider { status, .. } => *status,
            ApiError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "The error envelope.")]
pub struct ErrorEnvelope {
    #[doc = "The error."]
    pub error: ErrorBody,
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "An error.")]
pub struct ErrorBody {
    #[doc = "One of `invalid_request`, `authentication`, `permission_denied`,\n\
        `recent_sign_in_required`, `other_sign_in_required` (a session from the\n\
        SSO of an organization that doesn't manage the account, or an SSO\n\
        session for instance administration other than one from the org chosen\n\
        for instance admins, can't do this; sign in another way), `not_found`,\n\
        `conflict`, `session_not_carried` (a session none of whose requests went through\n\
        Kaeso, such as one a source reports, can't be stopped),\n\
        `org_scheduled_for_deletion`, `request_too_large`, `rate_limited`,\n\
        `unavailable`, `provider_error` (only the Playground's model\n\
        requests), `internal`."]
    #[schema(example = "not_found")]
    #[serde(rename = "type")]
    pub kind: String,
    #[doc = "What went wrong and what to do, for the person reading it."]
    #[schema(example = "No such project, or you cannot see it.")]
    pub message: String,
    #[doc = "The request field at fault, when there is one."]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub param: Option<String>,
    #[doc = "For an address that names Kaeso's own container, such as `localhost`: the\n\
        host that leads to the computer Kaeso runs on, when Kaeso may reach it."]
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(example = "host.docker.internal")]
    pub host: Option<String>,
    #[doc = "For `permission_denied`: the right the caller lacks, when one right\n\
        would allow the request (`orgs/{org}/rights/{right}/grantors` names\n\
        who can grant it)."]
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(example = "logs.export")]
    pub right: Option<String>,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = self.status();
        let kind = self.kind();
        let request = request_id::current()
            .map(|id| id.to_string())
            .unwrap_or_default();
        let mut right = None;
        let mut host = None;
        let (message, param, retry_after) = match self {
            ApiError::InvalidRequest { message, param } => (message, param, None),
            ApiError::OtherHost {
                message,
                param,
                host: h,
            } => {
                host = Some(h.to_owned());
                (message, Some(param.to_owned()), None)
            }
            ApiError::MissingRight { right: r, message } => {
                right = Some(r.to_owned());
                (message, None, None)
            }
            ApiError::RateLimited {
                message,
                retry_after,
            }
            | ApiError::Provider {
                message,
                retry_after,
                ..
            } => (message, None, retry_after),
            ApiError::RecentSignInRequired => (RECENT_SIGN_IN.to_owned(), None, None),
            ApiError::OtherSignInRequired => (OTHER_SIGN_IN.to_owned(), None, None),
            ApiError::OrgScheduledForDeletion => (ORG_READ_ONLY.to_owned(), None, None),
            ApiError::SessionNotCarried => {
                (NOT_CARRIED.to_owned(), Some("session".to_owned()), None)
            }
            ApiError::Internal(cause) => {
                tracing::error!(error = %cause, "internal error");
                (
                    format!(
                        "Something went wrong in the gateway; report request {request} to your admin."
                    ),
                    None,
                    None,
                )
            }
            ApiError::Authentication(m)
            | ApiError::PermissionDenied(m)
            | ApiError::AddressNotAllowed(m)
            | ApiError::NotFound(m)
            | ApiError::MethodNotAllowed(m)
            | ApiError::Conflict(m)
            | ApiError::Stale(m)
            | ApiError::TooLarge(m)
            | ApiError::Unavailable(m) => (m, None, None),
        };
        let body = ErrorEnvelope {
            error: ErrorBody {
                kind: kind.to_owned(),
                message,
                param,
                host,
                right,
            },
        };
        let mut response = (status, Json(body)).into_response();
        if let Some(secs) = retry_after
            && let Ok(v) = HeaderValue::from_str(&secs.to_string())
        {
            response.headers_mut().insert(header::RETRY_AFTER, v);
        }
        response
    }
}

pub const DATABASE_UNAVAILABLE: &str =
    "Kaeso cannot reach its database right now; try again shortly.";

/// A code from an authenticator app is made of the time, so a wrong clock refuses every one.
pub const SERVER_CLOCK_WRONG: &str =
    "That code isn't valid; this server's clock is wrong, so ask your admin to set it.";

pub const DATABASE_DISK_FULL: &str =
    "Kaeso's database has no room left on its disk; ask your admin to make room.";

impl From<kaeso_store::StoreError> for ApiError {
    fn from(e: kaeso_store::StoreError) -> ApiError {
        if e.is_postgres_disk_full() {
            return ApiError::unavailable(DATABASE_DISK_FULL, e);
        }
        if e.is_unavailable() {
            return ApiError::unavailable(DATABASE_UNAVAILABLE, e);
        }
        ApiError::Internal(e.to_string())
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(e: sqlx::Error) -> ApiError {
        kaeso_store::StoreError::from(e).into()
    }
}

impl From<kaeso_core::rights::GrantExceedsHolder> for ApiError {
    fn from(e: kaeso_core::rights::GrantExceedsHolder) -> ApiError {
        ApiError::PermissionDenied(e.to_string())
    }
}

impl From<kaeso_core::rights::MissingDependency> for ApiError {
    fn from(e: kaeso_core::rights::MissingDependency) -> ApiError {
        ApiError::invalid("rights", e.to_string())
    }
}

impl From<kaeso_core::rights::StrandedHolders> for ApiError {
    fn from(e: kaeso_core::rights::StrandedHolders) -> ApiError {
        ApiError::invalid("rights", e.to_string())
    }
}

impl From<kaeso_core::rights::GrantCheckError> for ApiError {
    fn from(e: kaeso_core::rights::GrantCheckError) -> ApiError {
        match e {
            kaeso_core::rights::GrantCheckError::Exceeds(e) => e.into(),
            kaeso_core::rights::GrantCheckError::Dependency(e) => e.into(),
        }
    }
}

pub async fn unknown_endpoint() -> ApiError {
    ApiError::NotFound("No such endpoint in the Platform API.".into())
}

pub async fn method_not_allowed(method: axum::http::Method) -> ApiError {
    ApiError::MethodNotAllowed(format!(
        "This endpoint does not accept `{method}` requests."
    ))
}

pub type ApiResult<T> = Result<T, ApiError>;

#[cfg(test)]
mod tests {
    use super::*;
    use kaeso_store::StoreError;

    fn answer(e: StoreError) -> (StatusCode, String) {
        let e = ApiError::from(e);
        (e.status(), e.to_string())
    }

    #[test]
    fn an_address_outside_the_allowed_networks_answers_as_a_permission_refusal() {
        let message = "This agent is not allowed from `192.0.2.1` here; ask an admin to add it.";
        let typed = ApiError::AddressNotAllowed(message.to_owned());
        let plain = ApiError::PermissionDenied(message.to_owned());
        assert_eq!(
            (typed.status(), typed.kind(), typed.to_string()),
            (plain.status(), plain.kind(), plain.to_string())
        );
        assert_eq!(typed.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn a_refused_address_names_the_host_that_works() {
        let refused = ApiError::OtherHost {
            message: "Enter another address.".to_owned(),
            param: "base_url",
            host: "host.docker.internal",
        };
        let response = refused.into_response();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let body = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap();
        let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["error"]["type"], "invalid_request");
        assert_eq!(body["error"]["param"], "base_url");
        assert_eq!(body["error"]["host"], "host.docker.internal");
    }

    #[test]
    fn outages_of_every_store_answer_503_and_bad_queries_500() {
        let refused = || std::io::Error::from(std::io::ErrorKind::ConnectionRefused);
        for down in [
            StoreError::Postgres(sqlx::Error::PoolTimedOut),
            StoreError::ClickHouse(clickhouse::error::Error::Network(Box::new(refused()))),
            StoreError::Valkey(redis::RedisError::from(refused())),
        ] {
            assert_eq!(
                answer(down),
                (StatusCode::SERVICE_UNAVAILABLE, DATABASE_UNAVAILABLE.into())
            );
        }
        for bug in [
            StoreError::Postgres(sqlx::Error::RowNotFound),
            StoreError::ClickHouse(clickhouse::error::Error::BadResponse("Code: 62".into())),
            StoreError::Valkey(redis::RedisError::from((
                redis::ErrorKind::UnexpectedReturnType,
                "not a string",
            ))),
        ] {
            assert_eq!(answer(bug).0, StatusCode::INTERNAL_SERVER_ERROR);
        }
    }
}
