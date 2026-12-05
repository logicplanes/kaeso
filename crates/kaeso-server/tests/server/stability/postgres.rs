use std::time::Duration;

use axum::http::StatusCode;
use secrecy::ExposeSecret;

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

async fn new_project(env: &Env, name: &str) -> StatusCode {
    env.app
        .post(
            &format!("/orgs/{}/projects", env.owner.org_id),
            serde_json::json!({ "name": name }),
            Some(&env.owner.cookie),
        )
        .await
        .status
}

async fn warm(env: &Env) {
    let reads = tokio::join!(projects(env), projects(env), projects(env), projects(env));
    assert_eq!(
        reads,
        (
            StatusCode::OK,
            StatusCode::OK,
            StatusCode::OK,
            StatusCode::OK
        )
    );
    settle_app(&env.app).await;
}

// Turns the test's database into a server that takes no writes, as an old primary that came
// back as a standby, for every session that starts from then on. Its own connection was opened
// before, so it can turn it back.
struct Standby {
    admin: sqlx::PgConnection,
    database: String,
}

impl Standby {
    async fn of(env: &Env) -> Standby {
        use sqlx::Connection;
        let mut admin = sqlx::PgConnection::connect(env.services.pg_url.expose_secret())
            .await
            .unwrap();
        let database = sqlx::query_scalar("SELECT current_database()")
            .fetch_one(&mut admin)
            .await
            .unwrap();
        Standby { admin, database }
    }

    async fn new_sessions_read_only(&mut self, read_only: bool) {
        let change = if read_only {
            "SET default_transaction_read_only = on"
        } else {
            "RESET default_transaction_read_only"
        };
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "ALTER DATABASE \"{}\" {change}",
            self.database
        )))
        .execute(&mut self.admin)
        .await
        .unwrap();
    }
}

type Held = Vec<sqlx::pool::PoolConnection<sqlx::Postgres>>;

// What the gateway's pooled connections see when the server behind their address became a
// standby: pings and reads answer, writes are refused. They stay out of the pool until released.
async fn read_only_pooled_connections(env: &Env) -> Held {
    let pool = &env.app.state.pg;
    let mut held = Vec::new();
    for _ in 0..pool.num_idle() {
        held.push(pool.acquire().await.unwrap());
    }
    for conn in &mut held {
        sqlx::raw_sql("SET default_transaction_read_only = on")
            .execute(&mut **conn)
            .await
            .unwrap();
    }
    assert!(!held.is_empty());
    held
}

