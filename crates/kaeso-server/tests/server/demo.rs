#![allow(clippy::unwrap_used)]

use crate::common;

use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Method, Request, StatusCode, header};
use common::App;
use kaeso_testkit::mock_provider::MockProvider;
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};

const READ_ONLY: &str = "This demo is read-only; install Kaeso to change it.";
const NO_PROVIDERS: &str = "This demo calls no providers; install Kaeso to connect your own.";
const DEMO_USER: (&str, &str) = ("KAESO_AUTH_DEMO_USER", "owner@example.com");
const LOOPBACK: (&str, &str) = (
    "KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS",
    "127.0.0.0/8,::1/128",
);

async fn demo() -> (TestServices, App, common::Owner, App) {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let demo = App::start_with(&s, &[DEMO_USER]).await;
    (s, app, owner, demo)
}

async fn visit(demo: &App) -> String {
    let r = demo
        .post("/auth/demo", json!({}), None)
        .await
        .expect_status(StatusCode::OK);
    r.cookie().unwrap()
}

fn is_refused(r: &common::Resp) -> bool {
    r.status == StatusCode::FORBIDDEN
        && r.body.pointer("/error/message").and_then(Value::as_str) == Some(READ_ONLY)
}

// Every row of every table, by table, and every key of this install in Valkey with its value.
async fn stored(s: &TestServices) -> BTreeMap<String, String> {
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT quote_ident(table_name) FROM information_schema.tables \
         WHERE table_schema = 'public' AND table_type = 'BASE TABLE'",
    )
    .fetch_all(&s.pg)
    .await
    .unwrap();
    assert!(tables.len() > 50, "only {} tables", tables.len());
    let mut all = BTreeMap::new();
    for table in tables {
        let rows: String = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT COALESCE(string_agg(t::text, E'\\n' ORDER BY t::text), '') FROM {table} t"
        )))
        .fetch_one(&s.pg)
        .await
        .unwrap();
        all.insert(table, rows);
    }
    let mut conn = s.valkey.conn();
    let keys: Vec<String> = redis::cmd("KEYS")
        .arg(format!("{}*", s.valkey_prefix))
        .query_async(&mut conn)
        .await
        .unwrap();
    for key in keys {
        let value: Option<Vec<u8>> = redis::cmd("DUMP")
            .arg(&key)
            .query_async(&mut conn)
            .await
            .unwrap();
        all.insert(key, format!("{value:?}"));
    }
    all
}

async fn visit_from(demo: &App, peer: [u8; 4], browser: &str) -> String {
    let r = demo
        .raw(
            Request::post("/platform/v1/auth/demo")
                .header(header::ORIGIN, common::ORIGIN)
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::USER_AGENT, browser)
                .extension(ConnectInfo(SocketAddr::from((peer, 40000))))
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .expect_status(StatusCode::OK);
    r.cookie().unwrap()
}

