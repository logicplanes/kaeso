use kaeso_kpp::{Block, DialectId, KppError, Reply, Request, RequestKind, StreamMode};
use serde_json::{Value, json};

use super::OpenAiChat;
use crate::codec::{Codec, EgressCtx, HeaderList};
use crate::dispatch;
use crate::test_support::fixtures;

const A: DialectId = DialectId::AnthropicMessages;
const B: DialectId = DialectId::BedrockConverse;
const C: DialectId = DialectId::OpenAiChat;
const G: DialectId = DialectId::Gemini;
const R: DialectId = DialectId::OpenAiResponses;

fn decoded(body: &[u8]) -> Request {
    let mut req =
        dispatch::decode_request(C, RequestKind::Generate, body, &HeaderList::new()).unwrap();
    if let Request::Generate(r) = &mut req {
        r.sampling.max_output_tokens.get_or_insert(100);
    }
    req
}

fn fixture(name: &str) -> (Value, Request) {
    let (_, body) = fixtures("openai_chat", "requests", "json")
        .into_iter()
        .find(|(n, _)| n == name)
        .unwrap();
    (serde_json::from_slice(&body).unwrap(), decoded(&body))
}

fn sent(target: DialectId, req: &Request) -> Result<(Value, Vec<String>), KppError> {
    let mut ctx = EgressCtx::new(req);
    dispatch::check(target, req, &ctx)?;
    let out = dispatch::encode_request(target, req, &mut ctx)?;
    Ok((serde_json::from_slice(&out.body).unwrap(), ctx.left_out))
}

fn keys_named(v: &Value, key: &str) -> usize {
    match v {
        Value::Object(m) => {
            usize::from(m.contains_key(key)) + m.values().map(|x| keys_named(x, key)).sum::<usize>()
        }
        Value::Array(items) => items.iter().map(|x| keys_named(x, key)).sum(),
        _ => 0,
    }
}

#[test]
fn cursors_replayed_tool_calls_reach_every_format_without_their_stream_index() {
    let (_, req) = fixture("cursor-tool-call-replay");
    for target in [A, B, G, R] {
        let (body, left_out) = sent(target, &req).unwrap_or_else(|e| panic!("{target}: {e}"));
        assert_eq!(
            left_out,
            ["messages[6].name", "messages[7].name"],
            "{target}: only the tool messages' names, which carry meaning, are named"
        );
        assert_eq!(keys_named(&body, "index"), 0, "{target}: {body}");
        let text = body.to_string();
        for id in [
            "toolu_01AbCdEfGhIjKlMnOpQrStUv",
            "toolu_01WxYzAbCdEfGhIjKlMnOpQr",
        ] {
            assert_eq!(
                text.matches(id).count(),
                2,
                "{target}: call and result keep {id}"
            );
        }
    }
}

#[test]
fn a_chat_provider_gets_the_replayed_index_as_sent() {
    let (original, req) = fixture("cursor-tool-call-replay");
    let (body, left_out) = sent(C, &req).unwrap();
    assert!(left_out.is_empty(), "{left_out:?}");
    assert_eq!(
        body["messages"][5]["tool_calls"],
        original["messages"][5]["tool_calls"]
    );
    assert_eq!(body["messages"][5]["tool_calls"][1]["index"], 1);

    let (original, req) = fixture("openai-python-stream-replay");
    let (body, _) = sent(C, &req).unwrap();
    assert_eq!(body["messages"][1], original["messages"][1]);
}

#[test]
fn openai_pythons_streamed_message_crosses_with_nothing_left_out() {
    let (_, req) = fixture("openai-python-stream-replay");
    for target in [A, B, G, R] {
        let (body, left_out) = sent(target, &req).unwrap_or_else(|e| panic!("{target}: {e}"));
        assert!(
            left_out.is_empty(),
            "{target}: every field is null or a position: {left_out:?}"
        );
        for key in ["index", "parsed", "parsed_arguments", "function_call"] {
            assert_eq!(keys_named(&body, key), 0, "{target} {key}: {body}");
        }
    }
}

