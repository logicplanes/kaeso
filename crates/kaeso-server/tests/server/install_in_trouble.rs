#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use crate::common;

use axum::Router;
use axum::http::StatusCode;
use common::App;
use common::v1::{call, messages};
use kaeso_core::clock::Clock;
use kaeso_testkit::services::TestServices;
use reqwest::header::{DATE, HeaderMap};
use serde_json::{Value, json};
use time::format_description::well_known::Rfc2822;

async fn listed(app: &App, cookie: &str, problem: &str) -> Vec<Value> {
    let r = app.get("/instance/system", cookie).await;
    r.body["settings_to_check"]
        .as_array()
        .unwrap_or_else(|| panic!("{:?}", r.body))
        .iter()
        // The tests share what the gateway knows of PostgreSQL's disk.
        .filter(|p| p["problem"] == problem)
        .cloned()
        .collect()
}

fn named(problem: &str, setting: &str) -> Value {
    json!({ "problem": problem, "setting": setting, "found": null, "limit": null })
}

// Another server answers with a time that makes this one `minutes` fast.
fn fast_by(app: &App, minutes: i64) {
    let now = app.clock.now();
    let theirs = (now - time::Duration::minutes(minutes))
        .format(&Rfc2822)
        .unwrap();
    let headers = HeaderMap::from_iter([(DATE, theirs.parse().unwrap())]);
    app.state
        .server_clock
        .heard("kpmr.example.com", now, &headers);
}

async fn clickhouse_that_says(status: StatusCode, message: &'static str) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let router = Router::new().fallback(move || async move { (status, message) });
    tokio::spawn(async move { axum::serve(listener, router).await });
    url
}

#[tokio::test]
async fn a_wrong_clock_is_named_on_the_system_page_and_to_who_enters_a_code() {
    const WRONG: &str =
        "That code isn't valid; this server's clock is wrong, so ask your admin to set it.";
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let clock = "clock_wrong";
    assert_eq!(
        listed(&app, &owner.cookie, clock).await,
        Vec::<Value>::new()
    );

    let begin = app.post("/me/totp", json!({}), Some(&owner.cookie)).await;
    let secret = begin.body["secret"].as_str().unwrap().to_owned();
    let confirm = |code: String| {
        app.post(
            "/me/totp/confirm",
            json!({ "code": code }),
            Some(&owner.cookie),
        )
    };
    let r = confirm("000000".into()).await;
    assert_eq!(
        r.body["error"]["message"],
        "That code isn't valid; check your device's clock and try the next one."
    );

    fast_by(&app, 10);
    let found = listed(&app, &owner.cookie, clock).await;
    // A real second may pass on the way.
    let seconds = found[0]["found"].as_str().unwrap().parse::<i64>().unwrap();
    assert!((590..=600).contains(&seconds), "{found:?}");
    assert_eq!(
        confirm("000000".into()).await.body["error"]["message"],
        WRONG
    );
    let on = confirm(common::totp_code(&secret, &app)).await;
    let cookie = on.expect_status(StatusCode::OK).cookie().unwrap();

    let wrong = json!({ "code": "000000" });
    let r = app
        .post("/me/recovery-codes", wrong.clone(), Some(&cookie))
        .await;
    assert_eq!(r.body["error"]["message"], WRONG, "{:?}", r.body);
    let recovery = json!({ "recovery_code": "aaaa-bbbb-cccc-dddd" });
    let r = app
        .post("/me/recovery-codes", recovery, Some(&cookie))
        .await;
    assert_eq!(
        r.body["error"]["message"], "That code isn't valid or was already used.",
        "a recovery code needs no clock"
    );

    fast_by(&app, 0);
    assert_eq!(listed(&app, &cookie, clock).await, Vec::<Value>::new());
    let r = app.post("/me/recovery-codes", wrong, Some(&cookie)).await;
    assert_eq!(
        r.body["error"]["message"],
        "That code isn't valid or was already used."
    );
    s.cleanup().await;
}

#[tokio::test]
async fn a_full_disk_of_postgresql_is_named_in_the_answer_and_on_the_system_page() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    sqlx::raw_sql(
        "CREATE FUNCTION no_room() RETURNS trigger LANGUAGE plpgsql AS \
         $$ BEGIN RAISE EXCEPTION 'could not extend file: No space left on device' \
         USING ERRCODE = 'disk_full'; END $$; \
         CREATE TRIGGER no_room BEFORE INSERT ON projects \
         FOR EACH ROW EXECUTE FUNCTION no_room();",
    )
    .execute(&app.state.pg)
    .await
    .unwrap();
    let r = app
        .post(
            &format!("/orgs/{}/projects", owner.org_id),
            json!({ "name": "Second" }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        r.body["error"]["message"],
        "Kaeso's database has no room left on its disk; ask your admin to make room."
    );
    assert_eq!(
        listed(&app, &owner.cookie, "postgres_disk_full").await,
        [named("postgres_disk_full", "KAESO_POSTGRES_URL")]
    );
    s.cleanup().await;
}

#[tokio::test]
async fn a_password_clickhouse_refuses_is_named_on_the_system_page_alone() {
    let url = clickhouse_that_says(
        StatusCode::FORBIDDEN,
        "Code: 516. DB::Exception: kaeso: Authentication failed: password is incorrect, or there is no user with such name. (AUTHENTICATION_FAILED)",
    )
    .await;
    let s = TestServices::start().await;
    let app = App::start_with(&s, &[("KAESO_CLICKHOUSE_URL", &url)]).await;
    let owner = app.setup().await;
    assert_eq!(
        listed(&app, &owner.cookie, "clickhouse_password_refused").await,
        [named("clickhouse_password_refused", "KAESO_CLICKHOUSE_URL")]
    );
    let public = serde_json::to_value(kaeso_server::health::check(&app.state).await).unwrap();
    assert_eq!(
        public,
        json!({ "status": "degraded", "postgres": "ok", "valkey": "ok", "clickhouse": "down" })
    );
    s.cleanup().await;
}

#[tokio::test]
async fn a_full_disk_of_clickhouse_is_named_once_request_logs_do_not_fit() {
    let url = clickhouse_that_says(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Code: 243. DB::Exception: Cannot reserve 1.00 MiB, not enough space. (NOT_ENOUGH_SPACE)",
    )
    .await;
    let env = common::v1::env(None, Some(&[("KAESO_CLICKHOUSE_URL", &url)])).await;
    let cookie = &env.owner.cookie;
    let full = "clickhouse_disk_full";
    assert_eq!(listed(&env.app, cookie, full).await, Vec::<Value>::new());

    let sent = messages("claude-haiku-4-5", "Hello");
    let r = call(&env, "/v1/messages", Some(&env.key), true, Some(sent)).await;
    assert_eq!(r.status, StatusCode::OK);
    env.app.state.in_flight.settled().await;
    kaeso_server::services::logs::flush_once(&env.app.state)
        .await
        .unwrap_err();
    assert_eq!(
        listed(&env.app, cookie, full).await,
        [named(full, "KAESO_CLICKHOUSE_URL")]
    );
}
