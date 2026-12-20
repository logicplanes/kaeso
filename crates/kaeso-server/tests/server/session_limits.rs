#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;
use crate::limits::{base, key_of, limit, limits_of};

use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::v1::{Answer, Env};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

const SESSION: &str = "1f0c6a44-8c1e-4f43-b3f4-2a8f6bd0a0e1";
const OTHER: &str = "7a1d2c3b-0e4f-4a5b-8c6d-9e0f1a2b3c4d";

/// One Claude Code turn: a Messages request in `session` (none without one), with the mock's
/// markers in its text, streamed or not, and further headers.
async fn turn(
    env: &Env,
    key: &str,
    session: Option<&str>,
    (text, stream): (&str, bool),
    headers: &[(&str, &str)],
) -> Answer {
    let mut req = Request::builder()
        .uri("/v1/messages")
        .method("POST")
        .header("x-api-key", key)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json");
    if let Some(s) = session {
        req = req.header("x-claude-code-session-id", s);
    }
    for (name, value) in headers {
        req = req.header(*name, *value);
    }
    let mut body = json!({
        "model": "claude-haiku-4-5",
        "max_tokens": 18,
        "messages": [{ "role": "user", "content": text }],
    });
    if stream {
        body["stream"] = json!(true);
    }
    let req = req
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let headers = resp.headers().clone();
    let body = resp
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec();
    // A turn's usage is charged once its reply has ended.
    env.app.state.in_flight.settled().await;
    Answer {
        status,
        headers,
        body,
    }
}

async fn hi(env: &Env, key: &str, session: Option<&str>) -> Answer {
    turn(env, key, session, ("Hi", false), &[]).await
}

fn refused(r: &Answer, message: &str) {
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert_eq!(r.json()["error"]["message"], message, "{}", r.text());
    assert_eq!(
        r.header("retry-after"),
        None,
        "a session's limit never frees up"
    );
}

#[tokio::test]
async fn a_session_budget_stops_only_the_session_that_used_it_up() {
    let env = common::v1::env(None, None).await;
    let lim = limit(
        &env,
        json!({ "level": "project", "kind": "request_budget", "period": "session", "amount": 2 }),
    )
    .await;
    assert_eq!(lim["period"], "session");
    assert_eq!(
        lim["description"],
        "request budget of 2 requests per session"
    );
    assert_eq!(
        lim["used"],
        Value::Null,
        "each session has a use of its own"
    );
    assert_eq!(lim["resets_at"], Value::Null);
    assert_eq!(lim["window_start"], Value::Null);
    for _ in 0..2 {
        let r = hi(&env, &env.key, Some(SESSION)).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    }
    refused(
        &hi(&env, &env.key, Some(SESSION)).await,
        "Session limit reached: the project's request budget of 2 requests per session; start a new session or ask an admin.",
    );
    assert_eq!(hi(&env, &env.key, Some(OTHER)).await.status, StatusCode::OK);
    for _ in 0..3 {
        let r = hi(&env, &env.key, None).await;
        assert_eq!(
            r.status,
            StatusCode::OK,
            "a request of no session isn't counted"
        );
    }
    env.app.clock.advance(time::Duration::days(29));
    assert_eq!(
        hi(&env, &env.key, Some(SESSION)).await.status,
        StatusCode::TOO_MANY_REQUESTS,
        "a session resumed within 30 days counts on"
    );
}

