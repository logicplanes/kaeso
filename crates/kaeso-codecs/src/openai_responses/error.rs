use kaeso_kpp::{DialectId, ErrorKind, KppError, Origin};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::codec::{EncodedError, HeaderList, parse_retry_after};
use crate::wire::Short;

#[derive(Debug, Deserialize)]
struct ErrorResponse {
    error: ErrorObject,
}

#[derive(Debug, Deserialize)]
struct ErrorObject {
    #[serde(default)]
    message: Option<String>,
    #[serde(default, rename = "type")]
    ty: Option<String>,
    #[serde(default)]
    param: Option<Value>,
    #[serde(default)]
    code: Option<Value>,
}

const BILLING: &[&str] = &[
    "insufficient_quota",
    "credit_balance_exhausted",
    "organization_spend_limit_exceeded",
    "project_spend_limit_exceeded",
    "organization_usage_limit_exceeded",
    "billing_hard_limit_reached",
    "billing_not_active",
    "subscription_sharing_usage_limit_exceeded",
    // The limit an admin of a ChatGPT Business workspace set for a member. OpenAI's guide doesn't
    // list it; OpenCode and pi know it (`fixtures/openai_responses/errors/README.md`).
    "subscription_sharing_workplace_individual_usage_limit_exceeded",
    // Moonshot's 429 for an empty balance or a disabled account:
    // https://platform.kimi.ai/docs/api/errors
    "exceeded_current_quota_error",
    // StepFun's 429s for a project or member that used up its share of an organization's
    // credit: https://platform.stepfun.com/docs/zh/api-reference/error-codes
    "project_credit_limit_exceeded",
    "member_project_credit_limit_exceeded",
    // A gateway's used-up budget as Codex reads it, such as another Kaeso's
    // (openai/codex `codex-rs/codex-api/src/api_bridge.rs`).
    "spend_limit_reached",
];

// How OpenAI opens its 401 for a key that works but lacks the right for the endpoint, such as a
// restricted key without Model capabilities. OpenAI's own CLI reads this opening and the two codes
// in `kind_for_code` (openai/openai-cli v1.65.0 `internal/app/api_permission_errors.go`).
const MISSING_SCOPES: &str =
    "You have insufficient permissions for this operation. Missing scopes: ";

// How SpaceX opens its refusal of an account without credit, which it sends as 402 or as 403.
const OUT_OF_CREDITS: &str = "You have run out of credits";

pub(crate) fn kind_for_code(code: &str) -> Option<ErrorKind> {
    Some(match code {
        "context_length_exceeded" => ErrorKind::ContextTooLong,
        "missing_scope" | "insufficient_permissions" => ErrorKind::PermissionDenied,
        c if BILLING.contains(&c) => ErrorKind::Billing,
        "server_is_overloaded" | "service_unavailable_error" | "engine_overloaded_error" => {
            ErrorKind::Overloaded
        }
        "content_policy_violation"
        | "content_filter"
        | "bio_policy"
        | "cyber_policy"
        | "misalignment_policy_violation"
        | "image_content_policy_violation" => ErrorKind::ContentFiltered,
        "rate_limit_exceeded" | "rate_limit_error" | "slow_down" => ErrorKind::RateLimited,
        "server_error" => ErrorKind::ProviderError,
        "vector_store_timeout" => ErrorKind::Timeout,
        "invalid_prompt" | "invalid_request_error" => ErrorKind::InvalidRequest,
        c if c.starts_with("invalid_image") || c.starts_with("image_") || c.ends_with("_image") => {
            ErrorKind::InvalidRequest
        }
        // Tencent TokenHub's six-digit codes, where its HTTP status alone says less: input
        // beyond the context and an unknown model both answer 400, a content filter 451
        // (https://cloud.tencent.com/document/product/1823/131595).
        "400003" => ErrorKind::ContextTooLong,
        "400004" => ErrorKind::NotFound,
        "451001" => ErrorKind::ContentFiltered,
        // Jina AI's codes, where its status alone says less: an empty balance answers 403 and a
        // token limit or an unknown model 400 (https://docs.jina.ai/api.md, Errors).
        "AUTHZ_INSUFFICIENT_BALANCE" => ErrorKind::Billing,
        "INPUT_TOKEN_LIMIT_EXCEEDED" => ErrorKind::ContextTooLong,
        "INPUT_MODEL_NOT_FOUND" => ErrorKind::NotFound,
        // Baidu Qianfan's codes, where its status says less: too long an input answers 400, an
        // account in arrears and a withdrawn model 403
        // (https://cloud.baidu.com/doc/qianfan-api/s/rmwbl43x7).
        "tokens_too_long" | "characters_too_long" => ErrorKind::ContextTooLong,
        "account_overdue" => ErrorKind::Billing,
        "model_offline" => ErrorKind::NotFound,
        _ => return None,
    })
}

