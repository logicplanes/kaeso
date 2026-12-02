#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use common::v1::{Answer, Capture, Env, call, chat, messages};
use serde_json::{Value, json};

const MODEL: &str = "claude-haiku-4-5";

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
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(key.body["secret"].as_str().unwrap()),
        false,
        Some(chat(MODEL, "Hi")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(r.json()["usage"].get("cost").is_none(), "{}", r.text());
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