#[test]
fn an_index_that_is_not_a_position_is_still_refused() {
    for index in [json!("0"), json!(-1), json!(1.5)] {
        let body = json!({"model": "m", "max_completion_tokens": 100, "messages": [
            {"role": "user", "content": "Read it."},
            {"role": "assistant", "content": null, "tool_calls": [
                {"id": "call_1", "index": index, "type": "function", "function": {"name": "read", "arguments": "{}"}}
            ]},
            {"role": "tool", "tool_call_id": "call_1", "content": "done"}
        ]});
        let req = decoded(body.to_string().as_bytes());
        let e = sent(A, &req).unwrap_err();
        assert!(e.message.contains(".index`"), "{index}: {}", e.message);
        assert!(
            sent(C, &req).is_ok(),
            "{index}: a Chat provider gets it as sent"
        );
    }
}

#[test]
fn a_providers_reply_keeps_a_tool_calls_index_where_it_was() {
    let body = include_bytes!(
        "../../fixtures/openai_chat/providers/ollama-cloud/responses/recorded-tools-single.json"
    );
    let ctx = EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off);
    let reply = OpenAiChat::decode_response(200, &HeaderList::new(), body, &ctx).unwrap();
    let Reply::Generate(r) = reply else {
        panic!("{reply:?}")
    };
    let Some(Block::ToolCall(call)) = r.blocks.first() else {
        panic!("{:?}", r.blocks)
    };
    assert!(
        call.extras.fields.contains_key("index"),
        "the logged reply keeps its form: {:?}",
        call.extras
    );
    assert!(!call.extras.form.contains_key("index"));
}

#[test]
fn grok_builds_image_attachment_reaches_every_format() {
    let (_, req) = fixture("grok-build-image-attachment");
    for target in [A, B, G, R] {
        let (body, left_out) = sent(target, &req).unwrap_or_else(|e| panic!("{target}: {e}"));
        assert!(left_out.is_empty(), "{target}: {left_out:?}");
        assert_eq!(keys_named(&body, "providerOptions"), 0, "{target}: {body}");
        assert_eq!(keys_named(&body, "dimensions"), 0, "{target}: {body}");
        assert!(
            body.to_string().contains("iVBORw0KGgo"),
            "{target}: the image is sent: {body}"
        );
    }
}

#[test]
fn a_chat_provider_gets_grok_builds_image_part_as_sent() {
    let (original, req) = fixture("grok-build-image-attachment");
    let (body, left_out) = sent(C, &req).unwrap();
    assert!(left_out.is_empty(), "{left_out:?}");
    assert_eq!(
        body["messages"][2]["content"],
        original["messages"][2]["content"]
    );
}

#[test]
fn provider_options_for_another_app_are_still_refused() {
    let (mut original, _) = fixture("grok-build-image-attachment");
    original["messages"][2]["content"][0]["providerOptions"] =
        json!({"cursor": {"mimeType": "image/png"}, "openai": {"imageDetail": "low"}});
    let req = decoded(original.to_string().as_bytes());
    for target in [A, B, G, R] {
        let err = sent(target, &req).unwrap_err();
        assert!(
            err.message.contains("providerOptions"),
            "{target}: {}",
            err.message
        );
    }
}

#[test]
fn kilo_codes_breakpoints_reach_claude_on_the_blocks_they_mark() {
    let (_, req) = fixture("kilo-code-message-cache-control");
    let (body, left_out) = sent(A, &req).unwrap();
    assert!(left_out.is_empty(), "{left_out:?}");
    let ephemeral = json!({"type": "ephemeral"});
    let system = body["system"].as_array().unwrap();
    assert_eq!(system.last().unwrap()["cache_control"], ephemeral);
    let call = body["messages"][1]["content"]
        .as_array()
        .unwrap()
        .last()
        .unwrap();
    assert_eq!(call["type"], "tool_use");
    assert_eq!(call["cache_control"], ephemeral);
    let result = &body["messages"][2]["content"][0];
    assert_eq!(result["type"], "tool_result");
    assert_eq!(result["cache_control"], ephemeral);
    assert_eq!(
        keys_named(&body, "cache_control"),
        3,
        "the app's own breakpoints, no others: {body}"
    );
}

#[test]
fn kilo_codes_breakpoints_reach_every_other_format() {
    let (_, req) = fixture("kilo-code-message-cache-control");
    for target in [B, G, R] {
        let (body, left_out) = sent(target, &req).unwrap_or_else(|e| panic!("{target}: {e}"));
        assert!(left_out.is_empty(), "{target}: {left_out:?}");
        assert_eq!(keys_named(&body, "cache_control"), 0, "{target}: {body}");
    }
    let (body, _) = sent(B, &req).unwrap();
    assert_eq!(keys_named(&body, "cachePoint"), 3, "{body}");
}

