#![allow(clippy::unwrap_used, clippy::expect_used)]

use crate::common;

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::routing::get;
use kaeso_core::secret;
use kaeso_store::pg::tokens::{self, TokenKind};
use kaeso_testkit::services::TestServices;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::{Notify, mpsc};
use tokio_util::sync::CancellationToken;
use tower::ServiceExt;

async fn get_json(
    app: Router,
    path: &str,
) -> (StatusCode, serde_json::Value, axum::http::HeaderMap) {
    let res = app
        .oneshot(Request::get(path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = res.status();
    let headers = res.headers().clone();
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 20)
        .await
        .unwrap();
    (status, serde_json::from_slice(&bytes).unwrap(), headers)
}

#[tokio::test]
async fn health_and_readiness() {
    let s = TestServices::start().await;
    let state = common::state(&s).await;
    state
        .clickhouse
        .as_ref()
        .unwrap()
        .migrate(&state.pg)
        .await
        .unwrap();
    let (status, body, headers) =
        get_json(kaeso_server::app::router(state.clone()), "/healthz").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");
    let id = headers["kaeso-request-id"].to_str().unwrap();
    assert!(id.starts_with("req_") && id.len() == 30, "{id}");

    let (status, body, _) = get_json(kaeso_server::app::router(state.clone()), "/readyz").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "degraded");
    assert_eq!(body["clickhouse"], "down");
    s.cleanup().await;
}

#[tokio::test]
async fn clickhouse_down_is_degraded_and_valkey_down_is_not_ready() {
    let s = TestServices::start().await;
    let ch_down = common::state_with(&s, &[("KAESO_CLICKHOUSE_URL", "http://127.0.0.1:1")]).await;
    let (status, body, _) = get_json(kaeso_server::app::router(ch_down), "/readyz").await;
    assert_eq!(
        (status, body["status"].as_str()),
        (StatusCode::OK, Some("degraded"))
    );
    assert!(body.get("clickhouse_reason").is_none(), "{body}");

    let vk_down = common::state_with(&s, &[("KAESO_VALKEY_URL", "redis://127.0.0.1:1")]).await;
    let (status, body, _) = get_json(kaeso_server::app::router(vk_down), "/readyz").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["status"], "not_ready");
    assert_eq!(body["valkey"], "down");
    assert_eq!(body["postgres"], "ok");
    s.cleanup().await;
}

#[tokio::test]
async fn readiness_says_when_something_else_answers_for_clickhouse() {
    let s = TestServices::start().await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let mesh = axum::Router::new().fallback(|| async {
        (
            StatusCode::FORBIDDEN,
            [("server", "istio-envoy")],
            "RBAC: access denied",
        )
    });
    tokio::spawn(async move { axum::serve(listener, mesh).await });
    let url = format!("http://kaeso:kaeso@127.0.0.1:{port}");
    let state = common::state_with(&s, &[("KAESO_CLICKHOUSE_URL", &url)]).await;
    let (status, body, _) = get_json(kaeso_server::app::router(state), "/readyz").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        serde_json::json!({
            "status": "degraded",
            "postgres": "ok",
            "valkey": "ok",
            "clickhouse": "down",
            "clickhouse_reason": "something between Kaeso and ClickHouse answered 403 Forbidden; the gateway's log says what",
        })
    );
    s.cleanup().await;
}

#[tokio::test]
async fn an_install_without_request_logs_is_ready_and_says_logs_are_off() {
    let s = TestServices::start().await;
    let state = common::state_with(&s, &[("KAESO_CLICKHOUSE_URL", "")]).await;
    assert!(!state.request_logs());
    let (status, body, _) = get_json(kaeso_server::app::router(state.clone()), "/readyz").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ready");
    assert_eq!(body["clickhouse"], "off");
    assert_eq!(body["postgres"], "ok");
    s.cleanup().await;
}