pub(crate) fn kind_for(status: Option<u16>, ty: Option<&str>, code: Option<&str>) -> ErrorKind {
    let by_code = |strong_only: bool| {
        [code, ty].into_iter().flatten().find_map(|c| {
            kind_for_code(c).filter(|k| {
                !strong_only
                    || !matches!(
                        k,
                        ErrorKind::ProviderError
                            | ErrorKind::InvalidRequest
                            | ErrorKind::RateLimited
                    )
            })
        })
    };
    if let Some(kind) = by_code(true) {
        return kind;
    }
    match status {
        Some(400 | 409 | 422) => ErrorKind::InvalidRequest,
        Some(401) => ErrorKind::Authentication,
        Some(402) => ErrorKind::Billing,
        Some(403) => ErrorKind::PermissionDenied,
        // Providers answer 410 for a model or feature they retired.
        Some(404 | 410) => ErrorKind::NotFound,
        Some(413) => ErrorKind::RequestTooLarge,
        Some(429) => ErrorKind::RateLimited,
        Some(408 | 504) => ErrorKind::Timeout,
        Some(503) => ErrorKind::Overloaded,
        Some(_) => ErrorKind::ProviderError,
        None => by_code(false).unwrap_or(ErrorKind::ProviderError),
    }
}

/// The kind of an error with a message. The message counts only for OpenAI's 401 for a missing
/// right where it comes without a code, which always goes before it, and for a 403 that says the
/// account is out of credit.
pub(crate) fn kind_of(
    status: Option<u16>,
    ty: Option<&str>,
    code: Option<&str>,
    message: Option<&str>,
) -> ErrorKind {
    if status == Some(401)
        && code.is_none()
        && message.is_some_and(|m| m.starts_with(MISSING_SCOPES))
    {
        return ErrorKind::PermissionDenied;
    }
    match kind_for(status, ty, code) {
        ErrorKind::PermissionDenied
            if status == Some(403) && message.is_some_and(|m| m.starts_with(OUT_OF_CREDITS)) =>
        {
            ErrorKind::Billing
        }
        kind => kind,
    }
}

