#![allow(clippy::unwrap_used)]

use crate::common;

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Method, Request, StatusCode};
use common::App;
use common::v1::{Capture, Env, messages};
use serde_json::{Value, json};

const PROXY: &str = "127.0.0.1";

struct Answer {
    status: StatusCode,
    body: Value,
    request_id: String,
}

impl Answer {
    fn message(&self) -> &str {
        self.body
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or_default()
    }
}

async fn send(app: &App, mut req: Request<Body>, peer: &str, forwarded: Option<&str>) -> Answer {
    let addr = SocketAddr::new(peer.parse::<IpAddr>().unwrap(), 40000);
    req.extensions_mut().insert(ConnectInfo(addr));
    if let Some(f) = forwarded {
        req.headers_mut()
            .insert("x-forwarded-for", f.parse().unwrap());
    }
    let resp = app.raw(req).await;
    Answer {
        status: resp.status,
        request_id: resp
            .headers
            .get("kaeso-request-id")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_owned(),
        body: resp.body,
    }
}

async fn ask(app: &App, key: &str, peer: &str, forwarded: Option<&str>) -> Answer {
    let req = Request::builder()
        .method("POST")
        .uri("/v1/messages")
        .header("x-api-key", key)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json")
        .body(Body::from(
            serde_json::to_vec(&messages("claude-haiku-4-5", "hi")).unwrap(),
        ))
        .unwrap();
    send(app, req, peer, forwarded).await
}

async fn platform(app: &App, key: &str, path: &str, peer: &str) -> Answer {
    let req = Request::builder()
        .method("GET")
        .uri(format!("/platform/v1{path}"))
        .header("authorization", format!("Bearer {key}"))
        .body(Body::empty())
        .unwrap();
    send(app, req, peer, None).await
}