#[tokio::test]
async fn setup_links_are_issued_until_a_user_exists() {
    let s = TestServices::start().await;
    let state = common::state(&s).await;
    let first = kaeso_server::setup::issue_link(&state)
        .await
        .unwrap()
        .unwrap();
    assert!(
        first.starts_with("https://kaeso.test/setup#token="),
        "{first}"
    );
    let second = kaeso_server::setup::issue_link(&state)
        .await
        .unwrap()
        .unwrap();
    assert_ne!(first, second);
    let token = |url: &str| url.split("#token=").nth(1).unwrap().to_owned();
    let now = state.clock.now();
    assert!(
        tokens::peek(
            &state.pg,
            TokenKind::Setup,
            &secret::hash(&token(&first)),
            now
        )
        .await
        .unwrap()
        .is_none()
    );
    let live = tokens::peek(
        &state.pg,
        TokenKind::Setup,
        &secret::hash(&token(&second)),
        now,
    )
    .await
    .unwrap()
    .unwrap();
    assert!(live.expires_at > now + time::Duration::hours(23));
    let (stored,): (i64,) =
        sqlx::query_as("SELECT count(*) FROM sign_in_tokens WHERE token_hash = $1")
            .bind(token(&second).as_bytes())
            .fetch_one(&state.pg)
            .await
            .unwrap();
    assert_eq!(stored, 0);
    sqlx::query("INSERT INTO users (id, email, name) VALUES (gen_random_uuid(), 'owner@example.com', 'Owner')")
        .execute(&state.pg)
        .await
        .unwrap();
    assert!(
        kaeso_server::setup::issue_link(&state)
            .await
            .unwrap()
            .is_none()
    );
    s.cleanup().await;
}

fn handler(
    started: &Arc<Notify>,
    wait: Duration,
    reply: &'static str,
) -> axum::routing::MethodRouter {
    let started = started.clone();
    get(move || {
        let started = started.clone();
        async move {
            started.notify_one();
            tokio::time::sleep(wait).await;
            reply
        }
    })
}

async fn reached(started: &Notify) {
    tokio::time::timeout(Duration::from_secs(10), started.notified())
        .await
        .expect("the request reached the handler");
}

#[tokio::test]
async fn graceful_shutdown_finishes_open_requests_and_refuses_new_ones() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let started = Arc::new(Notify::new());
    let router = Router::new()
        .route(
            "/slow",
            handler(&started, Duration::from_millis(500), "done"),
        )
        .route(
            "/forever",
            handler(&started, Duration::from_secs(3600), "never"),
        );
    let shutdown = CancellationToken::new();
    let server = tokio::spawn(kaeso_server::serve::serve_until(
        listener,
        router,
        shutdown.clone(),
        Duration::from_secs(2),
        connections(Duration::from_secs(30), 4096),
        CancellationToken::new(),
    ));
    let client = reqwest::Client::new();
    let in_flight = tokio::spawn({
        let client = client.clone();
        async move {
            client
                .get(format!("http://{addr}/slow"))
                .send()
                .await?
                .text()
                .await
        }
    });
    reached(&started).await;
    shutdown.cancel();
    assert_eq!(in_flight.await.unwrap().unwrap(), "done");
    server.await.unwrap().unwrap();
    let refused = reqwest::Client::new()
        .get(format!("http://{addr}/slow"))
        .send()
        .await
        .unwrap_err();
    assert!(refused.is_connect(), "{refused:?}");
}

#[tokio::test]
async fn graceful_shutdown_gives_up_after_the_grace_period() {
    let started = Arc::new(Notify::new());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let shutdown = CancellationToken::new();
    let overdue = CancellationToken::new();
    let server = tokio::spawn(kaeso_server::serve::serve_until(
        listener,
        Router::new().route(
            "/forever",
            handler(&started, Duration::from_secs(3600), "never"),
        ),
        shutdown.clone(),
        Duration::from_millis(300),
        connections(Duration::from_secs(30), 4096),
        overdue.clone(),
    ));
    let stuck = tokio::spawn(async move { reqwest::get(format!("http://{addr}/forever")).await });
    reached(&started).await;
    let started = tokio::time::Instant::now();
    shutdown.cancel();
    tokio::time::timeout(Duration::from_secs(10), server)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let waited = started.elapsed();
    assert!(waited >= Duration::from_millis(300), "{waited:?}");
    assert!(waited < Duration::from_secs(5), "{waited:?}");
    assert!(overdue.is_cancelled(), "open requests are told to end");
    let closed = tokio::time::timeout(Duration::from_secs(5), stuck)
        .await
        .expect("the client sees the connection close")
        .unwrap()
        .unwrap_err();
    assert!(!closed.is_timeout(), "{closed:?}");
}

