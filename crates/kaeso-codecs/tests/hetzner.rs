#![cfg(test)]

use std::path::Path;
use std::time::Duration;

use kaeso_codecs::anthropic_messages::MessagesProfile;
use kaeso_codecs::openai_chat::ChatProfile;
use kaeso_codecs::openai_responses::ResponsesProfile;
use kaeso_codecs::{EgressCtx, HeaderList, dispatch};
use kaeso_kpp::{Block, DialectId, ErrorKind, KppError, Reply, Request, RequestKind, StreamMode};
use serde_json::{Value, json};

const C: DialectId = DialectId::OpenAiChat;
const R: DialectId = DialectId::OpenAiResponses;
const A: DialectId = DialectId::AnthropicMessages;
const E: DialectId = DialectId::OpenAiEmbeddings;

const LOOSE: &[&str] = &["Aleph-Alpha/"];
const QWEN: &str = "Qwen/Qwen4-35B-A3B";
const BIENENELFE: &str = "Aleph-Alpha/Bienenelfe-1";

fn fixture(dialect: &str, file: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(dialect)
        .join("providers/hetzner")
        .join(file);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn refusal(dialect: DialectId, status: u16, body: &[u8]) -> KppError {
    let ctx = EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off);
    let headers = match status {
        429 => HeaderList::new().with("retry-after", "7"),
        _ => HeaderList::new(),
    };
    dispatch::decode_provider_error(dialect, status, &headers, body, &ctx)
}

fn plain(name: &str) -> Vec<u8> {
    fixture("openai_chat", &format!("plain/{name}.txt"))
}

#[test]
fn a_plain_text_error_keeps_hetzners_words_in_every_format() {
    for (name, status, kind) in [
        ("recorded-refused-token-401", 401, ErrorKind::Authentication),
        ("recorded-unknown-model-401", 401, ErrorKind::Authentication),
        ("recorded-embedding-model-404", 404, ErrorKind::NotFound),
        ("recorded-bad-json-400", 400, ErrorKind::InvalidRequest),
        ("rate-limited-doc-429", 429, ErrorKind::RateLimited),
        ("consumption-cap-doc-429", 429, ErrorKind::Billing),
    ] {
        let body = plain(name);
        for dialect in [C, R, A, E] {
            let err = refusal(dialect, status, &body);
            assert_eq!(err.kind, kind, "{name} on {dialect:?}");
            assert_eq!(err.status, Some(status), "{name} on {dialect:?}");
            assert_eq!(err.message.as_bytes(), body, "{name} on {dialect:?}");
            assert_eq!(
                err.retry_after,
                (status == 429).then_some(Duration::from_secs(7)),
                "{name} on {dialect:?}"
            );
        }
    }
}

#[test]
fn plain_text_from_anyone_else_still_says_that_kaeso_could_not_read_it() {
    for dialect in [C, R, A, E] {
        let err = refusal(dialect, 429, b"Too many requests");
        assert_eq!(err.kind, ErrorKind::RateLimited);
        assert!(
            err.message.starts_with("The provider returned"),
            "{}",
            err.message
        );
    }
}

#[test]
fn a_request_past_300_seconds_is_a_timeout_whatever_the_body_says() {
    for dialect in [C, R, A] {
        assert_eq!(refusal(dialect, 504, b"").kind, ErrorKind::Timeout);
        assert_eq!(
            refusal(dialect, 504, b"Gateway Timeout").kind,
            ErrorKind::Timeout
        );
    }
}

#[test]
fn a_body_that_is_too_large_reads_as_that_on_the_messages_api_too() {
    let body = fixture(
        "anthropic_messages",
        "errors/recorded-request-too-large.json",
    );
    for dialect in [C, R, A, E] {
        let err = refusal(dialect, 413, &body);
        assert_eq!(err.kind, ErrorKind::RequestTooLarge, "{dialect:?}");
        assert_eq!(err.message, "LLM request body exceeded the buffer limit");
    }
}

#[test]
fn a_validation_error_wrapped_in_a_message_is_unwrapped() {
    let body = fixture("anthropic_messages", "errors/recorded-effort-none.json");
    let err = refusal(A, 400, &body);
    assert_eq!(err.kind, ErrorKind::InvalidRequest);
    assert!(
        err.message.starts_with("1 validation error:"),
        "{}",
        err.message
    );
}

fn decode(dialect: DialectId, body: &Value) -> Request {
    dispatch::decode_request(
        dialect,
        RequestKind::Generate,
        &serde_json::to_vec(body).unwrap(),
        &HeaderList::new(),
    )
    .unwrap()
}

fn ctx(req: &Request) -> EgressCtx {
    EgressCtx::new(req)
        .with_chat_profile(
            ChatProfile::compatible("Hetzner")
                .reasoning_fields(&["reasoning"])
                .loose_tools(LOOSE),
        )
        .with_responses_profile(
            ResponsesProfile::compatible("Hetzner")
                .without_hosted_tools()
                .loose_tools(LOOSE),
        )
        .with_messages_profile(MessagesProfile::compatible("Hetzner").loose_tools(LOOSE))
}

fn sent(target: DialectId, req: &Request) -> (Value, EgressCtx) {
    let mut ctx = ctx(req);
    let out = dispatch::encode_request(target, req, &mut ctx).unwrap();
    (serde_json::from_slice(&out.body).unwrap(), ctx)
}