// sqlx pings a released connection before it is idle again, so a request sent right after the
// release could find none idle and open a new one in its place.
async fn release(env: &Env, held: Held) {
    let pool = &env.app.state.pg;
    let count = held.len();
    drop(held);
    within(
        Duration::from_secs(5),
        "the held connections' return to the pool",
        async {
            while pool.num_idle() < count {
                tokio::task::yield_now().await;
            }
        },
    )
    .await;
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

// The old primary came back as a standby behind the same address. Its pooled connections still
// answer the pool's check, so only a refused write shows what they reach.
#[tokio::test]
async fn console_writes_land_again_once_the_old_postgres_primary_is_back_as_a_standby() {
    let stores = Stores::start().await;
    let env = env_through(&stores, &[]).await;
    warm(&env).await;
    let mut standby = Standby::of(&env).await;
    let held = read_only_pooled_connections(&env).await;
    release(&env, held).await;
    standby.new_sessions_read_only(true).await;
    assert_eq!(
        within(
            Duration::from_secs(20),
            "a write to the standby",
            new_project(&env, "Refused")
        )
        .await,
        StatusCode::SERVICE_UNAVAILABLE,
        "a refused write is an outage to retry"
    );
    standby.new_sessions_read_only(false).await;
    for n in 1..=4 {
        assert_eq!(
            within(
                Duration::from_secs(20),
                "a write after the failover",
                new_project(&env, &format!("After {n}"))
            )
            .await,
            StatusCode::CREATED,
            "write {n} reached a connection to the standby"
        );
    }
}

// A write that finds no idle connection opens new ones, which reach the standby too, so it times out
// without a refused statement; the pooled connections opened before are checked all the same.
#[tokio::test]
async fn console_writes_land_again_after_one_that_only_reached_new_connections_to_the_standby() {
    let stores = Stores::start().await;
    let env = env_through(&stores, &[]).await;
    warm(&env).await;
    let mut standby = Standby::of(&env).await;
    let held = read_only_pooled_connections(&env).await;
    standby.new_sessions_read_only(true).await;
    assert_eq!(
        within(
            Duration::from_secs(20),
            "a write while only new connections are free",
            new_project(&env, "Timed out")
        )
        .await,
        StatusCode::SERVICE_UNAVAILABLE
    );
    release(&env, held).await;
    standby.new_sessions_read_only(false).await;
    for n in 1..=4 {
        assert_eq!(
            within(
                Duration::from_secs(20),
                "a write after the failover",
                new_project(&env, &format!("After {n}"))
            )
            .await,
            StatusCode::CREATED,
            "write {n} reached a connection to the standby"
        );
    }
}

// While the address still reaches the standby, new connections reach it too; the gateway closes
// them instead of keeping them for half an hour.
#[tokio::test]
async fn the_gateway_keeps_no_postgres_connection_to_a_server_that_takes_no_writes() {
    let stores = Stores::start().await;
    let env = env_through(&stores, &[]).await;
    warm(&env).await;
    let mut standby = Standby::of(&env).await;
    standby.new_sessions_read_only(true).await;
    stores.postgres.break_open_connections();
    assert_eq!(
        within(
            Duration::from_secs(20),
            "a read while only the standby answers",
            projects(&env)
        )
        .await,
        StatusCode::SERVICE_UNAVAILABLE
    );
    standby.new_sessions_read_only(false).await;
    assert_eq!(new_project(&env, "First").await, StatusCode::CREATED);
    assert_eq!(projects(&env).await, StatusCode::OK);
}

async fn upload(env: &Env, dataset: &str, lines: &str) -> StatusCode {
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let request = axum::http::Request::builder()
        .method("POST")
        .uri(format!(
            "/platform/v1/orgs/{}/projects/{}/datasets/{dataset}/items/upload",
            env.owner.org_id, env.project
        ))
        .header(
            "cookie",
            format!("__Host-kaeso_session={}", env.owner.cookie),
        )
        .header("origin", crate::common::ORIGIN)
        .header("content-type", "application/x-ndjson")
        .body(axum::body::Body::from(lines.to_owned()))
        .unwrap();
    let response = env.app.router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let _ = response.into_body().collect().await;
    status
}

// A server that stops taking in what it is sent, as a hung server or pooler does: its receive
// window closes for good while a dataset's items are on their way, and nothing in flight ever
// counts as lost, so only the gateway's TCP user timeout ends the wait.
#[tokio::test]
async fn a_dataset_upload_whose_postgres_server_stops_taking_it_in_fails_within_the_user_timeout() {
    let stores = Stores::start().await;
    let env = env_through(
        &stores,
        &[
            ("KAESO_POSTGRES_TCP_KEEPALIVE", "1s"),
            ("KAESO_POSTGRES_TCP_USER_TIMEOUT", "3s"),
        ],
    )
    .await;
    let created = env
        .app
        .post(
            &format!(
                "/orgs/{}/projects/{}/datasets",
                env.owner.org_id, env.project
            ),
            serde_json::json!({ "name": "Long mail" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED);
    let dataset = created.body["id"].as_str().unwrap().to_owned();
    // More than the kernels and the gateway's socket buffers between them hold.
    let item = serde_json::json!({
        "input": { "messages": [{ "role": "user", "content": "x".repeat(200_000) }] }
    })
    .to_string();
    let lines = vec![item; 120].join("\n");
    // New connections prepare the insert afresh, so the proxy sees its text.
    stores.postgres.break_open_connections();
    stores.postgres.stall_after("INSERT INTO dataset_items", 1);
    let started = std::time::Instant::now();
    assert_eq!(
        within(
            Duration::from_secs(40),
            "the upload",
            upload(&env, &dataset, &lines)
        )
        .await,
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(stores.postgres.stalled(), 1);
    assert!(
        started.elapsed() < Duration::from_secs(15),
        "took {:?}",
        started.elapsed()
    );
    assert_eq!(
        super::postgres_count(&env, "SELECT count(*) FROM dataset_items").await,
        0,
        "all or nothing"
    );
    assert_eq!(projects(&env).await, StatusCode::OK);
}
