#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

//! Claude binds its signed thinking to the `tools` and messages it was written under. An
//! Anthropic-format app that sends the conversation again with other tools, as the Grok Build TUI
//! does for a summary without any, or with an earlier tool result it shortened after a pause, gets
//! an answer instead of Claude's 400. The mock checks the binding as Claude does
//! (`[mock:bound-tools]`, `[mock:bound-content]`).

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

const SHORTENED: &str = "test_discount ... FAILED\n\n[…trimmed…]\n\nFAILED (failures=1)";

fn shortened_conversation(signature: &str, turns: usize) -> Value {
    let mut messages = vec![
        json!({"role": "user", "content": "Find why the discount test fails. [mock:bound-content]"}),
        json!({"role": "assistant", "content": [{"type": "tool_use", "id": "toolu_01A",
            "name": "run_terminal_command", "input": {"command": "python -m unittest"}}]}),
        json!({"role": "user", "content": [{"type": "tool_result", "tool_use_id": "toolu_01A",
            "content": SHORTENED}]}),
        json!({"role": "assistant", "content": [
            {"type": "thinking", "thinking": "The loop stops one item short.", "signature": signature},
            {"type": "text", "text": "The loop in `discount` skips the last item."}]}),
    ];
    for turn in 0..turns {
        messages.push(json!({"role": "user", "content": format!("Go on with step {turn}.")}));
        messages.push(json!({"role": "assistant", "content": format!("Step {turn} is done.")}));
    }
    messages.push(json!({"role": "user", "content": "Fix it."}));
    Value::Array(messages)
}

async fn shortened(env: &Env, signature: &str, turns: usize, thinking: Value) -> Answer {
    let body = json!({
        "model": MODEL,
        "max_tokens": 1024,
        "thinking": thinking,
        "tools": tools(),
        "messages": shortened_conversation(signature, turns),
    });
    call(env, "/v1/messages", Some(&env.key), true, Some(body)).await
}

fn drops(sent: &kaeso_testkit::mock_provider::Received) -> bool {
    sent.json()["thinking"]["block_binding"] == json!({"prefix_mismatch_behavior": "drop_block"})
        && sent.header("anthropic-beta") == Some(BETA)
}

#[tokio::test]
async fn a_conversation_with_an_earlier_tool_result_shortened_is_answered_with_its_changed_thinking_dropped()
 {
    let env = env().await;
    let adaptive = json!({"type": "adaptive", "display": "summarized"});
    let signature = "EqQBCkYIBxgCKkBzaG9ydGVuZWQtYnktdGhlLWFwcA==";

    let first = shortened(&env, signature, 0, adaptive.clone()).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.text());
    assert_eq!(first.header("kaeso-adapted"), Some("thinking"));
    let sent = env.mock.received();
    assert_eq!(sent.len(), 2, "Claude's 400, then the request again");
    assert_eq!(sent[0].json()["thinking"], adaptive);
    assert_eq!(sent[0].header("anthropic-beta"), None);
    assert!(drops(&sent[1]), "{}", sent[1].json());
    assert_eq!(
        sent[1].json()["messages"][3]["content"][0]["signature"],
        signature
    );
    let o = env.outcomes().await.pop().unwrap();
    assert_eq!(o.status, 200);
    let [fell] = o.fallbacks.as_slice() else {
        panic!("{:?}", o.fallbacks)
    };
    assert!(fell.retried && !fell.skipped, "{fell:?}");
    assert_eq!(fell.status, 400);
    assert!(
        fell.error_message
            .contains("Content before this block differs"),
        "{fell:?}"
    );

    env.mock.clear();
    let next = shortened(&env, signature, 1, adaptive.clone()).await;
    assert_eq!(next.status, StatusCode::OK, "{}", next.text());
    assert_eq!(next.header("kaeso-adapted"), Some("thinking"));
    let sent = env.mock.received();
    assert_eq!(sent.len(), 1, "the conversation's next turn goes once");
    assert!(drops(&sent[0]), "{}", sent[0].json());
    assert!(env.outcomes().await.pop().unwrap().fallbacks.is_empty());

    env.mock.clear();
    let other = messages(&env, Some(tools()), adaptive).await;
    assert_eq!(other.status, StatusCode::OK, "{}", other.text());
    assert_eq!(other.header("kaeso-adapted"), None);
    assert_eq!(env.mock.last().unwrap().header("anthropic-beta"), None);
}

#[tokio::test]
async fn an_app_that_chose_claudes_error_gets_it_for_a_shortened_tool_result_too() {
    let env = env().await;
    let chose = json!({"type": "adaptive", "block_binding": {"prefix_mismatch_behavior": "error"}});
    let answer = shortened(
        &env,
        "EqQBCkYIBxgCKkBjaG9zZS1pdHMtZXJyb3I=",
        0,
        chose.clone(),
    )
    .await;
    assert_eq!(answer.status, StatusCode::BAD_REQUEST, "{}", answer.text());
    assert!(
        answer.json()["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Content before this block differs"),
        "{}",
        answer.text()
    );
    let sent = env.mock.received();
    assert_eq!(sent.len(), 1, "sent once");
    assert_eq!(sent[0].json()["thinking"], chose);
}