#[test]
fn a_chat_provider_gets_kilo_codes_breakpoints_as_written() {
    let (original, req) = fixture("kilo-code-message-cache-control");
    let (body, left_out) = sent(C, &req).unwrap();
    assert!(left_out.is_empty(), "{left_out:?}");
    assert_eq!(body["messages"], original["messages"]);
}

#[test]
fn a_message_breakpoint_goes_on_its_last_part_unless_the_part_has_one() {
    let body = json!({"model": "m", "max_completion_tokens": 100, "messages": [
        {"role": "user", "content": "Hi.", "cache_control": {"type": "ephemeral", "ttl": "1h"}},
        {"role": "assistant", "content": "Hello."},
        {"role": "user", "cache_control": {"type": "ephemeral"}, "content": [
            {"type": "text", "text": "One."},
            {"type": "text", "text": "Two.", "cache_control": {"type": "ephemeral", "ttl": "1h"}}
        ]}
    ]});
    let req = decoded(body.to_string().as_bytes());
    let (out, left_out) = sent(A, &req).unwrap();
    assert!(left_out.is_empty(), "{left_out:?}");
    let hour = json!({"type": "ephemeral", "ttl": "1h"});
    assert_eq!(out["messages"][0]["content"][0]["cache_control"], hour);
    assert_eq!(out["messages"][2]["content"][1]["cache_control"], hour);
    assert_eq!(keys_named(&out, "cache_control"), 2, "{out}");
}

#[test]
fn a_message_breakpoint_claude_cant_read_is_still_refused() {
    for (i, message) in [
        json!({"role": "system", "content": "Be brief.", "cache_control": {"type": "persistent"}}),
        json!({"role": "user", "content": "Hi.", "cache_control": {"type": "ephemeral", "ttl": "1d"}}),
        json!({"role": "tool", "tool_call_id": "call_1", "content": "done", "cache_control": {"type": "ephemeral", "scope": "global"}}),
    ]
    .into_iter()
    .enumerate()
    {
        let mut messages = vec![
            json!({"role": "user", "content": "Read it."}),
            json!({"role": "assistant", "content": null, "tool_calls": [
                {"id": "call_1", "type": "function", "function": {"name": "read", "arguments": "{}"}}
            ]}),
        ];
        match i {
            0 => messages.insert(0, message),
            _ if message["role"] == "tool" => messages.push(message),
            _ => messages = vec![message],
        }
        let req = decoded(
            json!({"model": "m", "max_completion_tokens": 100, "messages": messages})
                .to_string()
                .as_bytes(),
        );
        let e = sent(A, &req).unwrap_err();
        assert!(e.message.contains("cache_control"), "{i}: {}", e.message);
        assert!(sent(C, &req).is_ok(), "{i}: a Chat provider gets it as sent");
    }
}

#[test]
fn arguments_rewritten_since_they_were_read_are_sent_as_rewritten() {
    for literal in [" {\"q\":\"ada\"}\n", "ada, cut off"] {
        let body = json!({"model": "m", "messages": [
            {"role": "user", "content": "Look her up."},
            {"role": "assistant", "content": null, "tool_calls": [
                {"id": "call_1", "type": "function", "function": {"name": "find", "arguments": literal}}
            ]},
            {"role": "tool", "tool_call_id": "call_1", "content": "found"},
        ]});
        let mut req = decoded(body.to_string().as_bytes());
        let (out, _) = sent(C, &req).unwrap();
        let written = |out: &serde_json::Value| {
            out["messages"][1]["tool_calls"][0]["function"]["arguments"].clone()
        };
        assert_eq!(written(&out), literal, "as the app wrote them");

        let kaeso_kpp::Request::Generate(g) = &mut req else {
            panic!()
        };
        let kaeso_kpp::Block::ToolCall(call) = &mut g.messages[1].blocks[0] else {
            panic!()
        };
        let rewritten = call.arguments.get().replace("ada", "[NAME]");
        call.arguments = kaeso_kpp::RawJson::from_string(rewritten).unwrap();
        let (out, _) = sent(C, &req).unwrap();
        assert_eq!(
            written(&out),
            literal.trim().replace("ada", "[NAME]"),
            "{literal}"
        );
    }
}
