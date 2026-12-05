#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

//! A model's signed reasoning reaches only a provider that can verify it: an app that sends
//! back DeepSeek's or Grok's reasoning as Claude thinking, after an alias fell back or the app
//! switched models, gets an answer instead of Claude's "Invalid `signature`". The mock refuses
//! such thinking on Anthropic's own path as Claude does (`[mock:signatures]`).

use crate::common;

use std::sync::Arc;

use axum::http::StatusCode;
use common::v1::{Answer, Capture, Env, call};
use serde_json::{Value, json};

const DEEPSEEKS_SIGNATURE: &str = "c2lnbmF0dXJlLWV4YW1wbGUtMDAwMQ==";
const BLOB: &str = "kpp:reasoning:v1:";

async fn env() -> Env {
    let env = common::v1::env(Some(Arc::new(Capture::default())), None).await;
    let org = &env.owner.org_id;
    for (provider, secret, model) in [
        (
            "deepseek",
            "sk-test-deepseek-signatures-0000",
            "deepseek-flash",
        ),
        ("xai", "xai-test-signatures-credential-0000", "grok-4.7"),
    ] {
        let r = env
            .app
            .post(
                &format!("/orgs/{org}/credentials"),
                json!({ "provider": provider, "name": provider, "secret": secret }),
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
        let r = env
            .app
            .post(
                &format!("/orgs/{org}/projects/{}/models", env.project),
                json!({ "provider": provider, "model_id": model }),
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    }
    env
}

async fn model_id(env: &Env, model: &str) -> String {
    let models = env
        .app
        .get(
            &format!("/orgs/{}/projects/{}/models", env.owner.org_id, env.project),
            &env.owner.cookie,
        )
        .await;
    models.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["model_id"] == model)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn messages(env: &Env, model: &str, turns: Value) -> Answer {
    let body = json!({
        "model": model,
        "max_tokens": 1024,
        "thinking": { "type": "adaptive" },
        "messages": turns,
    });
    call(env, "/v1/messages", Some(&env.key), true, Some(body)).await
}

fn sent_thinking(env: &Env) -> Vec<Value> {
    env.mock.last().unwrap().json()["messages"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|m| m["content"].as_array().cloned().unwrap_or_default())
        .filter(|b| b["type"] == "thinking")
        .collect()
}

#[tokio::test]
async fn deepseeks_thinking_reaches_claude_neither_after_a_fallback_nor_after_a_model_switch() {
    let env = env().await;
    let deepseek = model_id(&env, "deepseek-flash").await;
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let r = env
        .app
        .post(
            &format!(
                "/orgs/{}/projects/{}/aliases",
                env.owner.org_id, env.project
            ),
            json!({ "name": "agent", "route": {
                "type": "model", "model": deepseek,
                "fallback": { "type": "model", "model": claude }
            } }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);

    let ask = "Hi! [mock:fixture=providers/deepseek/thinking-cache-hit] [mock:signatures]";
    let first = messages(&env, "agent", json!([{ "role": "user", "content": ask }])).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.text());
    assert_eq!(first.header("kaeso-provider"), Some("deepseek"));
    assert!(
        !first.text().contains(DEEPSEEKS_SIGNATURE),
        "{}",
        first.text()
    );
    let answer = first.json()["content"].clone();
    assert_eq!(answer[0]["type"], "thinking");
    assert!(answer[0]["signature"].as_str().unwrap().starts_with(BLOB));

    let history = |next: &str| {
        json!([
            { "role": "user", "content": ask },
            { "role": "assistant", "content": answer },
            { "role": "user", "content": next },
        ])
    };
    let fell_back = messages(
        &env,
        "agent",
        history("Tell me more. [mock:fail=deepseek-flash overloaded]"),
    )
    .await;
    assert_eq!(fell_back.status, StatusCode::OK, "{}", fell_back.text());
    assert_eq!(fell_back.header("kaeso-provider"), Some("anthropic"));
    assert_eq!(env.mock.last().unwrap().path, "/v1/messages");
    assert!(sent_thinking(&env).is_empty(), "{:?}", sent_thinking(&env));

    let switched = messages(&env, "claude-haiku-4-5", history("Tell me more.")).await;
    assert_eq!(switched.status, StatusCode::OK, "{}", switched.text());
    assert!(sent_thinking(&env).is_empty());

    let back = messages(&env, "deepseek-flash", history("Tell me more.")).await;
    assert_eq!(back.status, StatusCode::OK, "{}", back.text());
    assert_eq!(env.mock.last().unwrap().path, "/anthropic/v1/messages");
    let thinking = sent_thinking(&env);
    assert_eq!(thinking.len(), 1, "{thinking:?}");
    assert_eq!(thinking[0]["signature"], DEEPSEEKS_SIGNATURE);
    assert_eq!(
        thinking[0]["thinking"],
        "The user greets me and asks how I am. I'll answer briefly."
    );
}

// And back: after a switch from Claude to Grok, the TUI sends Claude's thinking signature as a
// reasoning item's `encrypted_content`, which xAI can't decrypt (400).
#[tokio::test]
async fn claude_thinking_an_app_moves_into_grok_reasoning_is_left_out() {
    let env = env().await;
    let claude_signature = "CAQS+AUKEAgUGAI4AUIIdGhpbmtpbmcSDFgecEAqhXJnd6ibThoM85GfgtSg";
    let r = call(
        &env,
        "/v1/responses",
        Some(&env.key),
        false,
        Some(json!({
            "model": "grok-4.7",
            "store": false,
            "include": ["reasoning.encrypted_content"],
            "input": [
                { "role": "user", "content": "Think about it." },
                { "type": "reasoning", "id": "", "encrypted_content": claude_signature,
                  "summary": [{ "type": "summary_text", "text": "Thinking it over." }] },
                { "role": "assistant", "content": "Done." },
                { "role": "user", "content": "Now in short." }
            ],
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-provider"), Some("xai"));
    let sent = env.mock.last().unwrap().json();
    assert!(
        sent["input"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["type"] != "reasoning"),
        "{sent}"
    );
}

// Grok Build's TUI copies a Grok turn's reasoning `encrypted_content` into a thinking signature
// when the session switches to Claude.
#[tokio::test]
async fn grok_reasoning_an_app_moves_into_claude_thinking_is_left_out() {
    let env = env().await;
    let ask = "Think about it. [mock:fixture=reasoning-encrypted] [mock:signatures]";
    let first = call(
        &env,
        "/v1/responses",
        Some(&env.key),
        false,
        Some(json!({
            "model": "grok-4.7",
            "store": false,
            "include": ["reasoning.encrypted_content"],
            "reasoning": { "effort": "low", "summary": "auto" },
            "input": ask,
        })),
    )
    .await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.text());
    assert_eq!(first.header("kaeso-provider"), Some("xai"));
    let output = first.json()["output"].clone();
    let reasoning = output
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["type"] == "reasoning")
        .unwrap()
        .clone();
    let sealed = reasoning["encrypted_content"].as_str().unwrap();
    assert!(sealed.starts_with(BLOB), "{reasoning}");
    let summary = reasoning["summary"][0]["text"].as_str().unwrap_or_default();

    let turns = json!([
        { "role": "user", "content": "Think about it. [mock:signatures]" },
        { "role": "assistant", "content": [
            { "type": "thinking", "thinking": summary, "signature": sealed },
            { "type": "text", "text": "Done." }
        ] },
        { "role": "user", "content": "Now in short." },
    ]);
    let r = messages(&env, "claude-haiku-4-5", turns.clone()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(sent_thinking(&env).is_empty(), "{:?}", sent_thinking(&env));

    let mut unsigned = turns;
    unsigned[1]["content"][0]["signature"] = json!("");
    let r = messages(&env, "claude-haiku-4-5", unsigned).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(sent_thinking(&env).is_empty());
}