async fn set(env: &Env, path: &str, networks: &[&str]) -> Value {
    let r = env
        .app
        .call(
            Method::PUT,
            &format!("/orgs/{}{path}/allowed-networks", env.owner.org_id),
            Some(json!({ "allowed_networks": networks })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body
}

async fn env() -> Env {
    common::v1::env(Some(Arc::new(Capture::default())), None).await
}

fn refused_from(a: &Answer, address: &str) {
    assert_eq!(a.status, StatusCode::FORBIDDEN, "{:?}", a.body);
    assert_eq!(
        a.message(),
        format!("This API key is not allowed from `{address}`; ask an admin to add it.")
    );
}

#[tokio::test]
async fn a_key_works_only_from_every_list_that_is_set() {
    let env = env().await;
    let project = format!("/projects/{}", env.project);
    assert_eq!(
        ask(&env.app, &env.key, "198.51.100.1", None).await.status,
        StatusCode::OK
    );

    let view = set(
        &env,
        "/security",
        &["203.0.113.9/24", "2001:db8::/32", "203.0.113.0/24"],
    )
    .await;
    assert_eq!(
        view["allowed_networks"],
        json!(["203.0.113.0/24", "2001:db8::/32"])
    );
    for allowed in ["203.0.113.7", "2001:db8::7", "::ffff:203.0.113.7"] {
        let a = ask(&env.app, &env.key, allowed, None).await;
        assert_eq!(a.status, StatusCode::OK, "{allowed}: {:?}", a.body);
    }
    let a = ask(&env.app, &env.key, "198.51.100.1", None).await;
    refused_from(&a, "198.51.100.1");
    assert_eq!(a.body["type"], "error", "{:?}", a.body);
    assert_eq!(a.body["error"]["type"], "permission_error");
    refused_from(
        &ask(&env.app, &env.key, "2001:db9::1", None).await,
        "2001:db9::1",
    );
    refused_from(
        &ask(&env.app, &env.key, "::ffff:198.51.100.1", None).await,
        "198.51.100.1",
    );

    set(&env, &project, &["203.0.113.0/28", "2001:db8:1::/48"]).await;
    assert_eq!(
        ask(&env.app, &env.key, "203.0.113.7", None).await.status,
        StatusCode::OK
    );
    refused_from(
        &ask(&env.app, &env.key, "203.0.113.200", None).await,
        "203.0.113.200",
    );
    refused_from(
        &ask(&env.app, &env.key, "2001:db8:2::1", None).await,
        "2001:db8:2::1",
    );

    let keys = env
        .app
        .get(
            &format!("/orgs/{}{project}/keys", env.owner.org_id),
            &env.owner.cookie,
        )
        .await;
    let key = keys.body["data"][0]["id"].as_str().unwrap().to_owned();
    let view = set(&env, &format!("{project}/keys/{key}"), &["203.0.113.7"]).await;
    assert_eq!(view["allowed_networks"], json!(["203.0.113.7/32"]));
    assert_eq!(
        ask(&env.app, &env.key, "203.0.113.7", None).await.status,
        StatusCode::OK
    );
    refused_from(
        &ask(&env.app, &env.key, "203.0.113.8", None).await,
        "203.0.113.8",
    );

    set(&env, &format!("{project}/keys/{key}"), &[]).await;
    set(&env, &project, &[]).await;
    set(&env, "/security", &[]).await;
    assert_eq!(
        ask(&env.app, &env.key, "198.51.100.1", None).await.status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn the_address_comes_from_trusted_proxies_only() {
    let env = env().await;
    set(&env, "/security", &["203.0.113.0/24"]).await;
    let a = ask(&env.app, &env.key, PROXY, Some("203.0.113.7")).await;
    assert_eq!(a.status, StatusCode::OK, "{:?}", a.body);
    refused_from(
        &ask(&env.app, &env.key, PROXY, Some("198.51.100.1")).await,
        "198.51.100.1",
    );
    let spoofed = ask(&env.app, &env.key, "198.51.100.1", Some("203.0.113.7")).await;
    refused_from(&spoofed, "198.51.100.1");
}

#[tokio::test]
async fn a_refusal_is_logged_and_counted() {
    let recorder = metrics_exporter_prometheus::PrometheusBuilder::new().build_recorder();
    let handle = recorder.handle();
    let _recording = metrics::set_default_local_recorder(&recorder);
    kaeso_server::metrics::describe();
    let env = env().await;
    set(&env, "/security", &["203.0.113.0/24"]).await;
    let a = ask(&env.app, &env.key, "198.51.100.1", None).await;
    refused_from(&a, "198.51.100.1");
    let logged = env.capture.recorded(&a.request_id).await;
    assert_eq!(logged.status, 403);
    assert_eq!(
        logged.error_message.as_deref(),
        Some("This API key is not allowed from `198.51.100.1`; ask an admin to add it.")
    );
    let caller = logged.caller.unwrap();
    assert_eq!(caller.project_id, common::uuid(&env.project));
    assert!(caller.key_id.is_some());
    assert!(
        handle
            .render()
            .contains("kaeso_ip_allowlist_refusals_total{list=\"org\"} 1"),
        "{}",
        handle.render()
    );
}

#[tokio::test]
async fn platform_keys_and_the_portal_are_checked_and_sessions_are_not() {
    let env = env().await;
    let org = format!("/orgs/{}", env.owner.org_id);
    let created = env
        .app
        .post(
            &format!("{org}/platform-keys"),
            json!({ "name": "terraform", "expires_in_days": 30, "allowed_networks": ["2001:db8::/32"] }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{:?}", created.body);
    assert_eq!(created.body["allowed_networks"], json!(["2001:db8::/32"]));
    let secret = created.body["secret"].as_str().unwrap().to_owned();
    let id = created.body["id"].as_str().unwrap().to_owned();
    let path = format!("{org}/projects");
    assert_eq!(
        platform(&env.app, &secret, &path, "2001:db8::1")
            .await
            .status,
        StatusCode::OK
    );
    let a = platform(&env.app, &secret, &path, "203.0.113.7").await;
    refused_from(&a, "203.0.113.7");
    assert_eq!(a.body["error"]["type"], "permission_denied", "{:?}", a.body);

    set(&env, &format!("/platform-keys/{id}"), &[]).await;
    set(&env, "/security", &["203.0.113.0/24"]).await;
    assert_eq!(
        platform(&env.app, &secret, &path, "203.0.113.7")
            .await
            .status,
        StatusCode::OK
    );
    refused_from(
        &platform(&env.app, &secret, &path, "2001:db8::1").await,
        "2001:db8::1",
    );

    let portal = |peer: &'static str| {
        let req = Request::builder()
            .method("POST")
            .uri(format!("/mcp/{}", env.project))
            .header("authorization", format!("Bearer {}", env.key))
            .header("content-type", "application/json")
            .header("accept", "application/json, text/event-stream")
            .body(Body::from(
                json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }).to_string(),
            ))
            .unwrap();
        send(&env.app, req, peer, None)
    };
    refused_from(&portal("198.51.100.1").await, "198.51.100.1");
    let inside = portal("203.0.113.7").await;
    assert!(
        !inside.message().contains("not allowed from"),
        "{:?}",
        inside.body
    );

    let session = env.app.get(&path, &env.owner.cookie).await;
    assert_eq!(session.status, StatusCode::OK, "{:?}", session.body);
    let seen = env.app.get("/me/address", &env.owner.cookie).await;
    assert_eq!(seen.status, StatusCode::OK, "{:?}", seen.body);
}

#[tokio::test]
async fn a_changed_list_reaches_every_gateway_without_a_restart() {
    let env = env().await;
    let other = env.second_gateway().await;
    for app in [&env.app, &other] {
        assert_eq!(
            ask(app, &env.key, "198.51.100.1", None).await.status,
            StatusCode::OK
        );
    }
    set(&env, "/security", &["203.0.113.0/24"]).await;
    common::eventually("the other gateway refuses the address", || async {
        ask(&other, &env.key, "198.51.100.1", None).await.status == StatusCode::FORBIDDEN
    })
    .await;
    refused_from(
        &ask(&env.app, &env.key, "198.51.100.1", None).await,
        "198.51.100.1",
    );
    set(&env, "/security", &["203.0.113.0/24", "198.51.100.0/24"]).await;
    common::eventually("the other gateway allows the address", || async {
        ask(&other, &env.key, "198.51.100.1", None).await.status == StatusCode::OK
    })
    .await;
    set(
        &env,
        &format!("/projects/{}", env.project),
        &["203.0.113.0/24"],
    )
    .await;
    common::eventually("the other gateway follows the project's list", || async {
        ask(&other, &env.key, "198.51.100.1", None).await.status == StatusCode::FORBIDDEN
    })
    .await;
}

#[tokio::test]
async fn lists_are_validated_and_audited() {
    let env = env().await;
    let org = format!("/orgs/{}", env.owner.org_id);
    let path = format!("{org}/security/allowed-networks");
    let put = |networks: Value| {
        let body = json!({ "allowed_networks": networks });
        let (app, path, cookie) = (&env.app, &path, &env.owner.cookie);
        async move { app.call(Method::PUT, path, Some(body), Some(cookie)).await }
    };
    let bad = put(json!(["office"])).await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST, "{:?}", bad.body);
    assert_eq!(bad.body["error"]["param"], "allowed_networks");
    let many: Vec<String> = (0..51).map(|i| format!("10.0.{i}.0/24")).collect();
    let long = put(json!(many)).await;
    assert_eq!(long.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        long.body["error"]["message"],
        "`allowed_networks` takes at most 50 networks."
    );
    assert_eq!(put(json!(many[..50])).await.status, StatusCode::OK);

    set(&env, &format!("/projects/{}", env.project), &["10.0.0.0/8"]).await;
    let log = env
        .app
        .get(&format!("{org}/audit-log"), &env.owner.cookie)
        .await;
    let actions: Vec<&str> = log.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["action"].as_str())
        .collect();
    for action in ["security.allowed_networks", "project.allowed_networks"] {
        assert!(actions.contains(&action), "{action}: {actions:?}");
    }
}
