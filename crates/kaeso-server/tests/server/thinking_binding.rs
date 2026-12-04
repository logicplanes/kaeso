#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

//! Claude binds its signed thinking to the `tools` it was written under. An Anthropic-format app
//! that sends the conversation again with other tools, as the Grok Build TUI does for a summary
//! without any, gets an answer instead of Claude's 400. The mock checks the binding as Claude
//! does (`[mock:bound-tools]`).

use crate::common;

use std::sync::Arc;

use axum::http::StatusCode;
use common::v1::{Answer, Capture, Env, call};
use serde_json::{Value, json};

const MODEL: &str = "claude-sonnet-5-5";
const BETA: &str = "thinking-binding-controls-2026-08-01";

async fn env() -> Env {
    let env = common::v1::env(Some(Arc::new(Capture::default())), None).await;
    let r = env
        .app
        .post(
            &format!("/orgs/{}/projects/{}/models", env.owner.org_id, env.project),
            json!({ "provider": "anthropic", "model_id": MODEL }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    env
}

fn tools() -> Value {
    json!([
        {"name": "run_terminal_command", "input_schema": {"type": "object"}},
        {"name": "search_replace", "input_schema": {"type": "object"}}
    ])
}

fn conversation(last: &str) -> Value {
    json!([
        {"role": "user", "content":
            "Find why the discount test fails. [mock:bound-tools=run_terminal_command,search_replace]"},
        {"role": "assistant", "content": [{"type": "tool_use", "id": "toolu_01A",
            "name": "run_terminal_command", "input": {"command": "python -m unittest"}}]},
        {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "toolu_01A",
            "content": "FAILED (failures=1)"}]},
        {"role": "assistant", "content": [
            {"type": "thinking", "thinking": "The loop stops one item short.",
             "signature": "EqQBCkYIBxgCKkBzaWduZWQtYnktdGhlLW1vY2s="},
            {"type": "text", "text": "The loop in `discount` skips the last item."}]},
        {"role": "user", "content": last}
    ])
}

async fn messages(env: &Env, tools: Option<Value>, thinking: Value) -> Answer {
    let mut body = json!({
        "model": MODEL,
        "max_tokens": 1024,
        "thinking": thinking,
        "messages": conversation("Summarize this session in one paragraph."),
    });
    if let Some(tools) = tools {
        body["tools"] = tools;
    }
    call(env, "/v1/messages", Some(&env.key), true, Some(body)).await
}

#[tokio::test]
async fn a_summary_without_the_conversations_tools_is_answered_with_claudes_thinking_bound() {
    let env = env().await;
    let adaptive = json!({"type": "adaptive", "display": "summarized"});

    let same = messages(&env, Some(tools()), adaptive.clone()).await;
    assert_eq!(same.status, StatusCode::OK, "{}", same.text());
    let sent = env.mock.last().unwrap();
    assert_eq!(sent.json()["thinking"], adaptive);
    assert_eq!(sent.header("anthropic-beta"), None);
    assert_eq!(same.header("kaeso-adapted"), None);

    let side = messages(&env, None, adaptive.clone()).await;
    assert_eq!(side.status, StatusCode::OK, "{}", side.text());
    assert_eq!(side.header("kaeso-provider"), Some("anthropic"));
    assert_eq!(side.header("kaeso-adapted"), Some("thinking"));
    let sent = env.mock.last().unwrap();
    let body = sent.json();
    assert_eq!(
        body["thinking"]["block_binding"],
        json!({"prefix_mismatch_behavior": "drop_block"}),
        "{body}"
    );
    assert_eq!(sent.header("anthropic-beta"), Some(BETA));
    assert_eq!(
        body["messages"][3]["content"][0]["signature"],
        "EqQBCkYIBxgCKkBzaWduZWQtYnktdGhlLW1vY2s="
    );
}

#[tokio::test]
async fn an_app_that_chose_claudes_error_gets_it() {
    let env = env().await;
    let chose = json!({"type": "adaptive", "block_binding": {"prefix_mismatch_behavior": "error"}});
    let side = messages(&env, None, chose.clone()).await;
    assert_eq!(side.status, StatusCode::BAD_REQUEST, "{}", side.text());
    assert!(
        side.json()["error"]["message"]
            .as_str()
            .unwrap()
            .contains("The `tools` list differs"),
        "{}",
        side.text()
    );
    assert_eq!(env.mock.last().unwrap().json()["thinking"], chose);
}
