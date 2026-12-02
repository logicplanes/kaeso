#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use common::v1::{Answer, Capture, Env, call, chat, messages};
use kaeso_testkit::mock_provider::MockProvider;
use serde_json::{Value, json};

const MODEL: &str = "claude-haiku-4-5";
const FLASH: &str = "deepseek-flash";
const SAID_BY_THE_PROVIDER: [&str; 4] = [
    "cost_partial",
    "cost_currency",
    "cost_in_currency",
    "cost_details",
];

async fn env() -> Env {
    common::v1::env(Some(Arc::new(Capture::default())), None).await
}

async fn logged_cost(env: &Env) -> Value {
    let o = env.outcomes().await.pop().unwrap();
    let cost = kaeso_server::services::usage::costed(&o).1.normalize();
    assert!(!cost.is_zero());
    serde_json::from_str(&cost.to_string()).unwrap()
}

fn frames(a: &Answer) -> Vec<Value> {
    a.text()
        .lines()
        .filter_map(|l| l.strip_prefix("data: "))
        .filter_map(|d| serde_json::from_str(d).ok())
        .collect()
}

// DeepSeek through the mock, as Chat Completions, which serves fixtures without usage.
async fn env_with_chat_provider() -> (Env, MockProvider) {
    let provider = MockProvider::start().await;
    let env = common::v1::env(
        Some(Arc::new(Capture::default())),
        Some(&[(
            "KAESO_PROVIDERS_DEEPSEEK_BASE_URL",
            provider.base_url.as_str(),
        )]),
    )
    .await;
    let org = &env.owner.org_id;
    let r = env
        .app
        .post(
            &format!("/orgs/{org}/credentials"),
            json!({ "provider": "deepseek", "name": "DeepSeek", "secret": "sk-test-deepseek-credential-0005" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let r = env
        .app
        .post(
            &format!("/orgs/{org}/projects/{}/models", env.project),
            json!({ "provider": "deepseek", "model_id": FLASH, "overrides": { "egress_dialect": "openai_chat" } }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    (env, provider)
}

async fn without_content(env: &Env) {
    let r = env
        .app
        .call(
            Method::PATCH,
            &format!(
                "/orgs/{}/projects/{}/logs/settings",
                env.owner.org_id, env.project
            ),
            Some(json!({ "content_logging": false })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.body["effective_content_logging"], false, "{:?}", r.body);
}

async fn key_without_costs(env: &Env) -> String {
    let base = format!("/orgs/{}/projects/{}", env.owner.org_id, env.project);
    let account = env
        .app
        .post(
            &format!("{base}/service-accounts"),
            json!({ "name": "no-costs", "role": "developer", "rights_removed": ["costs.view"] }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(account.status, StatusCode::CREATED, "{:?}", account.body);
    let key = env
        .app
        .post(
            &format!(
                "{base}/service-accounts/{}/keys",
                account.body["id"].as_str().unwrap()
            ),
            json!({ "name": "no-costs" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(key.status, StatusCode::CREATED, "{:?}", key.body);
    key.body["secret"].as_str().unwrap().to_owned()
}

fn with_cost(events: &[Value]) -> Vec<&Value> {
    events
        .iter()
        .filter(|f| f.to_string().contains("\"cost"))
        .collect()
}

async fn set(env: &Env, enabled: bool) -> common::Resp {
    env.app
        .call(
            Method::PATCH,
            &format!(
                "/orgs/{}/projects/{}/usage-cost",
                env.owner.org_id, env.project
            ),
            Some(json!({ "enabled": enabled })),
            Some(&env.owner.cookie),
        )
        .await
}

#[tokio::test]
async fn a_reply_says_its_cost_in_its_usage_in_every_format() {
    let env = env().await;
    let asked = [
        ("/v1/chat/completions", false, chat(MODEL, "Hi"), "usage"),
        ("/v1/messages", true, messages(MODEL, "Hi"), "usage"),
        (
            "/v1/responses",
            false,
            json!({ "model": MODEL, "input": "Hi" }),
            "usage",
        ),
        (
            "/v1beta/models/claude-haiku-4-5:generateContent",
            false,
            json!({ "contents": [{ "role": "user", "parts": [{ "text": "Hi" }] }] }),
            "usageMetadata",
        ),
    ];
    for (path, anthropic, body, usage) in asked {
        let r = call(&env, path, Some(&env.key), anthropic, Some(body)).await;
        assert_eq!(r.status, StatusCode::OK, "{path}: {}", r.text());
        let usage = &r.json()[usage];
        assert_eq!(usage["cost"], logged_cost(&env).await, "{path}: {usage}");
        assert_eq!(
            r.header("kaeso-cost"),
            Some(usage["cost"].to_string().as_str()),
            "{path}"
        );
        for absent in [
            "cost_partial",
            "cost_currency",
            "costPartial",
            "costCurrency",
        ] {
            assert!(usage.get(absent).is_none(), "{path}: {usage}");
        }
    }
}

#[tokio::test]
async fn a_stream_says_its_cost_in_its_last_usage_event() {
    let env = env().await;
    let translated = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(json!({
            "model": MODEL,
            "stream": true,
            "stream_options": { "include_usage": true },
            "messages": [{ "role": "user", "content": "Hi" }],
        })),
    )
    .await;
    assert_eq!(translated.status, StatusCode::OK, "{}", translated.text());
    let with_usage: Vec<Value> = frames(&translated)
        .into_iter()
        .filter(|f| f["usage"].is_object())
        .collect();
    assert_eq!(with_usage.len(), 1, "{}", translated.text());
    assert_eq!(with_usage[0]["usage"]["cost"], logged_cost(&env).await);

    let mut body = messages(MODEL, "Hi");
    body["stream"] = json!(true);
    let same = call(&env, "/v1/messages", Some(&env.key), true, Some(body)).await;
    assert_eq!(same.status, StatusCode::OK, "{}", same.text());
    let events = frames(&same);
    let costs: Vec<&Value> = events
        .iter()
        .filter(|f| f.to_string().contains("\"cost\""))
        .collect();
    assert_eq!(costs.len(), 1, "{}", same.text());
    assert_eq!(costs[0]["type"], "message_delta");
    assert_eq!(costs[0]["usage"]["cost"], logged_cost(&env).await);

    let responses = call(
        &env,
        "/v1/responses",
        Some(&env.key),
        false,
        Some(json!({ "model": MODEL, "input": "Hi", "stream": true })),
    )
    .await;
    assert_eq!(responses.status, StatusCode::OK, "{}", responses.text());
    let events = frames(&responses);
    let done = events.last().unwrap();
    assert_eq!(done["type"], "response.completed");
    assert_eq!(done["response"]["usage"]["cost"], logged_cost(&env).await);
}

#[tokio::test]
async fn a_key_whose_owner_may_not_see_costs_gets_no_cost() {
    let env = env().await;
    let key = key_without_costs(&env).await;
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&key),
        false,
        Some(chat(MODEL, "Hi")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(r.json()["usage"].get("cost").is_none(), "{}", r.text());
}

#[tokio::test]
async fn a_cost_the_provider_wrote_never_reaches_the_app() {
    let env = env().await;
    // The mock's `usage-cost` fixtures carry a cost of the provider's own, partial and in euros.
    let hint = "Hi [mock:fixture=usage-cost]";
    let streamed = "Hi [mock:fixture=stream-usage-cost]";
    for (path, anthropic, body) in [
        ("/v1/messages", true, messages(MODEL, hint)),
        ("/v1/chat/completions", false, chat(MODEL, hint)),
    ] {
        let r = call(&env, path, Some(&env.key), anthropic, Some(body)).await;
        assert_eq!(r.status, StatusCode::OK, "{path}: {}", r.text());
        let usage = &r.json()["usage"];
        assert_eq!(usage["cost"], logged_cost(&env).await, "{path}: {usage}");
        for gone in SAID_BY_THE_PROVIDER {
            assert!(usage.get(gone).is_none(), "{path}: {usage}");
        }
    }
    // Decoded and encoded again, then, without content logging, passed through as it came.
    for passed_through in [false, true] {
        if passed_through {
            without_content(&env).await;
        }
        let mut body = messages(MODEL, streamed);
        body["stream"] = json!(true);
        let s = call(&env, "/v1/messages", Some(&env.key), true, Some(body)).await;
        assert_eq!(s.status, StatusCode::OK, "{}", s.text());
        let events = frames(&s);
        let costs = with_cost(&events);
        assert_eq!(costs.len(), 1, "{}", s.text());
        assert_eq!(costs[0]["type"], "message_delta");
        assert_eq!(costs[0]["usage"]["cost"], logged_cost(&env).await);
        for gone in SAID_BY_THE_PROVIDER {
            assert!(costs[0]["usage"].get(gone).is_none(), "{}", s.text());
        }
    }
    let key = key_without_costs(&env).await;
    let r = call(
        &env,
        "/v1/messages",
        Some(&key),
        true,
        Some(messages(MODEL, hint)),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(!r.text().contains("\"cost"), "{}", r.text());
    let mut body = messages(MODEL, streamed);
    body["stream"] = json!(true);
    let s = call(&env, "/v1/messages", Some(&key), true, Some(body)).await;
    assert_eq!(s.status, StatusCode::OK, "{}", s.text());
    assert!(!s.text().contains("\"cost"), "{}", s.text());
}

#[tokio::test]
async fn a_reply_without_the_providers_usage_says_the_estimate_and_a_stream_no_cost() {
    let (env, _provider) = env_with_chat_provider().await;
    let hint = "Hello there [mock:fixture=without-usage]";
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages(FLASH, hint)),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(env.outcomes().await.last().unwrap().usage_estimated);
    let cost = logged_cost(&env).await;
    assert_eq!(r.json()["usage"]["cost"], cost, "{}", r.text());
    assert_eq!(
        r.header("kaeso-cost")
            .map(|h| serde_json::from_str::<Value>(h).unwrap()),
        Some(cost)
    );
    // A Chat reply without usage keeps having none; the header still says the estimate.
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat(FLASH, hint)),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(r.json().get("usage").is_none(), "{}", r.text());
    assert!(r.header("kaeso-cost").is_some_and(|h| h != "0"));

    let mut body = messages(FLASH, "Hello there [mock:fixture=stream-doc]");
    body["stream"] = json!(true);
    let s = call(&env, "/v1/messages", Some(&env.key), true, Some(body)).await;
    assert_eq!(s.status, StatusCode::OK, "{}", s.text());
    assert!(s.text().contains("message_stop"), "{}", s.text());
    assert!(!s.text().contains("\"cost"), "{}", s.text());
    assert!(env.outcomes().await.last().unwrap().usage_estimated);
}

#[tokio::test]
async fn a_gemini_stream_says_its_cost_in_its_last_chunk() {
    let env = env().await;
    let s = call(
        &env,
        "/v1beta/models/claude-haiku-4-5:streamGenerateContent?alt=sse",
        Some(&env.key),
        false,
        Some(json!({ "contents": [{ "role": "user", "parts": [{ "text": "Hi" }] }] })),
    )
    .await;
    assert_eq!(s.status, StatusCode::OK, "{}", s.text());
    let events = frames(&s);
    let costs = with_cost(&events);
    assert_eq!(costs.len(), 1, "{}", s.text());
    assert!(
        std::ptr::eq(costs[0], events.last().unwrap()),
        "{}",
        s.text()
    );
    assert_eq!(costs[0]["usageMetadata"]["cost"], logged_cost(&env).await);
}

#[tokio::test]
async fn a_project_turns_the_cost_in_replies_off_and_the_change_is_audited() {
    let env = env().await;
    let path = format!(
        "/orgs/{}/projects/{}/usage-cost",
        env.owner.org_id, env.project
    );
    let before = env.app.get(&path, &env.owner.cookie).await;
    assert_eq!(before.body, json!({ "enabled": true }));
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat(MODEL, "Hi")),
    )
    .await;
    assert!(r.json()["usage"]["cost"].is_number(), "{}", r.text());

    let off = set(&env, false).await;
    assert_eq!(off.status, StatusCode::OK, "{:?}", off.body);
    assert_eq!(off.body, json!({ "enabled": false }));
    assert_eq!(env.app.get(&path, &env.owner.cookie).await.body, off.body);
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat(MODEL, "Hi")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(r.json()["usage"].get("cost").is_none(), "{}", r.text());
    assert!(r.header("kaeso-cost").is_some(), "the header stays");
    let mut body = messages(MODEL, "Hi");
    body["stream"] = json!(true);
    let stream = call(&env, "/v1/messages", Some(&env.key), true, Some(body)).await;
    assert!(!stream.text().contains("\"cost\""), "{}", stream.text());

    let audit = env
        .app
        .get(
            &format!(
                "/orgs/{}/audit-log?action=usage_cost.project_update",
                env.owner.org_id
            ),
            &env.owner.cookie,
        )
        .await;
    let event = &audit.body["data"][0];
    assert_eq!(
        (&event["before"]["enabled"], &event["after"]["enabled"]),
        (&json!(true), &json!(false)),
        "{:?}",
        audit.body
    );

    assert_eq!(set(&env, true).await.body, json!({ "enabled": true }));
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat(MODEL, "Hi")),
    )
    .await;
    assert!(r.json()["usage"]["cost"].is_number(), "{}", r.text());
}
