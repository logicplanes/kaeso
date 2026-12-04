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
// new connections reach the new one. Every pooled connection is such a dead end, and none may
// cost a request more than one bounded check.
#[tokio::test]
async fn a_postgres_failover_that_leaves_connections_hanging_costs_no_console_request() {
    let stores = Stores::start().await;
    let env = env_through(&stores, &[]).await;
    assert_eq!(ask(&env, "Before").await, StatusCode::OK);
    let warm = tokio::join!(
        projects(&env),
        projects(&env),
        projects(&env),
        projects(&env)
    );
    assert_eq!(
        warm,
        (
            StatusCode::OK,
            StatusCode::OK,
            StatusCode::OK,
            StatusCode::OK
        )
    );
    settle_app(&env.app).await;
    stores.postgres.freeze_open_connections();
    for read in 1..=4 {
        let started = std::time::Instant::now();
        let status = within(
            Duration::from_secs(30),
            "a console read after the failover",
            projects(&env),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "read {read}");
        assert!(
            started.elapsed() < kaeso_store::pg::PING_WAIT + Duration::from_secs(2),
            "read {read} took {:?}",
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

// Broken connections make the pool open new ones, which prepare their statements afresh, so the
// proxy sees the statement's text.
#[tokio::test]
async fn a_console_read_whose_postgres_connection_breaks_is_read_again_on_another() {
    let stores = Stores::start().await;
    let env = env_through(&stores, &[]).await;
    assert_eq!(projects(&env).await, StatusCode::OK);
    stores.postgres.break_open_connections();
    stores.postgres.lose_answers_to(
        "FROM org_memberships m LEFT JOIN org_roles r ON r.id = m.role_id WHERE m.org_id = $1 AND m.user_id = $2",
        1,
    );
    assert_eq!(projects(&env).await, StatusCode::OK);
    assert_eq!(stores.postgres.lost_answers(), 1);
}

// The server may have carried out a write whose answer was lost, so it is never sent twice: a
// second try would lose its answer too.
#[tokio::test]
async fn a_console_write_whose_postgres_connection_breaks_is_not_sent_again() {
    let stores = Stores::start().await;
    let env = env_through(&stores, &[]).await;
    assert_eq!(projects(&env).await, StatusCode::OK);
    stores.postgres.break_open_connections();
    stores
        .postgres
        .lose_answers_to("INSERT INTO projects (id, org_id, name)", 2);
    let created = env
        .app
        .post(
            &format!("/orgs/{}/projects", env.owner.org_id),
            serde_json::json!({ "name": "Lost answer" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(created.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(stores.postgres.lost_answers(), 1);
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
