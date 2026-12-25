use std::time::Duration;

use axum::http::StatusCode;
use futures::StreamExt;
use futures::stream::FuturesUnordered;
use http_body_util::BodyExt;
use serde_json::{Value, json};

use super::{clickhouse_count, env, settle, usage_failed_and_cost, usage_requests, within};
use crate::common::v1::{Env, call, open_stream};

const MODEL: &str = "claude-haiku-4-5";

fn streamed(text: &str) -> Value {
    json!({ "model": MODEL, "max_tokens": 256, "stream": true, "messages": [{ "role": "user", "content": text }] })
}

fn whole(text: &str) -> Value {
    json!({ "model": MODEL, "max_tokens": 256, "messages": [{ "role": "user", "content": text }] })
}

async fn statuses(env: &Env) -> Vec<u16> {
    env.services
        .clickhouse
        .client()
        .query("SELECT status FROM request_log ORDER BY started_at")
        .fetch_all::<u16>()
        .await
        .unwrap()
}

fn worst(body: &Value) -> i64 {
    let bytes = serde_json::to_vec(body).unwrap().len() as u64;
    let input = kaeso_core::estimate::tokens_of_bytes(bytes);
    i64::try_from(input + body["max_tokens"].as_u64().unwrap()).unwrap()
}

#[tokio::test]
async fn a_provider_that_goes_silent_mid_stream_ends_the_request_and_everything_it_held() {
    let env = env(&[("KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT", "1s")]).await;
    let watching = env.app.state.running.watch();
    let (_, body) = open_stream(&env, "/v1/messages", true, &streamed("Hi [mock:stall]")).await;
    let text = within(Duration::from_secs(10), "the stream", body.collect()).await;
    let text = String::from_utf8(text.unwrap().to_bytes().to_vec()).unwrap();
    assert!(text.contains("event: error"), "{text}");
    within(
        Duration::from_secs(5),
        "the provider connection's end",
        env.mock.wait_for_dropped_streams(1),
    )
    .await;
    settle(&env).await;
    assert!(env.app.state.running.is_empty(), "nothing runs any more");
    let logged = statuses(&env).await;
    assert_eq!(logged.len(), 1, "logged once: {logged:?}");
    assert!(logged[0] >= 500, "{logged:?}");
    drop(watching);
}

#[tokio::test]
async fn a_provider_that_never_answers_fails_within_its_timeouts_streamed_or_not() {
    let env = env(&[
        ("KAESO_UPSTREAM_FIRST_BYTE_TIMEOUT", "1s"),
        ("KAESO_UPSTREAM_REQUEST_TIMEOUT", "1s"),
    ])
    .await;
    let hang = format!("Hi [mock:fail={MODEL} stall]");
    let streamed = within(
        Duration::from_secs(10),
        "a streamed request",
        call(
            &env,
            "/v1/messages",
            Some(&env.key),
            true,
            Some(streamed(&hang)),
        ),
    )
    .await;
    let plain = within(
        Duration::from_secs(10),
        "a request",
        call(
            &env,
            "/v1/messages",
            Some(&env.key),
            true,
            Some(whole(&hang)),
        ),
    )
    .await;
    for r in [&streamed, &plain] {
        assert_eq!(r.status, StatusCode::GATEWAY_TIMEOUT, "{}", r.text());
        assert!(r.header("kaeso-request-id").is_some());
    }
    settle(&env).await;
    assert_eq!(statuses(&env).await, [504, 504], "each is logged");
    assert_eq!(usage_requests(&env).await, 2);
    let asked = kaeso_kpp::GenerateRequest::new(MODEL)
        .with_message(kaeso_kpp::Message::user(hang.as_str()));
    let input = kaeso_core::estimate::input_tokens(&asked).unwrap();
    assert_eq!(
        usage_failed_and_cost(&env).await,
        (2, i64::try_from(2 * input * 1_000).unwrap()),
        "both failed, and each costs the input its provider got, at $1 a million tokens"
    );
}

#[tokio::test]
async fn an_app_that_leaves_mid_stream_frees_its_budget_and_the_provider_connection() {
    let env = env(&[]).await;
    let gate = env.mock.gate();
    let first = streamed(&format!("Hi {}", gate.steps_marker()));
    let after = whole(&"x".repeat(first.to_string().len() - 30));
    crate::limits::limit(
        &env,
        json!({ "level": "project", "kind": "token_budget", "period": "month", "amount": worst(&first) + worst(&after) - 5 }),
    )
    .await;
    let (_, mut body) = open_stream(&env, "/v1/messages", true, &first).await;
    crate::common::v1::read_until(&mut body, "message_start").await;
    drop(body);
    within(
        Duration::from_secs(5),
        "the provider connection's end",
        env.mock.wait_for_dropped_streams(1),
    )
    .await;
    settle(&env).await;
    let r = call(&env, "/v1/messages", Some(&env.key), true, Some(after)).await;
    assert_eq!(
        r.status,
        StatusCode::OK,
        "the stream's hold is gone: {}",
        r.text()
    );
    settle(&env).await;
    let mut logged = statuses(&env).await;
    logged.sort_unstable();
    assert_eq!(logged, [200, 499]);
}

#[tokio::test]
async fn a_storm_of_429s_fails_each_request_fast_and_resends_none() {
    let env = env(&[]).await;
    let storm = format!("Hi [mock:fail={MODEL} rate-limit]");
    let answers: Vec<_> = (0..20)
        .map(|_| {
            call(
                &env,
                "/v1/messages",
                Some(&env.key),
                true,
                Some(whole(&storm)),
            )
        })
        .collect::<FuturesUnordered<_>>()
        .collect()
        .await;
    for r in &answers {
        assert!(
            r.status == StatusCode::TOO_MANY_REQUESTS
                || r.status == StatusCode::SERVICE_UNAVAILABLE,
            "{} {}",
            r.status,
            r.text()
        );
    }
    let sent = env
        .mock
        .received()
        .iter()
        .filter(|r| r.path == "/v1/messages")
        .count();
    assert!(sent <= 20, "no request is sent twice: {sent}");
    settle(&env).await;
    assert_eq!(statuses(&env).await.len(), 20, "each is logged once");
    assert_eq!(usage_requests(&env).await, 20);
    assert_eq!(usage_failed_and_cost(&env).await, (20, 0), "none is billed");
}

#[tokio::test]
async fn a_connection_that_breaks_mid_stream_is_logged_and_billed_once() {
    let env = env(&[]).await;
    let (_, body) = open_stream(&env, "/v1/messages", true, &streamed("Hi [mock:cut]")).await;
    let text = within(Duration::from_secs(10), "the stream", body.collect()).await;
    let text = String::from_utf8(text.unwrap().to_bytes().to_vec()).unwrap();
    assert!(text.contains("event: error"), "{text}");
    settle(&env).await;
    assert_eq!(statuses(&env).await.len(), 1);
    assert!(usage_requests(&env).await <= 1);
    assert_eq!(
        clickhouse_count(&env, "SELECT count() FROM request_log WHERE status = 200").await,
        0
    );
}