#[tokio::test]
async fn the_same_session_id_from_another_key_counts_apart() {
    let env = common::v1::env(None, None).await;
    let (other, _) = key_of(&env, "teammate", json!({})).await;
    limit(
        &env,
        json!({ "level": "project", "kind": "request_budget", "period": "session", "amount": 1 }),
    )
    .await;
    assert_eq!(
        hi(&env, &env.key, Some(SESSION)).await.status,
        StatusCode::OK
    );
    assert_eq!(
        hi(&env, &env.key, Some(SESSION)).await.status,
        StatusCode::TOO_MANY_REQUESTS
    );
    let r = hi(&env, &other, Some(SESSION)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
}

#[tokio::test]
async fn replies_say_what_is_left_of_a_session_budget() {
    let env = common::v1::env(None, None).await;
    let (secret, id) = key_of(&env, "told", json!({})).await;
    limit(
        &env,
        json!({ "level": "key", "key": id, "kind": "request_budget", "period": "session", "amount": 3 }),
    )
    .await;
    let r = hi(&env, &secret, Some(SESSION)).await;
    assert_eq!(
        limits_of(&r),
        ["\"key.requests.session\";limit=3;remaining=3"]
    );
    let r = hi(&env, &secret, Some(SESSION)).await;
    assert_eq!(
        limits_of(&r),
        ["\"key.requests.session\";limit=3;remaining=2"]
    );
    assert!(limits_of(&hi(&env, &secret, None).await).is_empty());
}

#[tokio::test]
async fn a_session_token_budget_counts_the_tokens_of_its_requests() {
    let env = common::v1::env(None, None).await;
    limit(
        &env,
        json!({ "level": "project", "kind": "token_budget", "period": "session", "amount": 50 }),
    )
    .await;
    assert_eq!(
        hi(&env, &env.key, Some(SESSION)).await.status,
        StatusCode::OK
    );
    let r = hi(&env, &env.key, Some(SESSION)).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "This request could exceed the project's token budget of 50 tokens per session; ask for fewer output tokens."
    );
}