pub(crate) fn decode(
    dialect: DialectId,
    status: u16,
    headers: &HeaderList,
    body: &[u8],
) -> KppError {
    let origin = Origin::new(dialect);
    let value: Option<Value> = serde_json::from_slice(body).ok();
    let parsed = value
        .as_ref()
        .and_then(|v| ErrorResponse::deserialize(v).ok());
    let mut err = match parsed {
        Some(ErrorResponse { error: e }) => {
            let code = e.code.as_ref().and_then(Value::as_str);
            let kind = kind_of(Some(status), e.ty.as_deref(), code, e.message.as_deref());
            let message = e.message.filter(|m| !m.is_empty()).unwrap_or_else(|| {
                format!("The provider returned HTTP {status} without a message.")
            });
            let mut err = KppError::new(kind, message);
            if let Some(Value::String(p)) = e.param {
                err = err.with_param(p);
            }
            err
        }
        None => match (
            value.as_ref().and_then(|v| {
                crate::cloudflare::envelope_message(v).or_else(|| crate::ionos::envelope_message(v))
            }),
            // A bare `error` or `message`, or FastAPI's `detail` (Voyage AI, Jina AI) outside an
            // RFC 9457 problem document, whose `title` belongs with it.
            value.as_ref().and_then(|v| {
                v.get("error")
                    .or_else(|| v.get("message"))
                    .or_else(|| v.get("title").is_none().then(|| v.get("detail")).flatten())
            }),
        ) {
            (Some(message), _) => KppError::new(kind_for(Some(status), None, None), message),
            (None, Some(Value::String(message))) if !message.trim().is_empty() => {
                // A bare `code` beside the text, as Jina AI sends it.
                let code = value
                    .as_ref()
                    .and_then(|v| v.get("code"))
                    .and_then(Value::as_str);
                let kind = kind_of(Some(status), None, code, Some(message));
                KppError::new(kind, message.clone())
            }
            _ => {
                let text = String::from_utf8_lossy(body);
                KppError::new(
                    kind_for(Some(status), None, None),
                    format!(
                        "The provider returned HTTP {status} with a body Kaeso could not read: {}",
                        Short(text.trim(), 300)
                    ),
                )
            }
        },
    };
    err = err.with_status(status).with_origin(origin);
    err = err.with_raw(
        value.unwrap_or_else(|| Value::String(String::from_utf8_lossy(body).into_owned())),
    );
    if let Some(retry) = parse_retry_after(headers) {
        err = err.with_retry_after(retry);
    }
    err
}

pub(crate) fn wire_for_kind(err: &KppError) -> (u16, &'static str, Option<&'static str>) {
    match &err.kind {
        ErrorKind::InvalidRequest => (400, "invalid_request_error", None),
        ErrorKind::Authentication => (401, "invalid_request_error", None),
        ErrorKind::PermissionDenied => (403, "request_forbidden", None),
        ErrorKind::NotFound => (404, "invalid_request_error", None),
        ErrorKind::RequestTooLarge => (413, "invalid_request_error", None),
        // A limit that lasts until a budget or plan resets is a used-up quota, which OpenAI
        // answers with `insufficient_quota` and its clients don't retry.
        ErrorKind::RateLimited if err.retry == Some(kaeso_kpp::Retry::AfterReset) => {
            (429, "insufficient_quota", Some("insufficient_quota"))
        }
        ErrorKind::RateLimited => (429, "rate_limit_error", Some("rate_limit_exceeded")),
        ErrorKind::Overloaded => (
            503,
            "service_unavailable_error",
            Some("server_is_overloaded"),
        ),
        ErrorKind::ContextTooLong => (
            400,
            "invalid_request_error",
            Some("context_length_exceeded"),
        ),
        ErrorKind::ContentFiltered => (
            400,
            "invalid_request_error",
            Some("content_policy_violation"),
        ),
        ErrorKind::Unsupported { .. } => (400, "invalid_request_error", None),
        ErrorKind::Timeout => (504, "server_error", Some("timeout")),
        ErrorKind::Billing => (429, "insufficient_quota", Some("insufficient_quota")),
        _ => {
            let status = err
                .status
                .filter(|s| (500..600).contains(s) && *s != 503)
                .unwrap_or(500);
            (status, "server_error", None)
        }
    }
}

fn is_openai(origin: Option<&Origin>) -> bool {
    origin.is_some_and(|o| {
        matches!(
            o.dialect,
            DialectId::OpenAiChat
                | DialectId::OpenAiResponses
                | DialectId::OpenAiEmbeddings
                | DialectId::OpenAiImages
                | DialectId::OpenAiSpeech
                | DialectId::OpenAiTranscriptions
                | DialectId::OpenAiVideos
                | DialectId::OpenAiDecisions
        )
    })
}

