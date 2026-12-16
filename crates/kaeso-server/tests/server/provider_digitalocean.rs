#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::sync::Arc;

use axum::http::StatusCode;
use common::v1::{Capture, Env, call, chat, messages};
use serde_json::{Value, json};

const SECRET: &str = "doo_v1_test-digitalocean-credential-0001";
const GPT_OSS: &str = "openai-gpt-oss-120b";
const CLAUDE: &str = "anthropic-claude-opus-4.5";
const GLM: &str = "glm-5.3";
const EMBED: &str = "qwen3-embedding-0.6b";

fn fixture(name: &str) -> String {
    format!("[mock:fixture=providers/digitalocean/{name}]")
}

async fn env() -> Env {
    let env = common::v1::env(Some(Arc::new(Capture::default())), None).await;
    let org = &env.owner.org_id;
    let r = env
        .app
        .post(
            &format!("/orgs/{org}/credentials"),
            json!({ "provider": "digitalocean", "name": "digitalocean", "secret": SECRET }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    for model in [GPT_OSS, CLAUDE, GLM, EMBED] {
        let r = env
            .app
            .post(
                &format!("/orgs/{org}/projects/{}/models", env.project),
                json!({ "provider": "digitalocean", "model_id": model }),
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{model}: {:?}", r.body);
    }
    env
}

fn sent_to_digitalocean(env: &Env, path: &str) -> Value {
    let sent = env.mock.last().unwrap();
    assert_eq!(sent.path, path);
    assert_eq!(
        sent.header("authorization"),
        Some(format!("Bearer {SECRET}").as_str())
    );
    sent.json()
}

#[tokio::test]
async fn chat_apps_reach_digitalocean_with_the_key_and_the_end_user_as_user() {
    let env = env().await;
    let mut body = chat(GPT_OSS, "Hello");
    body["safety_identifier"] = json!("user-0001");
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(body),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-provider"), Some("digitalocean"));
    let sent = sent_to_digitalocean(&env, "/v1/chat/completions");
    assert_eq!(sent["model"], GPT_OSS);
    assert_eq!(sent["user"], "user-0001");
    assert!(sent.get("safety_identifier").is_none());
}

#[tokio::test]
async fn a_claude_models_cache_reads_count_as_part_of_the_prompt() {
    let env = env().await;
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat(
            CLAUDE,
            &format!("Who may end the agreement? {}", fixture("claude-cache-doc")),
        )),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let usage = &r.json()["usage"];
    assert_eq!(usage["prompt_tokens"], 1057);
    assert_eq!(usage["prompt_tokens_details"]["cached_tokens"], 1043);
    assert_eq!(usage["completion_tokens"], 100);
    let o = env.outcomes().await.pop().unwrap();
    assert_eq!(o.provider, Some("digitalocean"));
    assert!(!format!("{o:?}").contains(SECRET));
    let billed = o.usage.unwrap();
    assert_eq!(
        (billed.input_tokens, billed.cache_read_tokens),
        (14, 1043),
        "{billed:?}"
    );
}

fn sse_data(text: &str) -> Vec<Value> {
    text.lines()
        .filter_map(|l| l.strip_prefix("data: "))
        .filter_map(|d| serde_json::from_str(d).ok())
        .collect()
}

#[tokio::test]
async fn a_streamed_claude_models_usage_counts_its_cache_as_part_of_the_prompt() {
    let env = env().await;
    let mut body = chat(
        CLAUDE,
        &format!(
            "Who may end the agreement? {}",
            fixture("claude-cache-stream-doc")
        ),
    );
    body["stream"] = json!(true);
    body["stream_options"] = json!({ "include_usage": true });
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(body),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let chunks = sse_data(&r.text());
    let usage = &chunks.iter().rev().find(|c| !c["usage"].is_null()).unwrap()["usage"];
    assert_eq!(usage["prompt_tokens"], 1057, "{usage}");
    assert_eq!(usage["prompt_tokens_details"]["cached_tokens"], 1043);
    assert_eq!(usage["total_tokens"], 1157);
    let billed = env.outcomes().await.pop().unwrap().usage.unwrap();
    assert_eq!(
        (billed.input_tokens, billed.cache_read_tokens),
        (14, 1043),
        "{billed:?}"
    );
}

#[tokio::test]
async fn a_model_above_the_accounts_tier_is_one_the_key_cant_call_not_a_refused_key() {
    let env = env().await;
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat(
            CLAUDE,
            "Hello [mock:error=providers/digitalocean/recorded-subscription-tier]",
        )),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.text());
    assert!(
        r.text()
            .contains("this model is not available for your subscription tier"),
        "{}",
        r.text()
    );
    assert!(!r.text().contains("refused this project's provider key"));
}

#[tokio::test]
async fn anthropic_apps_reach_claude_at_the_messages_api_and_other_models_through_chat() {
    let env = env().await;
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages(CLAUDE, "Hello")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let sent = sent_to_digitalocean(&env, "/v1/messages");
    assert_eq!(sent["model"], CLAUDE);

    env.mock.clear();
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages(GLM, "Hello")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        sent_to_digitalocean(&env, "/v1/chat/completions")["model"],
        GLM
    );
}

#[tokio::test]
async fn embeddings_reach_digitalocean_and_dimensions_are_refused_before_anything_is_sent() {
    let env = env().await;
    let r = call(
        &env,
        "/v1/embeddings",
        Some(&env.key),
        false,
        Some(json!({
            "model": EMBED,
            "input": format!("hello world {}", fixture("hello-world-doc")),
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        r.json()["data"][0]["embedding"],
        json!([0.0123, -0.0456, 0.0001])
    );
    assert_eq!(sent_to_digitalocean(&env, "/v1/embeddings")["model"], EMBED);

    env.mock.clear();
    let r = call(
        &env,
        "/v1/embeddings",
        Some(&env.key),
        false,
        Some(json!({ "model": EMBED, "input": "hello", "dimensions": 256 })),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert!(
        r.json()["error"]["message"]
            .as_str()
            .unwrap()
            .contains("DigitalOcean"),
        "{}",
        r.text()
    );
    assert!(env.mock.received().is_empty());
}

#[tokio::test]
async fn a_refused_digitalocean_key_reaches_apps_as_a_provider_error_with_its_message() {
    let env = env().await;
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat(
            GPT_OSS,
            "Hello [mock:error=providers/digitalocean/recorded-invalid-api-key]",
        )),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_GATEWAY, "{}", r.text());
    let o = env.outcomes().await.pop().unwrap();
    assert_eq!(o.provider, Some("digitalocean"));
    assert!(format!("{o:?}").contains("Unable to authenticate you"));
    assert!(!format!("{o:?}").contains(SECRET));
}
