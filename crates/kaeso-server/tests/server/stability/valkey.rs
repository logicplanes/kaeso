use std::time::Duration;

use axum::http::StatusCode;
use serde_json::json;

use super::{Stores, env_through, settle_app, within};
use crate::common::v1::{Env, call, messages};

async fn ask(env: &Env, text: &str) -> StatusCode {
    call(
        env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("claude-haiku-4-5", text)),
    )
    .await
    .status
}

#[tokio::test]
async fn requests_answer_within_seconds_while_valkey_stops_answering_and_after_it_is_back() {
    let stores = Stores::start().await;
    let env = env_through(&stores, &[]).await;
    assert_eq!(ask(&env, "Before").await, StatusCode::OK);
    settle_app(&env.app).await;
    stores.valkey.pause();
    assert_eq!(
        within(Duration::from_secs(10), "a request", ask(&env, "During")).await,
        StatusCode::OK
    );
    stores.valkey.pass();
    assert_eq!(
        within(Duration::from_secs(10), "a request", ask(&env, "After")).await,
        StatusCode::OK
    );
}

#[tokio::test]
async fn a_hard_budget_refuses_within_seconds_while_valkey_stops_answering() {
    let stores = Stores::start().await;
    let env = env_through(&stores, &[]).await;
    crate::limits::limit(
        &env,
        json!({ "level": "project", "kind": "token_budget", "period": "month", "amount": 100_000 }),
    )
    .await;
    assert_eq!(ask(&env, "Before").await, StatusCode::OK);
    settle_app(&env.app).await;
    stores.valkey.pause();
    let during = within(Duration::from_secs(10), "a request", ask(&env, "During")).await;
    // 529 is Anthropic's own status for a service that can't take the request now.
    assert!(
        during == StatusCode::SERVICE_UNAVAILABLE || during.as_u16() == 529,
        "fails closed: {during}"
    );
    stores.valkey.pass();
    crate::common::eventually("requests are admitted again", || async {
        ask(&env, "After").await == StatusCode::OK
    })
    .await;
}

#[tokio::test]
async fn a_project_with_the_response_cache_is_served_while_valkey_stops_answering() {
    let stores = Stores::start().await;
    let env = env_through(&stores, &[]).await;
    let r = env
        .app
        .call(
            axum::http::Method::PATCH,
            &format!(
                "/orgs/{}/projects/{}/response-cache",
                env.owner.org_id, env.project
            ),
            Some(json!({ "enabled": true })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(ask(&env, "Cached").await, StatusCode::OK);
    settle_app(&env.app).await;
    stores.valkey.pause();
    for text in ["Cached", "Not cached yet"] {
        assert_eq!(
            within(Duration::from_secs(10), "a request", ask(&env, text)).await,
            StatusCode::OK
        );
    }
    stores.valkey.pass();
}

// A failover behind one address: the old server vanished without closing its connections.
#[tokio::test]
async fn a_valkey_failover_that_leaves_connections_hanging_is_over_within_seconds() {
    let stores = Stores::start().await;
    let env = env_through(&stores, &[]).await;
    crate::limits::limit(
        &env,
        json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": 1000 }),
    )
    .await;
    assert_eq!(ask(&env, "Before").await, StatusCode::OK);
    stores.valkey.freeze_open_connections();
    let _ = within(Duration::from_secs(10), "a request", ask(&env, "During")).await;
    crate::common::eventually("requests reach the new server", || async {
        ask(&env, "After").await == StatusCode::OK
    })
    .await;
}
