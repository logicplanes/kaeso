#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::sync::Arc;

use axum::http::StatusCode;
use common::v1::{Answer, Capture, Env, call, chat, messages};
use serde_json::{Value, json};

const SECRET: &str = "hit_testhetznerinferencetoken000000000000000000000001";
const QWEN: &str = "Qwen/Qwen4-35B-A3B";
const GLM: &str = "zai-org/GLM-5.3";
const BIENENELFE: &str = "Aleph-Alpha/Bienenelfe-1";
const EMBED: &str = "BAAI/bge-m3";

fn fixture(name: &str) -> String {
    format!("[mock:fixture=providers/hetzner/{name}]")
}

async fn env() -> Env {
    let env = common::v1::env(Some(Arc::new(Capture::default())), None).await;
    let org = &env.owner.org_id;
    let r = env
        .app
        .post(
            &format!("/orgs/{org}/credentials"),
            json!({ "provider": "hetzner", "name": "hetzner", "secret": SECRET }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    for model in [QWEN, GLM, BIENENELFE, EMBED] {
        let r = env
            .app
            .post(
                &format!("/orgs/{org}/projects/{}/models", env.project),
                json!({ "provider": "hetzner", "model_id": model }),
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{model}: {:?}", r.body);
    }
    env
}

fn named(model: &str) -> String {
    format!("hetzner/{model}")
}

fn sent(env: &Env, path: &str) -> Value {
    let sent = env.mock.last().unwrap();
    assert_eq!(sent.path, path);
    assert_eq!(
        sent.header("authorization"),
        Some(format!("Bearer {SECRET}").as_str())
    );
    sent.json()
}

async fn post(env: &Env, path: &str, body: Value) -> Answer {
    call(
        env,
        path,
        Some(&env.key),
        path == "/v1/messages",
        Some(body),
    )
    .await
}

#[tokio::test]
async fn chat_apps_reach_hetzner_with_the_token_and_without_the_end_users_id() {
    let env = env().await;
    let mut body = chat(
        &named(QWEN),
        &format!("Prime? {}", fixture("recorded-reasoning")),
    );
    body["user"] = json!("user-0001");
    let r = post(&env, "/v1/chat/completions", body).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-provider"), Some("hetzner"));
    assert!(r.json()["choices"][0]["message"]["reasoning"].is_string());
    let sent = sent(&env, "/v1/chat/completions");
    assert_eq!(sent["model"], QWEN);
    assert!(sent.get("user").is_none() && sent.get("safety_identifier").is_none());
    let o = env.outcomes().await.pop().unwrap();
    assert_eq!(o.provider, Some("hetzner"));
    assert!(!format!("{o:?}").contains(SECRET));
}

#[tokio::test]
async fn cached_input_is_billed_at_its_own_price() {
    let env = env().await;
    let r = post(
        &env,
        "/v1/chat/completions",
        chat(
            &named(BIENENELFE),
            &format!("Say hi. {}", fixture("recorded-cached")),
        ),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let usage = env.outcomes().await.pop().unwrap().usage.unwrap();
    assert_eq!(
        (
            usage.input_tokens,
            usage.cache_read_tokens,
            usage.output_tokens
        ),
        (1, 240, 16)
    );
}

#[tokio::test]
async fn anthropic_apps_reach_the_messages_api_which_counts_tokens_too() {
    let env = env().await;
    let r = post(&env, "/v1/messages", messages(&named(GLM), "Hello")).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(sent(&env, "/v1/messages")["model"], GLM);

    env.mock.clear();
    let mut body = messages(&named(GLM), "Hello");
    body.as_object_mut().unwrap().remove("max_tokens");
    let r = post(&env, "/v1/messages/count_tokens", body).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(sent(&env, "/v1/messages/count_tokens")["model"], GLM);
}

#[tokio::test]
async fn responses_apps_go_through_chat_and_get_the_reasoning_to_send_back() {
    let env = env().await;
    let r = post(
        &env,
        "/v1/responses",
        json!({
            "model": named(QWEN),
            "input": format!("Prime? {}", fixture("recorded-reasoning")),
            "tools": [{ "type": "web_search" }],
        }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    sent(&env, "/v1/chat/completions");
    let reply = r.json();
    let reasoning = reply["output"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["type"] == "reasoning")
        .unwrap();
    assert!(
        !reasoning["summary"].as_array().unwrap().is_empty(),
        "{reply}"
    );
    assert!(reasoning["encrypted_content"].is_string(), "{reply}");
}

#[tokio::test]
async fn a_strict_tool_reaches_bienenelfe_without_strict_and_the_app_is_told() {
    let env = env().await;
    let mut body = chat(&named(BIENENELFE), "Hello");
    body["tools"] = json!([{ "type": "function", "function": { "name": "f", "strict": true,
        "parameters": { "type": "object", "properties": {}, "additionalProperties": false } } }]);
    let r = post(&env, "/v1/chat/completions", body).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(
        sent(&env, "/v1/chat/completions")["tools"][0]["function"]
            .get("strict")
            .is_none()
    );
    assert_eq!(r.header("kaeso-adapted"), Some("tools[0]"));
}

#[tokio::test]
async fn embeddings_reach_hetzner() {
    let env = env().await;
    let r = post(
        &env,
        "/v1/embeddings",
        json!({
            "model": named(EMBED),
            "input": format!("Hello world {}", fixture("recorded-base64")),
            "encoding_format": "base64",
        }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(sent(&env, "/v1/embeddings")["model"], EMBED);
}

async fn refused(env: &Env, error: &str) -> Answer {
    let text = format!("Hello [mock:error=providers/hetzner/{error}]");
    post(env, "/v1/chat/completions", chat(&named(QWEN), &text)).await
}

#[tokio::test]
async fn an_unknown_model_is_a_404_and_never_a_refused_token() {
    let env = env().await;
    let r = refused(&env, "recorded-unknown-model-401").await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.text());
    assert!(!r.text().contains("refused this project's provider key"));
}

#[tokio::test]
async fn a_refused_token_is_a_provider_error_that_keeps_hetzners_word_in_the_log() {
    let env = env().await;
    let r = refused(&env, "recorded-refused-token-401").await;
    assert_eq!(r.status, StatusCode::BAD_GATEWAY, "{}", r.text());
    let o = env.outcomes().await.pop().unwrap();
    assert!(format!("{o:?}").contains("unauthorized"));
}

#[tokio::test]
async fn a_rate_limit_passes_on_as_one_with_the_time_to_wait() {
    let env = env().await;
    let r = refused(&env, "rate-limited-doc-429").await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert_eq!(r.header("retry-after"), Some("7"));
    assert!(r.text().contains("ResourceExhausted - rate limit exceeded"));
}

#[tokio::test]
async fn a_used_up_consumption_cap_is_a_billing_refusal_no_app_should_retry() {
    let env = env().await;
    let r = refused(&env, "consumption-cap-doc-429").await;
    assert_eq!(r.status, StatusCode::BAD_GATEWAY, "{}", r.text());
    assert!(r.text().contains("billing or quota"), "{}", r.text());
    assert_eq!(r.header("x-should-retry"), Some("false"));
    assert_eq!(
        env.mock
            .received()
            .iter()
            .filter(|c| c.path == "/v1/chat/completions")
            .count(),
        1
    );
}
