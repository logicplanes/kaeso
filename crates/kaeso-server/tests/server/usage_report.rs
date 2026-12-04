#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use crate::common;

use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use common::{App, Owner};
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};

const RUNNING: &str = env!("CARGO_PKG_VERSION");
const FIELDS: [&str; 8] = [
    "schema",
    "install_id",
    "version",
    "channel",
    "deploy",
    "arch",
    "replicas",
    "requests",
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

async fn start(s: &TestServices, url: &str, extra: &[(&str, &str)]) -> App {
    let mut env = vec![
        ("KAESO_UPDATES_RELEASES_URL", url),
        ("KAESO_UPDATES_CHECK", "true"),
        ("KAESO_USAGE_REPORT", "on"),
    ];
    env.extend_from_slice(extra);
    App::start_with(s, &env).await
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

async fn notice(app: &App, owner: &Owner) -> bool {
    app.get("/auth/session", &owner.cookie).await.body["usage_report_notice"]
        .as_bool()
        .unwrap()
}

#[tokio::test]
async fn the_report_goes_once_a_day_after_a_week_with_exactly_the_documented_fields() {
    let s = TestServices::start().await;
    let (server, url) = release_server().await;
    let app = start(&s, &url, &[]).await;
    let owner = app.setup().await;

    let before = view(&app, &owner).await;
    assert_eq!(before["sending"], true);
    assert_eq!(before["enabled"], true);
    assert_eq!(before["stopped_by"], Value::Null);
    assert_eq!(before["notice"], true);
    assert!(notice(&app, &owner).await);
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
    assert_eq!(next["schema"], 1);
    assert_eq!(next["version"], RUNNING);
    assert_eq!(next["channel"], "stable");
    assert_eq!(next["deploy"], "other");
    assert_eq!(next["replicas"], "1");
    assert_eq!(next["requests"], "0");
    let id = next["install_id"].as_str().unwrap().to_owned();
    assert_eq!(id.len(), 32);
    assert_eq!(before["last"], Value::Null);

    tick(&app).await;
    assert_eq!(server.lock().unwrap().checks, 1);
    assert!(sent(&server).is_empty(), "nothing in the first week");

    app.clock.advance(time::Duration::days(6));
    tick(&app).await;
    assert!(sent(&server).is_empty(), "nothing in the first week");

    app.clock
        .advance(time::Duration::days(1) + time::Duration::minutes(1));
    tick(&app).await;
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
        format!("kaeso-gateway/{RUNNING}")
    );
    for private in [header::COOKIE, header::AUTHORIZATION, header::REFERER] {
        assert!(headers.get(&private).is_none(), "{private}");
    }
    assert_eq!(
        String::from_utf8(raw).unwrap(),
        format!(
            r#"{{"schema":1,"install_id":"{id}","version":"{RUNNING}","channel":"stable","deploy":"other","arch":"{}","replicas":"1","requests":"0"}}"#,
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

    for _ in 0..4 {
        app.clock.advance(time::Duration::hours(5));
        tick(&app).await;
    }
    assert_eq!(sent(&server).len(), 1, "at most one a day");
    app.clock.advance(time::Duration::hours(6));
    tick(&app).await;
    assert_eq!(sent(&server).len(), 2, "the next day's");
    s.cleanup().await;
}

#[tokio::test]
async fn the_request_count_is_the_previous_utc_days_as_a_range() {
    let s = TestServices::start().await;
    let (server, url) = release_server().await;
    let app = start(&s, &url, &[]).await;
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
async fn keeping_it_on_in_the_notice_starts_it_at_once_and_turning_it_off_stops_it() {
    let s = TestServices::start().await;
    let (server, url) = release_server().await;
    let app = start(&s, &url, &[]).await;
    let owner = app.setup().await;

    let kept = app
        .call(
            axum::http::Method::PATCH,
            "/instance/usage-report",
            Some(json!({ "enabled": true })),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(kept.body["notice"], false);
    assert!(!notice(&app, &owner).await);
    tick(&app).await;
    assert_eq!(sent(&server).len(), 1, "an answered notice skips the week");

    let off = app
        .call(
            axum::http::Method::PATCH,
            "/instance/usage-report",
            Some(json!({ "enabled": false })),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(off.body["sending"], false);
    assert_eq!(off.body["enabled"], false);
    assert_eq!(off.body["next_at"], Value::Null);
    for _ in 0..3 {
        app.clock.advance(time::Duration::days(2));
        tick(&app).await;
    }
    assert_eq!(sent(&server).len(), 1, "off sends nothing");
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
    assert_eq!(events.len(), 2);
    assert_eq!(events[0]["before"], json!({ "enabled": true }));
    assert_eq!(events[0]["after"], json!({ "enabled": false }));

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
async fn the_configuration_turns_it_off_whatever_the_switch_says() {
    let (server, url) = release_server().await;
    for (env, stopped_by) in [
        (("KAESO_USAGE_REPORT", "off"), "config"),
        (("KAESO_USAGE_REPORT", "false"), "config"),
        (("KAESO_UPDATES_CHECK", "false"), "update_checks"),
    ] {
        let s = TestServices::start().await;
        let app = start(&s, &url, &[env]).await;
        let owner = app.setup().await;
        let v = view(&app, &owner).await;
        assert_eq!(v["sending"], false, "{env:?}");
        assert_eq!(v["enabled"], true, "{env:?}");
        assert_eq!(v["stopped_by"], stopped_by, "{env:?}");
        assert_eq!(v["notice"], false, "{env:?}");
        assert_eq!(v["next_at"], Value::Null, "{env:?}");
        assert!(!notice(&app, &owner).await, "{env:?}");
        app.clock.advance(time::Duration::days(8));
        tick(&app).await;
        assert!(sent(&server).is_empty(), "{env:?}");
        s.cleanup().await;
    }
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
    for _ in 0..4 {
        app.clock.advance(time::Duration::hours(5));
        tick(&app).await;
    }
    assert_eq!(sent(&server).len(), 1, "no retries before the next day");

    server.lock().unwrap().refuse = Some((429, Some("259200")));
    app.clock.advance(time::Duration::hours(6));
    tick(&app).await;
    assert_eq!(sent(&server).len(), 2);
    app.clock.advance(time::Duration::days(2));
    tick(&app).await;
    assert_eq!(sent(&server).len(), 2, "the server asked for three days");
    server.lock().unwrap().refuse = None;
    app.clock
        .advance(time::Duration::days(1) + time::Duration::minutes(1));
    tick(&app).await;
    assert_eq!(sent(&server).len(), 3);
    let ok = view(&app, &owner).await;
    assert_eq!(ok["last_error"], Value::Null);
    assert!(ok["last"].is_object());
    s.cleanup().await;
}

#[tokio::test]
async fn a_new_install_id_is_random_and_the_audit_log_never_holds_it() {
    let s = TestServices::start().await;
    let (_server, url) = release_server().await;
    let app = start(&s, &url, &[]).await;
    let owner = app.setup().await;
    let before = view(&app, &owner).await["next"]["install_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let after = app
        .post(
            "/instance/usage-report/install-id",
            json!({}),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    let id = after.body["next"]["install_id"].as_str().unwrap();
    assert_ne!(id, before);
    assert_eq!(id.len(), 32);
    let audit = app
        .get(
            "/instance/audit-log?action=instance.usage_report_id",
            &owner.cookie,
        )
        .await;
    let text = audit.body.to_string();
    assert_eq!(audit.body["data"].as_array().unwrap().len(), 1);
    assert!(!text.contains(id) && !text.contains(&before), "{text}");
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
            Some(json!({ "enabled": false })),
            None,
        )
        .await;
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
    let still = view(&app, &owner).await;
    assert_eq!(still["enabled"], true);
    s.cleanup().await;
}