#[tokio::test]
async fn metrics_are_exposed() {
    let recorder = metrics_exporter_prometheus::PrometheusBuilder::new().build_recorder();
    let handle = recorder.handle();
    metrics::with_local_recorder(&recorder, kaeso_server::metrics::describe);
    let res = kaeso_server::metrics::router(handle)
        .oneshot(Request::get("/metrics").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let text = String::from_utf8(
        axum::body::to_bytes(res.into_body(), 1 << 20)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    let build_info = format!(
        "kaeso_build_info{{version=\"{}\"}} 1",
        env!("CARGO_PKG_VERSION")
    );
    assert!(text.contains(&build_info), "{text}");
}

#[test]
fn the_update_metric_moves_to_the_newest_release_and_back_to_the_running_one() {
    let recorder = metrics_exporter_prometheus::PrometheusBuilder::new().build_recorder();
    let handle = recorder.handle();
    let reported = kaeso_server::metrics::UpdateAvailable::default();
    let running = env!("CARGO_PKG_VERSION");
    let line = |version: &str, value: u8| {
        format!("kaeso_update_available{{version=\"{version}\"}} {value}")
    };
    metrics::with_local_recorder(&recorder, || reported.report(Some("90.0.0")));
    assert!(handle.render().contains(&line("90.0.0", 1)));
    metrics::with_local_recorder(&recorder, || reported.report(Some("90.1.0")));
    let text = handle.render();
    assert!(text.contains(&line("90.0.0", 0)), "{text}");
    assert!(text.contains(&line("90.1.0", 1)), "{text}");
    metrics::with_local_recorder(&recorder, || reported.report(None));
    let text = handle.render();
    assert!(text.contains(&line("90.1.0", 0)), "{text}");
    assert!(text.contains(&line(running, 0)), "{text}");
}

#[tokio::test]
async fn a_database_outage_answers_503_with_a_clear_message() {
    let s = TestServices::start().await;
    let app = common::App::start(&s).await;
    let owner = app.setup().await;
    let projects = format!("/orgs/{}/projects", owner.org_id);
    assert_eq!(
        app.get(&projects, &owner.cookie).await.status,
        StatusCode::OK
    );
    app.state.pg.close().await;
    let r = app.get(&projects, &owner.cookie).await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE, "{:?}", r.body);
    assert_eq!(r.error_type(), "unavailable");
    assert_eq!(
        r.body["error"]["message"],
        "Kaeso cannot reach its database right now; try again shortly."
    );
    s.cleanup().await;
}

#[tokio::test]
async fn shutdown_sends_the_emails_still_queued() {
    let s = TestServices::start().await;
    let mail = kaeso_mail::MemorySink::new();
    mail.fail_next("owner@example.com", 1);
    let state = kaeso_server::serve::prepare_with(
        common::config(
            &s,
            &[
                ("KAESO_LISTEN", "127.0.0.1:0"),
                ("KAESO_METRICS_LISTEN", "127.0.0.1:0"),
            ],
        ),
        kaeso_server::serve::Overrides {
            mail: Some(kaeso_mail::Transport::Memory(mail.clone())),
            ..kaeso_server::serve::Overrides::default()
        },
    )
    .await
    .unwrap();
    state.mailer.send(kaeso_mail::templates::test(
        kaeso_mail::Locale::En,
        "owner@example.com",
    ));
    let metrics = metrics_exporter_prometheus::PrometheusBuilder::new()
        .build_recorder()
        .handle();
    kaeso_server::serve::run(state, metrics, std::future::ready(()))
        .await
        .unwrap();
    assert_eq!(mail.to("owner@example.com").len(), 1);
    s.cleanup().await;
}

// A Realtime session holds the same token, on a connection the listener has let go of.
struct Ending {
    state: kaeso_server::state::AppState,
    stop: CancellationToken,
    hands_over: CancellationToken,
    gateway: tokio::task::JoinHandle<()>,
}

async fn ending(s: &TestServices, listen: &str) -> Ending {
    let extra = [
        ("KAESO_LISTEN", listen),
        ("KAESO_METRICS_LISTEN", "127.0.0.1:0"),
        ("KAESO_SHUTDOWN_GRACE", "300ms"),
    ];
    let state = common::state_with(s, &extra).await;
    let (stop, hands_over) = (CancellationToken::new(), CancellationToken::new());
    let metrics = metrics_exporter_prometheus::PrometheusBuilder::new()
        .build_recorder()
        .handle();
    let run =
        kaeso_server::serve::run_until(state.clone(), metrics, stop.clone(), hands_over.clone());
    let gateway = tokio::spawn(async move { run.await.unwrap() });
    Ending {
        state,
        stop,
        hands_over,
        gateway,
    }
}

async fn soon<T>(what: &str, happens: impl Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(20), happens)
        .await
        .expect(what)
}