#[tokio::test]
async fn a_tool_call_budget_counts_the_tool_calls_of_each_reply() {
    let env = common::v1::env(None, None).await;
    limit(
        &env,
        json!({ "level": "project", "kind": "tool_call_budget", "period": "session", "amount": 8 }),
    )
    .await;
    let calls = ("[mock:fixture=recorded-tools-parallel]", false);
    assert_eq!(
        turn(&env, &env.key, Some(SESSION), calls, &[]).await.status,
        StatusCode::OK
    );
    assert_eq!(
        hi(&env, &env.key, Some(SESSION)).await.status,
        StatusCode::OK
    );
    let streamed = ("[mock:fixture=tools-parallel]", true);
    // Without its content logged, a same-format stream would pass through unread.
    let r = turn(
        &env,
        &env.key,
        Some(SESSION),
        streamed,
        &[("kaeso-log-content", "off")],
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(r.text().contains("tool_use"), "{}", r.text());
    refused(
        &turn(&env, &env.key, Some(SESSION), streamed, &[]).await,
        "Session limit reached: the project's tool call budget of 8 tool calls per session; start a new session or ask an admin.",
    );
    assert_eq!(
        turn(&env, &env.key, Some(OTHER), streamed, &[])
            .await
            .status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn a_session_runs_no_longer_than_its_duration() {
    let env = common::v1::env(None, None).await;
    let (secret, id) = key_of(&env, "timed", json!({})).await;
    limit(
        &env,
        json!({ "level": "key", "key": id, "kind": "duration", "period": "session", "amount": 30 }),
    )
    .await;
    assert_eq!(
        hi(&env, &secret, Some(SESSION)).await.status,
        StatusCode::OK
    );
    env.app.clock.advance(time::Duration::minutes(20));
    let r = hi(&env, &secret, Some(SESSION)).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(
        limits_of(&r),
        ["\"key.seconds.session\";limit=1800;remaining=600"]
    );
    env.app.clock.advance(time::Duration::minutes(10));
    refused(
        &hi(&env, &secret, Some(SESSION)).await,
        "Session limit reached: this key's duration of 30 minutes per session; start a new session or ask an admin.",
    );
    assert_eq!(hi(&env, &secret, Some(OTHER)).await.status, StatusCode::OK);
}

#[tokio::test]
async fn a_soft_session_budget_alerts_once_per_session_and_threshold() {
    let env = common::v1::env(None, None).await;
    limit(
        &env,
        json!({ "level": "project", "kind": "request_budget", "period": "session", "amount": 2, "hard": false, "alert_thresholds": [100] }),
    )
    .await;
    for _ in 0..4 {
        assert_eq!(
            hi(&env, &env.key, Some(SESSION)).await.status,
            StatusCode::OK
        );
    }
    env.app.wait_for_mail("owner@example.com", 1).await;
    for _ in 0..2 {
        assert_eq!(hi(&env, &env.key, Some(OTHER)).await.status, StatusCode::OK);
    }
    env.app.wait_for_mail("owner@example.com", 2).await;
    assert_eq!(
        env.app.state.in_flight.end(Duration::from_secs(10)).await,
        0
    );
    env.app.state.mailer.flush().await;
    let alerts: Vec<_> = env
        .app
        .mail
        .to("owner@example.com")
        .into_iter()
        .filter(|m| m.subject.contains("request budget"))
        .collect();
    assert_eq!(alerts.len(), 2, "{alerts:?}");
}

#[tokio::test]
async fn session_limits_are_checked_where_they_are_set() {
    let env = common::v1::env(None, None).await;
    let (_, id) = key_of(&env, "k", json!({})).await;
    let at = format!("{}/limits", base(&env));
    let post = |body: Value| {
        let (env, at) = (&env, at.clone());
        async move { env.app.post(&at, body, Some(&env.owner.cookie)).await }
    };
    let r = post(
        json!({ "level": "project", "kind": "tool_call_budget", "period": "month", "amount": 9 }),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "period");
    let r = post(
        json!({ "level": "project", "kind": "request_rate", "period": "session", "amount": 9 }),
    )
    .await;
    assert_eq!(r.body["error"]["param"], "period", "{:?}", r.body);
    let r = post(
        json!({ "level": "project", "kind": "duration", "period": "session", "amount": 43_201 }),
    )
    .await;
    assert_eq!(r.body["error"]["param"], "amount", "{:?}", r.body);
    let r = post(json!({ "level": "project", "kind": "duration", "period": "session", "amount": 60, "providers": ["anthropic"] })).await;
    assert_eq!(r.body["error"]["param"], "providers", "{:?}", r.body);
    let preview = env
        .app
        .post(
            &format!("{at}/preview"),
            json!({ "level": "project", "kind": "spend_budget", "period": "session", "amount": 5 }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(preview.status, StatusCode::OK, "{:?}", preview.body);
    assert_eq!(preview.body["used"], Value::Null);
    assert_eq!(
        preview.body["description"],
        "spend budget of 5 USD per session"
    );
    let r = post(
        json!({ "level": "project", "kind": "spend_budget", "period": "session", "amount": 5 }),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let r = post(json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "session", "amount": 8 })).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(
        r.body["error"]["message"],
        "This limit is higher than the spend budget of 5 USD per session of the project (5)."
    );
    let r = post(json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "month", "amount": 8 })).await;
    assert_eq!(
        r.status,
        StatusCode::CREATED,
        "a monthly budget isn't a session's: {:?}",
        r.body
    );
}

#[tokio::test]
async fn an_organizations_session_limit_counts_each_session_of_its_projects() {
    let env = common::v1::env(None, None).await;
    let r = env
        .app
        .post(
            &format!("/orgs/{}/limits", env.owner.org_id),
            json!({ "kind": "request_budget", "period": "session", "amount": 1 }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert_eq!(
        hi(&env, &env.key, Some(SESSION)).await.status,
        StatusCode::OK
    );
    refused(
        &hi(&env, &env.key, Some(SESSION)).await,
        "Session limit reached: the organization's request budget of 1 requests per session; start a new session or ask an admin.",
    );
    assert_eq!(hi(&env, &env.key, Some(OTHER)).await.status, StatusCode::OK);
}