fn strict_tools(model: &str) -> Request {
    let schema = json!({ "type": "object", "properties": {} });
    decode(
        C,
        &json!({
            "model": model,
            "max_completion_tokens": 64,
            "messages": [{ "role": "user", "content": "Hi" }],
            "tools": [
                { "type": "function", "function": { "name": "loose", "parameters": schema } },
                { "type": "function", "function": { "name": "strict", "parameters": schema, "strict": true } },
            ],
        }),
    )
}

#[test]
fn strict_tools_go_loose_to_a_model_that_refuses_them_and_are_named() {
    let req = strict_tools(BIENENELFE);
    for (target, at, left) in [
        (C, "/tools/1/function/strict", None),
        (A, "/tools/1/strict", None),
        (R, "/tools/1/strict", Some(&json!(false))),
    ] {
        let (body, ctx) = sent(target, &req);
        assert_eq!(body.pointer(at), left, "{target:?}: {body}");
        assert_eq!(body["tools"].as_array().unwrap().len(), 2, "{body}");
        assert!(
            ctx.adapted.iter().any(|p| p == "tools[1]"),
            "{target:?}: {:?}",
            ctx.adapted
        );
        assert!(!ctx.adapted.iter().any(|p| p == "tools[0]"));
    }
}

#[test]
fn strict_tools_stay_strict_for_every_other_model() {
    let req = strict_tools(QWEN);
    for (target, at) in [(C, "/tools/1/function/strict"), (R, "/tools/1/strict")] {
        let (body, ctx) = sent(target, &req);
        assert_eq!(body.pointer(at), Some(&json!(true)), "{body}");
        assert!(ctx.adapted.is_empty(), "{:?}", ctx.adapted);
    }
}

fn hosted(tool: &Value) -> Request {
    decode(
        R,
        &json!({
            "model": QWEN,
            "input": "What's new?",
            "tools": [tool, { "type": "function", "name": "f", "parameters": { "type": "object", "properties": {} }, "strict": false }],
        }),
    )
}

#[test]
fn a_web_search_hetzner_would_ignore_is_left_out_and_named() {
    let (body, ctx) = sent(R, &hosted(&json!({ "type": "web_search" })));
    assert_eq!(body["tools"].as_array().unwrap().len(), 1, "{body}");
    assert_eq!(body["tools"][0]["name"], "f");
    assert!(
        ctx.left_out.iter().any(|p| p == "tools[0]"),
        "{:?}",
        ctx.left_out
    );
}

#[test]
fn another_hosted_tool_is_refused_before_anything_is_sent() {
    let req = hosted(&json!({ "type": "file_search", "vector_store_ids": ["vs_1"] }));
    let err = dispatch::encode_request(R, &req, &mut ctx(&req)).unwrap_err();
    assert!(err.unsupported_feature().is_some(), "{err:?}");
    assert_eq!(
        err.message,
        "Hetzner doesn't run the hosted tool `file_search`; send function tools instead."
    );
    let mut openai = EgressCtx::new(&req);
    assert!(dispatch::encode_request(R, &req, &mut openai).is_ok());
}

fn reply(dialect: DialectId, folder: &str, name: &str) -> kaeso_kpp::Response {
    let req = decode(
        dialect,
        &serde_json::from_slice(&fixture(folder, &format!("requests/{name}.json"))).unwrap(),
    );
    let body = fixture(folder, &format!("responses/{name}.json"));
    match dispatch::decode_response(dialect, 200, &HeaderList::new(), &body, &ctx(&req)).unwrap() {
        Reply::Generate(r) => r,
        other => panic!("{other:?}"),
    }
}

#[test]
fn cached_tokens_are_read_apart_from_the_rest_of_the_prompt_in_both_formats() {
    let counts = |r: &kaeso_kpp::Response| {
        let u = &r.usage;
        (
            u.input_tokens,
            u.cache_read_tokens,
            u.cache_write_tokens,
            u.output_tokens,
        )
    };
    assert_eq!(
        counts(&reply(C, "openai_chat", "recorded-cached")),
        (1, 240, 0, 16)
    );
    let messages = "anthropic_messages";
    assert_eq!(
        counts(&reply(A, messages, "recorded-cache-read")),
        (1, 240, 0, 10)
    );
    assert_eq!(
        counts(&reply(A, messages, "recorded-cache-write")),
        (1, 0, 240, 10)
    );
}

#[test]
fn reasoning_is_read_in_every_format_and_a_forced_tool_call_despite_its_stop() {
    let thinks =
        |r: &kaeso_kpp::Response| r.blocks.iter().any(|b| matches!(b, Block::Reasoning(_)));
    for (dialect, folder, name) in [
        (C, "openai_chat", "recorded-reasoning"),
        (R, "openai_responses", "recorded-reasoning"),
        (A, "anthropic_messages", "recorded-thinking"),
    ] {
        let r = reply(dialect, folder, name);
        assert!(thinks(&r), "{folder}: {r:?}");
    }
    let forced = reply(C, "openai_chat", "recorded-forced-tool");
    assert!(
        forced
            .blocks
            .iter()
            .any(|b| matches!(b, Block::ToolCall(_)))
    );
}