#[tokio::test]
async fn a_gateway_that_hands_over_waits_for_open_sessions_past_the_grace_period() {
    let s = TestServices::start().await;
    let mut it = ending(&s, "127.0.0.1:0").await;
    let session = it.state.in_flight.token();
    let cut = it.state.in_flight.cut();
    it.hands_over.cancel();
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(!cut.is_cancelled(), "the session goes on");
    assert!(!it.gateway.is_finished());
    drop(session);
    soon("it ends with its last session", &mut it.gateway)
        .await
        .unwrap();
    s.cleanup().await;
}

#[tokio::test]
async fn a_gateway_that_hands_over_answers_a_request_open_past_the_grace_period_and_takes_no_new_one()
 {
    let s = TestServices::start().await;
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let at = free.local_addr().unwrap();
    drop(free);
    let it = ending(&s, &at.to_string()).await;
    common::eventually("the gateway listens", || async {
        TcpStream::connect(at).await.is_ok()
    })
    .await;
    let mut open = TcpStream::connect(at).await.unwrap();
    let head = "POST /platform/v1/auth/invites/lookup HTTP/1.1\r\nhost: kaeso.example.com\r\norigin: https://kaeso.example.com\r\ncontent-type: application/json\r\ncontent-length: 2\r\n\r\n{";
    open.write_all(head.as_bytes()).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    it.hands_over.cancel();
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(TcpStream::connect(at).await.is_err(), "no new connection");
    open.write_all(b"}").await.unwrap();
    let mut answer = String::new();
    soon(
        "the open request is answered",
        open.read_to_string(&mut answer),
    )
    .await
    .unwrap();
    assert!(answer.starts_with("HTTP/1.1 4"), "{answer}");
    assert!(!answer.contains("restarting"), "{answer}");
    soon("the gateway ends", it.gateway).await.unwrap();
    s.cleanup().await;
}

#[tokio::test]
async fn a_gateway_told_to_stop_ends_open_sessions_after_the_grace_period_also_while_it_hands_over()
{
    let s = TestServices::start().await;
    for first in ["stop", "hand over"] {
        let it = ending(&s, "127.0.0.1:0").await;
        let session = it.state.in_flight.token();
        let cut = it.state.in_flight.cut();
        if first == "hand over" {
            it.hands_over.cancel();
            tokio::time::sleep(Duration::from_millis(600)).await;
            assert!(!cut.is_cancelled());
        }
        let told = tokio::time::Instant::now();
        it.stop.cancel();
        soon("the session is told to end", cut.cancelled()).await;
        assert!(told.elapsed() >= Duration::from_millis(300), "{first}");
        drop(session);
        soon("the gateway ends", it.gateway).await.unwrap();
    }
    s.cleanup().await;
}

