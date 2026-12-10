#![cfg(test)]

//! An Anthropic Messages app's own signed thinking that Claude refused because something before
//! it changed, as when the app shortened an earlier tool result after a pause, goes again with
//! `drop_block` once the gateway knows.

use std::path::Path;

use kaeso_codecs::anthropic_messages::{refuses_unbound_thinking, unbound_thinking_id};
use kaeso_codecs::{EgressCtx, HeaderList, dispatch};
use kaeso_kpp::{DialectId, Request, RequestKind, StreamMode};
use serde_json::{Value, json};

const A: DialectId = DialectId::AnthropicMessages;
const SIGNATURE: &str = "EqQBCkYIBxgCKkBzaG9ydGVuZWQtYnktdGhlLWFwcA==";
const BETA: &str = "thinking-binding-controls-2026-08-01";

fn body(thinking: Value) -> Value {
    json!({
        "model": "claude-opus-5-5",
        "max_tokens": 2048,
        "thinking": thinking,
        "tools": [{"name": "run_terminal_command", "input_schema": {"type": "object"}}],
        "messages": [
            {"role": "user", "content": "Find why the discount test fails."},
            {"role": "assistant", "content": [{"type": "tool_use", "id": "toolu_01A",
                "name": "run_terminal_command", "input": {"command": "python -m unittest"}}]},
            {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "toolu_01A",
                "content": "test_discount ... FAILED\n\n[…trimmed…]\n\nFAILED (failures=1)"}]},
            {"role": "assistant", "content": [
                {"type": "thinking", "thinking": "The loop stops one item short.",
                 "signature": SIGNATURE},
                {"type": "text", "text": "The loop in `discount` skips the last item."}]},
            {"role": "user", "content": "Fix it."}
        ]
    })
}

fn decoded(dialect: DialectId, body: &Value) -> Request {
    dispatch::decode_request(
        dialect,
        RequestKind::Generate,
        &serde_json::to_vec(body).unwrap(),
        &HeaderList::new(),
    )
    .unwrap()
}

fn generate(req: &Request) -> &kaeso_kpp::GenerateRequest {
    let Request::Generate(g) = req else {
        panic!("a generation")
    };
    g
}

fn sent(req: &Request, ctx: EgressCtx) -> (Value, HeaderList, EgressCtx) {
    let mut ctx = ctx.with_provider("anthropic").with_adaptive_thinking(true);
    let enc = dispatch::encode_request(A, req, &mut ctx).unwrap();
    (serde_json::from_slice(&enc.body).unwrap(), enc.headers, ctx)
}

fn drop_block() -> Value {
    json!({"prefix_mismatch_behavior": "drop_block"})
}

#[test]
fn the_first_signed_thinking_names_an_anthropic_apps_conversation() {
    let adaptive = decoded(A, &body(json!({"type": "adaptive"})));
    assert_eq!(unbound_thinking_id(generate(&adaptive)), Some(SIGNATURE));

    let chose = decoded(
        A,
        &body(json!({"type": "adaptive", "block_binding": {"prefix_mismatch_behavior": "error"}})),
    );
    assert_eq!(unbound_thinking_id(generate(&chose)), None, "the app chose");

    let mut without = body(json!({"type": "adaptive"}));
    without["messages"][3]["content"]
        .as_array_mut()
        .unwrap()
        .remove(0);
    assert_eq!(unbound_thinking_id(generate(&decoded(A, &without))), None);

    let chat = decoded(
        DialectId::OpenAiChat,
        &json!({"model": "claude-opus-5-5", "messages": [{"role": "user", "content": "Hi"}]}),
    );
    assert_eq!(unbound_thinking_id(generate(&chat)), None);
}

#[test]
fn an_unbound_conversation_asks_claude_to_drop_its_changed_thinking() {
    let req = decoded(
        A,
        &body(json!({"type": "adaptive", "display": "summarized"})),
    );
    let checks = || EgressCtx::new(&req).with_thinking_binding(true);

    let (as_written, headers, ctx) = sent(&req, checks());
    assert_eq!(
        as_written["thinking"],
        json!({"type": "adaptive", "display": "summarized"})
    );
    assert_eq!(headers.get("anthropic-beta"), None);
    assert!(ctx.adapted.is_empty(), "{:?}", ctx.adapted);

    let (unbound, headers, ctx) = sent(&req, checks().with_thinking_unbound());
    assert_eq!(unbound["thinking"]["display"], "summarized", "{unbound}");
    assert_eq!(
        unbound["thinking"]["block_binding"],
        drop_block(),
        "{unbound}"
    );
    assert_eq!(headers.get("anthropic-beta"), Some(BETA));
    assert_eq!(ctx.adapted, ["thinking"]);
    assert_eq!(unbound["messages"][3]["content"][0]["signature"], SIGNATURE);

    let (unchecked, headers, _) = sent(
        &req,
        EgressCtx::new(&req)
            .with_thinking_binding(false)
            .with_thinking_unbound(),
    );
    assert_eq!(
        unchecked["thinking"].get("block_binding"),
        None,
        "{unchecked}"
    );
    assert_eq!(headers.get("anthropic-beta"), None);
}

#[test]
fn an_unbound_conversation_with_thinking_off_leaves_the_changed_thinking_out() {
    let req = decoded(A, &body(json!({"type": "disabled"})));
    let (body, headers, ctx) = sent(
        &req,
        EgressCtx::new(&req)
            .with_thinking_binding(true)
            .with_thinking_unbound(),
    );
    assert_eq!(body["thinking"], json!({"type": "disabled"}));
    assert_eq!(headers.get("anthropic-beta"), None);
    assert_eq!(body["messages"][3]["content"][0]["type"], "text", "{body}");
    assert_eq!(ctx.left_out, ["messages[3].content[0]"]);
}

#[test]
fn claudes_refusal_of_thinking_whose_conversation_changed_is_recognised() {
    let ctx =
        EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off).with_provider("anthropic");
    let refusal = |name: &str| {
        let body = std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("fixtures/anthropic_messages/errors")
                .join(name),
        )
        .unwrap();
        dispatch::decode_provider_error(A, 400, &HeaderList::new(), &body, &ctx)
    };
    assert!(refuses_unbound_thinking(&refusal(
        "invalid-request-thinking-bound-content.json"
    )));
    assert!(refuses_unbound_thinking(&refusal(
        "invalid-request-thinking-bound-tools.json"
    )));
    assert!(
        !refuses_unbound_thinking(&refusal("invalid-request-thinking-signature.json")),
        "another model's thinking stays refused"
    );
    assert!(!refuses_unbound_thinking(&refusal(
        "invalid-request-prefill.json"
    )));
}
