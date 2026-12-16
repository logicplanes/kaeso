#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use crate::common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use common::{App, Owner};
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};

#[derive(Clone, Debug)]
struct Operation {
    method: Method,
    path: String,
    access: String,
}

impl Operation {
    fn at(&self, org: &str, project: &str) -> String {
        fill(
            &self
                .path
                .trim_start_matches("/platform/v1")
                .replace("{org}", org)
                .replace("{project}", project),
        )
    }

    fn public(&self) -> bool {
        self.access == "public"
    }

    fn for_sessions_or_admins(&self) -> bool {
        let rest = self.path.trim_start_matches("/platform/v1/");
        matches!(
            self.access.as_str(),
            "session" | "account" | "instance_admin"
        ) || rest.starts_with("instance/")
            || rest == "me"
            || rest.starts_with("me/")
    }
}

impl std::fmt::Display for Operation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.method, self.path)
    }
}

fn fill(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    let mut rest = path;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let end = rest[start..].find('}').unwrap() + start;
        out.push_str(if rest[start..end].starts_with("{*") {
            "x0/x1"
        } else {
            "x0"
        });
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

fn operations() -> Vec<Operation> {
    let doc = serde_json::to_value(kaeso_server::platform::openapi()).unwrap();
    let mut out = Vec::new();
    for (path, item) in doc["paths"].as_object().unwrap() {
        for (method, op) in item.as_object().unwrap() {
            out.push(Operation {
                method: method.to_uppercase().parse().unwrap(),
                path: path.clone(),
                access: op["x-kaeso-access"].as_str().unwrap().to_owned(),
            });
        }
    }
    assert!(out.len() > 300, "only {} operations", out.len());
    out
}

fn body_for(method: &Method) -> Option<Value> {
    (method != Method::GET && method != Method::DELETE).then(|| json!({}))
}

async fn as_key(app: &App, op: &Operation, path: &str, key: &str) -> common::Resp {
    app.with_key(op.method.clone(), path, body_for(&op.method), key)
        .await
}

async fn as_session(app: &App, op: &Operation, path: &str, cookie: Option<&str>) -> common::Resp {
    app.call(op.method.clone(), path, body_for(&op.method), cookie)
        .await
}

async fn created(app: &App, path: &str, body: Value, cookie: &str) -> (String, String) {
    let r = app
        .post(path, body, Some(cookie))
        .await
        .expect_status(StatusCode::CREATED);
    (
        r.body["id"].as_str().unwrap().to_owned(),
        r.body["secret"].as_str().unwrap().to_owned(),
    )
}

struct Keys {
    org_archived: String,
    org_disabled: String,
    org_expiring: String,
    project_archived: String,
    project_disabled: String,
    project_expiring: String,
    signed_out: String,
}

async fn keys(app: &App, owner: &Owner, project: &str) -> Keys {
    let org = &owner.org_id;
    let org_keys = format!("/orgs/{org}/platform-keys");
    let project_keys = format!("/orgs/{org}/projects/{project}/keys");
    let org_key = |name: &'static str| json!({ "name": name });
    let project_key = |name: &'static str| json!({ "name": name, "access": "both" });
    let (archived, org_archived) =
        created(app, &org_keys, org_key("archived"), &owner.cookie).await;
    let (disabled, org_disabled) =
        created(app, &org_keys, org_key("disabled"), &owner.cookie).await;
    let (_, org_expiring) = created(
        app,
        &org_keys,
        json!({ "name": "expiring", "expires_in_days": 1 }),
        &owner.cookie,
    )
    .await;
    let (p_archived, project_archived) =
        created(app, &project_keys, project_key("archived"), &owner.cookie).await;
    let (p_disabled, project_disabled) =
        created(app, &project_keys, project_key("disabled"), &owner.cookie).await;
    let (_, project_expiring) = created(
        app,
        &project_keys,
        json!({ "name": "expiring", "access": "both", "expires_in_days": 1 }),
        &owner.cookie,
    )
    .await;
    for key in [&org_archived, &org_disabled, &org_expiring] {
        app.with_key(Method::GET, &format!("/orgs/{org}/projects"), None, key)
            .await
            .expect_status(StatusCode::OK);
    }
    for key in [&project_archived, &project_disabled, &project_expiring] {
        app.with_key(
            Method::GET,
            &format!("/orgs/{org}/projects/{project}"),
            None,
            key,
        )
        .await
        .expect_status(StatusCode::OK);
        let models = Request::builder()
            .uri("/v1/models")
            .header(header::AUTHORIZATION, format!("Bearer {key}"))
            .body(Body::empty())
            .unwrap();
        assert_eq!(app.raw(models).await.status, StatusCode::OK);
    }
    for path in [
        format!("{org_keys}/{archived}/archive"),
        format!("{org_keys}/{disabled}/disable"),
        format!("{project_keys}/{p_archived}/archive"),
        format!("{project_keys}/{p_disabled}/disable"),
    ] {
        let r = app.post(&path, json!({}), Some(&owner.cookie)).await;
        assert!(r.status.is_success(), "{path}: {:?}", r.body);
    }

    let fresh = app
        .post(
            "/auth/password",
            json!({ "email": "owner@example.com", "password": common::PASSWORD }),
            None,
        )
        .await
        .expect_status(StatusCode::OK)
        .cookie()
        .unwrap();
    app.post("/auth/logout", json!({}), Some(&fresh))
        .await
        .expect_status(StatusCode::NO_CONTENT);
    Keys {
        org_archived,
        org_disabled,
        org_expiring,
        project_archived,
        project_disabled,
        project_expiring,
        signed_out: fresh,
    }
}

// Well formed, so it reaches the lookup by hash rather than being refused by its shape.
fn made_up(prefix: &str) -> String {
    format!("{prefix}{}", "0".repeat(48))
}

fn refused_as_unknown(r: &common::Resp, what: &str) {
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{what}: {:?}", r.body);
    assert_eq!(
        r.body["error"]["type"], "authentication",
        "{what}: {:?}",
        r.body
    );
}

#[tokio::test]
async fn every_platform_route_but_the_public_ones_refuses_callers_without_working_credentials() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let org = owner.org_id.clone();
    let project = common::first_project(&app, &owner).await;
    let k = keys(&app, &owner, &project).await;

    let mut checked = 0;
    for op in operations().iter().filter(|o| !o.public()) {
        let path = op.at(&org, &project);
        refused_as_unknown(
            &as_session(&app, op, &path, None).await,
            &format!("{op} without credentials"),
        );
        refused_as_unknown(
            &as_session(&app, op, &path, Some(&k.signed_out)).await,
            &format!("{op} with a signed-out session"),
        );
        for (what, key) in [
            ("an archived org key", &k.org_archived),
            ("a disabled org key", &k.org_disabled),
            ("an archived project key", &k.project_archived),
            ("a disabled project key", &k.project_disabled),
            ("a made-up project key", &made_up("sk-kso-")),
            ("a made-up org key", &made_up("sk-kso-org-")),
        ] {
            refused_as_unknown(
                &as_key(&app, op, &path, key).await,
                &format!("{op} with {what}"),
            );
        }
        checked += 1;
    }
    assert!(checked > 300, "only {checked} operations were checked");

    app.clock.advance(time::Duration::days(2));
    for op in operations().iter().filter(|o| !o.public()) {
        let path = op.at(&org, &project);
        for (what, key) in [
            ("an expired org key", &k.org_expiring),
            ("an expired project key", &k.project_expiring),
        ] {
            refused_as_unknown(
                &as_key(&app, op, &path, key).await,
                &format!("{op} with {what}"),
            );
        }
    }
    s.cleanup().await;
}

