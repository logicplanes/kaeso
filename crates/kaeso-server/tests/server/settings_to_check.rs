#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use crate::common;

use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode, header};
use common::App;
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};

async fn listed(app: &App, cookie: &str) -> Vec<Value> {
    let r = app.get("/instance/system", cookie).await;
    r.body["settings_to_check"]
        .as_array()
        .unwrap_or_else(|| panic!("{:?}", r.body))
        .iter()
        // The development stack's PostgreSQL takes what its own settings say.
        .filter(|s| s["problem"] != "too_few_postgres_connections")
        // Another test of this process may have filled it.
        .filter(|s| s["problem"] != "postgres_disk_full")
        .cloned()
        .collect()
}

// Asking for a sign-in link reads the caller's address for its throttle.
async fn request_through(app: &App, peer: [u8; 4], forwarded: Option<&str>) {
    let mut request = Request::post("/platform/v1/auth/magic-link")
        .header(header::ORIGIN, common::ORIGIN)
        .header(header::CONTENT_TYPE, "application/json")
        .extension(ConnectInfo(SocketAddr::from((peer, 40_000))));
    if let Some(forwarded) = forwarded {
        request = request.header("x-forwarded-for", forwarded);
    }
    let body = json!({ "email": "nobody@example.com" }).to_string();
    app.raw(request.body(Body::from(body)).unwrap())
        .await
        .expect_status(StatusCode::OK);
}

#[tokio::test]
async fn a_proxy_that_is_not_trusted_shows_on_the_system_page_once_it_forwards_a_request() {
    let s = TestServices::start().await;
    let app = App::start_with(&s, &[("KAESO_TRUSTED_PROXIES", "10.0.0.0/8")]).await;
    let owner = app.setup().await;
    assert_eq!(listed(&app, &owner.cookie).await, Vec::<Value>::new());

    request_through(&app, [10, 0, 0, 2], Some("203.0.113.9")).await;
    request_through(&app, [172, 18, 0, 5], None).await;
    request_through(&app, [198, 51, 100, 7], Some("203.0.113.9")).await;
    assert_eq!(
        listed(&app, &owner.cookie).await,
        Vec::<Value>::new(),
        "a trusted proxy, a request nobody forwarded and a caller on the internet are fine"
    );

    request_through(&app, [10, 0, 0, 2], Some("203.0.113.9, 172.18.0.5")).await;
    request_through(&app, [172, 18, 0, 6], Some("203.0.113.9")).await;
    assert_eq!(
        listed(&app, &owner.cookie).await,
        [json!({
            "problem": "proxy_not_trusted",
            "setting": "KAESO_TRUSTED_PROXIES",
            "found": "172.18.0.5",
            "limit": null,
        })]
    );
}

#[tokio::test]
async fn the_public_demo_shows_its_visitors_no_settings() {
    let s = TestServices::start().await;
    let set_up = App::start(&s).await;
    set_up.setup().await;
    let demo = App::start_with(
        &s,
        &[
            ("KAESO_AUTH_DEMO_USER", "owner@example.com"),
            ("KAESO_AUTH_PASSWORD", "false"),
            ("KAESO_TRUSTED_PROXIES", "0.0.0.0/0"),
        ],
    )
    .await;
    let now = demo.state.server_clock.now();
    let years_slow = [(reqwest::header::DATE, "Thu, 31 Dec 2099 12:00:00 GMT")];
    let headers = years_slow.map(|(name, value)| (name, value.parse().unwrap()));
    demo.state
        .server_clock
        .heard("kpmr.example.com", now, &headers.into_iter().collect());
    assert!(demo.state.server_clock.off().is_some());
    let health = kaeso_server::health::check(&demo.state).await;
    let found = kaeso_server::services::settings_to_check::all(&demo.state, &health).await;
    assert_eq!(found, []);
}

#[tokio::test]
async fn settings_that_are_likely_a_mistake_are_listed_with_what_was_found() {
    let s = TestServices::start().await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_TRUSTED_PROXIES", "0.0.0.0/0"),
            ("KAESO_WEBHOOKS_ALLOWED_NETWORKS", "10.0.0.0/8,::/0"),
            ("KAESO_POSTGRES_POOL_SIZE", "100000"),
        ],
    )
    .await;
    let owner = app.setup().await;
    let r = app.get("/instance/system", &owner.cookie).await;
    let all = r.body["settings_to_check"].as_array().unwrap();
    let of = |problem: &str| {
        all.iter()
            .find(|s| s["problem"] == problem)
            .unwrap_or_else(|| panic!("{problem}: {all:?}"))
    };
    assert_eq!(of("every_proxy_trusted")["found"], "0.0.0.0/0");
    assert_eq!(
        of("every_network_allowed"),
        &json!({
            "problem": "every_network_allowed",
            "setting": "KAESO_WEBHOOKS_ALLOWED_NETWORKS",
            "found": "::/0",
            "limit": null,
        })
    );
    let connections = of("too_few_postgres_connections");
    assert_eq!(connections["setting"], "KAESO_POSTGRES_POOL_SIZE");
    assert_eq!(connections["found"], "100011");
    assert!(connections["limit"].as_i64().unwrap() > 0, "{connections}");
}
