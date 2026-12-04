use std::time::Duration;

use axum::http::StatusCode;

use super::{Stores, clickhouse_count, env_through, settle_app, within};
use crate::common::v1::{call, messages};

async fn ask(env: &crate::common::v1::Env, text: &str) {
    let r = call(
        env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("claude-haiku-4-5", text)),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
}

#[tokio::test]
async fn requests_answer_while_clickhouse_stops_answering_and_are_logged_once_it_answers() {
    let stores = Stores::start().await;
    let env = env_through(&stores, &[]).await;
    ask(&env, "Before").await;
    settle_app(&env.app).await;
    stores.clickhouse.pause();
    for text in ["One", "Two", "Three"] {
        within(Duration::from_secs(5), "a request", ask(&env, text)).await;
    }
    env.app.state.in_flight.settled().await;
    let flushing = {
        let state = env.app.state.clone();
        tokio::spawn(async move {
            kaeso_server::services::logs::flush_all(&state, Duration::from_secs(20)).await
        })
    };
    crate::common::eventually("the write reached the paused ClickHouse", || async {
        env.app.state.logs.is_empty()
    })
    .await;
    stores.clickhouse.pass();
    within(Duration::from_secs(25), "the flush", flushing)
        .await
        .unwrap();
    assert_eq!(
        clickhouse_count(&env, "SELECT count() FROM request_log").await,
        4
    );
}

#[tokio::test]
async fn requests_answer_while_clickhouse_refuses_and_their_rows_wait_for_it() {
    let stores = Stores::start().await;
    let env = env_through(&stores, &[]).await;
    ask(&env, "Before").await;
    settle_app(&env.app).await;
    stores.clickhouse.refuse();
    for text in ["One", "Two"] {
        within(Duration::from_secs(5), "a request", ask(&env, text)).await;
    }
    env.app.state.in_flight.settled().await;
    let failed = kaeso_server::services::logs::flush_once(&env.app.state).await;
    assert!(failed.is_err(), "{failed:?}");
    assert_eq!(env.app.state.logs.len(), 2, "the rows wait in memory");
    stores.clickhouse.pass();
    within(
        Duration::from_secs(15),
        "the flush",
        kaeso_server::services::logs::flush_all(&env.app.state, Duration::from_secs(10)),
    )
    .await;
    assert_eq!(
        clickhouse_count(&env, "SELECT count() FROM request_log").await,
        3
    );
}