#[tokio::test]
async fn a_start_told_to_stop_finishes_its_migrations_but_waits_for_nobody_elses() {
    use kaeso_server::serve::{Overrides, ServeError, prepare_until};
    use kaeso_store::pg;
    use secrecy::ExposeSecret as _;
    let s = TestServices::start().await;
    let empty = format!("{}_empty", s.name());
    let url = s.pg_url.expose_secret().replace(s.name(), &empty);
    assert_ne!(url, s.pg_url.expose_secret());
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE \"{empty}\"")))
        .execute(&s.pg)
        .await
        .unwrap();
    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    let start = |stop: &tokio_util::sync::CancellationToken| {
        let config = common::config(&s, &[("KAESO_POSTGRES_URL", &url)]);
        let stop = stop.clone();
        tokio::spawn(async move { prepare_until(config, Overrides::default(), &stop).await })
    };
    let waits = async |kind: &'static str| {
        common::eventually("the start waits for a lock", || async {
            let waiting: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_locks WHERE NOT granted AND locktype = $1 \
                 AND database = (SELECT oid FROM pg_database WHERE datname = current_database())",
            )
            .bind(kind)
            .fetch_one(&pool)
            .await
            .unwrap();
            waiting > 0
        })
        .await;
    };
    let soon = std::time::Duration::from_secs(10);

    // Another gateway migrates.
    let other = pg::migration_turn(&pool).await.unwrap();
    let stop = tokio_util::sync::CancellationToken::new();
    let started = start(&stop);
    waits("advisory").await;
    stop.cancel();
    let ended = tokio::time::timeout(soon, started)
        .await
        .expect("it doesn't wait for the other gateway")
        .unwrap();
    assert!(matches!(ended, Err(ServeError::Stopped)));
    drop(other);

    // It migrates itself: every migration waits for this table.
    sqlx::query(
        "CREATE TABLE _sqlx_migrations (version BIGINT PRIMARY KEY, description TEXT NOT NULL, \
         installed_on TIMESTAMPTZ NOT NULL DEFAULT now(), success BOOLEAN NOT NULL, \
         checksum BYTEA NOT NULL, execution_time BIGINT NOT NULL)",
    )
    .execute(&pool)
    .await
    .unwrap();
    let mut held = pool.begin().await.unwrap();
    sqlx::query("LOCK TABLE _sqlx_migrations IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *held)
        .await
        .unwrap();
    let stop = tokio_util::sync::CancellationToken::new();
    let started = start(&stop);
    waits("relation").await;
    stop.cancel();
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(!started.is_finished(), "its migrations are never cut short");
    held.commit().await.unwrap();
    let ended = tokio::time::timeout(soon, started)
        .await
        .expect("it ends right after its migrations")
        .unwrap();
    assert!(matches!(ended, Err(ServeError::Stopped)));
    let ran: i64 = sqlx::query_scalar("SELECT count(*) FROM _sqlx_migrations WHERE success")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(usize::try_from(ran).unwrap(), pg::MIGRATOR.iter().count());

    pool.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP DATABASE \"{empty}\" WITH (FORCE)"
    )))
    .execute(&s.pg)
    .await
    .unwrap();
    s.cleanup().await;
}

#[tokio::test]
async fn the_operator_resets_two_factor_by_email_address() {
    use kaeso_server::services::users::{OperatorReset, operator_reset_2fa};
    let s = TestServices::start().await;
    let app = common::App::start(&s).await;
    let owner = app.setup().await;
    let user: kaeso_core::id::UserId = owner.user_id.parse().unwrap();
    assert_eq!(
        operator_reset_2fa(&app.state, "nobody@example.com")
            .await
            .unwrap(),
        OperatorReset::UnknownEmail
    );
    kaeso_store::pg::totp::set_pending(&app.state.pg, user.uuid(), &[1], &[2], &[3], "k1")
        .await
        .unwrap();
    kaeso_store::pg::totp::use_step(
        &app.state.pg,
        user.uuid(),
        1,
        Some(time::OffsetDateTime::now_utc()),
    )
    .await
    .unwrap();
    let before = app.mail.to("owner@example.com").len();
    assert_eq!(
        operator_reset_2fa(&app.state, "owner@example.com")
            .await
            .unwrap(),
        OperatorReset::Removed
    );
    assert_eq!(
        app.get("/auth/session", &owner.cookie).await.status,
        StatusCode::UNAUTHORIZED
    );
    app.wait_for_mail("owner@example.com", before + 1).await;
    assert!(
        app.mail
            .to("owner@example.com")
            .iter()
            .any(|m| m.kind.as_str() == "two_factor_reset")
    );
    assert_eq!(
        operator_reset_2fa(&app.state, "owner@example.com")
            .await
            .unwrap(),
        OperatorReset::NothingToRemove
    );
    let cookie = app
        .post(
            "/auth/password",
            serde_json::json!({ "email": "owner@example.com", "password": "correct horse battery" }),
            None,
        )
        .await
        .cookie()
        .unwrap();
    let audit = app
        .get("/instance/audit-log?action=user.2fa_reset", &cookie)
        .await;
    let events = audit.body["data"].as_array().unwrap();
    assert_eq!(events.len(), 2, "{:?}", audit.body);
    assert_eq!(events[0]["actor"]["kind"], "system");
    s.cleanup().await;
}

const HEADER_TIMEOUT: Duration = Duration::from_millis(300);

fn connections(header_read_timeout: Duration, max: usize) -> kaeso_server::serve::Connections {
    kaeso_server::serve::Connections {
        header_read_timeout,
        idle_timeout: header_read_timeout,
        max,
        metered: true,
    }
}

