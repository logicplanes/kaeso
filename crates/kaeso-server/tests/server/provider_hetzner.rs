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
    let o = env.outcomes().await.pop().unwrap();
    // 1 token at $0.08, 240 at $0.021 and 16 at $0.33 a million.
    let cost = kaeso_server::services::usage::costed(&o).1.normalize();
    assert_eq!(cost.to_string(), "0.0000104");
    let usage = o.usage.unwrap();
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

#[tokio::test]
async fn a_streamed_reply_keeps_its_reasoning_for_an_app_of_another_format() {
    let env = env().await;
    let r = post(
        &env,
        "/v1/responses",
        json!({
            "model": named(QWEN),
            "input": format!("Prime? {}", fixture("recorded-reasoning-stream")),
            "stream": true,
        }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(r.text().contains("response.reasoning_summary_text.delta"));
    assert!(r.text().contains("response.completed"), "{}", r.text());
}

#[tokio::test]
async fn fields_hetzner_would_ignore_are_refused_before_anything_is_sent() {
    let env = env().await;
    let with = |mut body: Value, field: &str, value: Value| {
        body[field] = value;
        body
    };
    let asked = [
        (
            "/v1/chat/completions",
            chat(&named(QWEN), "Hi"),
            "store",
            json!(true),
        ),
        (
            "/v1/chat/completions",
            chat(&named(QWEN), "Hi"),
            "service_tier",
            json!("flex"),
        ),
        (
            "/v1/chat/completions",
            chat(&named(QWEN), "Hi"),
            "metadata",
            json!({ "a": "b" }),
        ),
        (
            "/v1/chat/completions",
            chat(&named(QWEN), "Hi"),
            "prompt_cache_retention",
            json!("24h"),
        ),
        (
            "/v1/messages",
            messages(&named(GLM), "Hi"),
            "container",
            json!("container_1"),
        ),
    ];
    for (path, body, field, value) in asked {
        let r = post(&env, path, with(body, field, value)).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{field}: {}", r.text());
        assert!(
            r.text().contains(field) && r.text().contains("Hetzner"),
            "{}",
            r.text()
        );
    }
    assert!(env.mock.received().is_empty());
}

#[tokio::test]
async fn a_prompt_too_long_tells_an_anthropic_app_to_compact() {
    let env = env().await;
    let text = "Hello [mock:error=providers/hetzner/recorded-context-length]";
    let r = post(&env, "/v1/messages", messages(&named(GLM), text)).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    let said = r.json()["error"]["message"].as_str().unwrap().to_owned();
    assert!(said.starts_with("prompt is too long: "), "{said}");
}

#[tokio::test]
async fn a_refused_token_reads_the_same_on_every_path() {
    let env = env().await;
    let text = "Hello [mock:error=providers/hetzner/recorded-refused-token-401]";
    let r = post(&env, "/v1/messages", messages(&named(GLM), text)).await;
    assert_eq!(r.status, StatusCode::BAD_GATEWAY, "{}", r.text());
    let o = env.outcomes().await.pop().unwrap();
    assert_eq!(o.error_message.as_deref(), Some("unauthorized"));
}

#[tokio::test]
async fn testing_a_refused_token_shows_hetzners_word_for_it() {
    let env = env().await;
    let credentials = format!("/orgs/{}/credentials", env.owner.org_id);
    let r = env
        .app
        .post(
            &credentials,
            json!({ "provider": "hetzner", "name": "wrong",
                "secret": "hit_[mock:models=list-refuses-key]-0002" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let path = format!("{credentials}/{}/check", r.body["id"].as_str().unwrap());
    let r = env
        .app
        .post(&path, json!({}), Some(&env.owner.cookie))
        .await;
    assert_eq!(
        r.body,
        json!({ "result": "refused", "models": null, "detail": "unauthorized" })
    );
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
    assert_eq!(o.error_message.as_deref(), Some("unauthorized"));
}

#[tokio::test]
async fn a_rate_limit_passes_on_as_one_with_the_time_to_wait() {
    let env = env().await;
    let r = refused(&env, "rate-limited-doc-429").await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert_eq!(r.header("retry-after"), Some("7"));
    assert_eq!(
        r.json()["error"]["message"],
        "ResourceExhausted - rate limit exceeded"
    );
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
