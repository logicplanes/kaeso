#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::sync::Arc;

use axum::http::StatusCode;
use common::v1::{Answer, Capture, Env, call, chat, messages};
use rust_decimal::Decimal;
use serde_json::{Value, json};

const OPENROUTER_SECRET: &str = "sk-or-v1-test-openrouter-credential-0004";
const VERCEL_SECRET: &str = "vck_test-vercel-credential-0007";
// KPMR lists it at its cheapest endpoint's $0.007 in and $5.80 out per million tokens.
const GLM: &str = "z-ai/glm-5.2";
const EMBEDDING: &str = "openai/text-embedding-3-small";

async fn env(provider: &str, secret: &str, models: &[(&str, Option<Value>)]) -> Env {
    let env = common::v1::env(Some(Arc::new(Capture::default())), None).await;
    let org = &env.owner.org_id;
    let r = env
        .app
        .post(
            &format!("/orgs/{org}/credentials"),
            json!({ "provider": provider, "name": provider, "secret": secret }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    for (model, overrides) in models {
        let mut added = json!({ "provider": provider, "model_id": model });
        if let Some(o) = overrides {
            added["overrides"] = o.clone();
        }
        let r = env
            .app
            .post(
                &format!("/orgs/{org}/projects/{}/models", env.project),
                added,
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{model}: {:?}", r.body);
    }
    env
}

async fn openrouter() -> Env {
    env(
        "openrouter",
        OPENROUTER_SECRET,
        &[(GLM, None), (EMBEDDING, None)],
    )
    .await
}

fn usd(s: &str) -> Decimal {
    s.parse().unwrap()
}

fn asking(fixture: &str) -> String {
    format!("What is the capital of France? [mock:fixture=providers/openrouter/{fixture}]")
}

// What the request log, budgets and usage totals record for the last request.
async fn recorded(env: &Env) -> (Decimal, bool) {
    let o = env.outcomes().await.pop().unwrap();
    (
        kaeso_server::services::usage::costed(&o).1.normalize(),
        kaeso_server::services::usage::cost_known(&o),
    )
}

fn frames(a: &Answer) -> Vec<Value> {
    a.text()
        .lines()
        .filter_map(|l| l.strip_prefix("data: "))
        .filter_map(|d| serde_json::from_str(d).ok())
        .collect()
}

fn number(cost: &str) -> Value {
    serde_json::from_str(cost).unwrap()
}

async fn answered(env: &Env, path: &str, anthropic: bool, body: Value) -> Answer {
    let r = call(env, path, Some(&env.key), anthropic, Some(body)).await;
    assert_eq!(r.status, StatusCode::OK, "{path}: {}", r.text());
    assert_eq!(r.header("kaeso-provider"), Some("openrouter"));
    r
}

#[tokio::test]
async fn an_openrouter_chat_reply_costs_what_openrouter_says_it_charged() {
    let env = openrouter().await;
    let model = format!("openrouter/{GLM}");
    let r = answered(
        &env,
        "/v1/chat/completions",
        false,
        chat(&model, &asking("doc-usage-cost")),
    )
    .await;
    assert_eq!(
        recorded(&env).await,
        (usd("0.95"), true),
        "`usage.cost`, not 194 prompt and 2 completion tokens at KPMR's $0.007 and $5.80"
    );
    assert_eq!(r.json()["usage"]["cost"], number("0.95"), "{}", r.text());
    assert_eq!(r.header("kaeso-cost"), Some("0.95"));
    assert!(
        r.json()["usage"].get("cost_details").is_none(),
        "OpenRouter's own breakdown stays out of the reply: {}",
        r.text()
    );

    answered(
        &env,
        "/v1/chat/completions",
        false,
        chat(&model, &asking("doc-usage-byok")),
    )
    .await;
    assert_eq!(
        recorded(&env).await,
        (usd("0.002"), true),
        "with a bring-your-own key, OpenRouter's $0.0001 fee and the provider's $0.0019"
    );

    answered(
        &env,
        "/v1/chat/completions",
        false,
        chat(&model, &asking("doc-usage-cost-null")),
    )
    .await;
    assert_eq!(
        recorded(&env).await,
        (usd("0.000012958"), true),
        "a null cost falls back to KPMR: (194 × 0.007 + 2 × 5.8) / 1M"
    );
}

#[tokio::test]
async fn an_openrouter_stream_costs_what_its_last_usage_says_it_charged() {
    let env = openrouter().await;
    let r = answered(
        &env,
        "/v1/chat/completions",
        false,
        json!({
            "model": format!("openrouter/{GLM}"),
            "stream": true,
            "stream_options": { "include_usage": true },
            "messages": [{ "role": "user", "content": asking("doc-usage-cost-stream") }],
        }),
    )
    .await;
    let with_usage: Vec<Value> = frames(&r)
        .into_iter()
        .filter(|f| f["usage"].is_object())
        .collect();
    assert_eq!(with_usage.len(), 1, "{}", r.text());
    assert_eq!(with_usage[0]["usage"]["cost"], number("0.95"));
    assert_eq!(recorded(&env).await, (usd("0.95"), true));
}

#[tokio::test]
async fn a_responses_app_on_openrouter_gets_the_charged_cost_too() {
    let env = openrouter().await;
    let r = answered(
        &env,
        "/v1/responses",
        false,
        json!({ "model": format!("openrouter/{GLM}"), "input": asking("doc-usage-cost") }),
    )
    .await;
    assert_eq!(r.json()["usage"]["cost"], number("0.95"), "{}", r.text());
    assert_eq!(recorded(&env).await, (usd("0.95"), true));
}

#[tokio::test]
async fn openrouters_messages_api_says_what_it_charged_in_its_reply_and_its_stream() {
    let env = openrouter().await;
    let model = format!("openrouter/{GLM}");
    let r = answered(
        &env,
        "/v1/messages",
        true,
        messages(&model, &asking("doc-usage-cost")),
    )
    .await;
    assert_eq!(
        r.json()["usage"]["cost"],
        number("0.000234"),
        "{}",
        r.text()
    );
    assert_eq!(recorded(&env).await, (usd("0.000234"), true));

    let mut body = messages(&model, &asking("doc-usage-cost-stream"));
    body["stream"] = json!(true);
    let r = answered(&env, "/v1/messages", true, body).await;
    let costs: Vec<Value> = frames(&r)
        .into_iter()
        .filter(|f| f["usage"]["cost"].is_number())
        .collect();
    assert_eq!(costs.len(), 1, "{}", r.text());
    assert_eq!(costs[0]["type"], "message_delta");
    assert_eq!(costs[0]["usage"]["cost"], number("0.000234"));
    assert_eq!(recorded(&env).await, (usd("0.000234"), true));

    answered(
        &env,
        "/v1/messages",
        true,
        messages(&model, &asking("hello")),
    )
    .await;
    assert_eq!(
        recorded(&env).await,
        (usd("0.000104484"), true),
        "a reply without a cost falls back to KPMR: (12 × 0.007 + 18 × 5.8) / 1M"
    );
}

#[tokio::test]
async fn openrouter_embeddings_cost_what_openrouter_says_it_charged() {
    let env = openrouter().await;
    answered(
        &env,
        "/v1/embeddings",
        false,
        json!({ "model": format!("openrouter/{EMBEDDING}"), "input": asking("doc-usage-cost") }),
    )
    .await;
    assert_eq!(recorded(&env).await, (usd("0.0001"), true));
}

#[tokio::test]
async fn a_cost_a_provider_doesnt_document_as_its_charge_is_ignored() {
    // Vercel's recorded reply carries `usage.cost: 9.07e-07`, which its documentation doesn't
    // describe; the catalogue's price stays the cost.
    let env = env(
        "vercel",
        VERCEL_SECRET,
        &[(
            "mistral/mistral-nemo",
            Some(json!({ "input_price": "1", "output_price": "1" })),
        )],
    )
    .await;
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat(
            "mistral/mistral-nemo",
            "Hi [mock:fixture=providers/vercel/recorded-basic]",
        )),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        recorded(&env).await,
        (usd("0.000031"), true),
        "23 prompt and 8 completion tokens at $1 a million each"
    );
    assert_eq!(r.json()["usage"]["cost"], number("0.000031"));
}