async fn serving(
    router: Router,
    header_read_timeout: Duration,
) -> (std::net::SocketAddr, CancellationToken) {
    serving_at_most(router, header_read_timeout, 4096).await
}

async fn serving_at_most(
    router: Router,
    header_read_timeout: Duration,
    max: usize,
) -> (std::net::SocketAddr, CancellationToken) {
    serving_with(router, connections(header_read_timeout, max)).await
}

async fn serving_with(
    router: Router,
    connections: kaeso_server::serve::Connections,
) -> (std::net::SocketAddr, CancellationToken) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let shutdown = CancellationToken::new();
    tokio::spawn(kaeso_server::serve::serve_until(
        listener,
        router,
        shutdown.clone(),
        Duration::from_secs(1),
        connections,
        CancellationToken::new(),
    ));
    (addr, shutdown)
}

async fn ask(stream: &mut TcpStream) {
    stream
        .write_all(b"GET / HTTP/1.1\r\nHost: kaeso.test\r\n\r\n")
        .await
        .unwrap();
}

async fn answer(stream: &mut TcpStream) -> String {
    let mut buf = vec![0; 1024];
    let n = stream.read(&mut buf).await.unwrap();
    buf.truncate(n);
    String::from_utf8_lossy(&buf).into_owned()
}

async fn answer_to(stream: &mut TcpStream) -> String {
    ask(stream).await;
    answer(stream).await
}

async fn once_nothing_can_run() {
    // With the clock paused, the sleep ends only once every task waits and no socket is ready.
    tokio::time::pause();
    tokio::time::sleep(Duration::from_secs(1)).await;
    tokio::time::resume();
}

#[tokio::test]
async fn connections_over_the_limit_wait_until_one_closes() {
    let (entering, mut entered) = mpsc::unbounded_channel();
    let router = Router::new().route(
        "/",
        get(
            move |axum::extract::ConnectInfo(peer): axum::extract::ConnectInfo<
                std::net::SocketAddr,
            >| {
                entering.send(peer).unwrap();
                async { "hi" }
            },
        ),
    );
    let (addr, shutdown) = serving_at_most(router, Duration::from_secs(30), 1).await;
    let mut first = TcpStream::connect(addr).await.unwrap();
    let first_peer = first.local_addr().unwrap();
    assert!(answer_to(&mut first).await.contains("200 OK"));
    let mut second = TcpStream::connect(addr).await.unwrap();
    let second_peer = second.local_addr().unwrap();
    ask(&mut second).await;
    // Loopback delivers in order, so the second request is in the gateway's socket once this answer is back.
    assert!(answer_to(&mut first).await.contains("200 OK"));
    once_nothing_can_run().await;
    let served: Vec<_> = std::iter::from_fn(|| entered.try_recv().ok()).collect();
    assert_eq!(
        served,
        [first_peer, first_peer],
        "the first held the only slot"
    );
    drop(first);
    let reply = tokio::time::timeout(Duration::from_secs(10), answer(&mut second))
        .await
        .expect("served once the first closed");
    assert!(reply.contains("200 OK"), "{reply}");
    assert_eq!(entered.recv().await, Some(second_peer));
    shutdown.cancel();
}

#[tokio::test]
async fn the_connection_gauges_count_open_connections_against_the_limit() {
    let recorder = metrics_exporter_prometheus::PrometheusBuilder::new().build_recorder();
    let handle = recorder.handle();
    let _local = metrics::set_default_local_recorder(&recorder);
    let gauge = |name: &str| -> f64 {
        handle
            .render()
            .lines()
            .find_map(|l| l.strip_prefix(&format!("{name} ")))
            .map_or(0.0, |v| v.parse().unwrap())
    };
    let router = Router::new().route("/", get(|| async { "hi" }));
    let (addr, shutdown) = serving_at_most(router, Duration::from_secs(30), 3).await;
    let mut first = TcpStream::connect(addr).await.unwrap();
    assert!(answer_to(&mut first).await.contains("200 OK"));
    let mut second = TcpStream::connect(addr).await.unwrap();
    assert!(answer_to(&mut second).await.contains("200 OK"));
    assert_eq!(gauge("kaeso_connections_open"), 2.0);
    assert_eq!(gauge("kaeso_connections_max"), 3.0);
    drop(first);
    drop(second);
    let mut open = gauge("kaeso_connections_open");
    for _ in 0..100 {
        if open == 0.0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
        open = gauge("kaeso_connections_open");
    }
    assert_eq!(open, 0.0, "closed connections leave the gauge");
    shutdown.cancel();
}