pub(crate) fn encode(err: &KppError) -> EncodedError {
    let (kind_status, ty, code) = wire_for_kind(err);
    let replay = is_openai(err.origin.as_ref())
        && match &err.raw {
            Some(Value::Object(m))
                if m.get("object").and_then(Value::as_str) != Some("response") =>
            {
                match m.get("error").map(ErrorObject::deserialize) {
                    Some(Ok(e)) => {
                        let code = e.code.as_ref().and_then(Value::as_str);
                        let status = err.status.unwrap_or(kind_status);
                        kind_of(Some(status), e.ty.as_deref(), code, e.message.as_deref())
                            == err.kind
                            && e.message.as_deref() == Some(err.message.as_str())
                    }
                    _ => false,
                }
            }
            _ => false,
        };
    let unchanged_string = is_openai(err.origin.as_ref())
        && match &err.raw {
            Some(Value::Object(m)) => matches!(
                m.get("error"),
                Some(Value::String(message))
                    if *message == err.message
            ),
            _ => false,
        };
    let (status, body) = match (&err.raw, replay) {
        (Some(raw), true) => (err.status.unwrap_or(kind_status), raw.clone()),
        _ => (
            if unchanged_string {
                err.status.unwrap_or(kind_status)
            } else {
                kind_status
            },
            json!({
                "error": {
                    "message": err.message,
                    "type": ty,
                    "param": app_param(err),
                    "code": code,
                }
            }),
        ),
    };
    let mut headers = HeaderList::new().with("content-type", "application/json");
    if let Some(retry) = err.retry_after {
        crate::codec::push_retry_headers(&mut headers, retry, true);
    }
    let body = serde_json::to_vec(&body).unwrap_or_else(|_| b"{}".to_vec());
    EncodedError::new(status, headers, body)
}

/// A limit's refusal of the gateway's own, which no provider sent, that a retry can't pass: a
/// budget or a plan's limit used up until it resets, or a request too large for what is left.
pub(crate) fn is_final_own_refusal(err: &KppError) -> bool {
    err.kind == ErrorKind::RateLimited
        && matches!(
            err.retry,
            Some(kaeso_kpp::Retry::AfterReset | kaeso_kpp::Retry::Futile)
        )
        && err.origin.is_none()
}

/// Such a refusal as Codex reads a gateway's: `usage_limit_reached` with the code
/// `spend_limit_reached`, whose message it shows as sent and doesn't retry
/// (openai/codex `codex-rs/codex-api/src/api_bridge.rs`, `GatewaySpendLimitExceeded`).
pub(crate) fn encode_spend_limit(err: &KppError) -> EncodedError {
    let body = json!({
        "error": {
            "message": err.message,
            "type": "usage_limit_reached",
            "param": app_param(err),
            "code": "spend_limit_reached",
        }
    });
    let mut headers = HeaderList::new().with("content-type", "application/json");
    if let Some(retry) = err.retry_after {
        crate::codec::push_retry_headers(&mut headers, retry, true);
    }
    let body = serde_json::to_vec(&body).unwrap_or_else(|_| b"{}".to_vec());
    EncodedError::new(429, headers, body)
}

/// Whether an error is the gateway's own answer to a refused provider key or account: a server
/// error that a retry can't change. The SDKs stop at its `x-should-retry`, which Codex doesn't
/// read; it sends every 5xx again.
pub(crate) fn is_final_own_failure(err: &KppError) -> bool {
    err.kind == ErrorKind::ProviderError
        && err.retry == Some(kaeso_kpp::Retry::Futile)
        && err.origin.is_none()
}

/// Such a failure as Codex shows it without asking again: a 400 with the code `invalid_prompt`,
/// whose message it shows as sent (openai/codex `codex-rs/codex-api/src/api_bridge.rs`,
/// `InvalidPrompt`).
pub(crate) fn encode_final_failure(err: &KppError) -> EncodedError {
    let body = json!({
        "error": {
            "message": err.message,
            "type": "invalid_request_error",
            "param": app_param(err),
            "code": "invalid_prompt",
        }
    });
    let headers = HeaderList::new().with("content-type", "application/json");
    let body = serde_json::to_vec(&body).unwrap_or_else(|_| b"{}".to_vec());
    EncodedError::new(400, headers, body)
}

pub(crate) fn stream_error_event(err: &KppError) -> Value {
    Value::Object(stream_error_fields(err))
}

/// The fields of OpenAI's `error` event.
pub(crate) fn stream_error_fields(err: &KppError) -> Map<String, Value> {
    let (_, ty, code) = wire_for_kind(err);
    Map::from_iter([
        ("type".to_owned(), "error".into()),
        ("code".to_owned(), code.unwrap_or(ty).into()),
        ("message".to_owned(), err.message.as_str().into()),
        ("param".to_owned(), app_param(err).into()),
    ])
}