#[tokio::test]
async fn account_and_instance_routes_refuse_keys_and_instance_routes_refuse_people_who_are_not_instance_admins()
 {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let org = owner.org_id.clone();
    let project = common::first_project(&app, &owner).await;
    let (_, org_key) = created(
        &app,
        &format!("/orgs/{org}/platform-keys"),
        json!({ "name": "automation" }),
        &owner.cookie,
    )
    .await;
    let (_, project_key) = created(
        &app,
        &format!("/orgs/{org}/projects/{project}/keys"),
        json!({ "name": "script", "access": "both" }),
        &owner.cookie,
    )
    .await;
    let (member, _) = common::join_first_project(
        &app,
        &owner,
        json!({ "email": "member@example.com", "role": "admin" }),
        "Member",
    )
    .await;

    let mut checked = 0;
    for op in operations().iter().filter(|o| o.for_sessions_or_admins()) {
        let path = op.at(&org, &project);
        if op.public() {
            continue;
        }
        for (what, key) in [("an org key", &org_key), ("a project key", &project_key)] {
            let r = as_key(&app, op, &path, key).await;
            assert_eq!(
                r.status,
                StatusCode::FORBIDDEN,
                "{op} with {what}: {:?}",
                r.body
            );
            assert_eq!(r.body["error"]["type"], "permission_denied", "{op}");
        }
        if op.path.starts_with("/platform/v1/instance/") {
            let r = as_session(&app, op, &path, Some(&member)).await;
            assert_eq!(r.status, StatusCode::FORBIDDEN, "{op}: {:?}", r.body);
            assert_eq!(
                r.body["error"]["message"], "Only instance admins can do this.",
                "{op}"
            );
        }
        checked += 1;
    }
    assert!(checked > 60, "only {checked} operations were checked");

    s.cleanup().await;
}

