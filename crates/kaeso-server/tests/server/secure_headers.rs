#![allow(clippy::unwrap_used)]

use crate::common;

use axum::body::Body;
use axum::http::{Method, Request, header};
use common::App;
use kaeso_testkit::services::TestServices;

const APP_ORIGIN: &str = "https://app.example.com";

#[tokio::test]
async fn every_answer_of_the_gateway_carries_the_security_headers() {
    let s = TestServices::start().await;
    let app = App::start_with(&s, &[("KAESO_CORS_ALLOWED_ORIGINS", APP_ORIGIN)]).await;
    let owner = app.setup().await;
    let project = common::first_project(&app, &owner).await;
    let session = format!("__Host-kaeso_session={}", owner.cookie);
    let requests = [
        Request::builder().uri("/healthz"),
        Request::builder().uri("/readyz"),
        Request::builder().uri("/robots.txt"),
        Request::builder().uri("/sign-in"),
        Request::builder().uri("/platform/v1/auth/methods"),
        Request::builder()
            .uri("/platform/v1/auth/session")
            .header(header::COOKIE, session.as_str()),
        Request::builder().uri("/platform/v1/nowhere"),
        Request::builder()
            .method(Method::POST)
            .uri("/v1/chat/completions"),
        Request::builder().uri("/v1/models"),
        Request::builder().uri("/v1beta/models"),
        Request::builder().uri("/v1/nowhere"),
        Request::builder()
            .method(Method::OPTIONS)
            .uri("/v1/chat/completions")
            .header(header::ORIGIN, APP_ORIGIN)
            .header("access-control-request-method", "POST"),
        Request::builder().method(Method::POST).uri("/mcp"),
        Request::builder()
            .method(Method::POST)
            .uri(format!("/mcp/{project}")),
        Request::builder().uri("/.well-known/oauth-authorization-server"),
        Request::builder().uri("/oauth/authorize"),
        Request::builder().method(Method::POST).uri("/oauth/token"),
        Request::builder()
            .method(Method::POST)
            .uri("/ingest/v1/events"),
        Request::builder().uri(format!("/platform/v1/orgs/{}/scim/v2/Users", owner.org_id)),
    ];
    for builder in requests {
        let req = builder.body(Body::empty()).unwrap();
        let what = format!("{} {}", req.method(), req.uri());
        let (status, headers, _) = app.raw_bytes(req).await;
        for (name, value) in [
            ("x-content-type-options", "nosniff"),
            ("x-frame-options", "DENY"),
            ("referrer-policy", "no-referrer"),
            (
                "content-security-policy",
                "default-src 'none'; frame-ancestors 'none'",
            ),
            (
                "strict-transport-security",
                "max-age=31536000; includeSubDomains",
            ),
        ] {
            assert_eq!(
                headers.get(name).and_then(|v| v.to_str().ok()),
                Some(value),
                "{what} ({status}): {name}"
            );
        }
    }
    s.cleanup().await;
}

#[tokio::test]
async fn an_install_on_plain_http_sends_no_hsts() {
    let s = TestServices::start().await;
    let app = App::start_with(&s, &[("KAESO_PUBLIC_URL", "http://127.0.0.1:8080")]).await;
    let (_, headers, _) = app
        .raw_bytes(
            Request::builder()
                .uri("/healthz")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(headers.get("x-content-type-options").unwrap(), "nosniff");
    assert!(headers.get("strict-transport-security").is_none());
    s.cleanup().await;
}
