use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use bytes::Bytes;
use kaeso_core::id::RequestId;
use kaeso_kpp::{DialectId, ErrorKind, KppError};
use serde::Deserialize;
use serde_json::json;
use time::format_description::well_known::Rfc3339;

use super::errors::{Served, error, respond};
use crate::http::client_ip::ClientIp;
use crate::services::feedback::{self, Author, Score};
use crate::state::AppState;

// Feedback is Kaeso's own endpoint; its errors take OpenAI's shape, which every SDK that can
// send to a custom path reads.
const D: DialectId = DialectId::OpenAiChat;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    request_id: String,
    score: Score,
    name: Option<String>,
    comment: Option<String>,
    user: Option<String>,
}

fn invalid(param: &str, message: impl Into<String>) -> KppError {
    error(ErrorKind::InvalidRequest, 400, message).with_param(param)
}

fn unavailable() -> KppError {
    error(
        ErrorKind::ProviderError,
        503,
        "Kaeso cannot record feedback right now. Try again shortly.",
    )
}

fn no_request(id: &str) -> KppError {
    error(
        ErrorKind::NotFound,
        404,
        format!("No logged request found with id '{id}' in this key's project."),
    )
    .with_param("request_id")
}

async fn record(
    state: &AppState,
    headers: &HeaderMap,
    ip: ClientIp,
    body: &Bytes,
) -> Result<serde_json::Value, KppError> {
    let key = super::auth::authenticate(state, headers, ip.0).await?;
    let req: Create = serde_json::from_slice(body).map_err(|e| {
        error(
            ErrorKind::InvalidRequest,
            400,
            format!("The feedback isn't valid: {e}."),
        )
    })?;
    let given = feedback::check(req.score, req.name, req.comment, req.user)
        .map_err(|e| invalid(e.param(), e.message()))?;
    let id: RequestId = req
        .request_id
        .parse()
        .map_err(|_| no_request(&req.request_id))?;
    let Some(clickhouse) = state.clickhouse.as_ref() else {
        return Err(error(
            ErrorKind::InvalidRequest,
            409,
            "Request logs are off on this install, so there is no request to score.",
        ));
    };
    let failed = |e: kaeso_store::StoreError| {
        tracing::error!(error = %e, "cannot read or write feedback");
        unavailable()
    };
    let of = feedback::request(state, clickhouse, key.org_id, key.project_id, id.uuid())
        .await
        .map_err(failed)?
        .ok_or_else(|| no_request(&req.request_id))?;
    let row = feedback::set(state, clickhouse, &of, &given, Author::Key(key.id))
        .await
        .map_err(failed)?;
    Ok(json!({
        "object": "feedback",
        "request_id": id.to_string(),
        "name": row.name,
        "score": row.score,
        "updated_at": row.updated_at.format(&Rfc3339).unwrap_or_default(),
    }))
}

pub(super) async fn create(
    State(state): State<AppState>,
    ip: ClientIp,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    match record(&state, &headers, ip, &body).await {
        Ok(v) => {
            let mut resp = Response::new(Body::from(v.to_string()));
            *resp.status_mut() = StatusCode::OK;
            resp.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/json"),
            );
            resp
        }
        Err(e) => respond(D, &e, &Served::default()),
    }
}
