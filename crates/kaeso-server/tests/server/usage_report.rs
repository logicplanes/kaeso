#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use crate::common;

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use common::{App, Owner};
use kaeso_server::services::usage_report::{self, REPLICA_WINDOW};
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};

const RUNNING: &str = env!("CARGO_PKG_VERSION");
const FIELDS: [&str; 7] = [
    "schema", "version", "channel", "deploy", "arch", "replicas", "requests",
];

#[derive(Default)]
struct Server {
    checks: u32,
    reports: Vec<(HeaderMap, Vec<u8>)>,
    refuse: Option<(u16, Option<&'static str>)>,
}

async fn releases(State(server): State<Arc<Mutex<Server>>>) -> Response {
    server.lock().unwrap().checks += 1;
    ([(header::ETAG, "\"empty\"")], axum::Json(json!([]))).into_response()
}

async fn report(
    State(server): State<Arc<Mutex<Server>>>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let mut server = server.lock().unwrap();
    server.reports.push((headers, body.to_vec()));
    match server.refuse {
        Some((status, retry)) => {
            let mut resp = StatusCode::from_u16(status).unwrap().into_response();
            if let Some(r) = retry {
                resp.headers_mut()
                    .insert(header::RETRY_AFTER, r.parse().unwrap());
            }
            resp
        }
        None => StatusCode::NO_CONTENT.into_response(),
    }
}

async fn release_server() -> (Arc<Mutex<Server>>, String) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = Arc::new(Mutex::new(Server::default()));
    let router = Router::new()
        .route("/v1/releases.json", get(releases))
        .route("/v1/reports", axum::routing::post(report))
        .with_state(server.clone());
    tokio::spawn(async move { axum::serve(listener, router).await });
    (server, format!("{base}/v1/releases.json"))
}

