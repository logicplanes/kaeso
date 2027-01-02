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

#[tokio::test]
async fn the_migration_waits_for_a_clickhouse_that_starts_after_it() {
    let stores = Stores::start().await;
    let env = env_through(&stores, &[]).await;
    let state = env.app.state.clone();
    let database =
        kaeso_store::clickhouse::ClickHouse::database(state.clickhouse.as_ref().unwrap())
            .to_owned();
    state
        .clickhouse
        .as_ref()
        .unwrap()
        .client()
        .clone()
        .with_database("default")
        .query("DROP DATABASE ?")
        .bind(clickhouse::sql::Identifier(&database))
        .execute()
        .await
        .unwrap();
    stores.clickhouse.refuse();
    let migrating = tokio::spawn(async move {
        kaeso_server::serve::migrate_clickhouse(&state)
            .await
            .map_err(|e| e.to_string())
    });
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!migrating.is_finished(), "it waits instead of failing");
    stores.clickhouse.pass();
    let migrated = within(Duration::from_secs(30), "the migration", migrating).await;
    assert_eq!(migrated.unwrap(), Ok(true));
    assert_eq!(
        clickhouse_count(&env, "SELECT count() FROM request_log").await,
        0,
        "the database that was missing is there with its tables"
    );
}

// Passes connections on to ClickHouse once `up` is true, and answers in its place until then, as a
// proxy does while ClickHouse starts.
async fn clickhouse_that_starts(
    listener: tokio::net::TcpListener,
    clickhouse: String,
    up: tokio::sync::watch::Receiver<bool>,
) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    while let Ok((mut client, _)) = listener.accept().await {
        let (clickhouse, up) = (clickhouse.clone(), *up.borrow());
        tokio::spawn(async move {
            if up {
                let mut server = tokio::net::TcpStream::connect(&clickhouse).await.unwrap();
                let _ = tokio::io::copy_bidirectional(&mut client, &mut server).await;
                return;
            }
            let mut request = vec![0; 16 * 1024];
            let _ = client.read(&mut request).await;
            let answer = "HTTP/1.1 503 Service Unavailable\r\nserver: envoy\r\n\
                          content-length: 19\r\nconnection: close\r\n\r\nno healthy upstream";
            let _ = client.write_all(answer.as_bytes()).await;
            let _ = client.shutdown().await;
            // Closing with unread bytes would reset the connection, and the answer could be lost.
            let _ = tokio::io::copy(&mut client, &mut tokio::io::sink()).await;
        });
    }
}

#[tokio::test]
async fn request_logs_begin_soon_after_a_clickhouse_that_starts_beside_the_gateway() {
    let said = crate::jobs::Captured::default();
    let _logging = tracing::subscriber::set_default(
        tracing_subscriber::fmt()
            .with_env_filter("kaeso_server=debug")
            .with_ansi(false)
            .with_writer(said.clone())
            .finish(),
    );
    let tries = |level: &str| {
        said.text()
            .lines()
            .filter(|l| l.contains(level) && l.contains("ClickHouse is not reachable"))
            .count()
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut url = url::Url::parse(&kaeso_testkit::services::clickhouse_url()).unwrap();
    let clickhouse = format!(
        "{}:{}",
        url.host_str().unwrap(),
        url.port_or_known_default().unwrap()
    );
    url.set_host(Some("127.0.0.1")).unwrap();
    url.set_port(Some(listener.local_addr().unwrap().port()))
        .unwrap();
    let (up, is_up) = tokio::sync::watch::channel(false);
    tokio::spawn(clickhouse_that_starts(listener, clickhouse, is_up));
    let env = crate::common::v1::env(
        None,
        Some(&[
            crate::common::RACING,
            ("KAESO_CLICKHOUSE_URL", url.as_str()),
        ]),
    )
    .await;
    ask(&env, "Hello").await;
    let state = env.app.state.clone();
    let stop = tokio_util::sync::CancellationToken::new();
    let _stop = stop.clone().drop_guard();
    kaeso_server::serve::spawn_clickhouse_migrations(state.clone(), stop);
    within(Duration::from_secs(8), "the third try", async {
        while tries("WARN") + tries("DEBUG") < 3 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    assert_eq!(tries("WARN"), 1, "one warning for an outage, not one a try");
    assert!(!state.clickhouse_migrated());
    up.send(true).unwrap();
    within(Duration::from_secs(20), "the migration", async {
        while !state.clickhouse_migrated() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
    assert!(
        said.text()
            .contains("ClickHouse is reachable; its migrations have run"),
        "{}",
        said.text()
    );
    settle_app(&env.app).await;
    assert_eq!(
        clickhouse_count(&env, "SELECT count() FROM request_log").await,
        1,
        "the request made meanwhile"
    );
}

#[tokio::test]
async fn a_write_a_service_mesh_refuses_says_so_and_its_rows_wait() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let mesh = axum::Router::new().fallback(|| async {
        (
            StatusCode::FORBIDDEN,
            [("server", "envoy")],
            "RBAC: access denied",
        )
    });
    tokio::spawn(async move { axum::serve(listener, mesh).await });
    let url = format!("http://kaeso:kaeso@127.0.0.1:{port}");
    let env = crate::common::v1::env(
        None,
        Some(&[crate::common::RACING, ("KAESO_CLICKHOUSE_URL", &url)]),
    )
    .await;
    ask(&env, "Hello").await;
    env.app.state.in_flight.settled().await;
    let failed = kaeso_server::services::logs::flush_once(&env.app.state)
        .await
        .unwrap_err()
        .to_string();
    assert!(
        failed.contains(
            "answered in its place: 403 Forbidden from the server `envoy`, \"RBAC: access denied\""
        ),
        "{failed}"
    );
    assert_eq!(env.app.state.logs.len(), 1, "the row waits in memory");
}