fn model_routes() -> Vec<String> {
    let mut out = Vec::new();
    for source in [
        include_str!("../../src/model_api/mod.rs"),
        include_str!("../../src/model_api/gemini.rs"),
    ] {
        let mut rest = source;
        while let Some(at) = rest.find(".route(") {
            rest = &rest[at + ".route(".len()..];
            let trimmed = rest.trim_start();
            if let Some(literal) = trimmed.strip_prefix('"') {
                let end = literal.find('"').unwrap();
                out.push(fill(&literal[..end]));
            }
        }
    }
    for constant in ["MODELS", "DECISIONS", "PREFIX"] {
        let source = include_str!("../../src/model_api/gemini.rs");
        let start = source
            .find(&format!("const {constant}: &str = \""))
            .unwrap_or_else(|| panic!("gemini.rs has no `{constant}`"));
        let value = &source[start..];
        let value = &value[value.find('"').unwrap() + 1..];
        out.push(fill(&value[..value.find('"').unwrap()]));
    }
    // Wildcard routes read what follows them, so placeholders alone can be refused before the key
    // is looked at; these are paths apps really call there.
    out.extend(
        [
            "/v1/models/gemini-x:generateContent",
            "/v1beta/models/gemini-x:generateContent",
            "/v1beta/models/gemini-x:streamGenerateContent",
            "/v1/text-to-speech/voice1",
            "/v1/text-to-speech/voice1/stream",
            "/v1/text-to-dialogue/stream",
            "/v1/music/stream",
            "/v1/voice-changer/voice1",
            "/v1/voices/voice1",
        ]
        .map(str::to_owned),
    );
    out.sort();
    out.dedup();
    assert!(out.len() > 50, "only {} model routes: {out:?}", out.len());
    out
}

async fn model_call(app: &App, method: &Method, path: &str, key: Option<&str>) -> common::Resp {
    let mut req = Request::builder()
        .method(method.clone())
        .uri(path)
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(key) = key {
        req = req.header(header::AUTHORIZATION, format!("Bearer {key}"));
    }
    let body = if method == Method::POST {
        Body::from(json!({ "model": "gpt-4o", "input": "hi" }).to_string())
    } else {
        Body::empty()
    };
    app.raw(req.body(body).unwrap()).await
}

// A request a route refuses before it looks at the key (a socket opened without an upgrade, a body
// it can't read) gets the same answer with any key; whatever it answers, it is never served.
fn never_served(r: &common::Resp, what: &str) {
    assert!(
        matches!(
            r.status,
            StatusCode::BAD_REQUEST
                | StatusCode::UNAUTHORIZED
                | StatusCode::FORBIDDEN
                | StatusCode::NOT_FOUND
                | StatusCode::METHOD_NOT_ALLOWED
                | StatusCode::UNSUPPORTED_MEDIA_TYPE
        ),
        "{what}: {} {:?}",
        r.status,
        r.body
    );
}

#[tokio::test]
async fn every_model_route_refuses_callers_without_a_working_key() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let project = common::first_project(&app, &owner).await;
    let k = keys(&app, &owner, &project).await;
    let (_, org_key) = created(
        &app,
        &format!("/orgs/{}/platform-keys", owner.org_id),
        json!({ "name": "automation" }),
        &owner.cookie,
    )
    .await;

    let mut asked = Vec::new();
    for path in model_routes() {
        for method in [Method::GET, Method::POST, Method::DELETE] {
            let what = format!("{method} {path}");
            let anonymous = model_call(&app, &method, &path, None).await;
            never_served(&anonymous, &format!("{what} without a key"));
            if anonymous.status != StatusCode::UNAUTHORIZED {
                continue;
            }
            for (who, key) in [
                ("an archived key", &k.project_archived),
                ("a disabled key", &k.project_disabled),
                ("a made-up key", &made_up("sk-kso-")),
            ] {
                let r = model_call(&app, &method, &path, Some(key)).await;
                assert_eq!(
                    r.status,
                    StatusCode::UNAUTHORIZED,
                    "{what} with {who}: {:?}",
                    r.body
                );
            }
            let r = model_call(&app, &method, &path, Some(&org_key)).await;
            assert_eq!(
                r.status,
                StatusCode::FORBIDDEN,
                "{what} with an org key: {:?}",
                r.body
            );
            asked.push((method, path.clone()));
        }
    }
    let listed: Vec<String> = asked.iter().map(|(m, p)| format!("{m} {p}")).collect();
    insta::assert_snapshot!("model_routes_that_ask_for_a_key", listed.join("\n"));
    assert!(
        asked.len() > 50,
        "only {} model calls asked for a key",
        asked.len()
    );

    app.clock.advance(time::Duration::days(2));
    for (method, path) in &asked {
        let r = model_call(&app, method, path, Some(&k.project_expiring)).await;
        assert_eq!(
            r.status,
            StatusCode::UNAUTHORIZED,
            "{method} {path} with an expired key: {:?}",
            r.body
        );
    }
    s.cleanup().await;
}

