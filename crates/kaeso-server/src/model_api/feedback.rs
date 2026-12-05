use std::time::Duration;

use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use bytes::Bytes;
use kaeso_core::id::RequestId;
use kaeso_kpp::{DialectId, ErrorKind, KppError, Retry};
use serde_json::{Map, Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::errors::{Served, error, respond};
use crate::http::client_ip::ClientIp;
use crate::services::feedback::{self, Author, Invalid, Score};
use crate::state::AppState;

// Feedback is Kaeso's own endpoint; its errors take OpenAI's shape, which every SDK that can
// send to a custom path reads.
const D: DialectId = DialectId::OpenAiChat;

const FIELDS: [&str; 5] = ["request_id", "score", "name", "comment", "user"];

// A request is logged once its reply ends and the gateway that served it writes its log
// buffer (every second by default), so a 404 for an id this young says `x-should-retry`.
const STILL_ARRIVING: time::Duration = time::Duration::minutes(10);
const RETRY_AFTER: Duration = Duration::from_secs(1);

struct Create {
    request_id: RequestId,
    given: feedback::Feedback,
}

fn invalid(param: &str, message: impl Into<String>) -> KppError {
    error(ErrorKind::InvalidRequest, 400, message).with_param(param)
}

fn refused(e: Invalid) -> KppError {
    invalid(e.param(), e.message())
}

fn text(
    fields: &mut Map<String, Value>,
    name: &str,
    wrong: Invalid,
) -> Result<Option<String>, KppError> {
    match fields.remove(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s)),
        Some(_) => Err(refused(wrong)),
    }
}

fn read(body: &[u8]) -> Result<Create, KppError> {
    let Ok(Value::Object(mut fields)) = serde_json::from_slice::<Value>(body) else {
        return Err(error(
            ErrorKind::InvalidRequest,
            400,
            "The body must be a JSON object.",
        ));
    };
    if let Some(other) = fields.keys().find(|k| !FIELDS.contains(&k.as_str())) {
        return Err(invalid(
            other,
            "The feedback takes only `request_id`, `score`, `name`, `comment` and `user`.",
        ));
    }
    let request_id = match fields.remove("request_id") {
        Some(Value::String(s)) => s.parse::<RequestId>().ok(),
        _ => None,
    }
    .ok_or_else(|| {
        invalid(
            "request_id",
            "`request_id` must be a request id, `req_…`, from a reply's `kaeso-request-id` header.",
        )
    })?;
    let score = match fields.remove("score") {
        Some(Value::Bool(b)) => Score::Boolean(b),
        Some(Value::Number(n)) => Score::Number(n.as_f64().unwrap_or(f64::NAN)),
        _ => return Err(refused(Invalid::Score)),
    };
    let name = text(&mut fields, "name", Invalid::Name)?;
    let comment = text(&mut fields, "comment", Invalid::Comment)?;
    let user = text(&mut fields, "user", Invalid::User)?;
    let given = feedback::check(score, name, comment, user).map_err(refused)?;
    Ok(Create { request_id, given })
}

fn unavailable() -> KppError {
    error(
        ErrorKind::ProviderError,
        503,
        "Kaeso cannot record feedback right now. Try again shortly.",
    )
}

fn no_request(id: RequestId, now: OffsetDateTime) -> KppError {
    let made = id.uuid().get_timestamp().and_then(|t| {
        let (s, ns) = t.to_unix();
        OffsetDateTime::from_unix_timestamp(i64::try_from(s).ok()?)
            .ok()
            .map(|at| at + time::Duration::nanoseconds(i64::from(ns)))
    });
    let young =
        made.is_some_and(|at| at > now - STILL_ARRIVING && at < now + time::Duration::minutes(1));
    if young {
        error(
            ErrorKind::NotFound,
            404,
            format!(
                "Request `{id}` isn't in the request log of this key's project yet; send the score once its reply has ended."
            ),
        )
        .with_param("request_id")
        .with_retry(Retry::Helps)
        .with_retry_after(RETRY_AFTER)
    } else {
        error(
            ErrorKind::NotFound,
            404,
            format!("Request `{id}` isn't in the request log of this key's project."),
        )
        .with_param("request_id")
    }
}

