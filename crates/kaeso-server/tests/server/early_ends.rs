#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

//! What a request costs that ends before its reply reached the app: what its provider had done by
//! then, in the request log, the usage and the budgets alike.

use crate::common;

use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use common::v1::{Capture, ChargedCapture, Env, call, chat, messages};
use kaeso_server::model_api::hooks::Outcome;
use kaeso_server::services::usage;
use kaeso_testkit::guardrail::MockGuardrail;
use rust_decimal::Decimal;
use serde_json::{Value, json};
use tower::ServiceExt;

async fn env(extra: &[(&str, &str)]) -> Env {
    let capture = Arc::new(Capture::default());
    let sink = Arc::new(ChargedCapture(capture.clone()));
    let mut env = common::v1::env_sunk(sink, Some(extra)).await;
    env.capture = capture;
    env
}

fn streaming(mut body: Value) -> Value {
    body["stream"] = json!(true);
    body
}

async fn budget(env: &Env, amount: &str) -> String {
    let base = format!("/orgs/{}/projects/{}", env.owner.org_id, env.project);
    let r = env
        .app
        .post(
            &format!("{base}/limits"),
            json!({ "level": "project", "kind": "spend_budget", "period": "month", "amount": amount, "hard": true }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    r.body["id"].as_str().unwrap().to_owned()
}

async fn counted(env: &Env, limit: &str) -> Decimal {
    let base = format!("/orgs/{}/projects/{}", env.owner.org_id, env.project);
    let r = env
        .app
        .get(&format!("{base}/limits/{limit}"), &env.owner.cookie)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body["used"].as_str().unwrap().parse().unwrap()
}

async fn last(env: &Env) -> Outcome {
    env.outcomes().await.pop().unwrap()
}

fn cost(o: &Outcome) -> Decimal {
    usage::costed(o).1.normalize()
}

fn usd(s: &str) -> Decimal {
    s.parse().unwrap()
}

// Claude Haiku 4.5: $1 a million tokens in, $5 out.
fn at_list_price(o: &Outcome) -> Decimal {
    let u = o.usage.as_ref().unwrap();
    (Decimal::from(u.input_tokens + 5 * u.output_tokens) / Decimal::from(1_000_000)).normalize()
}

#[tokio::test]
async fn a_stream_that_ends_early_costs_what_its_provider_had_written() {
    let env = env(&[("KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT", "1s")]).await;
    let limit = budget(&env, "1").await;
    let mut sum = Decimal::ZERO;
    for end in [
        "[mock:cut]",
        "[mock:stall]",
        "[mock:fixture=error-overloaded-mid-stream]",
    ] {
        for (path, anthropic) in [("/v1/messages", true), ("/v1/chat/completions", false)] {
            let text = format!("Hi {end}");
            let body = if anthropic {
                messages("claude-haiku-4-5", &text)
            } else {
                chat("claude-haiku-4-5", &text)
            };
            let r = call(&env, path, Some(&env.key), anthropic, Some(streaming(body))).await;
            assert_eq!(r.status, StatusCode::OK, "{end}: {}", r.text());
            let o = last(&env).await;
            assert!(o.status >= 500, "{end} {path}: {}", o.status);
            assert!(o.usage.as_ref().unwrap().input_tokens > 0, "{end} {path}");
            assert_eq!(cost(&o), at_list_price(&o), "{end} {path}");
            assert!(cost(&o) > Decimal::ZERO, "{end} {path}");
            assert!(usage::cost_known(&o), "{end} {path}");
            assert_eq!(usage::price_source(&o), "kpmr", "{end} {path}");
            sum += cost(&o);
        }
    }
    assert_eq!(counted(&env, &limit).await, sum.normalize());
}

#[tokio::test]
async fn streams_that_break_off_use_up_a_hard_budget() {
    let env = env(&[]).await;
    budget(&env, "0.0004").await;
    let mut body = streaming(messages("claude-haiku-4-5", "Hi [mock:cut]"));
    body["max_tokens"] = json!(20);
    for n in 0..40 {
        let r = call(
            &env,
            "/v1/messages",
            Some(&env.key),
            true,
            Some(body.clone()),
        )
        .await;
        env.app.state.in_flight.settled().await;
        if r.status == StatusCode::TOO_MANY_REQUESTS {
            assert!(n > 1, "{}", r.text());
            return;
        }
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    }
    panic!("a budget of $0.0004 lasted for 40 streams");
}

#[tokio::test]
async fn a_provider_that_answers_with_an_error_costs_nothing() {
    let env = env(&[]).await;
    let limit = budget(&env, "1").await;
    for stream in [false, true] {
        let mut body = messages("claude-haiku-4-5", "Hi [mock:error=overloaded]");
        body["stream"] = json!(stream);
        let r = call(&env, "/v1/messages", Some(&env.key), true, Some(body)).await;
        assert!(r.status.is_server_error(), "{}", r.status);
        assert_eq!(cost(&last(&env).await), Decimal::ZERO, "stream: {stream}");
    }
    let body = streaming(messages(
        "claude-haiku-4-5",
        "Hi [mock:fixture=error-overloaded-at-start]",
    ));
    call(&env, "/v1/messages", Some(&env.key), true, Some(body)).await;
    let o = last(&env).await;
    assert!(o.status >= 400);
    assert_eq!(cost(&o), Decimal::ZERO, "an error before any output");
    assert_eq!(counted(&env, &limit).await, Decimal::ZERO);
}

#[tokio::test]
async fn a_reply_a_guardrail_blocks_costs_what_its_provider_bills() {
    let env = env(&[("KAESO_GUARDRAILS_ALLOWED_NETWORKS", "127.0.0.0/8")]).await;
    let limit = budget(&env, "1").await;
    let g = MockGuardrail::start().await;
    let org = &env.owner.org_id;
    let r = env
        .app
        .post(
            &format!("/orgs/{org}/guardrails"),
            json!({ "name": "Replies", "url": g.url("/check?block=nice"), "phases": ["reply"], "streams": "hold" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let id = r.body["guardrail"]["id"].clone();
    let r = env
        .app
        .call(
            Method::PUT,
            &format!("/orgs/{org}/guardrails/projects"),
            Some(json!({ "project": env.project, "guardrails": [id] })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let mut sum = Decimal::ZERO;
    for stream in [false, true] {
        let mut body = messages("claude-haiku-4-5", "Hi");
        body["stream"] = json!(stream);
        let r = call(&env, "/v1/messages", Some(&env.key), true, Some(body)).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
        let o = last(&env).await;
        assert!(!o.usage_estimated, "the provider's own count is kept");
        assert_eq!(cost(&o), at_list_price(&o), "stream: {stream}");
        assert!(cost(&o) > Decimal::ZERO, "stream: {stream}");
        sum += cost(&o);
    }
    assert_eq!(counted(&env, &limit).await, sum.normalize());
}

// Three megabytes in base64, which Claude counts as about 1,600 tokens.
fn with_a_picture(text: &str) -> Value {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x04\0\0\0\x04\0\x08\x02\0\0\0".to_vec();
    png.resize(3 << 20, 7);
    json!({
        "model": "claude-haiku-4-5",
        "max_tokens": 64,
        "messages": [{ "role": "user", "content": [
            { "type": "image", "source": { "type": "base64", "media_type": "image/png", "data": STANDARD.encode(png) } },
            { "type": "text", "text": text },
        ] }],
    })
}

#[tokio::test]
async fn an_app_that_leaves_pays_for_a_picture_not_for_its_bytes() {
    let env = env(&[]).await;
    let mut gate = env.mock.gate();
    let body = with_a_picture(&format!("What is this? {}", gate.marker()));
    let request = Request::builder()
        .uri("/v1/messages")
        .method("POST")
        .header("x-api-key", &env.key)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let asked = env.app.router.clone().oneshot(request);
    tokio::select! {
        r = asked => panic!("answered before the app left: {:?}", r.map(|r| r.status())),
        () = gate.wait_for(1) => {}
    }
    gate.open();
    let o = last(&env).await;
    assert_eq!((o.status, o.cancelled), (499, true));
    assert!(o.usage_estimated);
    let input = o.usage.as_ref().unwrap().input_tokens;
    assert!((1_600..1_700).contains(&input), "{input}");
    assert_eq!(cost(&o), at_list_price(&o));
}

#[tokio::test]
async fn a_request_its_provider_never_answers_costs_its_input() {
    let env = env(&[]).await;
    let started = std::time::Instant::now();
    // The model's own timeout is a second.
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat("gpt-4o-mini", "Tell me a story [mock:stall]")),
    )
    .await;
    assert_eq!(r.status, StatusCode::GATEWAY_TIMEOUT, "{}", r.text());
    assert!(started.elapsed() < Duration::from_secs(20));
    let o = last(&env).await;
    assert!(o.usage_estimated);
    let u = o.usage.as_ref().unwrap();
    assert!((5..40).contains(&u.input_tokens), "{u:?}");
    assert_eq!(u.output_tokens, 0);
    assert!(cost(&o) > Decimal::ZERO);
}

#[tokio::test]
async fn a_compaction_costs_the_tokens_only_its_iterations_count() {
    let env = env(&[]).await;
    let limit = budget(&env, "1").await;
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages(
            "claude-haiku-4-5",
            "Hi [mock:fixture=compaction-on-demand]",
        )),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.json()["usage"]["input_tokens"], 0, "as Claude wrote it");
    let o = last(&env).await;
    let billed = usd("0.001524"); // 144 × $1 + 276 × $5, per million
    assert_eq!(cost(&o), billed);
    assert_eq!(r.header("kaeso-cost"), Some("0.001524"));
    assert_eq!(counted(&env, &limit).await, billed);
}

#[tokio::test]
async fn a_projects_own_input_price_keeps_web_searches_priced_and_admitted() {
    let env = env(&[]).await;
    let limit = budget(&env, "10").await;
    let base = format!("/orgs/{}/projects/{}", env.owner.org_id, env.project);
    let r = env
        .app
        .post(
            &format!("{base}/prices"),
            json!({ "provider": "anthropic", "model_id": "claude-haiku-4-5", "prices": { "input_price": "0.8" } }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let mut body = messages(
        "claude-haiku-4-5",
        "Hi [mock:fixture=web-search-server-tool]",
    );
    body["tools"] = json!([{ "type": "web_search_20250305", "name": "web_search", "max_uses": 1 }]);
    let r = call(&env, "/v1/messages", Some(&env.key), true, Some(body)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let o = last(&env).await;
    let u = o.usage.as_ref().unwrap();
    assert_eq!(u.web_searches, Some(1));
    assert!(usage::cost_known(&o));
    assert!(cost(&o) > usd("0.01"), "{}", cost(&o));
    assert_eq!(counted(&env, &limit).await, cost(&o));
}