/// Whether a stream error replays a provider's own `response.failed`.
pub(crate) fn replays_failed(err: &KppError) -> bool {
    let failed = |v: &Value| v.get("type").and_then(Value::as_str) == Some("response.failed");
    err.origin.as_ref().is_some_and(|o| o.is(super::DIALECT))
        && match &err.raw {
            Some(Value::Array(events)) => events.iter().any(failed),
            Some(event) => failed(event),
            None => false,
        }
}

// The codes of a used-up quota Codex knows in a stream; it would send the request again for
// another one (openai/codex `codex-rs/codex-api/src/error.rs`, `parse_terminal_provider_error`).
const QUOTA_IN_STREAM: &[&str] = &[
    "insufficient_quota",
    "credit_balance_exhausted",
    "project_spend_limit_exceeded",
    "organization_spend_limit_exceeded",
];

/// The `error` of the `response.failed` that ends a stream, after OpenAI's `error` event. Codex
/// reads only this one: its code says whether the request is worth sending again, and for a
/// short limit `headers` says after which time (openai/codex
/// `codex-rs/codex-api/src/sse/responses_error.rs`).
pub(crate) fn failed_error(err: &KppError) -> Value {
    let mut error = Map::from_iter([
        ("code".to_owned(), failed_code(err).into()),
        ("message".to_owned(), err.message.as_str().into()),
    ]);
    if let Some(wait) = err.retry_after
        && matches!(err.kind, ErrorKind::RateLimited | ErrorKind::Overloaded)
        && !crate::codec::is_past_retrying(err)
    {
        let secs = wait
            .as_secs()
            .saturating_add(u64::from(wait.subsec_nanos() > 0));
        error.insert(
            "headers".to_owned(),
            json!({ "retry-after": secs.to_string() }),
        );
    }
    Value::Object(error)
}

fn failed_code(err: &KppError) -> &str {
    let said = err
        .raw
        .as_ref()
        .filter(|_| err.origin.as_ref().is_some_and(|o| o.is(super::DIALECT)))
        .map(|raw| match raw {
            Value::Array(events) => events.first().unwrap_or(raw),
            event => event,
        })
        .and_then(|event| {
            let nested = event.get("error").filter(|e| e.is_object());
            nested.unwrap_or(event).get("code")?.as_str()
        })
        .filter(|code| !code.is_empty());
    if err.kind == ErrorKind::Billing || err.retry == Some(kaeso_kpp::Retry::AfterReset) {
        return said
            .filter(|code| QUOTA_IN_STREAM.contains(code))
            .unwrap_or("insufficient_quota");
    }
    if let Some(code) = said {
        return code;
    }
    match err.kind {
        ErrorKind::ContextTooLong => "context_length_exceeded",
        ErrorKind::ContentFiltered => "content_policy_violation",
        ErrorKind::NotFound => "model_not_found",
        // OpenAI's code for a request that can't succeed as it is.
        _ if crate::codec::is_past_retrying(err) => "invalid_prompt",
        ErrorKind::RateLimited => "rate_limit_exceeded",
        ErrorKind::Overloaded => "server_is_overloaded",
        _ => "server_error",
    }
}