async fn record(
    state: &AppState,
    headers: &HeaderMap,
    ip: ClientIp,
    body: &Bytes,
) -> Result<Value, KppError> {
    let key = super::auth::authenticate(state, headers, ip.0).await?;
    let Create { request_id, given } = read(body)?;
    let Some(clickhouse) = state.clickhouse.as_ref() else {
        return Err(error(
            ErrorKind::NotFound,
            404,
            "Request logs are off on this install, so there is no request to score.",
        )
        .with_param("request_id"));
    };
    let failed = |e: kaeso_store::StoreError| {
        tracing::error!(error = %e, "cannot read or write feedback");
        unavailable()
    };
    let of = feedback::request(
        state,
        clickhouse,
        key.org_id,
        key.project_id,
        request_id.uuid(),
    )
    .await
    .map_err(failed)?
    .ok_or_else(|| no_request(request_id, OffsetDateTime::now_utc()))?;
    let row = feedback::set(state, clickhouse, &of, &given, Author::Key(key.id))
        .await
        .map_err(failed)?;
    Ok(json!({
        "object": "feedback",
        "request_id": request_id.to_string(),
        "name": row.name,
        "score": row.score,
        "kind": row.kind,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn refusal(body: &str) -> KppError {
        read(body.as_bytes())
            .err()
            .unwrap_or_else(|| panic!("{body} was taken"))
    }

    #[test]
    fn a_body_names_the_field_it_gets_wrong() {
        let id = RequestId::new();
        for (body, param) in [
            ("[]".to_owned(), None),
            ("not json".to_owned(), None),
            (
                format!(r#"{{"request_id":"{id}","score":1,"extra":true}}"#),
                Some("extra"),
            ),
            (r#"{"score":1}"#.to_owned(), Some("request_id")),
            (
                r#"{"request_id":7,"score":1}"#.to_owned(),
                Some("request_id"),
            ),
            (
                r#"{"request_id":"not-an-id","score":1}"#.to_owned(),
                Some("request_id"),
            ),
            (format!(r#"{{"request_id":"{id}"}}"#), Some("score")),
            (
                format!(r#"{{"request_id":"{id}","score":"good"}}"#),
                Some("score"),
            ),
            (format!(r#"{{"request_id":"{id}","score":1e400}}"#), None),
            (
                format!(r#"{{"request_id":"{id}","score":1,"name":3}}"#),
                Some("name"),
            ),
            (
                format!(r#"{{"request_id":"{id}","score":1,"comment":[]}}"#),
                Some("comment"),
            ),
            (
                format!(r#"{{"request_id":"{id}","score":1,"user":{{}}}}"#),
                Some("user"),
            ),
        ] {
            let e = refusal(&body);
            assert_eq!(e.status, Some(400), "{body}");
            assert_eq!(e.param.as_deref(), param, "{body}");
            assert!(e.message.ends_with('.'), "{}", e.message);
        }
    }

    #[test]
    fn nulls_are_left_out_and_a_boolean_keeps_its_kind() {
        let id = RequestId::new();
        let read = read(
            format!(
                r#"{{"request_id":"{id}","score":false,"name":null,"comment":null,"user":null}}"#
            )
            .as_bytes(),
        )
        .unwrap_or_else(|e| panic!("{}", e.message));
        assert_eq!(read.request_id, id);
        assert_eq!(read.given.name, "score");
        assert_eq!(read.given.score, Score::Boolean(false));
        assert_eq!(
            (read.given.comment.as_str(), read.given.end_user.as_str()),
            ("", "")
        );
    }

    #[test]
    fn only_a_young_request_is_worth_asking_for_again() {
        let now = OffsetDateTime::now_utc();
        let young = no_request(RequestId::new(), now);
        assert_eq!(young.retry, Some(Retry::Helps));
        assert_eq!(young.retry_after, Some(RETRY_AFTER));
        assert_eq!(young.param.as_deref(), Some("request_id"));
        let old = RequestId::from_uuid(uuid::Uuid::new_v7(uuid::Timestamp::from_unix(
            uuid::NoContext,
            1_700_000_000,
            0,
        )));
        let old = no_request(old, now);
        assert_eq!((old.retry, old.retry_after), (None, None));
        assert_eq!(old.status, Some(404));
    }
}
