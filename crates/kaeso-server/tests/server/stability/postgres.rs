use std::time::Duration;

use axum::http::StatusCode;

use super::{Stores, env_through, settle_app, usage_requests, within};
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

async fn projects(env: &Env) -> StatusCode {
    env.app
        .get(
            &format!("/orgs/{}/projects", env.owner.org_id),
            &env.owner.cookie,
        )
        .await
        .status
}

#[tokio::test]
async fn requests_answer_while_postgres_stops_answering_and_their_usage_lands_once_after() {
    let stores = Stores::start().await;
    let env = env_through(&stores, &[]).await;
    assert_eq!(ask(&env, "Before").await, StatusCode::OK);
    settle_app(&env.app).await;
    stores.postgres.pause();
    assert_eq!(
        within(Duration::from_secs(10), "a request", ask(&env, "During")).await,
        StatusCode::OK
    );
    env.app.state.in_flight.settled().await;
    let flushing = {
        let state = env.app.state.clone();
        tokio::spawn(async move { kaeso_server::services::usage::flush(&state).await })
    };
    stores.postgres.pass();
    within(Duration::from_secs(20), "the usage flush", flushing)
        .await
        .unwrap()
        .unwrap();
    settle_app(&env.app).await;
    assert_eq!(usage_requests(&env).await, 2);
}

// A failover behind one address: the old server vanished without closing its connections, and
// new connections reach the new one.
#[tokio::test]
async fn a_postgres_failover_that_leaves_connections_hanging_is_over_within_a_minute() {
    let stores = Stores::start().await;
    let env = env_through(&stores, &[]).await;
    assert_eq!(ask(&env, "Before").await, StatusCode::OK);
    assert_eq!(projects(&env).await, StatusCode::OK);
    settle_app(&env.app).await;
    stores.postgres.freeze_open_connections();
    let first = within(
        Duration::from_secs(30),
        "a console read after the failover",
        projects(&env),
    )
    .await;
    assert!(
        first == StatusCode::OK || first == StatusCode::SERVICE_UNAVAILABLE,
        "{first}"
    );
    let started = std::time::Instant::now();
    let mut refused = 0;
    while projects(&env).await != StatusCode::OK {
        refused += 1;
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "the console still can't read after {refused} tries in {:?}",
            started.elapsed()
        );
    }
    assert_eq!(ask(&env, "After").await, StatusCode::OK);
    env.app.state.in_flight.settled().await;
    within(
        Duration::from_secs(30),
        "the usage flush",
        kaeso_server::services::usage::flush(&env.app.state),
    )
    .await
    .unwrap();
    assert_eq!(usage_requests(&env).await, 2);
}

#[tokio::test]
async fn usage_that_postgres_refuses_while_the_gateway_runs_is_written_once_it_is_back() {
    let stores = Stores::start().await;
    let env = env_through(&stores, &[]).await;
    assert_eq!(ask(&env, "Before").await, StatusCode::OK);
    settle_app(&env.app).await;
    stores.postgres.refuse();
    assert_eq!(ask(&env, "One").await, StatusCode::OK);
    assert_eq!(ask(&env, "Two").await, StatusCode::OK);
    env.app.state.in_flight.settled().await;
    assert!(
        kaeso_server::services::usage::flush(&env.app.state)
            .await
            .is_err()
    );
    assert!(
        kaeso_server::services::usage::flush(&env.app.state)
            .await
            .is_err()
    );
    stores.postgres.pass();
    within(
        Duration::from_secs(20),
        "the usage flush",
        kaeso_server::services::usage::flush(&env.app.state),
    )
    .await
    .unwrap();
    assert_eq!(
        usage_requests(&env).await,
        3,
        "written once, not per attempt"
    );
}