// `KAESO_USAGE_REPORT` unset, as on an install whose operator didn't choose: instance admins decide.
fn env<'a>(url: &'a str, extra: &[(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    let mut env = vec![
        ("KAESO_UPDATES_RELEASES_URL", url),
        ("KAESO_UPDATES_CHECK", "true"),
        ("KAESO_USAGE_REPORT", ""),
    ];
    env.extend_from_slice(extra);
    env
}

async fn start(s: &TestServices, url: &str, extra: &[(&str, &str)]) -> App {
    App::start_with(s, &env(url, extra)).await
}

// A gateway sends only once it has run as long as the replica count looks back.
fn settle(app: &App) {
    app.clock.advance(REPLICA_WINDOW);
}

async fn tick(app: &App) {
    let job = kaeso_server::jobs::all()
        .into_iter()
        .find(|j| j.name == "update_check")
        .unwrap();
    kaeso_server::jobs::run_once(&app.state, job)
        .await
        .unwrap()
        .unwrap();
}

fn sent(server: &Arc<Mutex<Server>>) -> Vec<Value> {
    server
        .lock()
        .unwrap()
        .reports
        .iter()
        .map(|(_, body)| serde_json::from_slice(body).unwrap())
        .collect()
}

async fn view(app: &App, owner: &Owner) -> Value {
    app.get("/instance/usage-report", &owner.cookie)
        .await
        .expect_status(StatusCode::OK)
        .body
}

async fn choose(app: &App, owner: &Owner, enabled: bool) -> Value {
    app.call(
        axum::http::Method::PATCH,
        "/instance/usage-report",
        Some(json!({ "enabled": enabled })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK)
    .body
}

// The next scheduled release check, which a report goes out after.
async fn next_check(app: &App) {
    app.clock.advance(time::Duration::minutes(6));
    tick(app).await;
}

/// One request to a model today, answered or failed.
async fn requested(app: &App, owner: &Owner, model: &str, answered: bool) {
    let projects = app
        .get(&format!("/orgs/{}/projects", owner.org_id), &owner.cookie)
        .await;
    sqlx::query(
        "INSERT INTO usage_daily (day, org_id, project_id, model_id, provider, requests, errors) \
         VALUES ($1, $2, $3, $4, 'openai', 1, $5)",
    )
    .bind(kaeso_core::clock::Clock::now(&app.clock).date())
    .bind(common::uuid(&owner.org_id))
    .bind(common::uuid(
        projects.body["data"][0]["id"].as_str().unwrap(),
    ))
    .bind(model)
    .bind(i64::from(!answered))
    .execute(&app.state.pg)
    .await
    .unwrap();
}

async fn notice(app: &App, owner: &Owner) -> bool {
    app.get("/auth/session", &owner.cookie).await.body["usage_report_notice"]
        .as_bool()
        .unwrap()
}

#[tokio::test]
async fn nothing_is_sent_until_an_instance_admin_agrees_then_exactly_the_documented_fields_once_a_day()
 {
    let s = TestServices::start().await;
    let (server, url) = release_server().await;
    let app = start(&s, &url, &[]).await;
    let owner = app.setup().await;

    let before = view(&app, &owner).await;
    assert_eq!(before["sending"], false);
    assert_eq!(before["enabled"], false);
    assert_eq!(before["config"], Value::Null);
    assert_eq!(before["stopped_by"], Value::Null);
    assert_eq!(before["next_at"], Value::Null);
    assert_eq!(before["notice"], true);
    assert!(!notice(&app, &owner).await, "nobody is asked during setup");
    requested(&app, &owner, "gpt-5", false).await;
    assert!(
        !notice(&app, &owner).await,
        "nor after a request that failed"
    );
    requested(&app, &owner, "claude-haiku-4-5", true).await;
    assert!(notice(&app, &owner).await, "asked once one went through");
    assert_eq!(
        before["destination"],
        url.replace("/v1/releases.json", "/v1/reports")
    );
    let next = &before["next"];
    let keys: Vec<&str> = next
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(keys.len(), FIELDS.len(), "{next}");
    for f in FIELDS {
        assert!(next.get(f).is_some(), "{f} in {next}");
    }
    assert_eq!(next["schema"], 2);
    assert_eq!(next["version"], RUNNING);
    assert_eq!(next["channel"], "stable");
    assert_eq!(next["deploy"], "other");
    assert_eq!(next["replicas"], "1");
    assert_eq!(next["requests"], "0");
    assert_eq!(before["last"], Value::Null);

    tick(&app).await;
    assert_eq!(server.lock().unwrap().checks, 1);
    assert!(sent(&server).is_empty(), "nothing without consent");
    // Days later, within the test session's lifetime: nothing goes out without an answer.
    for _ in 0..2 {
        app.clock.advance(time::Duration::days(3));
        tick(&app).await;
    }
    assert!(
        sent(&server).is_empty(),
        "nor days later, without an answer"
    );
    assert!(notice(&app, &owner).await, "still asked");

    let agreed = choose(&app, &owner, true).await;
    assert_eq!(agreed["sending"], true);
    assert_eq!(agreed["enabled"], true);
    assert_eq!(agreed["notice"], false);
    assert!(!notice(&app, &owner).await);
    next_check(&app).await;
    let reports = sent(&server);
    assert_eq!(reports.len(), 1);
    let (headers, raw) = server.lock().unwrap().reports[0].clone();
    assert!(raw.len() < 1024);
    assert_eq!(
        headers.get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    assert_eq!(
        headers.get(header::USER_AGENT).unwrap().to_str().unwrap(),
        "kaeso-gateway",
        "the version is in the report, not the request"
    );
    for private in [header::COOKIE, header::AUTHORIZATION, header::REFERER] {
        assert!(headers.get(&private).is_none(), "{private}");
    }
    assert_eq!(
        String::from_utf8(raw).unwrap(),
        format!(
            r#"{{"schema":2,"version":"{RUNNING}","channel":"stable","deploy":"other","arch":"{}","replicas":"1","requests":"0"}}"#,
            kaeso_server::services::usage_report::arch()
        ),
        "the fields in their documented order and nothing else"
    );

    let row = kaeso_store::pg::usage_report::get(&app.state.pg)
        .await
        .unwrap();
    assert_eq!(row.last_report.as_ref(), Some(&reports[0]));
    assert!(row.last_sent_at.is_some());
    assert_eq!(row.last_error, None);

    let midnight = next_midnight(&app);
    app.clock.set(midnight - time::Duration::minutes(1));
    tick(&app).await;
    assert_eq!(sent(&server).len(), 1, "one a UTC day");
    app.clock.set(midnight + time::Duration::hours(23));
    tick(&app).await;
    assert_eq!(
        sent(&server).len(),
        2,
        "the next UTC day's, before its last hour"
    );
    s.cleanup().await;
}

fn next_midnight(app: &App) -> time::OffsetDateTime {
    kaeso_core::clock::Clock::now(&app.clock)
        .to_offset(time::UtcOffset::UTC)
        .date()
        .next_day()
        .unwrap()
        .midnight()
        .assume_utc()
}

#[tokio::test]
async fn the_request_count_is_the_previous_utc_days_as_a_range() {
    let s = TestServices::start().await;
    let (server, url) = release_server().await;
    let app = start(&s, &url, &[]).await;
    settle(&app);
    let owner = app.setup().await;
    let projects = app
        .get(&format!("/orgs/{}/projects", owner.org_id), &owner.cookie)
        .await;
    let project = common::uuid(projects.body["data"][0]["id"].as_str().unwrap());
    let org = common::uuid(&owner.org_id);
    let today = kaeso_core::clock::Clock::now(&app.clock).date();
    let yesterday = today.previous_day().unwrap();
    for (day, model, requests) in [
        (yesterday, "gpt-5", 4_000_i64),
        (yesterday, "claude-haiku-4-5", 321),
        (today, "gpt-5", 900_000),
        (yesterday.previous_day().unwrap(), "gpt-5", 900_000),
    ] {
        sqlx::query(
            "INSERT INTO usage_daily (day, org_id, project_id, model_id, provider, requests) \
             VALUES ($1, $2, $3, $4, 'openai', $5)",
        )
        .bind(day)
        .bind(org)
        .bind(project)
        .bind(model)
        .bind(requests)
        .execute(&app.state.pg)
        .await
        .unwrap();
    }
    let v = view(&app, &owner).await;
    assert_eq!(v["next"]["requests"], "1000-9999", "4,321 yesterday");
    let text = v["next"].to_string();
    assert!(!text.contains("4321") && !text.contains("4000"), "{text}");

    app.call(
        axum::http::Method::PATCH,
        "/instance/usage-report",
        Some(json!({ "enabled": true })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    tick(&app).await;
    assert_eq!(
        sent(&server)[0]["requests"],
        v["next"]["requests"],
        "the preview is what goes out"
    );
    s.cleanup().await;
}

#[tokio::test]
async fn withdrawing_is_as_easy_as_agreeing_and_the_audit_log_keeps_each_answer_with_its_schema() {
    let s = TestServices::start().await;
    let (server, url) = release_server().await;
    let app = start(&s, &url, &[]).await;
    settle(&app);
    let owner = app.setup().await;

    let declined = choose(&app, &owner, false).await;
    assert_eq!(declined["notice"], false, "a no answers the question too");
    assert!(!notice(&app, &owner).await);
    tick(&app).await;
    assert!(sent(&server).is_empty());

    choose(&app, &owner, true).await;
    next_check(&app).await;
    assert_eq!(sent(&server).len(), 1, "agreeing sends at the next check");

    let off = choose(&app, &owner, false).await;
    assert_eq!(off["sending"], false);
    assert_eq!(off["enabled"], false);
    assert_eq!(off["next_at"], Value::Null);
    for _ in 0..3 {
        app.clock.advance(time::Duration::days(2));
        tick(&app).await;
    }
    assert_eq!(sent(&server).len(), 1, "withdrawn sends nothing");
    assert!(
        server.lock().unwrap().checks >= 4,
        "the release check goes on"
    );

    let audit = app
        .get(
            "/instance/audit-log?action=instance.usage_report",
            &owner.cookie,
        )
        .await;
    let events = audit.body["data"].as_array().unwrap();
    assert_eq!(events.len(), 3);
    let newest_first: Vec<(Value, Value)> = events
        .iter()
        .map(|e| (e["before"].clone(), e["after"].clone()))
        .collect();
    assert_eq!(
        newest_first,
        vec![
            (
                json!({ "enabled": true, "schema": 2 }),
                json!({ "enabled": false, "schema": 2 })
            ),
            (
                json!({ "enabled": false, "schema": 2 }),
                json!({ "enabled": true, "schema": 2 })
            ),
            (
                json!({ "enabled": false, "schema": null }),
                json!({ "enabled": false, "schema": 2 })
            ),
        ]
    );
    for e in events {
        assert_eq!(e["actor"]["kind"], "user", "who: {e}");
        assert!(e["at"].is_string(), "when: {e}");
    }

    let unknown = app
        .call(
            axum::http::Method::PATCH,
            "/instance/usage-report",
            Some(json!({ "enabled": true, "host": "kaeso.example.com" })),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(
        unknown.status,
        StatusCode::BAD_REQUEST,
        "{:?}",
        unknown.body
    );
    s.cleanup().await;
}

#[tokio::test]
async fn an_answer_holds_only_for_the_schema_it_was_given_for() {
    let s = TestServices::start().await;
    let (server, url) = release_server().await;
    let app = start(&s, &url, &[]).await;
    let owner = app.setup().await;
    requested(&app, &owner, "gpt-5", true).await;
    for (enabled, what) in [(true, "a yes"), (false, "a no")] {
        sqlx::query("UPDATE usage_report SET enabled = $1, consent_schema = 1")
            .bind(enabled)
            .execute(&app.state.pg)
            .await
            .unwrap();
        let v = view(&app, &owner).await;
        assert_eq!(v["sending"], false, "{what} for schema 1");
        assert_eq!(v["enabled"], false, "{what} for schema 1");
        assert_eq!(v["notice"], true, "{what} for schema 1 asks again");
        assert!(notice(&app, &owner).await, "{what}");
        tick(&app).await;
        assert!(sent(&server).is_empty(), "{what} for schema 1");
    }
    s.cleanup().await;
}

#[tokio::test]
async fn the_configuration_decides_when_it_is_set() {
    let (server, url) = release_server().await;
    for (env, stopped_by) in [
        (("KAESO_USAGE_REPORT", "off"), "config"),
        (("KAESO_USAGE_REPORT", "false"), "config"),
        (("KAESO_UPDATES_CHECK", "false"), "update_checks"),
    ] {
        let s = TestServices::start().await;
        let app = start(&s, &url, &[env]).await;
        let owner = app.setup().await;
        choose(&app, &owner, true).await;
        let v = view(&app, &owner).await;
        assert_eq!(v["sending"], false, "{env:?}");
        assert_eq!(v["stopped_by"], stopped_by, "{env:?}");
        assert_eq!(v["notice"], false, "{env:?}");
        assert_eq!(v["next_at"], Value::Null, "{env:?}");
        assert!(!notice(&app, &owner).await, "{env:?}");
        app.clock.advance(time::Duration::days(8));
        tick(&app).await;
        assert!(sent(&server).is_empty(), "{env:?}");
        s.cleanup().await;
    }

    let s = TestServices::start().await;
    let app = start(&s, &url, &[("KAESO_USAGE_REPORT", "on")]).await;
    let owner = app.setup().await;
    let v = view(&app, &owner).await;
    assert_eq!(v["config"], true);
    assert_eq!(
        v["sending"], true,
        "the operator agreed in the configuration"
    );
    assert_eq!(v["enabled"], false, "no instance admin chose");
    assert_eq!(v["notice"], false, "nobody to ask");
    assert!(!notice(&app, &owner).await);
    tick(&app).await;
    assert!(
        sent(&server).is_empty(),
        "a gateway that just started waits until one it replaced has left the replica count"
    );
    settle(&app);
    tick(&app).await;
    assert_eq!(
        sent(&server).len(),
        1,
        "at the first check 15 minutes after the start, without asking"
    );
    s.cleanup().await;
}

#[tokio::test]
async fn github_takes_no_reports() {
    let s = TestServices::start().await;
    let app = App::start_with(
        &s,
        &[
            (
                "KAESO_UPDATES_RELEASES_URL",
                "https://api.github.com/repos/logicplanes/kaeso/releases",
            ),
            ("KAESO_UPDATES_CHECK", "true"),
            ("KAESO_USAGE_REPORT", "on"),
        ],
    )
    .await;
    let owner = app.setup().await;
    let v = view(&app, &owner).await;
    assert_eq!(v["destination"], Value::Null);
    assert_eq!(v["sending"], false);
    assert_eq!(v["stopped_by"], "release_server");
    assert_eq!(v["notice"], false);
    s.cleanup().await;
}

#[tokio::test]
async fn a_refused_report_waits_a_day_and_a_long_retry_after_is_honoured() {
    let s = TestServices::start().await;
    let (server, url) = release_server().await;
    let app = start(&s, &url, &[]).await;
    settle(&app);
    let owner = app.setup().await;
    server.lock().unwrap().refuse = Some((500, None));
    app.call(
        axum::http::Method::PATCH,
        "/instance/usage-report",
        Some(json!({ "enabled": true })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    tick(&app).await;
    assert_eq!(sent(&server).len(), 1);
    let failed = view(&app, &owner).await;
    assert!(
        failed["last_error"]
            .as_str()
            .unwrap()
            .contains("answered 500"),
        "{failed}"
    );
    assert_eq!(failed["last"], Value::Null);
    let midnight = next_midnight(&app);
    app.clock.set(midnight - time::Duration::minutes(1));
    tick(&app).await;
    assert_eq!(sent(&server).len(), 1, "no retries before the next UTC day");

    server.lock().unwrap().refuse = Some((429, Some("259200")));
    let asked = midnight + time::Duration::hours(23);
    app.clock.set(asked);
    tick(&app).await;
    assert_eq!(sent(&server).len(), 2);
    app.clock.set(asked + time::Duration::days(2));
    tick(&app).await;
    assert_eq!(sent(&server).len(), 2, "the server asked for three days");
    server.lock().unwrap().refuse = None;
    app.clock
        .set(asked + time::Duration::days(3) + time::Duration::minutes(1));
    tick(&app).await;
    assert_eq!(sent(&server).len(), 3);
    let row = kaeso_store::pg::usage_report::get(&app.state.pg)
        .await
        .unwrap();
    assert_eq!(row.last_error, None);
    assert!(row.last_report.is_some());
    s.cleanup().await;
}

#[tokio::test]
async fn an_earlier_report_keeps_no_install_id_and_none_is_sent_or_shown() {
    let s = TestServices::start().await;
    let (server, url) = release_server().await;
    let app = start(&s, &url, &[]).await;
    settle(&app);
    let owner = app.setup().await;
    sqlx::query("UPDATE usage_report SET last_report = $1, last_sent_at = now()")
        .bind(json!({ "schema": 2, "version": RUNNING, "channel": "stable", "deploy": "other", "arch": "x86_64", "replicas": "1", "requests": "0" }))
        .execute(&app.state.pg)
        .await
        .unwrap();
    let v = view(&app, &owner).await;
    assert!(v["last"].is_object());
    let text = v.to_string();
    assert!(!text.contains("install_id"), "{text}");
    let columns: Vec<String> = sqlx::query_scalar(
        "SELECT column_name::text FROM information_schema.columns WHERE table_name = 'usage_report'",
    )
    .fetch_all(&app.state.pg)
    .await
    .unwrap();
    assert!(
        !columns.iter().any(|c| c.contains("install")),
        "{columns:?}"
    );
    app.post(
        "/instance/usage-report/install-id",
        json!({}),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::NOT_FOUND);
    app.call(
        axum::http::Method::PATCH,
        "/instance/usage-report",
        Some(json!({ "enabled": true })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    tick(&app).await;
    let raw = server.lock().unwrap().reports[0].1.clone();
    assert!(!String::from_utf8(raw).unwrap().contains("install"));
    s.cleanup().await;
}

#[tokio::test]
async fn only_instance_admins_in_a_console_session_change_it() {
    let s = TestServices::start().await;
    let (_server, url) = release_server().await;
    let app = start(&s, &url, &[]).await;
    let owner = app.setup().await;
    let anonymous = app
        .call(
            axum::http::Method::PATCH,
            "/instance/usage-report",
            Some(json!({ "enabled": true })),
            None,
        )
        .await;
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
    let still = view(&app, &owner).await;
    assert_eq!(still["enabled"], false);
    assert_eq!(still["notice"], true);
    s.cleanup().await;
}

// A restart to turn the report on, or an update, replaces the gateway. The one it replaced may stop
// without taking itself out of the count (killed, crashed): its last beat stays for 15 minutes.
#[tokio::test]
async fn a_gateway_that_replaced_another_counts_only_itself() {
    let s = TestServices::start().await;
    let (server, url) = release_server().await;
    let env = env(&url, &[("KAESO_USAGE_REPORT", "on")]);
    let old = App::start_with(&s, &env).await;
    usage_report::beat(&old.state).await;
    old.clock.advance(time::Duration::minutes(5));
    let new = old.second_instance_with(&s, &env).await;
    usage_report::beat(&new.state).await;
    let owner = new.setup().await;
    assert_eq!(
        view(&new, &owner).await["next"]["replicas"],
        "1",
        "the preview leaves out the gateway this one replaced"
    );

    tick(&new).await;
    next_check(&new).await;
    assert!(
        sent(&server).is_empty(),
        "nothing before the replaced gateway's last beat is out of the count"
    );
    new.clock
        .advance(REPLICA_WINDOW - time::Duration::minutes(6));
    tick(&new).await;
    let reports = sent(&server);
    assert_eq!(
        reports.len(),
        1,
        "at the first check 15 minutes after the start"
    );
    assert_eq!(reports[0]["replicas"], "1");
    assert_eq!(view(&new, &owner).await["last"], reports[0]);
    s.cleanup().await;
}

#[tokio::test]
async fn replicas_that_keep_running_count_and_one_that_ran_longer_sends_meanwhile() {
    let s = TestServices::start().await;
    let (server, url) = release_server().await;
    let env = env(&url, &[("KAESO_USAGE_REPORT", "on")]);
    let first = App::start_with(&s, &env).await;
    usage_report::beat(&first.state).await;
    settle(&first);
    let second = first.second_instance_with(&s, &env).await;
    usage_report::beat(&second.state).await;
    let owner = second.setup().await;
    first.clock.advance(time::Duration::minutes(1));
    usage_report::beat(&first.state).await;
    assert_eq!(
        view(&second, &owner).await["next"]["replicas"],
        "2-3",
        "a replica that beat since this one started runs"
    );

    tick(&second).await;
    assert!(sent(&server).is_empty(), "the new replica waits");
    next_check(&first).await;
    let reports = sent(&server);
    assert_eq!(reports.len(), 1, "the replica that ran longer sends");
    assert_eq!(reports[0]["replicas"], "2-3");
    s.cleanup().await;
}

#[tokio::test]
async fn a_gateway_that_stops_leaves_the_replica_count_at_once() {
    let s = TestServices::start().await;
    let state = kaeso_server::serve::prepare_with(
        common::config(
            &s,
            &[
                ("KAESO_LISTEN", "127.0.0.1:0"),
                ("KAESO_METRICS_LISTEN", "127.0.0.1:0"),
            ],
        ),
        kaeso_server::serve::Overrides::default(),
    )
    .await
    .unwrap();
    let replica = state.running.replica();
    let counted = move |pg: sqlx::PgPool| async move {
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM gateway_replicas WHERE replica = $1")
            .bind(replica)
            .fetch_one(&pg)
            .await
            .unwrap()
    };
    let pg = s.pg.clone();
    let stop_once_counted = async move {
        common::eventually("the gateway's first beat", || {
            let pg = pg.clone();
            async move { counted(pg).await == 1 }
        })
        .await;
    };
    let metrics = metrics_exporter_prometheus::PrometheusBuilder::new()
        .build_recorder()
        .handle();
    kaeso_server::serve::run(state, metrics, stop_once_counted)
        .await
        .unwrap();
    assert_eq!(
        counted(s.pg.clone()).await,
        0,
        "a gateway that stopped is out of the count"
    );
    s.cleanup().await;
}
