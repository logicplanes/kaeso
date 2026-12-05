#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use crate::common;

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Method, Request, StatusCode, header};
use common::App;
use common::v1::{Capture, Env, messages};
use kaeso_testkit::webhooks::MockReceiver;
use serde_json::{Value, json};

const PROXY: &str = "127.0.0.1";
const SESSION_ONLY: &str = "Only a console session can do this; API keys and agents can't.";
const BEYOND: &str =
    "A key can only create or rotate keys within its own limits; use a console session.";
const WIDENS: &str = "A key can't widen `allowed_networks` beyond its own; use a console session.";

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

    fn expect(self, status: StatusCode) -> Answer {
        assert_eq!(self.status, status, "{:?}", self.body);
        self
    }
}

async fn send_with(
    app: &App,
    mut req: Request<Body>,
    peer: &str,
    headers: &[(&'static str, &str)],
) -> Answer {
    let addr = SocketAddr::new(peer.parse::<IpAddr>().unwrap(), 40000);
    req.extensions_mut().insert(ConnectInfo(addr));
    for (name, value) in headers {
        req.headers_mut().append(*name, value.parse().unwrap());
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

async fn send(app: &App, req: Request<Body>, peer: &str, forwarded: Option<&str>) -> Answer {
    let headers: Vec<(&'static str, &str)> = forwarded
        .map(|f| ("x-forwarded-for", f))
        .into_iter()
        .collect();
    send_with(app, req, peer, &headers).await
}

fn message_request(key: &str) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri("/v1/messages")
        .header("x-api-key", key)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json")
        .body(Body::from(
            serde_json::to_vec(&messages("claude-haiku-4-5", "hi")).unwrap(),
        ))
        .unwrap()
}

async fn ask(app: &App, key: &str, peer: &str, forwarded: Option<&str>) -> Answer {
    send(app, message_request(key), peer, forwarded).await
}

async fn ask_with(app: &App, key: &str, peer: &str, headers: &[(&'static str, &str)]) -> Answer {
    send_with(app, message_request(key), peer, headers).await
}

async fn platform(app: &App, key: &str, path: &str, peer: &str) -> Answer {
    platform_as(app, key, Method::GET, path, None, peer).await
}

async fn platform_as(
    app: &App,
    key: &str,
    method: Method,
    path: &str,
    body: Option<Value>,
    peer: &str,
) -> Answer {
    let req = Request::builder()
        .method(method)
        .uri(format!("/platform/v1{path}"))
        .header("authorization", format!("Bearer {key}"));
    let req = match body {
        Some(b) => req
            .header("content-type", "application/json")
            .body(Body::from(serde_json::to_vec(&b).unwrap()))
            .unwrap(),
        None => req.body(Body::empty()).unwrap(),
    };
    send(app, req, peer, None).await
}

async fn put(env: &Env, path: &str, networks: &[&str]) -> common::Resp {
    env.app
        .call(
            Method::PUT,
            &format!("/orgs/{}{path}/allowed-networks", env.owner.org_id),
            Some(json!({ "allowed_networks": networks })),
            Some(&env.owner.cookie),
        )
        .await
}

async fn set(env: &Env, path: &str, networks: &[&str]) -> Value {
    let r = put(env, path, networks).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body
}

async fn env() -> Env {
    common::v1::env(
        Some(Arc::new(Capture::default())),
        Some(&[("KAESO_WEBHOOKS_ALLOWED_NETWORKS", "127.0.0.0/8")]),
    )
    .await
}

fn refused_from(a: &Answer, address: &str) {
    assert_eq!(a.status, StatusCode::FORBIDDEN, "{:?}", a.body);
    assert_eq!(
        a.message(),
        format!("This API key is not allowed from `{address}`; ask an admin to add it.")
    );
}

fn outside(r: &common::Resp, message: &str) {
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "allowed_networks");
    assert_eq!(r.body["error"]["message"], message);
}

async fn new_key(env: &Env, body: Value) -> (String, String) {
    let r = env
        .app
        .post(
            &format!("/orgs/{}/projects/{}/keys", env.owner.org_id, env.project),
            body,
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    (
        r.body["id"].as_str().unwrap().to_owned(),
        r.body["secret"].as_str().unwrap().to_owned(),
    )
}

async fn new_platform_key(env: &Env, networks: &[&str]) -> (String, String) {
    let r = env
        .app
        .post(
            &format!("/orgs/{}/platform-keys", env.owner.org_id),
            json!({ "name": "terraform", "expires_in_days": 30, "allowed_networks": networks }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    (
        r.body["id"].as_str().unwrap().to_owned(),
        r.body["secret"].as_str().unwrap().to_owned(),
    )
}

async fn first_key(env: &Env) -> String {
    let keys = env
        .app
        .get(
            &format!("/orgs/{}/projects/{}/keys", env.owner.org_id, env.project),
            &env.owner.cookie,
        )
        .await;
    keys.body["data"][0]["id"].as_str().unwrap().to_owned()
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
    assert_eq!(
        ask(&env.app, &env.key, "2001:db8:1::9", None).await.status,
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

    let key = first_key(&env).await;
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
    refused_from(
        &ask(&env.app, &env.key, "2001:db8:1::9", None).await,
        "2001:db8:1::9",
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
    set(&env, "/security", &["203.0.113.0/24", "2001:db8::/32"]).await;
    let ok = |a: Answer| assert_eq!(a.status, StatusCode::OK, "{:?}", a.body);
    let (app, key) = (&env.app, env.key.as_str());

    ok(ask(app, key, PROXY, Some("203.0.113.7")).await);
    refused_from(
        &ask(app, key, PROXY, Some("198.51.100.1")).await,
        "198.51.100.1",
    );

    // A caller that reaches the gateway directly can't name another address in any header.
    for (name, value) in [
        ("x-forwarded-for", "203.0.113.7"),
        ("forwarded", "for=203.0.113.7"),
        ("x-real-ip", "203.0.113.7"),
        ("true-client-ip", "203.0.113.7"),
        ("cf-connecting-ip", "203.0.113.7"),
    ] {
        let a = ask_with(app, key, "198.51.100.1", &[(name, value)]).await;
        refused_from(&a, "198.51.100.1");
    }
    refused_from(
        &ask(app, key, "2001:db9::1", Some("2001:db8::7")).await,
        "2001:db9::1",
    );

    // Behind a trusted proxy only `X-Forwarded-For` counts, read from the right.
    refused_from(
        &ask_with(app, key, PROXY, &[("forwarded", "for=203.0.113.7")]).await,
        PROXY,
    );
    refused_from(
        &ask(app, key, PROXY, Some("203.0.113.7, 198.51.100.1")).await,
        "198.51.100.1",
    );
    refused_from(
        &ask_with(
            app,
            key,
            PROXY,
            &[
                ("x-forwarded-for", "203.0.113.7"),
                ("x-forwarded-for", "198.51.100.1"),
            ],
        )
        .await,
        "198.51.100.1",
    );
    ok(ask(
        app,
        key,
        PROXY,
        Some("198.51.100.1, 203.0.113.7, 127.0.0.5"),
    )
    .await);
    refused_from(
        &ask(app, key, PROXY, Some("::ffff:198.51.100.1")).await,
        "198.51.100.1",
    );

    // IPv6 and dual-stack proxies.
    ok(ask(app, key, "::1", Some("2001:db8::7")).await);
    ok(ask(app, key, "::ffff:127.0.0.1", Some("203.0.113.7")).await);
    refused_from(
        &ask(app, key, "::1", Some("2001:db9::7")).await,
        "2001:db9::7",
    );

    let mut req = Request::builder()
        .method("GET")
        .uri("/platform/v1/me/address")
        .header(
            header::COOKIE,
            format!("__Host-kaeso_session={}", env.owner.cookie),
        )
        .body(Body::empty())
        .unwrap();
    req.headers_mut()
        .insert(header::ORIGIN, common::ORIGIN.parse().unwrap());
    let seen = send(app, req, PROXY, Some("::ffff:203.0.113.7")).await;
    assert_eq!(seen.status, StatusCode::OK, "{:?}", seen.body);
    assert_eq!(seen.body["address"], "203.0.113.7");
}

#[tokio::test]
async fn a_refusal_is_logged_and_counted_by_list() {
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
    assert_eq!(caller.key_id, Some(common::uuid(&first_key(&env).await)));

    let project = format!("/projects/{}", env.project);
    set(&env, &project, &["203.0.113.0/25"]).await;
    refused_from(
        &ask(&env.app, &env.key, "203.0.113.200", None).await,
        "203.0.113.200",
    );
    let key = first_key(&env).await;
    set(&env, &format!("{project}/keys/{key}"), &["203.0.113.7"]).await;
    refused_from(
        &ask(&env.app, &env.key, "203.0.113.8", None).await,
        "203.0.113.8",
    );
    let rendered = handle.render();
    for list in ["org", "project", "key"] {
        assert!(
            rendered.contains(&format!(
                "kaeso_ip_allowlist_refusals_total{{list=\"{list}\"}} 1"
            )),
            "{list}: {rendered}"
        );
    }
}

#[tokio::test]
async fn every_request_a_key_authenticates_is_checked() {
    let env = env().await;
    set(&env, "/security", &["203.0.113.0/24"]).await;
    let get = |path: &str, auth: (&'static str, String)| {
        Request::builder()
            .method("GET")
            .uri(path)
            .header(auth.0, auth.1)
            .body(Body::empty())
            .unwrap()
    };
    let bearer = || ("authorization", format!("Bearer {}", env.key));
    let cases = [
        get("/v1/models", bearer()),
        get("/v1/models/claude-haiku-4-5", bearer()),
        get("/v1/files/file-abc", bearer()),
        get("/v1/batches", bearer()),
        get("/v1/batches/batch_abc", bearer()),
        get("/v1/responses/resp_abc", bearer()),
        get("/v1/videos", bearer()),
        get("/v1/voices", ("xi-api-key", env.key.clone())),
        get("/v1beta/models", ("x-goog-api-key", env.key.clone())),
        Request::builder()
            .method("POST")
            .uri("/v1/chat/completions")
            .header("authorization", format!("Bearer {}", env.key))
            .header("content-type", "application/json")
            .body(Body::from(
                json!({ "model": "gpt-4o", "messages": [{ "role": "user", "content": "hi" }] })
                    .to_string(),
            ))
            .unwrap(),
    ];
    for req in cases {
        let what = format!("{} {}", req.method(), req.uri());
        let a = send(&env.app, req, "198.51.100.1", None).await;
        assert_eq!(a.status, StatusCode::FORBIDDEN, "{what}: {:?}", a.body);
        assert!(
            a.body
                .to_string()
                .contains("This API key is not allowed from `198.51.100.1`"),
            "{what}: {:?}",
            a.body
        );
    }
    let inside = send(&env.app, get("/v1/models", bearer()), "203.0.113.7", None).await;
    assert_eq!(inside.status, StatusCode::OK, "{:?}", inside.body);
}

#[tokio::test]
async fn platform_keys_and_the_portal_are_checked_and_sessions_are_not() {
    let env = env().await;
    let org = format!("/orgs/{}", env.owner.org_id);
    let (id, secret) = new_platform_key(&env, &["2001:db8::/32"]).await;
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
    let refused = portal("198.51.100.1").await;
    refused_from(&refused, "198.51.100.1");
    assert_eq!(refused.body["error"]["type"], "permission_denied");
    let inside = portal("203.0.113.7").await;
    assert!(
        !inside.message().contains("not allowed from"),
        "{:?}",
        inside.body
    );

    let mut req = Request::builder()
        .method("GET")
        .uri(format!("/platform/v1{path}"))
        .header(
            header::COOKIE,
            format!("__Host-kaeso_session={}", env.owner.cookie),
        )
        .body(Body::empty())
        .unwrap();
    req.headers_mut()
        .insert(header::ORIGIN, common::ORIGIN.parse().unwrap());
    let session = send(&env.app, req, "198.51.100.1", None).await;
    assert_eq!(session.status, StatusCode::OK, "{:?}", session.body);
}

#[tokio::test]
async fn only_a_recent_console_session_changes_the_organization_project_and_platform_key_lists() {
    let env = env().await;
    let org = format!("/orgs/{}", env.owner.org_id);
    let project = format!("{org}/projects/{}", env.project);
    let (platform_id, platform_key) = new_platform_key(&env, &["203.0.113.0/24"]).await;
    let (_, both) = new_key(
        &env,
        json!({ "name": "automation", "access": "both", "allowed_networks": ["203.0.113.0/24"] }),
    )
    .await;
    let body = || Some(json!({ "allowed_networks": [] }));
    for (key, path) in [
        (&platform_key, format!("{org}/security/allowed-networks")),
        (
            &platform_key,
            format!("{org}/platform-keys/{platform_id}/allowed-networks"),
        ),
        (&platform_key, format!("{project}/allowed-networks")),
        (&both, format!("{project}/allowed-networks")),
    ] {
        let a = platform_as(&env.app, key, Method::PUT, &path, body(), "203.0.113.7")
            .await
            .expect(StatusCode::FORBIDDEN);
        assert_eq!(a.message(), SESSION_ONLY, "{path}");
    }
    let view = env
        .app
        .get(&format!("{org}/security"), &env.owner.cookie)
        .await;
    assert_eq!(view.body["allowed_networks"], json!([]));

    env.app.clock.advance(time::Duration::minutes(16));
    for path in ["/security", &format!("/projects/{}", env.project)] {
        let r = put(&env, path, &["203.0.113.0/24"]).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{path}: {:?}", r.body);
        assert_eq!(r.body["error"]["type"], "recent_sign_in_required", "{path}");
    }
    let r = put(&env, &format!("/platform-keys/{platform_id}"), &[]).await;
    assert_eq!(r.body["error"]["type"], "recent_sign_in_required");
}

#[tokio::test]
async fn a_key_only_narrows_where_keys_work() {
    let env = env().await;
    let org = format!("/orgs/{}", env.owner.org_id);
    let base = format!("{org}/projects/{}", env.project);
    let (mine, limited) = new_key(
        &env,
        json!({ "name": "limited", "access": "both", "allowed_networks": ["203.0.113.0/24"] }),
    )
    .await;
    let (other, _) = new_key(&env, json!({ "name": "open" })).await;
    let (far, _) = new_key(
        &env,
        json!({ "name": "far", "allowed_networks": ["198.51.100.0/24"] }),
    )
    .await;
    let from = "203.0.113.7";
    let call = |key: &str, method: Method, path: String, body: Value| {
        let key = key.to_owned();
        let app = &env.app;
        async move { platform_as(app, &key, method, &path, Some(body), from).await }
    };
    let networks = |list: &[&str]| json!({ "allowed_networks": list });
    let own = format!("{base}/keys/{mine}/allowed-networks");
    let theirs = format!("{base}/keys/{other}/allowed-networks");

    for wider in [
        &["203.0.0.0/16"][..],
        &[],
        &["203.0.113.0/24", "198.51.100.0/24"],
    ] {
        let a = call(&limited, Method::PUT, own.clone(), networks(wider))
            .await
            .expect(StatusCode::FORBIDDEN);
        assert_eq!(a.message(), WIDENS);
    }
    let a = call(
        &limited,
        Method::PUT,
        own.clone(),
        networks(&["203.0.113.0/25"]),
    )
    .await
    .expect(StatusCode::OK);
    assert_eq!(a.body["allowed_networks"], json!(["203.0.113.0/25"]));

    for wider in [&[][..], &["198.51.100.0/24"], &["203.0.113.0/24"]] {
        let a = call(&limited, Method::PUT, theirs.clone(), networks(wider))
            .await
            .expect(StatusCode::FORBIDDEN);
        assert_eq!(a.message(), WIDENS);
    }
    call(
        &limited,
        Method::PUT,
        theirs.clone(),
        networks(&["203.0.113.64/26"]),
    )
    .await
    .expect(StatusCode::OK);

    let keys = format!("{base}/keys");
    for body in [
        json!({ "name": "unlisted" }),
        json!({ "name": "elsewhere", "allowed_networks": ["198.51.100.0/24"] }),
    ] {
        let a = call(&limited, Method::POST, keys.clone(), body)
            .await
            .expect(StatusCode::FORBIDDEN);
        assert_eq!(a.message(), BEYOND);
    }
    let made = call(
        &limited,
        Method::POST,
        keys.clone(),
        json!({ "name": "inside", "allowed_networks": ["203.0.113.0/26"] }),
    )
    .await
    .expect(StatusCode::CREATED);
    assert_eq!(made.body["allowed_networks"], json!(["203.0.113.0/26"]));

    let rotate = |id: &str| format!("{base}/keys/{id}/rotate");
    let a = call(
        &limited,
        Method::POST,
        rotate(&far),
        json!({ "grace_hours": 0 }),
    )
    .await
    .expect(StatusCode::FORBIDDEN);
    assert_eq!(a.message(), BEYOND);
    let rotated = call(
        &limited,
        Method::POST,
        rotate(&other),
        json!({ "grace_hours": 0 }),
    )
    .await
    .expect(StatusCode::CREATED);
    assert_eq!(rotated.body["allowed_networks"], json!(["203.0.113.64/26"]));

    let (_, platform_key) = new_platform_key(&env, &["203.0.113.0/24"]).await;
    let account = call(
        &platform_key,
        Method::POST,
        format!("{base}/service-accounts"),
        json!({ "name": "ci", "preset": "developer" }),
    )
    .await
    .expect(StatusCode::CREATED);
    let account_keys = format!(
        "{base}/service-accounts/{}/keys",
        account.body["id"].as_str().unwrap()
    );
    let a = call(
        &platform_key,
        Method::POST,
        account_keys.clone(),
        json!({ "name": "ci" }),
    )
    .await
    .expect(StatusCode::FORBIDDEN);
    assert_eq!(a.message(), BEYOND);
    call(
        &platform_key,
        Method::POST,
        account_keys,
        json!({ "name": "ci", "allowed_networks": ["203.0.113.0/28"] }),
    )
    .await
    .expect(StatusCode::CREATED);
    let far_list = format!("{base}/keys/{far}/allowed-networks");
    let a = call(&platform_key, Method::PUT, far_list, networks(&[]))
        .await
        .expect(StatusCode::FORBIDDEN);
    assert_eq!(a.message(), WIDENS);
}

#[tokio::test]
async fn a_lower_list_stays_inside_the_lists_above_it() {
    let env = env().await;
    let project = format!("/projects/{}", env.project);
    set(&env, "/security", &["203.0.113.0/24"]).await;
    let org_message =
        |net: &str| format!("`{net}` is outside the organization's allowed networks.");
    let project_message = |net: &str| format!("`{net}` is outside the project's allowed networks.");

    outside(
        &put(&env, &project, &["198.51.100.0/24"]).await,
        &org_message("198.51.100.0/24"),
    );
    outside(
        &put(&env, &project, &["2001:db8::/32"]).await,
        &org_message("2001:db8::/32"),
    );
    set(&env, &project, &["203.0.113.0/25", "203.0.113.128/25"]).await;
    set(&env, &project, &["203.0.113.0/25"]).await;

    let keys = format!("/orgs/{}{project}/keys", env.owner.org_id);
    let create = |list: &[&str]| {
        let body = json!({ "name": "ci", "allowed_networks": list });
        let (app, keys, cookie) = (&env.app, &keys, &env.owner.cookie);
        async move { app.post(keys, body, Some(cookie)).await }
    };
    outside(
        &create(&["203.0.113.128/26"]).await,
        &project_message("203.0.113.128/26"),
    );
    outside(
        &create(&["2001:db8::/32"]).await,
        &org_message("2001:db8::/32"),
    );
    let key = first_key(&env).await;
    outside(
        &put(&env, &format!("{project}/keys/{key}"), &["198.51.100.7"]).await,
        &org_message("198.51.100.7/32"),
    );
    let (kept, _) = new_key(
        &env,
        json!({ "name": "kept", "allowed_networks": ["203.0.113.96/27"] }),
    )
    .await;

    let platform = format!("/orgs/{}/platform-keys", env.owner.org_id);
    let r = env
        .app
        .post(
            &platform,
            json!({ "name": "terraform", "expires_in_days": 30, "allowed_networks": ["198.51.100.0/24"] }),
            Some(&env.owner.cookie),
        )
        .await;
    outside(&r, &org_message("198.51.100.0/24"));
    let (platform_id, _) = new_platform_key(&env, &["203.0.113.0/28"]).await;
    outside(
        &put(
            &env,
            &format!("/platform-keys/{platform_id}"),
            &["198.51.100.0/24"],
        )
        .await,
        &org_message("198.51.100.0/24"),
    );

    // The organization may always narrow; what it leaves out below lets nobody in, and a key
    // whose list it left behind can still be rotated.
    set(&env, "/security", &["203.0.113.0/26"]).await;
    refused_from(
        &ask(&env.app, &env.key, "203.0.113.100", None).await,
        "203.0.113.100",
    );
    let rotated = env
        .app
        .post(
            &format!("{keys}/{kept}/rotate"),
            json!({ "grace_hours": 0 }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    assert_eq!(rotated.body["allowed_networks"], json!(["203.0.113.96/27"]));
}

#[tokio::test]
async fn a_rotation_takes_the_list_the_old_key_has_when_it_is_replaced() {
    let env = env().await;
    let org = format!("/orgs/{}", env.owner.org_id);
    let (old, _) = new_key(
        &env,
        json!({ "name": "rotating", "allowed_networks": ["203.0.113.0/24"] }),
    )
    .await;

    // An admin's change that commits while the rotation runs must reach the new key.
    let mut change = env.app.state.pg.begin().await.unwrap();
    sqlx::query("UPDATE api_keys SET allowed_networks = '{198.51.100.0/24}' WHERE id = $1")
        .bind(common::uuid(&old))
        .execute(&mut *change)
        .await
        .unwrap();
    let path = format!("{org}/projects/{}/keys/{old}/rotate", env.project);
    let rotation = env
        .app
        .post(&path, json!({ "grace_hours": 0 }), Some(&env.owner.cookie));
    let pg = &env.app.state.pg;
    let commit = async move {
        common::eventually("the rotation waits for the change", || async {
            let waiting: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() \
                 AND wait_event_type = 'Lock' AND query LIKE '%RETURNING allowed_networks%'",
            )
            .fetch_one(pg)
            .await
            .unwrap();
            waiting > 0
        })
        .await;
        change.commit().await.unwrap();
    };
    let (rotated, ()) = tokio::join!(rotation, commit);
    let rotated = rotated.expect_status(StatusCode::CREATED);
    assert_eq!(rotated.body["allowed_networks"], json!(["198.51.100.0/24"]));

    let (platform_id, _) = new_platform_key(&env, &["2001:db8::/32"]).await;
    let rotated = env
        .app
        .post(
            &format!("{org}/platform-keys/{platform_id}/rotate"),
            json!({ "grace_hours": 0 }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    assert_eq!(rotated.body["allowed_networks"], json!(["2001:db8::/32"]));
}

#[tokio::test]
async fn a_key_rotating_another_key_is_refused_a_list_widened_meanwhile() {
    let env = env().await;
    let base = format!("/orgs/{}/projects/{}", env.owner.org_id, env.project);
    let (_, caller) = new_key(
        &env,
        json!({ "name": "automation", "access": "both", "allowed_networks": ["203.0.113.0/24"] }),
    )
    .await;
    let (target, _) = new_key(
        &env,
        json!({ "name": "web", "allowed_networks": ["203.0.113.0/25"] }),
    )
    .await;

    // An admin widens the target while the key's rotation of it is between its check and the copy.
    let mut widen = env.app.state.pg.begin().await.unwrap();
    sqlx::query("UPDATE api_keys SET allowed_networks = '{198.51.100.0/24}' WHERE id = $1")
        .bind(common::uuid(&target))
        .execute(&mut *widen)
        .await
        .unwrap();
    let rotate = format!("{base}/keys/{target}/rotate");
    let rotation = platform_as(
        &env.app,
        &caller,
        Method::POST,
        &rotate,
        Some(json!({ "grace_hours": 0 })),
        "203.0.113.7",
    );
    let pg = &env.app.state.pg;
    let commit = async move {
        common::eventually("the rotation waits for the change", || async {
            let waiting: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() \
                 AND wait_event_type = 'Lock' AND query LIKE '%RETURNING allowed_networks%'",
            )
            .fetch_one(pg)
            .await
            .unwrap();
            waiting > 0
        })
        .await;
        widen.commit().await.unwrap();
    };
    let (refused, ()) = tokio::join!(rotation, commit);
    let refused = refused.expect(StatusCode::FORBIDDEN);
    assert_eq!(refused.message(), BEYOND);
    let kept = env
        .app
        .get(&format!("{base}/keys/{target}"), &env.owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(kept.body["replaced_by"], Value::Null, "{:?}", kept.body);
    assert_eq!(kept.body["allowed_networks"], json!(["198.51.100.0/24"]));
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
    let project = format!("/projects/{}", env.project);
    set(&env, &project, &["203.0.113.0/24"]).await;
    common::eventually("the other gateway follows the project's list", || async {
        ask(&other, &env.key, "198.51.100.1", None).await.status == StatusCode::FORBIDDEN
    })
    .await;
    set(&env, &project, &[]).await;
    let key = first_key(&env).await;
    set(&env, &format!("{project}/keys/{key}"), &["203.0.113.0/24"]).await;
    common::eventually("the other gateway follows the key's list", || async {
        ask(&other, &env.key, "198.51.100.1", None).await.status == StatusCode::FORBIDDEN
    })
    .await;
}

#[tokio::test]
async fn lists_are_validated_and_audited() {
    let env = env().await;
    let org = format!("/orgs/{}", env.owner.org_id);
    let invalid = "Every entry of `allowed_networks` must be a network such as `203.0.113.0/24`.";
    for bad in [
        "office",
        "203.0.113.0/33",
        "::ffff:203.0.113.0/64",
        "203.0.113.7:443",
    ] {
        let r = put(&env, "/security", &[bad]).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{bad}: {:?}", r.body);
        assert_eq!(r.body["error"]["param"], "allowed_networks");
        assert_eq!(r.body["error"]["message"], invalid);
    }
    let many: Vec<String> = (0..51).map(|i| format!("10.0.{i}.0/24")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    let long = put(&env, "/security", &many).await;
    assert_eq!(long.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        long.body["error"]["message"],
        "`allowed_networks` takes at most 50 networks."
    );
    set(&env, "/security", &many[..50]).await;
    let view = set(
        &env,
        "/security",
        &[
            "::ffff:203.0.113.0/120",
            "::ffff:198.51.100.7",
            "2001:db8::/32",
        ],
    )
    .await;
    assert_eq!(
        view["allowed_networks"],
        json!(["203.0.113.0/24", "198.51.100.7/32", "2001:db8::/32"])
    );
    assert_eq!(
        ask(&env.app, &env.key, "::ffff:198.51.100.7", None)
            .await
            .status,
        StatusCode::OK
    );

    let project = format!("/projects/{}", env.project);
    set(&env, &project, &["203.0.113.0/24"]).await;
    let key = first_key(&env).await;
    set(&env, &format!("{project}/keys/{key}"), &["203.0.113.7"]).await;
    let (platform_id, _) = new_platform_key(&env, &[]).await;
    set(
        &env,
        &format!("/platform-keys/{platform_id}"),
        &["2001:db8::/48"],
    )
    .await;

    let audit = |action: &'static str| {
        let (app, cookie) = (&env.app, &env.owner.cookie);
        let path = format!("{org}/audit-log?action={action}");
        async move { app.get(&path, cookie).await.body["data"][0].clone() }
    };
    let event = audit("security.allowed_networks").await;
    assert_eq!(event["target_kind"], "org");
    assert_eq!(
        event["before"]["allowed_networks"]
            .as_array()
            .unwrap()
            .len(),
        50
    );
    assert_eq!(
        event["after"]["allowed_networks"],
        json!(["203.0.113.0/24", "198.51.100.7/32", "2001:db8::/32"])
    );
    let event = audit("project.allowed_networks").await;
    assert_eq!(event["project_id"], env.project.as_str());
    assert_eq!(event["before"]["allowed_networks"], json!([]));
    assert_eq!(
        event["after"]["allowed_networks"],
        json!(["203.0.113.0/24"])
    );
    let event = audit("key.allowed_networks").await;
    assert_eq!(event["target_kind"], "key");
    assert_eq!(event["target_id"], key.as_str());
    assert_eq!(event["before"]["allowed_networks"], json!([]));
    assert_eq!(
        event["after"]["allowed_networks"],
        json!(["203.0.113.7/32"])
    );
    let event = audit("platform_key.allowed_networks").await;
    assert_eq!(event["target_kind"], "platform_key");
    assert_eq!(event["target_id"], platform_id.as_str());
    assert_eq!(event["before"]["allowed_networks"], json!([]));
    assert_eq!(event["after"]["allowed_networks"], json!(["2001:db8::/48"]));
}

#[tokio::test]
async fn the_organizations_security_admins_and_webhooks_hear_about_a_changed_list() {
    let env = env().await;
    let receiver = MockReceiver::start().await;
    env.app
        .post(
            &format!("/orgs/{}/webhooks", env.owner.org_id),
            json!({ "name": "Security", "url": receiver.url, "kinds": ["org_security"] }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let (grace, _) = common::join_first_project(
        &env.app,
        &env.owner,
        json!({ "email": "grace@example.com", "role": "admin" }),
        "Grace Hopper",
    )
    .await;
    env.app
        .call(
            Method::PUT,
            &format!("/orgs/{}/security/allowed-networks", env.owner.org_id),
            Some(json!({ "allowed_networks": ["203.0.113.0/24"] })),
            Some(&grace),
        )
        .await
        .expect_status(StatusCode::OK);
    env.app.state.in_flight.settled().await;
    env.app.state.mailer.flush().await;
    let mail = env
        .app
        .mail
        .to("owner@example.com")
        .into_iter()
        .find(|m| m.kind.as_str() == "org_security")
        .expect("a security email");
    assert!(
        mail.text
            .contains("Grace Hopper changed the networks API keys are allowed from."),
        "{}",
        mail.text
    );
    for _ in 0..200 {
        kaeso_server::services::webhooks::run(env.app.state.clone())
            .await
            .unwrap();
        if !receiver.got().is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let event = receiver
        .got()
        .iter()
        .map(|got| got.json())
        .find(|e| e["type"] == "organization.security_changed")
        .expect("a security webhook");
    assert_eq!(event["data"]["change"], "allowed_networks");
    assert_eq!(event["data"]["by"], "Grace Hopper");
}

#[tokio::test]
async fn agents_and_portal_sign_ins_meet_the_organizations_and_projects_lists() {
    let env = env().await;
    let org = env.owner.org_id.clone();
    let agent =
        common::clients::agent_with(&env.app, &env.owner.cookie, &org, &["project.view"]).await;
    let signed_in = common::clients::portal(&env.app, &env.owner.cookie, &env.project).await;
    let project_path = format!("/orgs/{org}/projects/{}", env.project);
    let org_path = format!("/orgs/{org}");
    let agent_refused = |a: &Answer, address: &str| {
        assert_eq!(a.status, StatusCode::FORBIDDEN, "{:?}", a.body);
        assert_eq!(a.body["error"]["type"], "permission_denied");
        assert_eq!(
            a.message(),
            format!("This agent is not allowed from `{address}` here; ask an admin to add it.")
        );
    };
    let ping = |token: String, peer: &'static str| {
        let req = Request::builder()
            .method("POST")
            .uri(format!("/mcp/{}", env.project))
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .header("accept", "application/json, text/event-stream")
            .header("mcp-protocol-version", "2025-11-25")
            .body(Body::from(
                json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }).to_string(),
            ))
            .unwrap();
        send(&env.app, req, peer, None)
    };
    let through_mcp = |peer: &'static str| {
        let req = Request::builder()
            .method("POST")
            .uri("/mcp")
            .header("authorization", format!("Bearer {}", agent.access_token()))
            .header("content-type", "application/json")
            .body(Body::from(
                json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": "get_project", "arguments": { "org": org, "project": env.project, "agent_model": "claude" } } })
                    .to_string(),
            ))
            .unwrap();
        send(&env.app, req, peer, None)
    };

    for peer in ["198.51.100.1", "2001:db8::1"] {
        let open = platform(&env.app, agent.access_token(), &project_path, peer).await;
        assert_eq!(open.status, StatusCode::OK, "no list: {:?}", open.body);
    }
    set(&env, "/security", &["203.0.113.0/24"]).await;
    platform(&env.app, agent.access_token(), &project_path, "203.0.113.7")
        .await
        .expect(StatusCode::OK);
    agent_refused(
        &platform(
            &env.app,
            agent.access_token(),
            &project_path,
            "198.51.100.1",
        )
        .await,
        "198.51.100.1",
    );
    agent_refused(
        &platform(&env.app, agent.access_token(), &org_path, "198.51.100.1").await,
        "198.51.100.1",
    );
    let called = through_mcp("198.51.100.1").await.expect(StatusCode::OK);
    assert_eq!(called.body["result"]["isError"], true, "{:?}", called.body);
    assert!(
        called.body["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("This agent is not allowed from `198.51.100.1` here"),
        "{:?}",
        called.body
    );
    let inside = through_mcp("203.0.113.7").await.expect(StatusCode::OK);
    assert_eq!(inside.body["result"]["isError"], false, "{:?}", inside.body);

    ping(signed_in.access_token().to_owned(), "203.0.113.7")
        .await
        .expect(StatusCode::OK);
    let outside = ping(signed_in.access_token().to_owned(), "198.51.100.1").await;
    assert_eq!(outside.status, StatusCode::FORBIDDEN, "{:?}", outside.body);
    assert_eq!(outside.body["error"]["type"], "permission_denied");
    assert_eq!(
        outside.message(),
        "This sign-in is not allowed from `198.51.100.1`; ask an admin to add it."
    );

    set(
        &env,
        &format!("/projects/{}", env.project),
        &["203.0.113.8/32"],
    )
    .await;
    agent_refused(
        &platform(&env.app, agent.access_token(), &project_path, "203.0.113.7").await,
        "203.0.113.7",
    );
    platform(&env.app, agent.access_token(), &org_path, "203.0.113.7")
        .await
        .expect(StatusCode::OK);
    platform(&env.app, agent.access_token(), &project_path, "203.0.113.8")
        .await
        .expect(StatusCode::OK);
    assert_eq!(
        ping(signed_in.access_token().to_owned(), "203.0.113.7")
            .await
            .status,
        StatusCode::FORBIDDEN,
        "the changed project list reaches a cached sign-in at once"
    );
    ping(signed_in.access_token().to_owned(), "203.0.113.8")
        .await
        .expect(StatusCode::OK);

    set(&env, &format!("/projects/{}", env.project), &[]).await;
    set(&env, "/security", &[]).await;
    platform(
        &env.app,
        agent.access_token(),
        &project_path,
        "198.51.100.1",
    )
    .await
    .expect(StatusCode::OK);
    ping(signed_in.access_token().to_owned(), "198.51.100.1")
        .await
        .expect(StatusCode::OK);
}