async fn until_closed(stream: &mut TcpStream) -> (Vec<u8>, Duration) {
    let started = tokio::time::Instant::now();
    let mut received = Vec::new();
    tokio::time::timeout(Duration::from_secs(10), stream.read_to_end(&mut received))
        .await
        .expect("the gateway closed the connection")
        .ok();
    (received, started.elapsed())
}

#[tokio::test]
async fn a_client_that_never_finishes_its_headers_is_disconnected() {
    let (addr, shutdown) = serving(
        Router::new().route("/", get(|| async { "hi" })),
        HEADER_TIMEOUT,
    )
    .await;
    let mut stalled = TcpStream::connect(addr).await.unwrap();
    stalled
        .write_all(b"GET / HTTP/1.1\r\nHost: kaeso.test\r\nX-Slow: ")
        .await
        .unwrap();
    let (received, waited) = until_closed(&mut stalled).await;
    assert!(waited >= HEADER_TIMEOUT, "{waited:?}");
    assert!(
        !String::from_utf8_lossy(&received).contains("200 OK"),
        "{received:?}"
    );
    shutdown.cancel();
}

#[tokio::test]
async fn a_client_that_sends_nothing_is_disconnected() {
    let (addr, shutdown) = serving(
        Router::new().route("/", get(|| async { "hi" })),
        HEADER_TIMEOUT,
    )
    .await;
    let mut silent = TcpStream::connect(addr).await.unwrap();
    let (received, waited) = until_closed(&mut silent).await;
    assert!(received.is_empty(), "{received:?}");
    assert!(waited >= HEADER_TIMEOUT, "{waited:?}");
    shutdown.cancel();
}

#[tokio::test]
async fn a_client_that_stalls_in_the_http2_preface_is_disconnected() {
    let (addr, shutdown) = serving(
        Router::new().route("/", get(|| async { "hi" })),
        HEADER_TIMEOUT,
    )
    .await;
    let mut stalled = TcpStream::connect(addr).await.unwrap();
    stalled
        .write_all(b"PRI * HTTP/2.0\r\n\r\nSM")
        .await
        .unwrap();
    let (received, waited) = until_closed(&mut stalled).await;
    assert!(received.is_empty(), "{received:?}");
    assert!(waited >= HEADER_TIMEOUT, "{waited:?}");
    shutdown.cancel();
}

#[tokio::test]
async fn an_idle_connection_outlasts_the_header_timeout_while_the_gateway_has_room() {
    let router = Router::new().route("/", get(|| async { "hi" }));
    let idle_timeout = HEADER_TIMEOUT * 10;
    let with_room_for = |max| kaeso_server::serve::Connections {
        idle_timeout,
        ..connections(HEADER_TIMEOUT, max)
    };

    let (addr, shutdown) = serving_with(router.clone(), with_room_for(4)).await;
    let mut reused = TcpStream::connect(addr).await.unwrap();
    assert!(answer_to(&mut reused).await.contains("200 OK"));
    tokio::time::sleep(HEADER_TIMEOUT * 2).await;
    // The gateway's clock starts when it has written the answer, before that is read here.
    let asked = tokio::time::Instant::now();
    assert!(answer_to(&mut reused).await.contains("200 OK"));
    until_closed(&mut reused).await;
    let waited = asked.elapsed();
    assert!(waited >= idle_timeout, "{waited:?}");
    let mut silent = TcpStream::connect(addr).await.unwrap();
    let (_, waited) = until_closed(&mut silent).await;
    assert!(waited < idle_timeout, "no request yet: {waited:?}");
    shutdown.cancel();

    let (addr, shutdown) = serving_with(router, with_room_for(1)).await;
    let mut only = TcpStream::connect(addr).await.unwrap();
    let asked = tokio::time::Instant::now();
    assert!(answer_to(&mut only).await.contains("200 OK"));
    until_closed(&mut only).await;
    let waited = asked.elapsed();
    assert!(
        (HEADER_TIMEOUT..idle_timeout).contains(&waited),
        "{waited:?}"
    );
    shutdown.cancel();
}