// A provider error from another format names a field of the request Kaeso built, not the app's.
fn app_param(err: &KppError) -> Option<&str> {
    let foreign = err.origin.as_ref().is_some_and(|o| !o.is(super::DIALECT));
    err.param.as_deref().filter(|_| !foreign)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    const D: DialectId = DialectId::OpenAiResponses;

    #[test]
    fn kinds_follow_status_type_and_code() {
        let k = |s, t: &str, c: Option<&str>| kind_for(Some(s), Some(t), c);
        assert_eq!(
            k(
                400,
                "invalid_request_error",
                Some("context_length_exceeded")
            ),
            ErrorKind::ContextTooLong
        );
        assert_eq!(
            k(429, "insufficient_quota", Some("insufficient_quota")),
            ErrorKind::Billing
        );
        assert_eq!(
            k(429, "tokens", Some("rate_limit_exceeded")),
            ErrorKind::RateLimited
        );
        assert_eq!(
            k(
                503,
                "service_unavailable_error",
                Some("server_is_overloaded")
            ),
            ErrorKind::Overloaded
        );
        assert_eq!(
            k(401, "invalid_request_error", Some("invalid_api_key")),
            ErrorKind::Authentication
        );
        assert_eq!(
            k(403, "request_forbidden", None),
            ErrorKind::PermissionDenied
        );
        assert_eq!(
            k(404, "invalid_request_error", Some("model_not_found")),
            ErrorKind::NotFound
        );
        assert_eq!(k(500, "server_error", None), ErrorKind::ProviderError);
        assert_eq!(k(504, "x", None), ErrorKind::Timeout);
        assert_eq!(k(413, "x", None), ErrorKind::RequestTooLarge);
        assert_eq!(
            k(402, "invalid_request_error", Some("invalid_request_error")),
            ErrorKind::Billing
        );
    }

    #[test]
    fn unknown_bodies_keep_the_kind_of_their_status() {
        let e = decode(D, 502, &HeaderList::new(), b"<html>bad gateway</html>");
        assert_eq!(e.kind, ErrorKind::ProviderError);
        assert_eq!(e.status, Some(502));
        assert_eq!(
            e.raw,
            Some(Value::String("<html>bad gateway</html>".into()))
        );
        let e = decode(D, 418, &HeaderList::new(), b"{\"x\":1}");
        assert_eq!(e.kind, ErrorKind::ProviderError);
        let e = decode(D, 429, &HeaderList::new(), b"Too Many Requests");
        assert_eq!(e.kind, ErrorKind::RateLimited);
        let e = decode(D, 401, &HeaderList::new(), b"<html>Unauthorized</html>");
        assert_eq!(e.kind, ErrorKind::Authentication);
    }

    #[test]
    fn a_missing_right_is_no_refused_key_and_a_code_goes_before_the_message() {
        let of = |status: u16, code: Value, message: &str| {
            let body = json!({"error": {"message": message, "type": "invalid_request_error", "param": null, "code": code}});
            let body = serde_json::to_vec(&body).unwrap();
            let e = decode(D, status, &HeaderList::new(), &body);
            let sent = encode(&e);
            assert_eq!(
                (sent.status, sent.body),
                (status, body),
                "replayed as it came"
            );
            e.kind
        };
        let missing = format!("{MISSING_SCOPES}model.request. Check your role.");
        for (status, code, message, kind) in [
            (
                401,
                json!("missing_scope"),
                "Any words",
                ErrorKind::PermissionDenied,
            ),
            (
                401,
                json!("insufficient_permissions"),
                "Any words",
                ErrorKind::PermissionDenied,
            ),
            (401, Value::Null, &*missing, ErrorKind::PermissionDenied),
            (403, Value::Null, &*missing, ErrorKind::PermissionDenied),
            (
                401,
                json!("invalid_api_key"),
                &*missing,
                ErrorKind::Authentication,
            ),
            (
                401,
                Value::Null,
                "Missing scopes: model.request",
                ErrorKind::Authentication,
            ),
            (
                401,
                Value::Null,
                "Incorrect API key provided: sk-…",
                ErrorKind::Authentication,
            ),
        ] {
            assert_eq!(
                of(status, code.clone(), message),
                kind,
                "{status} {code} {message}"
            );
        }
    }

    #[test]
    fn changed_errors_are_not_replayed_from_their_raw_body() {
        let body = br#"{"error":{"message":"Rate limit reached","type":"tokens","param":null,"code":"rate_limit_exceeded"}}"#;
        let mut e = decode(D, 429, &HeaderList::new(), body);
        let same = encode(&e);
        assert_eq!(
            same.body,
            serde_json::to_vec(&serde_json::from_slice::<Value>(body).unwrap()).unwrap()
        );
        e.kind = ErrorKind::Overloaded;
        let out = encode(&e);
        assert_eq!(out.status, 503);
        let v: Value = serde_json::from_slice(&out.body).unwrap();
        assert_eq!(v["error"]["code"], "server_is_overloaded");
        let mut e = decode(D, 429, &HeaderList::new(), body);
        e.message = "Kaeso: try later".into();
        let v: Value = serde_json::from_slice(&encode(&e).body).unwrap();
        assert_eq!(v["error"]["message"], "Kaeso: try later");
    }

    #[test]
    fn string_errors_keep_their_message_in_the_openai_shape() {
        let body = br#"{"code":"invalid-argument","error":"Model grok-4.3 does not support parameter presencePenalty."}"#;
        let e = decode(D, 400, &HeaderList::new(), body);
        assert_eq!(e.kind, ErrorKind::InvalidRequest);
        assert_eq!(
            e.message,
            "Model grok-4.3 does not support parameter presencePenalty."
        );
        assert_eq!(e.raw, Some(serde_json::from_slice(body).unwrap()));
        let out = encode(&e);
        assert_eq!(out.status, 400);
        let v: Value = serde_json::from_slice(&out.body).unwrap();
        assert_eq!(v["error"]["message"], e.message);
        assert_eq!(v["error"]["type"], "invalid_request_error");
        let blank = decode(D, 400, &HeaderList::new(), br#"{"error":" "}"#);
        assert!(blank.message.contains("could not read"));
        let body =
            br#"{"id":"00000000-0000-0000-0000-000000000000","message":"model 'x' not found."}"#;
        let e = decode(D, 404, &HeaderList::new(), body);
        assert_eq!(
            (e.kind, e.message.as_str()),
            (ErrorKind::NotFound, "model 'x' not found.")
        );
        assert_eq!(e.raw, Some(serde_json::from_slice(body).unwrap()));
        let gone = decode(
            D,
            410,
            &HeaderList::new(),
            br#"{"error":"Live search is deprecated."}"#,
        );
        assert_eq!(gone.kind, ErrorKind::NotFound);
        assert_eq!(encode(&gone).status, 410);
        let mut changed = gone;
        changed.message = "Kaeso: try later".into();
        assert_eq!(encode(&changed).status, 404);
        let mut key = decode(
            D,
            400,
            &HeaderList::new(),
            br#"{"code":"invalid-argument","error":"Incorrect API key provided. You can obtain an API key from https://console.x.ai."}"#,
        );
        assert_eq!(key.kind, ErrorKind::InvalidRequest);
        key.kind = ErrorKind::Authentication;
        let out = encode(&key);
        assert_eq!(out.status, 400);
        let v: Value = serde_json::from_slice(&out.body).unwrap();
        assert_eq!(v["error"]["message"], key.message);
    }

    #[test]
    fn foreign_errors_get_openai_shape_and_status() {
        let e = KppError::new(ErrorKind::Overloaded, "busy")
            .with_status(529)
            .with_origin(DialectId::AnthropicMessages)
            .with_raw(json!({"type": "error", "error": {"type": "overloaded_error"}}))
            .with_retry_after(Duration::from_millis(1500));
        let out = encode(&e);
        assert_eq!(out.status, 503);
        let body: Value = serde_json::from_slice(&out.body).unwrap();
        assert_eq!(body["error"]["code"], "server_is_overloaded");
        assert_eq!(out.headers.get("retry-after"), Some("2"));
        assert_eq!(out.headers.get("retry-after-ms"), Some("1500"));
        let u = encode(&KppError::unsupported("top_k", "no").with_param("top_k"));
        assert_eq!(u.status, 400);
        let body: Value = serde_json::from_slice(&u.body).unwrap();
        assert_eq!(body["error"]["type"], "invalid_request_error");
        assert_eq!(body["error"]["param"], "top_k");
        assert_eq!(
            stream_error_event(&KppError::provider("x"))["code"],
            "server_error"
        );
    }

    #[test]
    fn a_failed_response_has_the_code_codex_decides_by() {
        use kaeso_kpp::Retry;
        let code = |e: &KppError| failed_error(e)["code"].as_str().unwrap().to_owned();
        let own = |kind| KppError::new(kind, "Because.");
        for (kind, expected) in [
            (ErrorKind::ContextTooLong, "context_length_exceeded"),
            (ErrorKind::ContentFiltered, "content_policy_violation"),
            (ErrorKind::NotFound, "model_not_found"),
            (ErrorKind::Billing, "insufficient_quota"),
            (ErrorKind::InvalidRequest, "invalid_prompt"),
            (ErrorKind::RequestTooLarge, "invalid_prompt"),
            (ErrorKind::PermissionDenied, "invalid_prompt"),
            (ErrorKind::Authentication, "invalid_prompt"),
            (ErrorKind::unsupported("top_k"), "invalid_prompt"),
            (ErrorKind::RateLimited, "rate_limit_exceeded"),
            (ErrorKind::Overloaded, "server_is_overloaded"),
            (ErrorKind::Timeout, "server_error"),
            (ErrorKind::ProviderError, "server_error"),
        ] {
            assert_eq!(code(&own(kind.clone())), expected, "{kind:?}");
        }
        let limit = own(ErrorKind::RateLimited);
        assert_eq!(
            code(&limit.clone().with_retry(Retry::AfterReset)),
            "insufficient_quota"
        );
        assert_eq!(code(&limit.with_retry(Retry::Futile)), "invalid_prompt");

        // What OpenAI's provider said stays, except a used-up quota Codex would ask for again.
        let said = |kind, raw| {
            KppError::new(kind, "Because.")
                .with_origin(super::super::DIALECT)
                .with_raw(raw)
        };
        let flat = json!({"type": "error", "code": "invalid_image", "message": "Because."});
        assert_eq!(
            code(&said(ErrorKind::InvalidRequest, flat)),
            "invalid_image"
        );
        let nested = json!({"type": "error", "error": {"code": "cyber_policy"}});
        assert_eq!(
            code(&said(ErrorKind::ContentFiltered, nested)),
            "cyber_policy"
        );
        for (sent, told) in [
            ("usage_limit_reached", "insufficient_quota"),
            ("credit_balance_exhausted", "credit_balance_exhausted"),
        ] {
            let raw = json!([{"type": "error", "code": sent}]);
            assert_eq!(code(&said(ErrorKind::Billing, raw)), told);
        }
        for raw in [json!([]), json!({"code": ""}), json!({"error": {}})] {
            assert_eq!(code(&said(ErrorKind::ProviderError, raw)), "server_error");
        }
    }

    #[test]
    fn a_failed_response_says_how_long_to_wait_when_a_client_would() {
        let limit = |wait| {
            failed_error(
                &KppError::new(ErrorKind::RateLimited, "Slow down.")
                    .with_retry_after(Duration::from_millis(wait)),
            )
        };
        assert_eq!(
            limit(1500),
            json!({"code": "rate_limit_exceeded", "message": "Slow down.", "headers": {"retry-after": "2"}})
        );
        // An hour is past what a client waits, so it shows the message instead.
        assert_eq!(
            limit(3_600_000),
            json!({"code": "invalid_prompt", "message": "Slow down."})
        );
        let down = KppError::provider("Down.").with_retry_after(Duration::from_secs(5));
        assert_eq!(
            failed_error(&down),
            json!({"code": "server_error", "message": "Down."})
        );
    }

    #[test]
    fn only_a_providers_own_failed_response_is_replayed() {
        let failed = json!({"type": "response.failed"});
        let error = json!({"type": "error"});
        let of = |raw: Value| {
            KppError::provider("x")
                .with_origin(super::super::DIALECT)
                .with_raw(raw)
        };
        assert!(replays_failed(&of(failed.clone())));
        assert!(replays_failed(&of(json!([error, failed]))));
        assert!(!replays_failed(&of(error)));
        assert!(!replays_failed(&KppError::provider("x")));
        assert!(!replays_failed(
            &KppError::provider("x").with_origin(super::super::DIALECT)
        ));
        assert!(!replays_failed(
            &KppError::provider("x")
                .with_origin(DialectId::OpenAiChat)
                .with_raw(failed)
        ));
    }
}