#[tokio::test]
async fn a_visitor_signs_in_as_the_demo_user_with_one_request() {
    let (_s, app, owner, demo) = demo().await;
    let methods = demo.call(Method::GET, "/auth/methods", None, None).await;
    assert_eq!(methods.body["demo"], json!(true), "{:?}", methods.body);
    assert_eq!(
        methods.body["app_handoff"],
        json!(false),
        "the app signs in to a demo by itself"
    );
    let elsewhere = app.call(Method::GET, "/auth/methods", None, None).await;
    assert_eq!(elsewhere.body["demo"], json!(false));
    assert_eq!(elsewhere.body["app_handoff"], json!(true));
    let session_elsewhere = app.get("/auth/session", &owner.cookie).await;
    assert_eq!(session_elsewhere.body["demo"], json!(false));

    let cookie = visit(&demo).await;
    let session = demo
        .get("/auth/session", &cookie)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(
        session.body["user"]["email"],
        json!("owner@example.com"),
        "{:?}",
        session.body
    );
    assert_eq!(session.body["demo"], json!(true));
    let org = session.body["memberships"][0]["org_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let projects = demo
        .get(&format!("/orgs/{org}/projects"), &cookie)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(projects.body["data"][0]["name"], json!("Checkout"));
}

#[tokio::test]
async fn the_demo_refuses_every_change_but_signing_out() {
    let (_s, _app, owner, demo) = demo().await;
    let cookie = visit(&demo).await;
    let refused = |r: common::Resp| {
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
        assert_eq!(
            r.body.pointer("/error/message").and_then(Value::as_str),
            Some(READ_ONLY)
        );
    };
    refused(
        demo.post(
            &format!("/orgs/{}/projects", owner.org_id),
            json!({ "name": "Search" }),
            Some(&cookie),
        )
        .await,
    );
    refused(
        demo.call(
            Method::PATCH,
            "/me",
            Some(json!({ "name": "Visitor" })),
            Some(&cookie),
        )
        .await,
    );
    refused(
        demo.post(
            "/auth/password",
            json!({ "email": "owner@example.com", "password": common::PASSWORD }),
            None,
        )
        .await,
    );
    let still = demo
        .get(&format!("/orgs/{}/projects", owner.org_id), &cookie)
        .await;
    assert_eq!(
        still.body["data"].as_array().unwrap().len(),
        1,
        "nothing was created"
    );

    demo.post("/auth/logout", json!({}), Some(&cookie))
        .await
        .expect_status(StatusCode::NO_CONTENT);
    demo.get("/auth/session", &cookie)
        .await
        .expect_status(StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn the_demo_says_what_a_limit_would_have_used_and_stores_nothing() {
    let (s, app, owner, demo) = demo().await;
    let project = common::first_project(&app, &owner).await;
    let cookie = visit(&demo).await;
    let of_org = format!("/orgs/{}/limits", owner.org_id);
    let of_project = format!("/orgs/{}/projects/{project}/limits", owner.org_id);
    for path in [&of_org, &of_project] {
        demo.get(path, &cookie).await.expect_status(StatusCode::OK);
    }
    let before = stored(&s).await;
    for (path, level) in [(&of_org, None), (&of_project, Some("project"))] {
        for (kind, period, amount) in [
            ("spend_budget", "month", "200"),
            ("spend_budget", "total", "200"),
            ("token_budget", "day", "5000"),
            ("request_budget", "week", "100"),
            ("request_rate", "minute", "60"),
        ] {
            let mut limit = json!({ "kind": kind, "period": period, "amount": amount });
            if let Some(level) = level {
                limit["level"] = json!(level);
            }
            let shown = demo
                .post(&format!("{path}/preview"), limit.clone(), Some(&cookie))
                .await
                .expect_status(StatusCode::OK);
            assert_eq!(shown.body["amount"], json!(amount), "{:?}", shown.body);
            let added = demo.post(path, limit, Some(&cookie)).await;
            assert!(
                is_refused(&added),
                "{path} {kind}: {} {:?}",
                added.status,
                added.body
            );
        }
        demo.post(&format!("{path}/preview"), json!({}), Some(&cookie))
            .await
            .expect_status(StatusCode::BAD_REQUEST);
    }
    let after = stored(&s).await;
    for (what, was) in &before {
        assert_eq!(after.get(what), Some(was), "{what} changed");
    }
    assert_eq!(before.len(), after.len(), "a key was added in Valkey");
    demo.post(
        &format!("{of_org}/preview"),
        json!({ "kind": "request_rate", "period": "minute", "amount": "60" }),
        None,
    )
    .await
    .expect_status(StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn the_demo_shows_what_a_shared_page_would_and_makes_no_link() {
    let (s, app, owner, demo) = demo().await;
    let project = common::first_project(&app, &owner).await;
    let links = format!("/orgs/{}/shared-links", owner.org_id);
    let made = app
        .post(
            &links,
            json!({ "kind": "analytics", "expires_in_days": 7 }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let link = made.body["link"]["id"].as_str().unwrap().to_owned();
    app.state.in_flight.settled().await;
    let cookie = visit(&demo).await;
    demo.get(&links, &cookie)
        .await
        .expect_status(StatusCode::OK);

    let before = stored(&s).await;
    for kind in [
        json!({ "kind": "analytics" }),
        json!({ "kind": "analytics", "project": project, "days": 400, "show_costs": true }),
        json!({ "kind": "budget", "project": project }),
        json!({ "kind": "project_card", "project": project }),
        json!({ "kind": "member", "member": owner.user_id }),
    ] {
        let mut asked = kind.clone();
        asked["expires_in_days"] = json!(7);
        let shown = demo
            .post(&format!("{links}/preview"), asked.clone(), Some(&cookie))
            .await
            .expect_status(StatusCode::OK);
        assert_eq!(shown.body["kind"], kind["kind"], "{:?}", shown.body);
        assert!(!shown.body.to_string().contains('@'), "{:?}", shown.body);
        assert!(is_refused(&demo.post(&links, asked, Some(&cookie)).await));
    }
    demo.get(&format!("{links}/{link}/preview"), &cookie)
        .await
        .expect_status(StatusCode::OK);
    for action in ["copy", "renew"] {
        let r = demo
            .post(
                &format!("{links}/{link}/{action}"),
                json!({}),
                Some(&cookie),
            )
            .await;
        assert!(is_refused(&r), "{action}: {} {:?}", r.status, r.body);
    }
    demo.post(&format!("{links}/preview"), json!({}), Some(&cookie))
        .await
        .expect_status(StatusCode::BAD_REQUEST);
    demo.state.in_flight.settled().await;
    let after = stored(&s).await;
    for (what, was) in &before {
        assert_eq!(after.get(what), Some(was), "{what} changed");
    }
    assert_eq!(before.len(), after.len(), "a key was added in Valkey");
    demo.post(
        &format!("{links}/preview"),
        json!({ "kind": "analytics" }),
        None,
    )
    .await
    .expect_status(StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn the_demo_refuses_every_route_it_does_not_name() {
    let (_s, app, owner, demo) = demo().await;
    let project = common::first_project(&app, &owner).await;
    let cookie = visit(&demo).await;
    let doc = serde_json::to_value(kaeso_server::platform::openapi()).unwrap();
    let mut open = BTreeSet::new();
    let mut refused = 0;
    for (route, item) in doc["paths"].as_object().unwrap() {
        let path = route
            .strip_prefix("/platform/v1")
            .unwrap()
            .replace("{org}", &owner.org_id)
            .replace("{project}", &project);
        for method in [Method::POST, Method::PUT, Method::PATCH, Method::DELETE] {
            let declared = item.get(method.as_str().to_lowercase()).is_some();
            // Signing out would end the visit the other routes are asked with.
            let session = (!path.ends_with("/logout")).then_some(cookie.as_str());
            let r = demo
                .call(method.clone(), &path, Some(json!({})), session)
                .await;
            if is_refused(&r) {
                refused += usize::from(declared);
            } else {
                open.insert(format!("{method} {route}"));
            }
        }
    }
    let named = [
        "POST /platform/v1/auth/demo",
        "POST /platform/v1/auth/logout",
        "POST /platform/v1/auth/methods",
        "POST /platform/v1/me/whats-new/seen",
        "POST /platform/v1/orgs/{org}/limits/preview",
        "POST /platform/v1/orgs/{org}/projects/{project}/limits/preview",
        "POST /platform/v1/orgs/{org}/shared-links/preview",
    ];
    assert_eq!(open, named.map(str::to_owned).into());
    assert!(refused > 200, "only {refused} changes were tried");
}

#[tokio::test]
async fn the_demo_opens_a_route_and_not_what_its_address_ends_with() {
    let (_s, app, owner, demo) = demo().await;
    let project = common::first_project(&app, &owner).await;
    let cookie = visit(&demo).await;
    let org = &owner.org_id;
    for path in [
        format!("/orgs/{org}/anything/limits/preview"),
        format!("/orgs/{org}/limits/preview/"),
        format!("/orgs/{org}//limits/preview"),
        format!("/orgs/{org}/limits/preview/more"),
        format!("/orgs/{org}/limits%2Fpreview"),
        format!("/orgs/{org}%2Flimits/preview"),
        format!("/orgs/{org}%2Fprojects/limits/preview"),
        format!("/orgs/{org}%2Fprojects%2F{project}/limits/preview"),
        format!("/orgs/{org}/projects/{project}%2F..%2F{project}/limits/preview"),
        format!("/orgs/{org}/projects/{project}/keys/limits/preview"),
        format!("/orgs/{org}/limit%73/preview"),
        "/limits/preview".to_owned(),
        "/platform/v1/auth/demo".to_owned(),
    ] {
        let r = demo
            .post(
                &path,
                json!({ "kind": "request_rate", "period": "minute", "amount": "60" }),
                Some(&cookie),
            )
            .await;
        assert!(is_refused(&r), "{path}: {} {:?}", r.status, r.body);
    }
}

#[tokio::test]
async fn the_demo_has_no_model_api_and_an_install_without_one_has_no_demo_sign_in() {
    let (_s, app, _owner, demo) = demo().await;
    let models = demo
        .raw(
            Request::builder()
                .method(Method::GET)
                .uri("/v1/models")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(models.status, StatusCode::NOT_FOUND);
    let r = app.post("/auth/demo", json!({}), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{:?}", r.body);
    assert!(r.cookie().is_none());
}

#[tokio::test]
async fn each_visitor_sees_only_their_own_session() {
    let (_s, app, owner, demo) = demo().await;
    let visitors = [
        ("203.0.113.7", "Firefox/144.0"),
        ("198.51.100.23", "Safari/26.1"),
    ];
    let first = visit_from(&demo, [203, 0, 113, 7], visitors[0].1).await;
    let second = visit_from(&demo, [198, 51, 100, 23], visitors[1].1).await;

    for (cookie, (ip, browser)) in [first, second].iter().zip(visitors) {
        for path in ["/me/sessions", "/auth/sessions"] {
            let listed = demo.get(path, cookie).await.expect_status(StatusCode::OK);
            let data = listed.body["data"].as_array().unwrap();
            assert_eq!(data.len(), 1, "{path} lists one session: {:?}", listed.body);
            assert_eq!(data[0]["current"], json!(true), "{path}");
            assert_eq!(data[0]["ip"], json!(ip), "{path}");
            assert_eq!(data[0]["user_agent"], json!(browser), "{path}");
        }
    }

    let elsewhere = app
        .get("/auth/sessions", &owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    let ips: Vec<&Value> = elsewhere.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| &s["ip"])
        .collect();
    for (ip, _) in visitors {
        assert!(
            ips.contains(&&json!(ip)),
            "an install without a demo lists every session: {ips:?}"
        );
    }
}

#[tokio::test]
async fn the_demo_asks_no_provider_which_models_it_lists() {
    let s = TestServices::start().await;
    let app = App::start_with(&s, &[LOOPBACK]).await;
    let owner = app.setup().await;
    let demo = App::start_with(&s, &[LOOPBACK, DEMO_USER]).await;
    let mock = MockProvider::start().await;
    app.post(
        &format!("/orgs/{}/custom-providers", owner.org_id),
        json!({ "id": "lab", "name": "Lab", "base_url": mock.base_url, "auth": "bearer", "generation": "openai_chat" }),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::CREATED);
    app.post(
        &format!("/orgs/{}/credentials", owner.org_id),
        json!({ "provider": "lab", "name": "lab", "secret": "lab-test-key-0000000001" }),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::CREATED);
    let project = common::first_project(&app, &owner).await;
    let offered = format!(
        "/orgs/{}/projects/{project}/models/offered?provider=lab",
        owner.org_id
    );
    app.get(&offered, &owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(mock.received().len(), 1, "an install without a demo asks");
    mock.clear();

    let cookie = visit(&demo).await;
    let r = demo.get(&offered, &cookie).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    assert_eq!(
        r.body.pointer("/error/message").and_then(Value::as_str),
        Some(NO_PROVIDERS)
    );
    assert!(mock.received().is_empty(), "the demo called the provider");
}