#[tokio::test]
async fn the_mcp_servers_and_source_ingest_refuse_callers_without_a_working_key() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let project = common::first_project(&app, &owner).await;
    let k = keys(&app, &owner, &project).await;
    let ping = json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }).to_string();
    for path in ["/mcp".to_owned(), format!("/mcp/{project}")] {
        for key in [
            None,
            Some(k.project_archived.as_str()),
            Some(k.project_disabled.as_str()),
            Some(k.org_archived.as_str()),
            Some(made_up("sk-kso-").as_str()),
        ] {
            let mut req = Request::builder()
                .method(Method::POST)
                .uri(&path)
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::ACCEPT, "application/json, text/event-stream");
            if let Some(key) = key {
                req = req.header(header::AUTHORIZATION, format!("Bearer {key}"));
            }
            let r = app.raw(req.body(Body::from(ping.clone())).unwrap()).await;
            assert_eq!(
                r.status,
                StatusCode::UNAUTHORIZED,
                "{path} {key:?}: {:?}",
                r.body
            );
            assert!(
                r.headers.contains_key(header::WWW_AUTHENTICATE),
                "{path} {key:?}: {:?}",
                r.headers
            );
        }
    }
    let sources = format!("/orgs/{}/projects/{project}/sources", owner.org_id);
    let mut source_keys = Vec::new();
    for name in ["archived", "replaced"] {
        let made = app
            .post(
                &sources,
                json!({ "kind": "http", "name": name }),
                Some(&owner.cookie),
            )
            .await
            .expect_status(StatusCode::CREATED);
        let id = made.body["source"]["id"]
            .as_str()
            .or(made.body["id"].as_str())
            .unwrap()
            .to_owned();
        source_keys.push((id, made.body["key"].as_str().unwrap().to_owned()));
    }
    let events = |key: &str| {
        Request::builder()
            .method(Method::POST)
            .uri("/ingest/v1/events")
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::AUTHORIZATION, format!("Bearer {key}"))
            .body(Body::from(json!({ "requests": [] }).to_string()))
            .unwrap()
    };
    for (_, key) in &source_keys {
        let r = app.raw(events(key)).await;
        assert!(
            !matches!(r.status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN),
            "{:?}",
            r.body
        );
    }
    for (path, (id, _)) in ["archive", "rotate"].iter().zip(&source_keys) {
        let r = app
            .post(
                &format!("{sources}/{id}/{path}"),
                json!({}),
                Some(&owner.cookie),
            )
            .await;
        assert!(r.status.is_success(), "{path}: {:?}", r.body);
    }
    let (archived, replaced) = (&source_keys[0].1, &source_keys[1].1);
    for path in [
        "/ingest/otlp/v1/logs",
        "/ingest/otlp/v1/traces",
        "/ingest/otlp/v1/metrics",
        "/ingest/v1/events",
        "/ingest/v1/litellm",
        "/ingest/v1/antigravity",
    ] {
        for (key, status) in [
            (None, StatusCode::UNAUTHORIZED),
            (Some(k.project_archived.clone()), StatusCode::UNAUTHORIZED),
            (Some(k.org_disabled.clone()), StatusCode::UNAUTHORIZED),
            (Some(made_up("sk-kso-src-")), StatusCode::UNAUTHORIZED),
            (Some(replaced.clone()), StatusCode::UNAUTHORIZED),
            (Some(archived.clone()), StatusCode::FORBIDDEN),
        ] {
            let mut req = Request::builder()
                .method(Method::POST)
                .uri(path)
                .header(header::CONTENT_TYPE, "application/json");
            if let Some(key) = &key {
                req = req.header(header::AUTHORIZATION, format!("Bearer {key}"));
            }
            let r = app.raw(req.body(Body::from("{}")).unwrap()).await;
            assert_eq!(r.status, status, "{path} {key:?}: {:?}", r.body);
        }
    }
    s.cleanup().await;
}