#[tokio::test]
async fn an_idle_keep_alive_connection_is_closed_after_the_timeout() {
    let (addr, shutdown) = serving(
        Router::new().route("/", get(|| async { "hi" })),
        HEADER_TIMEOUT,
    )
    .await;
    let mut client = TcpStream::connect(addr).await.unwrap();
    client
        .write_all(b"GET / HTTP/1.1\r\nHost: kaeso.test\r\n\r\n")
        .await
        .unwrap();
    let (received, waited) = until_closed(&mut client).await;
    let text = String::from_utf8_lossy(&received);
    assert!(text.starts_with("HTTP/1.1 200 OK"), "{text}");
    assert!(text.ends_with("hi"), "{text}");
    assert!(waited >= HEADER_TIMEOUT, "{waited:?}");
    shutdown.cancel();
}

#[tokio::test]
async fn a_request_may_run_longer_than_the_header_timeout() {
    let started = Arc::new(Notify::new());
    let (addr, shutdown) = serving(
        Router::new().route(
            "/slow",
            handler(&started, Duration::from_millis(900), "done"),
        ),
        HEADER_TIMEOUT,
    )
    .await;
    let reply = reqwest::get(format!("http://{addr}/slow"))
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert_eq!(reply, "done");
    shutdown.cancel();
}

#[tokio::test]
async fn clients_are_told_apart_by_their_address() {
    let router =
        Router::new().route(
            "/",
            get(
                |axum::extract::ConnectInfo(peer): axum::extract::ConnectInfo<
                    std::net::SocketAddr,
                >| async move { peer.ip().to_string() },
            ),
        );
    let (addr, shutdown) = serving(router, Duration::from_secs(30)).await;
    let reply = reqwest::get(format!("http://{addr}/"))
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert_eq!(reply, "127.0.0.1");
    shutdown.cancel();
}

#[tokio::test]
async fn http2_clients_with_prior_knowledge_are_served() {
    let (addr, shutdown) = serving(
        Router::new().route("/", get(|| async { "hi" })),
        Duration::from_secs(30),
    )
    .await;
    let reply = reqwest::Client::builder()
        .http2_prior_knowledge()
        .build()
        .unwrap()
        .get(format!("http://{addr}/"))
        .send()
        .await
        .unwrap();
    assert_eq!(reply.version(), reqwest::Version::HTTP_2);
    assert_eq!(reply.text().await.unwrap(), "hi");
    shutdown.cancel();
}

#[tokio::test]
async fn an_http2_preface_that_arrives_in_two_parts_is_served() {
    let (addr, shutdown) = serving(
        Router::new().route("/", get(|| async { "hi" })),
        Duration::from_secs(30),
    )
    .await;
    let mut client = TcpStream::connect(addr).await.unwrap();
    client.set_nodelay(true).unwrap();
    client.write_all(b"PRI * HTTP/2.0\r\n\r\nSM").await.unwrap();
    once_nothing_can_run().await;
    // The rest of the preface and an empty SETTINGS frame.
    client
        .write_all(b"\r\n\r\n\x00\x00\x00\x04\x00\x00\x00\x00\x00")
        .await
        .unwrap();
    let mut head = [0u8; 9];
    tokio::time::timeout(Duration::from_secs(5), client.read_exact(&mut head))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(head[3], 0x04, "the gateway's own SETTINGS frame: {head:?}");
    shutdown.cancel();
}

#[tokio::test]
async fn the_operator_sends_a_test_email_and_reads_the_mail_servers_answer() {
    let s = TestServices::start().await;
    let config = common::config(&s, &[]);
    let mail = kaeso_mail::MemorySink::new();
    kaeso_server::serve::send_test_email_with(
        &config,
        kaeso_mail::Transport::Memory(mail.clone()),
        "ops@example.com",
    )
    .await
    .unwrap();
    let sent = mail.to("ops@example.com");
    assert_eq!(sent.len(), 1);
    assert!(
        sent[0].text.contains("kaeso-instance mail test command"),
        "{}",
        sent[0].text
    );
    mail.fail_next("down@example.com", 1);
    let refused = kaeso_server::serve::send_test_email_with(
        &config,
        kaeso_mail::Transport::Memory(mail.clone()),
        "down@example.com",
    )
    .await;
    assert!(refused.is_err());
    s.cleanup().await;
}
