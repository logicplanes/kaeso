#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use common::{App, Owner};
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};

const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
const CHALLENGE: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
const REDIRECT: &str = "http://127.0.0.1:33418/callback";

struct Signed {
    client: String,
    access: String,
    refresh: String,
    agent: String,
}

fn form(pairs: &[(&str, &str)]) -> String {
    let mut s = url::form_urlencoded::Serializer::new(String::new());
    for (k, v) in pairs {
        s.append_pair(k, v);
    }
    s.finish()
}

async fn oauth_post(app: &App, path: &str, body: String) -> common::Resp {
    app.raw(
        Request::builder()
            .method(Method::POST)
            .uri(path)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(body))
            .unwrap(),
    )
    .await
}

async fn register(app: &App, name: &str) -> String {
    let r = app
        .raw(
            Request::builder()
                .method(Method::POST)
                .uri("/oauth/register")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "client_name": name, "redirect_uris": [REDIRECT], "token_endpoint_auth_method": "none" })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .expect_status(StatusCode::CREATED);
    r.body["client_id"].as_str().unwrap().to_owned()
}

fn location(r: &common::Resp) -> String {
    r.headers[header::LOCATION].to_str().unwrap().to_owned()
}

async fn authorize_url(app: &App, query: &str) -> common::Resp {
    app.raw(
        Request::builder()
            .uri(format!("/oauth/authorize?{query}"))
            .body(Body::empty())
            .unwrap(),
    )
    .await
}

async fn request_token(app: &App, client: &str) -> String {
    let q = form(&[
        ("response_type", "code"),
        ("client_id", client),
        ("redirect_uri", "http://127.0.0.1:50000/callback"),
        ("state", "st4te"),
        ("code_challenge", CHALLENGE),
        ("code_challenge_method", "S256"),
        ("resource", "https://kaeso.test/mcp"),
        ("scope", "kaeso"),
    ]);
    let r = authorize_url(app, &q).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{:?}", r.body);
    let to = location(&r);
    to.split_once("#request=").unwrap().1.to_owned()
}

fn grant(org: &str, org_rights: &[&str], project_rights: &[&str]) -> Value {
    json!({
        "preset": "builder",
        "customized": false,
        "instance": [],
        "account": ["account.view"],
        "orgs": [{
            "org": org,
            "included": true,
            "rights": org_rights,
            "projects": { "all": true, "rights": project_rights, "selected": [] }
        }],
        "future_orgs": null
    })
}

fn builder(org: &str) -> Value {
    grant(
        org,
        &[
            "org.view",
            "members.view",
            "usage.org.view",
            "costs.org.view",
        ],
        &[
            "project.view",
            "models.view",
            "limits.view",
            "usage.view",
            "costs.view",
        ],
    )
}

async fn approve(app: &App, cookie: &str, request: &str, grant: Value) -> common::Resp {
    app.post(
        "/me/agent-requests/approve",
        json!({ "request": request, "name": "Release helper", "grant": grant }),
        Some(cookie),
    )
    .await
}

fn query_of(url: &str) -> std::collections::HashMap<String, String> {
    let u = url::Url::parse(url).unwrap();
    u.query_pairs().into_owned().collect()
}

async fn exchange(app: &App, client: &str, code: &str) -> common::Resp {
    oauth_post(
        app,
        "/oauth/token",
        form(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("client_id", client),
            ("redirect_uri", "http://127.0.0.1:50000/callback"),
            ("code_verifier", VERIFIER),
        ]),
    )
    .await
}

async fn sign_in(app: &App, cookie: &str, grant: Value) -> Signed {
    let client = register(app, "Claude Code").await;
    let request = request_token(app, &client).await;
    let approved = approve(app, cookie, &request, grant)
        .await
        .expect_status(StatusCode::OK);
    let to = approved.body["redirect_to"].as_str().unwrap();
    let q = query_of(to);
    assert_eq!(q["state"], "st4te");
    assert_eq!(q["iss"], "https://kaeso.test");
    let tokens = exchange(app, &client, &q["code"])
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(tokens.body["token_type"], "Bearer");
    assert_eq!(tokens.body["expires_in"], 3600);
    Signed {
        client,
        access: tokens.body["access_token"].as_str().unwrap().to_owned(),
        refresh: tokens.body["refresh_token"].as_str().unwrap().to_owned(),
        agent: approved.body["agent"].as_str().unwrap().to_owned(),
    }
}

async fn mcp(app: &App, token: &str, method: &str, params: Value) -> common::Resp {
    app.raw(
        Request::builder()
            .method(Method::POST)
            .uri("/mcp")
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "application/json, text/event-stream")
            .body(Body::from(
                json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params })
                    .to_string(),
            ))
            .unwrap(),
    )
    .await
}

async fn tool(app: &App, token: &str, name: &str, args: Value) -> Value {
    let r = mcp(
        app,
        token,
        "tools/call",
        json!({ "name": name, "arguments": args }),
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(r.body["id"], 7, "{:?}", r.body);
    let result = r.body["result"].clone();
    meets_output_schema(name, &result);
    result
}

// Clients such as the official SDKs check `structuredContent` against the tool's output schema
// and refuse a result that doesn't match, so every call these tests make is checked the same way.
fn meets_output_schema(name: &str, result: &Value) {
    let Some(schema) = kaeso_server::mcp::tools::catalogue()
        .get(name)
        .and_then(|t| t.output_schema.clone())
    else {
        return;
    };
    if result["isError"] == true {
        return;
    }
    let structured = result.get("structuredContent");
    assert!(
        structured.is_some(),
        "{name} has an output schema but answered without structuredContent"
    );
    let structured = structured.unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    let errors: Vec<String> = validator
        .iter_errors(structured)
        .map(|e| e.to_string())
        .collect();
    assert!(errors.is_empty(), "{name}: {errors:?}\n{structured}");
}

async fn mcp_at(app: &App, token: &str, uri: &str, method: &str, params: Value) -> common::Resp {
    app.raw(
        Request::builder()
            .method(Method::POST)
            .uri(uri)
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "application/json, text/event-stream")
            .body(Body::from(
                json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params })
                    .to_string(),
            ))
            .unwrap(),
    )
    .await
}

async fn listed_at(app: &App, token: &str, uri: &str) -> Vec<String> {
    let r = mcp_at(app, token, uri, "tools/list", json!({}))
        .await
        .expect_status(StatusCode::OK);
    r.body["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_owned())
        .collect()
}

// Every tool the agent may use, whatever toolsets it lists.
async fn tool_names(app: &App, token: &str) -> Vec<String> {
    let r = mcp_at(app, token, "/mcp?toolsets=all", "tools/list", json!({}))
        .await
        .expect_status(StatusCode::OK);
    r.body["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_owned())
        .collect()
}

async fn setup() -> (TestServices, App, Owner) {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    (s, app, owner)
}

#[tokio::test]
async fn an_agent_discovers_signs_in_and_calls_tools_for_its_user() {
    let (_s, app, owner) = setup().await;
    let resource = app
        .raw(
            Request::builder()
                .uri("/.well-known/oauth-protected-resource/mcp")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(resource.body["resource"], "https://kaeso.test/mcp");
    assert_eq!(
        resource.body["authorization_servers"][0],
        "https://kaeso.test"
    );
    let server = app
        .raw(
            Request::builder()
                .uri("/.well-known/oauth-authorization-server")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(server.body["issuer"], "https://kaeso.test");
    assert_eq!(
        server.body["code_challenge_methods_supported"],
        json!(["S256"])
    );
    assert_eq!(
        server.body["registration_endpoint"],
        "https://kaeso.test/oauth/register"
    );

    let unauthenticated = app
        .raw(
            Request::builder()
                .method(Method::POST)
                .uri("/mcp")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .expect_status(StatusCode::UNAUTHORIZED);
    let challenge = unauthenticated.headers[header::WWW_AUTHENTICATE]
        .to_str()
        .unwrap();
    assert!(
        challenge.contains(
            "resource_metadata=\"https://kaeso.test/.well-known/oauth-protected-resource/mcp\""
        ),
        "{challenge}"
    );

    let client = register(&app, "Claude Code").await;
    let request = request_token(&app, &client).await;
    let viewed = app
        .post(
            "/me/agent-requests/view",
            json!({ "request": request }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(viewed.body["client"], "Claude Code");
    assert_eq!(viewed.body["redirect_host"], "127.0.0.1");

    let a = sign_in(&app, &owner.cookie, builder(&owner.org_id)).await;
    let init = mcp(&app, &a.access, "initialize", json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "claude-code", "version": "2.1.0" } }))
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(init.body["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(init.body["result"]["serverInfo"]["name"], "kaeso");
    assert!(init.body["result"]["capabilities"]["tools"].is_object());
    let note = app
        .raw(
            Request::builder()
                .method(Method::POST)
                .uri("/mcp")
                .header(header::AUTHORIZATION, format!("Bearer {}", a.access))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string(),
                ))
                .unwrap(),
        )
        .await;
    assert_eq!(note.status, StatusCode::ACCEPTED);

    let names = tool_names(&app, &a.access).await;
    assert!(names.contains(&"get_org_usage".to_owned()), "{names:?}");
    assert!(
        names.contains(&"get_project_models".to_owned()),
        "{names:?}"
    );
    assert!(
        !names.contains(&"post_org_projects".to_owned()),
        "not granted"
    );
    assert!(
        !names.iter().any(|n| n.starts_with("get_instance_")),
        "no instance rights"
    );
    assert!(
        !names.iter().any(|n| n.starts_with("get_me_agents")),
        "never a tool"
    );

    let org = tool(&app, &a.access, "get_org", json!({ "org": owner.org_id })).await;
    assert_eq!(org["isError"], false, "{org:?}");
    assert_eq!(org["structuredContent"]["name"], "Acme");
    assert!(
        names.iter().all(|n| n.len() <= 48),
        "{:?}",
        names.iter().max_by_key(|n| n.len())
    );
    assert!(
        !names.contains(&"get_orgs_org".to_owned()),
        "old names aren't listed"
    );
    let by_old_name = mcp(
        &app,
        &a.access,
        "tools/call",
        json!({ "name": "get_orgs_org", "arguments": { "org": owner.org_id } }),
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(by_old_name.body["error"]["code"], -32602);

    let refused = tool(
        &app,
        &a.access,
        "post_org_projects",
        json!({ "org": owner.org_id, "body": { "name": "New" } }),
    )
    .await;
    assert_eq!(refused["isError"], true);
    assert_eq!(
        refused["structuredContent"]["error"]["type"],
        "insufficient_rights"
    );
    assert_eq!(
        refused["structuredContent"]["error"]["right"],
        "projects.create"
    );
    let approve_url = refused["structuredContent"]["error"]["approve_url"]
        .as_str()
        .unwrap();
    assert!(
        approve_url.starts_with(&format!(
            "https://kaeso.test/settings/account/agents/{}?add=projects.create&org={}",
            a.agent, owner.org_id
        )),
        "{approve_url}"
    );

    let activity = app
        .get(&format!("/me/agents/{}/activity", a.agent), &owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    let calls = activity.body["data"].as_array().unwrap();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0]["tool"], "post_org_projects");
    assert_eq!(calls[1]["tool"], "get_org");
    assert_eq!(calls[0]["result"], "insufficient_rights");
    assert_eq!(calls[0]["status"], 403);
    assert_eq!(calls[0]["org_id"], owner.org_id);
    assert_eq!(calls[1]["result"], "ok");
}

#[tokio::test]
async fn what_no_agent_ever_gets_is_no_tool_and_is_refused_with_a_way_that_works() {
    let (_s, app, owner) = setup().await;
    let a = sign_in(
        &app,
        &owner.cookie,
        grant(&owner.org_id, &["org.view", "webhooks.view"], &[]),
    )
    .await;
    let found = tool(
        &app,
        &a.access,
        "describe_tools",
        json!({ "names": ["get_org_webhooks", "post_org_webhooks"] }),
    )
    .await;
    let found = &found["structuredContent"];
    assert_eq!(found["tools"][0]["name"], "get_org_webhooks", "{found}");
    assert_eq!(found["unknown"], json!(["post_org_webhooks"]));
    let called = mcp(
        &app,
        &a.access,
        "tools/call",
        json!({ "name": "post_org_webhooks", "arguments": { "org": owner.org_id, "body": {} } }),
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(
        called.body["error"]["message"],
        "Unknown tool: post_org_webhooks."
    );

    let post = async |path: String| {
        app.raw(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/platform/v1/orgs/{}/{path}", owner.org_id))
                .header(header::AUTHORIZATION, format!("Bearer {}", a.access))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .expect_status(StatusCode::FORBIDDEN)
    };
    for (path, right, message) in [
        (
            "webhooks",
            "webhooks.manage",
            "Agents never get `webhooks.manage`; do this in the console or with a platform key.",
        ),
        (
            "ownership-transfer",
            "org.ownership.transfer",
            "Agents never get `org.ownership.transfer`; do this in the console.",
        ),
        (
            "projects",
            "projects.create",
            "This agent doesn't have `projects.create`; its user can grant it in the console.",
        ),
    ] {
        let refused = post(path.to_owned()).await;
        assert_eq!(refused.body["error"]["right"], right, "{path}");
        assert_eq!(refused.body["error"]["message"], message, "{path}");
    }
}

#[tokio::test]
async fn tokens_rotate_and_a_reused_refresh_token_ends_the_sign_in() {
    let (_s, app, owner) = setup().await;
    let a = sign_in(&app, &owner.cookie, builder(&owner.org_id)).await;
    let refresh = |token: String| {
        let client = a.client.clone();
        let app = &app;
        async move {
            oauth_post(
                app,
                "/oauth/token",
                form(&[
                    ("grant_type", "refresh_token"),
                    ("refresh_token", &token),
                    ("client_id", &client),
                ]),
            )
            .await
        }
    };
    let next = refresh(a.refresh.clone())
        .await
        .expect_status(StatusCode::OK);
    let newer = next.body["refresh_token"].as_str().unwrap().to_owned();
    assert_ne!(newer, a.refresh);
    assert_eq!(next.headers[header::CACHE_CONTROL], "no-store");
    let replay = refresh(a.refresh.clone())
        .await
        .expect_status(StatusCode::BAD_REQUEST);
    assert_eq!(replay.body["error"], "invalid_grant");
    refresh(newer).await.expect_status(StatusCode::BAD_REQUEST);
    let still = mcp(
        &app,
        next.body["access_token"].as_str().unwrap(),
        "ping",
        json!({}),
    )
    .await;
    assert_eq!(
        still.status,
        StatusCode::UNAUTHORIZED,
        "the whole sign-in ended"
    );
}

async fn approved_code(app: &App, owner: &Owner, client: &str) -> String {
    let request = request_token(app, client).await;
    let approved = approve(app, &owner.cookie, &request, builder(&owner.org_id))
        .await
        .expect_status(StatusCode::OK);
    query_of(approved.body["redirect_to"].as_str().unwrap())["code"].clone()
}

#[tokio::test]
async fn a_token_request_without_redirect_uri_signs_in_and_a_different_one_is_refused() {
    let (_s, app, owner) = setup().await;
    let client = register(&app, "OAuth 2.1 agent").await;
    let without = approved_code(&app, &owner, &client).await;
    let tokens = oauth_post(
        &app,
        "/oauth/token",
        form(&[
            ("grant_type", "authorization_code"),
            ("code", &without),
            ("client_id", &client),
            ("code_verifier", VERIFIER),
        ]),
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(tokens.body["token_type"], "Bearer");
    let elsewhere = approved_code(&app, &owner, &client).await;
    let refused = oauth_post(
        &app,
        "/oauth/token",
        form(&[
            ("grant_type", "authorization_code"),
            ("code", &elsewhere),
            ("client_id", &client),
            ("redirect_uri", "http://127.0.0.1:50001/elsewhere"),
            ("code_verifier", VERIFIER),
        ]),
    )
    .await
    .expect_status(StatusCode::BAD_REQUEST);
    assert_eq!(
        refused.body["error_description"],
        "`redirect_uri` differs from the one authorized."
    );
}

#[tokio::test]
async fn codes_need_the_right_verifier_client_and_redirect_once() {
    let (_s, app, owner) = setup().await;
    let client = register(&app, "Codex").await;
    let request = request_token(&app, &client).await;
    let approved = approve(&app, &owner.cookie, &request, builder(&owner.org_id))
        .await
        .expect_status(StatusCode::OK);
    let code = query_of(approved.body["redirect_to"].as_str().unwrap())["code"].clone();
    let wrong_verifier = oauth_post(
        &app,
        "/oauth/token",
        form(&[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("client_id", &client),
            ("redirect_uri", "http://127.0.0.1:50000/callback"),
            ("code_verifier", &"a".repeat(43)),
        ]),
    )
    .await
    .expect_status(StatusCode::BAD_REQUEST);
    assert_eq!(wrong_verifier.body["error"], "invalid_grant");
    let reused = exchange(&app, &client, &code)
        .await
        .expect_status(StatusCode::BAD_REQUEST);
    assert_eq!(
        reused.body["error"], "invalid_grant",
        "a code works once, even after a failure"
    );
    let again = approve(&app, &owner.cookie, &request, builder(&owner.org_id)).await;
    assert_eq!(
        again.status,
        StatusCode::NOT_FOUND,
        "a request is used once"
    );

    let other = register(&app, "Other").await;
    let request = request_token(&app, &client).await;
    let approved = approve(&app, &owner.cookie, &request, builder(&owner.org_id))
        .await
        .expect_status(StatusCode::OK);
    let code = query_of(approved.body["redirect_to"].as_str().unwrap())["code"].clone();
    let stolen = exchange(&app, &other, &code)
        .await
        .expect_status(StatusCode::UNAUTHORIZED);
    assert_eq!(stolen.body["error"], "invalid_client");
}

#[tokio::test]
async fn an_agent_whose_registration_is_gone_signs_in_again_from_its_own_machine() {
    let (_s, app, owner) = setup().await;
    let gone = "cli_00000000000000000000000001";
    let request = request_token(&app, gone).await;
    let viewed = app
        .post(
            "/me/agent-requests/view",
            json!({ "request": request }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(viewed.body["client"], "MCP client");
    assert_eq!(viewed.body["redirect_host"], "127.0.0.1");
    let again = request_token(&app, gone).await;
    assert_ne!(again, request);
    let remote = authorize_url(
        &app,
        &form(&[
            ("client_id", "cli_00000000000000000000000002"),
            ("redirect_uri", "https://agent.example/cb"),
            ("response_type", "code"),
        ]),
    )
    .await;
    assert_eq!(
        location(&remote),
        "https://kaeso.test/authorize#error=invalid_client"
    );
}

#[tokio::test]
async fn authorize_refuses_bad_requests_without_leaking_to_strangers() {
    let (_s, app, _owner) = setup().await;
    let unknown = authorize_url(
        &app,
        "response_type=code&client_id=cli_00000000000000000000000000",
    )
    .await;
    assert_eq!(
        location(&unknown),
        "https://kaeso.test/authorize#error=invalid_client"
    );
    let client = register(&app, "Claude Code").await;
    let elsewhere = authorize_url(
        &app,
        &form(&[
            ("client_id", &client),
            ("redirect_uri", "https://evil.example/cb"),
            ("response_type", "code"),
        ]),
    )
    .await;
    assert_eq!(
        location(&elsewhere),
        "https://kaeso.test/authorize#error=invalid_redirect_uri"
    );
    for (bad, error) in [
        (
            form(&[
                ("client_id", &client),
                ("redirect_uri", REDIRECT),
                ("response_type", "token"),
            ]),
            "unsupported_response_type",
        ),
        (
            form(&[
                ("client_id", &client),
                ("redirect_uri", REDIRECT),
                ("response_type", "code"),
                ("code_challenge", CHALLENGE),
                ("code_challenge_method", "plain"),
            ]),
            "invalid_request",
        ),
        (
            form(&[
                ("client_id", &client),
                ("redirect_uri", REDIRECT),
                ("response_type", "code"),
                ("code_challenge", CHALLENGE),
                ("code_challenge_method", "S256"),
                ("resource", "https://other.example/mcp"),
            ]),
            "invalid_target",
        ),
        (
            form(&[
                ("client_id", &client),
                ("redirect_uri", REDIRECT),
                ("response_type", "code"),
                ("code_challenge", CHALLENGE),
                ("code_challenge_method", "S256"),
                ("scope", "admin"),
            ]),
            "invalid_scope",
        ),
    ] {
        let r = authorize_url(&app, &bad).await;
        assert_eq!(
            location(&r),
            format!("https://kaeso.test/authorize#error={error}")
        );
    }
    let bad_redirect = app
        .raw(
            Request::builder()
                .method(Method::POST)
                .uri("/oauth/register")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "redirect_uris": ["http://evil.example/cb"] }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .expect_status(StatusCode::BAD_REQUEST);
    assert_eq!(bad_redirect.body["error"], "invalid_redirect_uri");
}

#[tokio::test]
async fn an_agent_never_exceeds_its_user_or_the_policies() {
    let (_s, app, owner) = setup().await;
    let (member, member_id) = common::join_first_project(
        &app,
        &owner,
        json!({ "email": "dev@example.com", "role": "developer" }),
        "Dev",
    )
    .await;
    let developer = grant(
        &owner.org_id,
        &["org.view", "members.view", "usage.org.view"],
        &["project.view", "models.view", "usage.view"],
    );
    let a = sign_in(&app, &member, developer).await;
    let projects = tool(
        &app,
        &a.access,
        "get_org_projects",
        json!({ "org": owner.org_id }),
    )
    .await;
    assert_eq!(projects["isError"], false, "{projects:?}");

    app.call(
        Method::PATCH,
        &format!("/orgs/{}/members/{member_id}", owner.org_id),
        Some(json!({ "role": "member" })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    let usage = tool(
        &app,
        &a.access,
        "get_org_usage",
        json!({ "org": owner.org_id }),
    )
    .await;
    assert_eq!(
        usage["structuredContent"]["error"]["right"], "usage.org.view",
        "the user lost it, so the agent did"
    );
    assert!(
        !tool_names(&app, &a.access)
            .await
            .contains(&"get_org_usage".to_owned())
    );

    app.call(
        Method::PUT,
        &format!("/orgs/{}/security/agents", owner.org_id),
        Some(json!({ "allowed": false, "max": "full" })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    let closed = tool(&app, &a.access, "get_org", json!({ "org": owner.org_id })).await;
    assert_eq!(closed["isError"], true);
    assert!(
        closed["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("doesn't allow agents"),
        "{closed:?}"
    );

    app.call(
        Method::PUT,
        "/instance/settings/agents",
        Some(json!({ "allowed": false, "max": "configure" })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    let off = mcp(&app, &a.access, "ping", json!({})).await;
    assert_eq!(off.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn the_org_policy_caps_rights_and_only_sessions_change_policies() {
    let (_s, app, owner) = setup().await;
    let a = sign_in(
        &app,
        &owner.cookie,
        grant(
            &owner.org_id,
            &["org.view", "members.view", "projects.create"],
            &["project.view"],
        ),
    )
    .await;
    assert!(
        tool_names(&app, &a.access)
            .await
            .contains(&"post_org_projects".to_owned())
    );
    app.call(
        Method::PUT,
        &format!("/orgs/{}/security/agents", owner.org_id),
        Some(json!({ "allowed": true, "max": "observer" })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    assert!(
        !tool_names(&app, &a.access)
            .await
            .contains(&"post_org_projects".to_owned())
    );
    let policy = app
        .get(
            &format!("/orgs/{}/security/agents", owner.org_id),
            &owner.cookie,
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(policy.body, json!({ "allowed": true, "max": "observer" }));
    let by_agent = app
        .raw(
            Request::builder()
                .method(Method::PUT)
                .uri(format!(
                    "/platform/v1/orgs/{}/security/agents",
                    owner.org_id
                ))
                .header(header::AUTHORIZATION, format!("Bearer {}", a.access))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "allowed": true, "max": "full" }).to_string(),
                ))
                .unwrap(),
        )
        .await;
    assert_eq!(by_agent.status, StatusCode::FORBIDDEN);
    for path in ["/me/agents", "/me/sessions"] {
        let r = app
            .raw(
                Request::builder()
                    .uri(format!("/platform/v1{path}"))
                    .header(header::AUTHORIZATION, format!("Bearer {}", a.access))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{path}");
        assert_eq!(
            r.body["error"]["message"],
            "Agents can't do this; it needs a console session."
        );
    }
}

#[tokio::test]
async fn agent_role_changes_explain_why_tools_use_needs_the_console() {
    let (_s, app, owner) = setup().await;
    let a = sign_in(
        &app,
        &owner.cookie,
        grant(
            &owner.org_id,
            &["org.view", "roles.manage"],
            &["project.view", "tools.view"],
        ),
    )
    .await;
    let rights = json!(["project.view", "tools.view", "tools.use"]);
    let role = json!({ "scope": "project", "name": "Tool caller", "rights": rights });
    let path = format!("/orgs/{}/roles", owner.org_id);
    let created = app
        .post(
            &path,
            json!({ "scope": "project", "name": "Tool reader", "rights": ["project.view", "tools.view"] }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let id = created.body["id"].as_str().unwrap();
    let hint =
        "Use the console for roles with `tools.use` because CLI and MCP agents can't grant it.";
    for (name, args) in [
        (
            "post_org_roles",
            json!({ "org": owner.org_id, "body": role }),
        ),
        (
            "patch_org_role",
            json!({ "org": owner.org_id, "role": id, "body": { "rights": rights } }),
        ),
    ] {
        let result = tool(&app, &a.access, name, args).await;
        let error = &result["structuredContent"]["error"];
        assert_eq!(error["type"], "permission_denied", "{result:?}");
        assert_eq!(error["message"], hint);
    }
    let other = tool(
        &app,
        &a.access,
        "patch_org_role",
        json!({ "org": owner.org_id, "role": id, "body": { "rights": ["project.view", "tools.view", "tools.manage"] } }),
    )
    .await;
    assert_eq!(
        other["structuredContent"]["error"]["message"],
        "You can't grant `tools.manage`: you don't hold it yourself."
    );
    let saved = app
        .call(
            Method::PATCH,
            &format!("{path}/{id}"),
            Some(json!({ "rights": rights })),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(saved.body["rights"], rights);
    let rename = tool(
        &app,
        &a.access,
        "patch_org_role",
        json!({ "org": owner.org_id, "role": id, "body": { "name": "New name" } }),
    )
    .await;
    assert_eq!(rename["structuredContent"]["error"]["message"], hint);
}

#[tokio::test]
async fn consent_refuses_what_agents_may_never_have() {
    let (_s, app, owner) = setup().await;
    let client = register(&app, "Cursor").await;
    let request = request_token(&app, &client).await;
    let sso = approve(
        &app,
        &owner.cookie,
        &request,
        grant(&owner.org_id, &["org.view", "security.sso.manage"], &[]),
    )
    .await;
    assert_eq!(sso.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        sso.body["error"]["message"],
        "`security.sso.manage` can't be given to agents."
    );
    let tools = approve(
        &app,
        &owner.cookie,
        &request,
        grant(
            &owner.org_id,
            &["org.view"],
            &["project.view", "tools.view", "tools.use"],
        ),
    )
    .await;
    assert_eq!(tools.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        tools.body["error"]["message"],
        "`tools.use` can't be given to agents."
    );
    let mut g = builder(&owner.org_id);
    g["instance"] = json!([
        "instance.updates.apply",
        "instance.updates.manage",
        "instance.system.view"
    ]);
    let apply = approve(&app, &owner.cookie, &request, g).await;
    assert_eq!(
        apply.status,
        StatusCode::BAD_REQUEST,
        "the default policy allows Configure only"
    );
    assert!(
        apply.body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("instance.updates.apply")
    );

    let (member, _) = common::join_first_project(
        &app,
        &owner,
        json!({ "email": "m@example.com", "role": "member" }),
        "M",
    )
    .await;
    let mut g = builder(&owner.org_id);
    g["instance"] = json!(["instance.system.view"]);
    let not_admin = approve(&app, &member, &request, g).await;
    assert_eq!(not_admin.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        not_admin.body["error"]["message"],
        "Only instance admins can give an agent instance rights."
    );
    let beyond = approve(&app, &member, &request, builder(&owner.org_id)).await;
    assert_eq!(
        beyond.status,
        StatusCode::BAD_REQUEST,
        "a member holds no usage rights"
    );
}

#[tokio::test]
async fn sensitive_rights_need_a_recent_sign_in_and_instance_rights_reach_the_instance() {
    let (_s, app, owner) = setup().await;
    app.clock.advance(time::Duration::minutes(20));
    let client = register(&app, "Claude Code").await;
    let request = request_token(&app, &client).await;
    let mut g = builder(&owner.org_id);
    g["account"] = json!(["account.view", "account.keys.view", "account.keys.manage"]);
    let stale = approve(&app, &owner.cookie, &request, g).await;
    assert_eq!(stale.status, StatusCode::FORBIDDEN);
    assert_eq!(stale.error_type(), "recent_sign_in_required");
    let mut g = builder(&owner.org_id);
    g["instance"] = json!(["instance.system.view", "instance.audit_log.view"]);
    let a = approve(&app, &owner.cookie, &request, g)
        .await
        .expect_status(StatusCode::OK);
    let q = query_of(a.body["redirect_to"].as_str().unwrap());
    let tokens = exchange(&app, &client, &q["code"])
        .await
        .expect_status(StatusCode::OK);
    let access = tokens.body["access_token"].as_str().unwrap();
    let names = tool_names(&app, access).await;
    assert!(names.contains(&"get_instance_system".to_owned()));
    assert!(names.contains(&"get_instance_audit_log".to_owned()));
    assert!(!names.contains(&"get_instance_users".to_owned()));
    let system = tool(&app, access, "get_instance_system", json!({})).await;
    assert_eq!(system["isError"], false, "{system:?}");
    let users = tool(&app, access, "get_instance_users", json!({})).await;
    assert_eq!(
        users["structuredContent"]["error"]["right"],
        "instance.users.view"
    );
}

#[tokio::test]
async fn audit_logs_name_the_agent_and_filter_by_agents() {
    let (_s, app, owner) = setup().await;
    let a = sign_in(
        &app,
        &owner.cookie,
        grant(
            &owner.org_id,
            &[
                "org.view",
                "members.view",
                "projects.create",
                "audit_log.view",
            ],
            &["project.view"],
        ),
    )
    .await;
    let made = tool(
        &app,
        &a.access,
        "post_org_projects",
        json!({ "org": owner.org_id, "body": { "name": "Agent work" }, "agent_model": "gpt" }),
    )
    .await;
    assert_eq!(made["isError"], false, "{made:?}");
    let log = app
        .get(
            &format!("/orgs/{}/audit-log?by_agents=true", owner.org_id),
            &owner.cookie,
        )
        .await
        .expect_status(StatusCode::OK);
    let events = log.body["data"].as_array().unwrap();
    assert!(!events.is_empty());
    let e = &events[0];
    assert_eq!(e["action"], "project.create");
    assert_eq!(e["actor"]["kind"], "agent");
    assert_eq!(e["actor"]["id"], owner.user_id);
    assert_eq!(e["actor"]["agent"]["id"], a.agent);
    assert_eq!(e["actor"]["agent"]["name"], "Release helper");
    assert_eq!(e["actor"]["agent"]["model"], "gpt");
    assert!(events.iter().all(|e| e["actor"]["kind"] == "agent"));
    let all = app
        .get(&format!("/orgs/{}/audit-log", owner.org_id), &owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    assert!(all.body["data"].as_array().unwrap().len() > events.len());
    let instance = app
        .get("/instance/audit-log?action=agent.", &owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(instance.body["data"][0]["action"], "agent.authorize");
    assert_eq!(instance.body["data"][0]["actor"]["kind"], "user");

    let odd = tool(
        &app,
        &a.access,
        "get_org",
        json!({ "org": owner.org_id, "agent_model": "parrot" }),
    )
    .await;
    assert_eq!(odd["isError"], false, "{odd:?}");
    let viewed = app
        .get(&format!("/me/agents/{}", a.agent), &owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(viewed.body["model"], "unknown");
}

#[tokio::test]
async fn the_agents_tab_lists_renames_regrants_and_revokes() {
    let (_s, app, owner) = setup().await;
    let a = sign_in(&app, &owner.cookie, builder(&owner.org_id)).await;
    let listed = app
        .get("/me/agents", &owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    let agent = &listed.body["data"][0];
    assert_eq!(agent["id"], a.agent);
    assert_eq!(agent["client"], "Claude Code");
    assert_eq!(agent["model"], "unknown");
    assert_eq!(agent["grant"]["preset"], "builder");
    assert_eq!(
        agent["grant"]["orgs"][0]["rights"],
        json!([
            "org.view",
            "members.view",
            "usage.org.view",
            "costs.org.view"
        ])
    );
    assert!(agent.get("expires_at").is_none());

    let renamed = app
        .call(
            Method::PATCH,
            &format!("/me/agents/{}", a.agent),
            Some(json!({ "name": "Ops" })),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(renamed.body["name"], "Ops");
    assert_eq!(renamed.body["model"], "unknown");

    let mut more = builder(&owner.org_id);
    more["customized"] = json!(true);
    more["orgs"][0]["rights"] = json!([
        "org.view",
        "members.view",
        "usage.org.view",
        "costs.org.view",
        "projects.create"
    ]);
    let regranted = app
        .call(
            Method::PUT,
            &format!("/me/agents/{}/rights", a.agent),
            Some(more),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(regranted.body["grant"]["customized"], true);
    assert!(
        tool_names(&app, &a.access)
            .await
            .contains(&"post_org_projects".to_owned())
    );

    let org_view = app
        .get(&format!("/orgs/{}/agents", owner.org_id), &owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(org_view.body["data"][0]["id"], a.agent);
    assert_eq!(org_view.body["data"][0]["user"]["id"], owner.user_id);
    app.call(
        Method::DELETE,
        &format!("/orgs/{}/agents/{}", owner.org_id, a.agent),
        None,
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::NO_CONTENT);
    let closed = tool(&app, &a.access, "get_org", json!({ "org": owner.org_id })).await;
    assert_eq!(closed["isError"], true);
    assert_eq!(closed["structuredContent"]["error"]["type"], "not_found");

    app.call(
        Method::DELETE,
        &format!("/me/agents/{}", a.agent),
        None,
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::NO_CONTENT);
    assert_eq!(
        mcp(&app, &a.access, "ping", json!({})).await.status,
        StatusCode::UNAUTHORIZED
    );
    let empty = app
        .get("/me/agents", &owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(empty.body["data"], json!([]));
}

#[tokio::test]
async fn an_agent_keeps_working_until_it_goes_unused_for_ninety_days() {
    let (_s, app, owner) = setup().await;
    let a = sign_in(&app, &owner.cookie, builder(&owner.org_id)).await;
    let b = sign_in(&app, &owner.cookie, builder(&owner.org_id)).await;
    let refresh = |s: &Signed| {
        form(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", &s.refresh),
            ("client_id", &s.client),
        ])
    };
    app.clock.advance(time::Duration::days(60));
    let used = oauth_post(&app, "/oauth/token", refresh(&a))
        .await
        .expect_status(StatusCode::OK);
    assert!(used.body["access_token"].is_string());
    app.clock.advance(time::Duration::days(31));
    let unused = oauth_post(&app, "/oauth/token", refresh(&b))
        .await
        .expect_status(StatusCode::BAD_REQUEST);
    assert_eq!(unused.body["error"], "invalid_grant");
    let report = kaeso_server::jobs::cleanup::run(app.state.clone())
        .await
        .unwrap()
        .summary;
    assert!(report.contains("revoked 1 agents"), "{report}");
}

#[tokio::test]
async fn deny_sends_the_browser_back_with_access_denied() {
    let (_s, app, owner) = setup().await;
    let client = register(&app, "OpenCode").await;
    let request = request_token(&app, &client).await;
    let denied = app
        .post(
            "/me/agent-requests/deny",
            json!({ "request": request }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    let q = query_of(denied.body["redirect_to"].as_str().unwrap());
    assert_eq!(q["error"], "access_denied");
    assert_eq!(q["state"], "st4te");
    let used = app
        .post(
            "/me/agent-requests/view",
            json!({ "request": request }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(used.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_catalogue_names_instance_and_account_rights_presets_and_models() {
    let (_s, app, owner) = setup().await;
    let c = app
        .get("/me/agents/catalogue", &owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(c.body["presets"].as_array().unwrap().len(), 4);
    assert_eq!(c.body["presets"][1]["id"], "builder");
    assert_eq!(
        c.body["never_grantable"],
        json!([
            "org.ownership.transfer",
            "webhooks.manage",
            "security.sso.manage",
            "security.sso.require"
        ])
    );
    assert_eq!(
        c.body["instance"]["categories"][0]["rights"][0]["id"],
        "instance.system.view"
    );
    assert!(c.body["models"].as_array().unwrap().last() == Some(&json!("unknown")));
    let g = app
        .get("/me/agents/grantable", &owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(g.body["allowed"], true);
    assert_eq!(g.body["instance_max"], "configure");
    assert_eq!(g.body["orgs"][0]["id"], owner.org_id);
    assert!(
        !g.body["orgs"][0]["rights"]
            .as_array()
            .unwrap()
            .contains(&json!("security.sso.manage"))
    );
    assert!(!g.body["orgs"][0]["projects"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn mcp_speaks_json_rpc_and_refuses_strangers() {
    let (_s, app, owner) = setup().await;
    let a = sign_in(&app, &owner.cookie, builder(&owner.org_id)).await;
    let unknown = mcp(&app, &a.access, "prompts/list", json!({}))
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(unknown.body["error"]["code"], -32601);
    let no_tool = mcp(&app, &a.access, "tools/call", json!({ "name": "nope" })).await;
    assert_eq!(no_tool.body["error"]["code"], -32602);
    let bad_args = tool(
        &app,
        &a.access,
        "get_org",
        json!({ "org": owner.org_id, "extra": 1 }),
    )
    .await;
    assert_eq!(bad_args["isError"], true);
    let get = app
        .raw(Request::builder().uri("/mcp").body(Body::empty()).unwrap())
        .await;
    assert_eq!(get.status, StatusCode::METHOD_NOT_ALLOWED);
    let foreign = app
        .raw(
            Request::builder()
                .method(Method::POST)
                .uri("/mcp")
                .header(header::ORIGIN, "https://evil.example")
                .header(header::AUTHORIZATION, format!("Bearer {}", a.access))
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await;
    assert_eq!(foreign.status, StatusCode::FORBIDDEN);
    let old = app
        .raw(
            Request::builder()
                .method(Method::POST)
                .uri("/mcp")
                .header("mcp-protocol-version", "2024-01-01")
                .header(header::AUTHORIZATION, format!("Bearer {}", a.access))
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await;
    assert_eq!(old.status, StatusCode::BAD_REQUEST);
    let revoked = oauth_post(&app, "/oauth/revoke", form(&[("token", &a.refresh)])).await;
    assert_eq!(revoked.status, StatusCode::OK);
    assert_eq!(
        mcp(&app, &a.access, "ping", json!({})).await.status,
        StatusCode::UNAUTHORIZED
    );
}

fn refresh_form(s: &Signed) -> String {
    form(&[
        ("grant_type", "refresh_token"),
        ("refresh_token", &s.refresh),
        ("client_id", &s.client),
    ])
}

async fn stopped(app: &App, s: &Signed) -> bool {
    let call = mcp(app, &s.access, "ping", json!({})).await;
    let refresh = oauth_post(app, "/oauth/token", refresh_form(s)).await;
    call.status == StatusCode::UNAUTHORIZED
        && refresh.status == StatusCode::BAD_REQUEST
        && refresh.body["error"] == "invalid_grant"
}

#[tokio::test]
async fn agents_stop_when_every_session_of_their_user_ends() {
    let (_s, app, owner) = setup().await;
    let member_grant = grant(&owner.org_id, &["org.view"], &["project.view"]);
    let (ada, ada_id) = common::join_first_project(
        &app,
        &owner,
        json!({ "email": "ada@example.com", "role": "developer" }),
        "Ada",
    )
    .await;
    let (grace, grace_id) = common::join_first_project(
        &app,
        &owner,
        json!({ "email": "grace@example.com", "role": "developer" }),
        "Grace",
    )
    .await;
    let adas = sign_in(&app, &ada, member_grant.clone()).await;
    let graces = sign_in(&app, &grace, member_grant).await;
    let owners = sign_in(&app, &owner.cookie, builder(&owner.org_id)).await;

    app.post(
        &format!("/instance/users/{ada_id}/sessions/revoke"),
        json!({}),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::NO_CONTENT);
    assert!(stopped(&app, &adas).await, "ending the sessions");
    assert_eq!(
        mcp(&app, &graces.access, "ping", json!({})).await.status,
        StatusCode::OK,
        "another user's agent keeps working"
    );

    app.post(
        &format!("/instance/users/{grace_id}/reset-2fa"),
        json!({}),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::NO_CONTENT);
    assert!(stopped(&app, &graces).await, "resetting two-factor");

    let mails = app.mail.to("owner@example.com").len();
    app.post(
        "/auth/password-reset",
        json!({ "email": "owner@example.com" }),
        None,
    )
    .await;
    let reset = app.wait_for_token("owner@example.com", mails).await;
    app.post(
        "/auth/password-reset/verify",
        json!({ "token": reset, "password": "a brand new passphrase" }),
        None,
    )
    .await
    .expect_status(StatusCode::OK);
    assert!(stopped(&app, &owners).await, "resetting the password");
    let password = app
        .post(
            "/auth/password",
            json!({ "email": "owner@example.com", "password": "a brand new passphrase" }),
            None,
        )
        .await
        .expect_status(StatusCode::OK);
    let cookie = password.cookie().unwrap();
    let listed = app
        .get("/me/agents", &cookie)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(
        listed.body["data"],
        json!([]),
        "revoked, not only signed out"
    );
}

#[tokio::test]
async fn a_password_change_disconnects_agents_only_when_asked() {
    let (s, app, owner) = setup().await;
    let first = sign_in(&app, &owner.cookie, builder(&owner.org_id)).await;
    let changed = app
        .post(
            "/me/password",
            json!({ "current_password": common::PASSWORD, "new_password": "a second long passphrase" }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    let cookie = changed.cookie().unwrap();
    assert_eq!(
        mcp(&app, &first.access, "ping", json!({})).await.status,
        StatusCode::OK,
        "a plain password change keeps the agent"
    );

    let second = sign_in(&app, &cookie, builder(&owner.org_id)).await;
    let changed = app
        .post(
            "/me/password",
            json!({
                "current_password": "a second long passphrase",
                "new_password": "a third long passphrase",
                "revoke_agents": true,
            }),
            Some(&cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    let cookie = changed.cookie().unwrap();
    assert!(stopped(&app, &first).await, "the first agent");
    assert!(stopped(&app, &second).await, "the second agent");
    let listed = app
        .get("/me/agents", &cookie)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(listed.body["data"], json!([]));
    let who = app
        .get("/auth/session", &cookie)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(
        who.body["user"]["email"], "owner@example.com",
        "the caller stays signed in"
    );

    let audit = app
        .get("/instance/audit-log?action=user.password_change", &cookie)
        .await
        .expect_status(StatusCode::OK);
    let afters: Vec<&Value> = audit.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| &e["after"])
        .collect();
    assert_eq!(
        afters,
        [
            &json!({ "agents_revoked": 2, "portal_grants_revoked": 0 }),
            &Value::Null
        ]
    );
    s.cleanup().await;
}

#[tokio::test]
async fn a_reused_code_ends_the_tokens_it_was_exchanged_for() {
    let (_s, app, owner) = setup().await;
    let client = register(&app, "Codex").await;
    let request = request_token(&app, &client).await;
    let approved = approve(&app, &owner.cookie, &request, builder(&owner.org_id))
        .await
        .expect_status(StatusCode::OK);
    let code = query_of(approved.body["redirect_to"].as_str().unwrap())["code"].clone();
    let tokens = exchange(&app, &client, &code)
        .await
        .expect_status(StatusCode::OK);
    let signed = Signed {
        client: client.clone(),
        access: tokens.body["access_token"].as_str().unwrap().to_owned(),
        refresh: tokens.body["refresh_token"].as_str().unwrap().to_owned(),
        agent: approved.body["agent"].as_str().unwrap().to_owned(),
    };
    assert_eq!(
        mcp(&app, &signed.access, "ping", json!({})).await.status,
        StatusCode::OK
    );
    let replayed = exchange(&app, &client, &code)
        .await
        .expect_status(StatusCode::BAD_REQUEST);
    assert_eq!(replayed.body["error"], "invalid_grant");
    assert!(stopped(&app, &signed).await);
}

#[tokio::test]
async fn bad_requests_from_a_web_client_end_on_the_console_not_its_address() {
    let (_s, app, _owner) = setup().await;
    let web = "https://agent.example/cb";
    let registered = app
        .raw(
            Request::builder()
                .method(Method::POST)
                .uri("/oauth/register")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "client_name": "Web agent", "redirect_uris": [web] }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let client = registered.body["client_id"].as_str().unwrap().to_owned();
    for (bad, error) in [
        (
            form(&[
                ("client_id", &client),
                ("redirect_uri", web),
                ("response_type", "token"),
            ]),
            "unsupported_response_type",
        ),
        (
            form(&[
                ("client_id", &client),
                ("redirect_uri", web),
                ("response_type", "code"),
            ]),
            "invalid_request",
        ),
        (
            form(&[
                ("client_id", &client),
                ("redirect_uri", web),
                ("response_type", "code"),
                ("code_challenge", CHALLENGE),
                ("code_challenge_method", "S256"),
                ("scope", "admin"),
            ]),
            "invalid_scope",
        ),
    ] {
        let r = authorize_url(&app, &bad).await;
        assert_eq!(
            location(&r),
            format!("https://kaeso.test/authorize#error={error}")
        );
    }
    let good = authorize_url(
        &app,
        &form(&[
            ("client_id", &client),
            ("redirect_uri", web),
            ("response_type", "code"),
            ("code_challenge", CHALLENGE),
            ("code_challenge_method", "S256"),
        ]),
    )
    .await;
    assert!(location(&good).starts_with("https://kaeso.test/authorize#request="));
}

#[tokio::test]
async fn changing_instance_settings_and_updates_is_a_sensitive_grant() {
    let (_s, app, owner) = setup().await;
    app.clock.advance(time::Duration::minutes(20));
    let client = register(&app, "Claude Code").await;
    let request = request_token(&app, &client).await;
    for right in ["instance.settings.manage", "instance.updates.manage"] {
        let mut g = builder(&owner.org_id);
        g["instance"] = json!(["instance.system.view", right]);
        let stale = approve(&app, &owner.cookie, &request, g).await;
        assert_eq!(stale.status, StatusCode::FORBIDDEN, "{right}");
        assert_eq!(stale.error_type(), "recent_sign_in_required", "{right}");
    }
    let c = app
        .get("/me/agents/catalogue", &owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    let sensitive: Vec<&str> = c.body["instance"]["categories"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|cat| cat["rights"].as_array().unwrap())
        .filter(|r| r["sensitive"] == true)
        .map(|r| r["id"].as_str().unwrap())
        .collect();
    assert!(sensitive.contains(&"instance.settings.manage"));
    assert!(sensitive.contains(&"instance.updates.manage"));
}

async fn personal_key(app: &App, owner: &Owner, project: &str) -> String {
    let made = app
        .post(
            &format!("/orgs/{}/projects/{project}/keys", owner.org_id),
            json!({ "name": "mine" }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    made.body["id"].as_str().unwrap().to_owned()
}

async fn projects_of(app: &App, owner: &Owner) -> Vec<String> {
    app.get(&format!("/orgs/{}/projects", owner.org_id), &owner.cookie)
        .await
        .expect_status(StatusCode::OK)
        .body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap().to_owned())
        .collect()
}

fn with_keys(mut g: Value) -> Value {
    g["account"] = json!([
        "account.view",
        "account.keys.view",
        "account.keys.manage",
        "account.memberships.leave"
    ]);
    g
}

fn listed_ids(result: &Value) -> Vec<String> {
    assert_eq!(result["isError"], false, "{result:?}");
    result["structuredContent"]["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k["id"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn personal_keys_and_projects_stay_within_the_agents_grant() {
    let (_s, app, owner) = setup().await;
    app.post(
        &format!("/orgs/{}/projects", owner.org_id),
        json!({ "name": "Second" }),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::CREATED);
    let projects = projects_of(&app, &owner).await;
    assert_eq!(projects.len(), 2);
    let (first, second) = (&projects[0], &projects[1]);
    let key = personal_key(&app, &owner, second).await;

    let mut narrow = with_keys(grant(&owner.org_id, &["org.view"], &[]));
    narrow["orgs"][0]["projects"] = json!({
        "all": false,
        "rights": [],
        "selected": [{ "project": first, "rights": ["project.view", "keys.own.manage"] }]
    });
    let a = sign_in(&app, &owner.cookie, narrow).await;
    let seen = tool(
        &app,
        &a.access,
        "get_org_projects",
        json!({ "org": owner.org_id }),
    )
    .await;
    assert_eq!(listed_ids(&seen), vec![first.clone()], "only its project");
    let keys = tool(&app, &a.access, "get_me_keys", json!({})).await;
    assert!(listed_ids(&keys).is_empty(), "the key's project is closed");
    let one = tool(&app, &a.access, "get_me_key", json!({ "key": key })).await;
    assert_eq!(one["structuredContent"]["error"]["type"], "not_found");
    let disable = tool(
        &app,
        &a.access,
        "post_me_key_disable",
        json!({ "key": key }),
    )
    .await;
    assert_eq!(disable["structuredContent"]["error"]["type"], "not_found");

    let wide = with_keys(grant(
        &owner.org_id,
        &["org.view"],
        &["project.view", "keys.own.manage"],
    ));
    let b = sign_in(&app, &owner.cookie, wide).await;
    let keys = tool(&app, &b.access, "get_me_keys", json!({})).await;
    assert_eq!(listed_ids(&keys), vec![key.clone()]);
    let one = tool(&app, &b.access, "get_me_key", json!({ "key": key })).await;
    assert_eq!(one["isError"], false, "{one:?}");

    app.call(
        Method::PUT,
        &format!("/orgs/{}/security/agents", owner.org_id),
        Some(json!({ "allowed": false, "max": "full" })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    let keys = tool(&app, &b.access, "get_me_keys", json!({})).await;
    assert!(listed_ids(&keys).is_empty(), "the org refuses agents");
    let disable = tool(
        &app,
        &b.access,
        "post_me_key_disable",
        json!({ "key": key }),
    )
    .await;
    assert_eq!(
        disable["structuredContent"]["error"]["type"],
        "permission_denied"
    );
    let left = tool(
        &app,
        &b.access,
        "delete_me_membership",
        json!({ "org": owner.org_id }),
    )
    .await;
    assert_eq!(
        left["structuredContent"]["error"]["type"],
        "permission_denied"
    );
    let kept = app
        .get(&format!("/me/keys/{key}"), &owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    assert!(kept.body["disabled_at"].is_null());
}

#[tokio::test]
async fn an_agent_sees_only_the_orgs_and_projects_it_can_open() {
    let (_s, app, owner) = setup().await;
    app.post(
        &format!("/orgs/{}/projects", owner.org_id),
        json!({ "name": "Second" }),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::CREATED);
    let projects = projects_of(&app, &owner).await;
    let (first, second) = (&projects[0], &projects[1]);
    let elsewhere = app
        .post(
            "/me/orgs",
            json!({ "name": "Elsewhere" }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut g = grant(&owner.org_id, &["org.view", "members.view"], &[]);
    g["orgs"][0]["projects"] = json!({
        "all": false,
        "rights": [],
        "selected": [{ "project": first, "rights": ["project.view"] }]
    });
    g["orgs"].as_array_mut().unwrap().push(json!({
        "org": elsewhere,
        "included": false,
        "rights": [],
        "projects": { "all": true, "rights": [], "selected": [] }
    }));
    let a = sign_in(&app, &owner.cookie, g).await;

    let memberships = |result: Value| -> Vec<(String, Vec<String>)> {
        assert_eq!(result["isError"], false, "{result:?}");
        result["structuredContent"]["data"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| {
                let projects = m["projects"].as_array().unwrap().iter();
                (
                    m["org_id"].as_str().unwrap().to_owned(),
                    projects
                        .map(|p| p["id"].as_str().unwrap().to_owned())
                        .collect(),
                )
            })
            .collect()
    };
    let seen = tool(&app, &a.access, "get_me_memberships", json!({})).await;
    assert_eq!(
        memberships(seen),
        [(owner.org_id.clone(), vec![first.clone()])]
    );
    let rights = tool(
        &app,
        &a.access,
        "get_org_member_rights",
        json!({ "org": owner.org_id, "user": owner.user_id }),
    )
    .await;
    assert_eq!(rights["isError"], false, "{rights:?}");
    let shown: Vec<&str> = rights["structuredContent"]["projects"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["project"]["id"].as_str().unwrap())
        .collect();
    assert_eq!(shown, [first.as_str()]);

    let mine = app
        .get("/me/memberships", &owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(mine.body["data"].as_array().unwrap().len(), 2);
    assert_eq!(
        mine.body["data"][0]["projects"].as_array().unwrap().len(),
        2,
        "the console still sees {second}"
    );

    app.call(
        Method::PUT,
        &format!("/orgs/{}/security/agents", owner.org_id),
        Some(json!({ "allowed": false, "max": "full" })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    let seen = tool(&app, &a.access, "get_me_memberships", json!({})).await;
    assert!(memberships(seen).is_empty(), "the org refuses agents");
}

#[tokio::test]
async fn a_closed_org_cant_be_left_by_the_agent() {
    let (_s, app, owner) = setup().await;
    let (member, _) = common::join_first_project(
        &app,
        &owner,
        json!({ "email": "dev@example.com", "role": "developer" }),
        "Dev",
    )
    .await;
    let mut closed = with_keys(grant(&owner.org_id, &[], &[]));
    closed["orgs"][0]["included"] = json!(false);
    let a = sign_in(&app, &member, closed).await;
    let left = tool(
        &app,
        &a.access,
        "delete_me_membership",
        json!({ "org": owner.org_id }),
    )
    .await;
    assert_eq!(left["structuredContent"]["error"]["type"], "not_found");
    let still = app
        .get("/me/memberships", &member)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(still.body["data"][0]["org_id"], owner.org_id);
}

#[tokio::test]
async fn orgs_joined_later_show_as_open_and_stay_open_after_a_save() {
    let (_s, app, owner) = setup().await;
    let mut g = builder(&owner.org_id);
    g["future_orgs"] = json!({
        "rights": ["org.view", "members.view"],
        "project_rights": ["project.view", "models.view"]
    });
    let a = sign_in(&app, &owner.cookie, g).await;
    let made = app
        .post("/me/orgs", json!({ "name": "Later" }), Some(&owner.cookie))
        .await
        .expect_status(StatusCode::CREATED);
    let later = made.body["id"].as_str().unwrap().to_owned();
    let viewed = app
        .get(&format!("/me/agents/{}", a.agent), &owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    let orgs = viewed.body["grant"]["orgs"].as_array().unwrap();
    let shown = orgs.iter().find(|o| o["org"] == later).unwrap();
    assert_eq!(shown["included"], true);
    assert_eq!(shown["rights"], json!(["org.view", "members.view"]));
    assert_eq!(
        shown["projects"],
        json!({ "all": true, "rights": ["project.view", "models.view"], "selected": [] })
    );
    let saved = app
        .call(
            Method::PUT,
            &format!("/me/agents/{}/rights", a.agent),
            Some(viewed.body["grant"].clone()),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(saved.body["grant"], viewed.body["grant"]);
    let org = tool(&app, &a.access, "get_org", json!({ "org": later })).await;
    assert_eq!(org["isError"], false, "{org:?}");
}

fn from(peer: &str, mut req: Request<Body>) -> Request<Body> {
    let addr = std::net::SocketAddr::new(peer.parse().unwrap(), 40000);
    req.extensions_mut()
        .insert(axum::extract::ConnectInfo(addr));
    req
}

fn registration(redirect_uris: &[&str]) -> Request<Body> {
    Request::builder()
        .method(Method::POST)
        .uri("/oauth/register")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({ "client_name": "Stranger", "redirect_uris": redirect_uris }).to_string(),
        ))
        .unwrap()
}

#[tokio::test]
async fn errors_go_back_to_an_agent_only_once_someone_approved_it() {
    let (_s, app, owner) = setup().await;
    let scheme = "com.example.agent:/oauth";
    let stranger = app
        .raw(registration(&[scheme, REDIRECT]))
        .await
        .expect_status(StatusCode::CREATED)
        .body["client_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let bad = |client: &str, redirect: &str| {
        form(&[
            ("client_id", client),
            ("redirect_uri", redirect),
            ("response_type", "x"),
            ("state", "st4te"),
        ])
    };
    for redirect in [scheme, REDIRECT] {
        let r = authorize_url(&app, &bad(&stranger, redirect)).await;
        assert_eq!(r.status, StatusCode::SEE_OTHER);
        assert_eq!(
            location(&r),
            "https://kaeso.test/authorize#error=unsupported_response_type"
        );
    }
    let long_state = "s".repeat(2001);
    let r = authorize_url(
        &app,
        &form(&[
            ("client_id", &stranger),
            ("redirect_uri", REDIRECT),
            ("response_type", "code"),
            ("code_challenge", CHALLENGE),
            ("code_challenge_method", "S256"),
            ("state", &long_state),
        ]),
    )
    .await;
    assert_eq!(
        location(&r),
        "https://kaeso.test/authorize#error=invalid_request"
    );

    let a = sign_in(&app, &owner.cookie, builder(&owner.org_id)).await;
    let back = location(&authorize_url(&app, &bad(&a.client, REDIRECT)).await);
    assert!(back.starts_with(REDIRECT), "{back}");
    let q = query_of(&back);
    assert_eq!(q["error"], "unsupported_response_type");
    assert_eq!(q["state"], "st4te");
    assert_eq!(q["iss"], "https://kaeso.test");
    assert_eq!(
        location(&authorize_url(&app, &bad(&stranger, REDIRECT)).await),
        "https://kaeso.test/authorize#error=unsupported_response_type"
    );

    app.call(
        Method::DELETE,
        &format!("/me/agents/{}", a.agent),
        None,
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::NO_CONTENT);
    assert_eq!(
        location(&authorize_url(&app, &bad(&a.client, REDIRECT)).await),
        "https://kaeso.test/authorize#error=unsupported_response_type"
    );
}

#[tokio::test]
async fn each_address_gets_a_limited_number_of_registrations_sign_ins_and_token_calls() {
    let (_s, app, _owner) = setup().await;
    let flood = "203.0.113.60";
    for n in 0..20 {
        let r = app.raw(from(flood, registration(&[REDIRECT]))).await;
        assert_eq!(r.status, StatusCode::CREATED, "{n}: {:?}", r.body);
    }
    let refused = app.raw(from(flood, registration(&[REDIRECT]))).await;
    assert_eq!(refused.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(refused.body["error"], "temporarily_unavailable");
    let description = refused.body["error_description"].as_str().unwrap();
    assert!(
        description.starts_with("Too many attempts from your address; try again in "),
        "{description}"
    );
    let retry: u64 = refused.headers[header::RETRY_AFTER]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!((1..=3600).contains(&retry), "{retry}");
    let other = app
        .raw(from("198.51.100.60", registration(&[REDIRECT])))
        .await;
    assert_eq!(other.status, StatusCode::CREATED);

    let client = other.body["client_id"].as_str().unwrap().to_owned();
    let sign_in = || {
        Request::builder()
            .uri(format!(
                "/oauth/authorize?{}",
                form(&[
                    ("response_type", "code"),
                    ("client_id", &client),
                    ("redirect_uri", REDIRECT),
                    ("code_challenge", CHALLENGE),
                    ("code_challenge_method", "S256"),
                ])
            ))
            .body(Body::empty())
            .unwrap()
    };
    for n in 0..30 {
        let r = app.raw(from(flood, sign_in())).await;
        assert!(location(&r).contains("#request="), "{n}: {}", location(&r));
    }
    assert_eq!(
        location(&app.raw(from(flood, sign_in())).await),
        "https://kaeso.test/authorize#error=temporarily_unavailable"
    );
    let elsewhere = app.raw(from("198.51.100.61", sign_in())).await;
    assert!(location(&elsewhere).contains("#request="));

    let token_call = |path: &str| {
        Request::builder()
            .method(Method::POST)
            .uri(path)
            .body(Body::empty())
            .unwrap()
    };
    for n in 0..120 {
        let r = app.raw(from(flood, token_call("/oauth/token"))).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{n}: {:?}", r.body);
    }
    let r = app.raw(from(flood, token_call("/oauth/token"))).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(r.body["error"], "temporarily_unavailable");
    for n in 0..30 {
        let r = app.raw(from(flood, token_call("/oauth/revoke"))).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{n}: {:?}", r.body);
    }
    let r = app.raw(from(flood, token_call("/oauth/revoke"))).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    let r = app
        .raw(from("198.51.100.62", token_call("/oauth/revoke")))
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn registrations_no_agent_signed_in_with_are_capped_oldest_first() {
    let (_s, app, owner) = setup().await;
    let web = "https://agent.example/cb";
    let approved = sign_in(&app, &owner.cookie, builder(&owner.org_id)).await;
    let oldest = app
        .raw(from("198.51.100.70", registration(&[web])))
        .await
        .expect_status(StatusCode::CREATED)
        .body["client_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let now = app.state.clock.now();
    sqlx::query(
        "INSERT INTO agent_clients (id, name, redirect_uris, created_at) \
         SELECT gen_random_uuid(), 'Flood', ARRAY['https://agent.example/cb'], \
         $1 + n * interval '1 millisecond' FROM generate_series(1, 999) n",
    )
    .bind(now)
    .execute(&app.state.pg)
    .await
    .unwrap();
    app.clock.advance(time::Duration::seconds(5));
    let newest = app
        .raw(from("198.51.100.71", registration(&[web])))
        .await
        .expect_status(StatusCode::CREATED)
        .body["client_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let unused: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM agent_clients c \
         WHERE NOT EXISTS (SELECT 1 FROM agents a WHERE a.client_id = c.id)",
    )
    .fetch_one(&app.state.pg)
    .await
    .unwrap();
    assert_eq!(unused, 1000);
    let open = |client: &str| {
        form(&[
            ("response_type", "code"),
            ("client_id", client),
            ("redirect_uri", web),
            ("code_challenge", CHALLENGE),
            ("code_challenge_method", "S256"),
        ])
    };
    assert_eq!(
        location(&authorize_url(&app, &open(&oldest)).await),
        "https://kaeso.test/authorize#error=invalid_client"
    );
    assert!(location(&authorize_url(&app, &open(&newest)).await).contains("#request="));
    request_token(&app, &approved.client).await;
}

#[tokio::test]
async fn requests_from_one_network_never_push_out_another_networks_sign_in() {
    let (_s, app, owner) = setup().await;
    let client = register(&app, "Claude Code").await;
    let from = |peer: &str| {
        let q = form(&[
            ("response_type", "code"),
            ("client_id", &client),
            ("redirect_uri", "http://127.0.0.1:50000/callback"),
            ("code_challenge", CHALLENGE),
            ("code_challenge_method", "S256"),
            ("resource", "https://kaeso.test/mcp"),
        ]);
        let mut req = Request::builder()
            .uri(format!("/oauth/authorize?{q}"))
            .body(Body::empty())
            .unwrap();
        req.extensions_mut()
            .insert(axum::extract::ConnectInfo(std::net::SocketAddr::new(
                peer.parse().unwrap(),
                40000,
            )));
        let app = &app;
        async move {
            let r = app.raw(req).await;
            assert_eq!(r.status, StatusCode::SEE_OTHER, "{:?}", r.body);
            location(&r).split_once("#request=").unwrap().1.to_owned()
        }
    };
    let victim = from("198.51.100.7").await;
    for _ in 0..20 {
        from("203.0.113.9").await;
    }
    app.post(
        "/me/agent-requests/view",
        json!({ "request": victim }),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
}

#[tokio::test]
async fn a_client_keeps_only_its_newest_sign_in_requests() {
    let (_s, app, owner) = setup().await;
    let client = register(&app, "Claude Code").await;
    let first = request_token(&app, &client).await;
    let mut last = first.clone();
    for _ in 0..20 {
        last = request_token(&app, &client).await;
    }
    let view = |request: &str| {
        app.post(
            "/me/agent-requests/view",
            json!({ "request": request }),
            Some(&owner.cookie),
        )
    };
    assert_eq!(view(&first).await.status, StatusCode::NOT_FOUND);
    view(&last).await.expect_status(StatusCode::OK);
}

#[tokio::test]
async fn the_usage_view_is_linked_listed_and_served_under_a_strict_policy() {
    let (_s, app, owner) = setup().await;
    let a = sign_in(&app, &owner.cookie, builder(&owner.org_id)).await;
    let init = mcp(&app, &a.access, "initialize", json!({ "protocolVersion": "2025-11-25", "capabilities": { "extensions": { "io.modelcontextprotocol/ui": { "mimeTypes": ["text/html;profile=mcp-app"] } } }, "clientInfo": { "name": "claude-ai", "version": "1.0" } }))
        .await
        .expect_status(StatusCode::OK);
    assert!(init.body["result"]["capabilities"]["resources"].is_object());

    let listed = mcp(&app, &a.access, "tools/list", json!({}))
        .await
        .expect_status(StatusCode::OK);
    let tools = listed.body["result"]["tools"].as_array().unwrap();
    let stats = tools
        .iter()
        .find(|t| t["name"] == "show_usage_stats")
        .unwrap();
    assert_eq!(stats["_meta"]["ui"]["resourceUri"], "ui://kaeso/stats");
    assert_eq!(stats["_meta"]["ui/resourceUri"], "ui://kaeso/stats");
    assert!(
        tools
            .iter()
            .filter(|t| t["name"] != "show_usage_stats")
            .all(|t| t.get("_meta").is_none()),
        "only the usage tool names a view"
    );

    let resources = mcp(&app, &a.access, "resources/list", json!({}))
        .await
        .expect_status(StatusCode::OK);
    let listed = &resources.body["result"]["resources"];
    assert_eq!(listed.as_array().unwrap().len(), 1);
    assert_eq!(listed[0]["uri"], "ui://kaeso/stats");
    assert_eq!(listed[0]["mimeType"], "text/html;profile=mcp-app");
    assert_eq!(
        listed[0]["_meta"]["ui"]["csp"],
        json!({ "connectDomains": [], "resourceDomains": [], "frameDomains": [], "baseUriDomains": [] })
    );

    let read = mcp(
        &app,
        &a.access,
        "resources/read",
        json!({ "uri": "ui://kaeso/stats" }),
    )
    .await
    .expect_status(StatusCode::OK);
    let item = &read.body["result"]["contents"][0];
    assert_eq!(item["uri"], "ui://kaeso/stats");
    assert_eq!(item["mimeType"], "text/html;profile=mcp-app");
    assert_eq!(item["_meta"]["ui"]["csp"], listed[0]["_meta"]["ui"]["csp"]);
    assert_eq!(item["_meta"]["ui"]["prefersBorder"], true);
    let html = item["text"].as_str().unwrap();
    assert!(html.starts_with("<!doctype html>"));
    assert!(html.contains("Content-Security-Policy"));
    assert!(!html.contains(&a.access), "the view holds no token");

    let missing = mcp(
        &app,
        &a.access,
        "resources/read",
        json!({ "uri": "ui://kaeso/other" }),
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(missing.body["error"]["code"], -32002);
    let templates = mcp(&app, &a.access, "resources/templates/list", json!({}))
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(templates.body["result"]["resourceTemplates"], json!([]));
}

#[tokio::test]
async fn usage_stats_answer_with_a_summary_and_the_data_the_view_draws() {
    let (_s, app, owner) = setup().await;
    let project = common::first_project(&app, &owner).await;
    let a = sign_in(&app, &owner.cookie, builder(&owner.org_id)).await;
    let week_without_logs = tool(&app, &a.access, "show_usage_stats", json!({})).await;
    assert_eq!(week_without_logs["isError"], false, "{week_without_logs:?}");
    assert_eq!(
        week_without_logs["structuredContent"]["totals"]["latency_p95_ms"],
        Value::Null
    );
    app.state
        .clickhouse
        .as_ref()
        .unwrap()
        .migrate(&app.state.pg)
        .await
        .unwrap();

    let week = tool(
        &app,
        &a.access,
        "show_usage_stats",
        json!({ "metric": "cost", "agent_model": "claude" }),
    )
    .await;
    assert_eq!(week["isError"], false, "{week:?}");
    let text = week["content"][0]["text"].as_str().unwrap();
    assert!(text.starts_with("Cost of "), "{text}");
    assert!(
        text.contains("in the last 7 days: $0.00. 0 requests, 0 failed."),
        "{text}"
    );
    let s = &week["structuredContent"];
    assert_eq!(s["metric"], "cost");
    assert_eq!(
        (
            s["range"].as_str(),
            s["group_by"].as_str(),
            s["step"].as_str()
        ),
        (Some("7d"), Some("model"), Some("day"))
    );
    assert_eq!(s["scope"]["org"]["id"], owner.org_id.as_str());
    assert_eq!(s["scope"]["project"], Value::Null);
    assert_eq!(s["series"].as_array().unwrap().len(), 7);
    assert_eq!(s["totals"]["requests"], 0);
    assert_eq!(s["totals"]["cost"], "0");
    assert_eq!(s["totals"]["latency_p95_ms"], Value::Null);
    assert_eq!(s["groups"], json!([]));
    assert_eq!(
        s["console_url"],
        format!("https://kaeso.test/orgs/{}/analytics", owner.org_id)
    );

    let day = tool(&app, &a.access, "show_usage_stats", json!({ "range": "24h", "group_by": "key", "metric": "latency", "org": owner.org_id, "project": project })).await;
    assert_eq!(day["isError"], false, "{day:?}");
    let s = &day["structuredContent"];
    assert_eq!(s["step"], "hour");
    assert_eq!(s["series"].as_array().unwrap().len(), 24);
    assert_eq!(s["series"][0]["value"], Value::Null);
    assert_eq!(s["scope"]["project"]["id"], project.as_str());
    assert_eq!(
        s["console_url"],
        format!(
            "https://kaeso.test/orgs/{}/projects/{project}/analytics",
            owner.org_id
        )
    );

    let wrong = tool(
        &app,
        &a.access,
        "show_usage_stats",
        json!({ "range": "1y" }),
    )
    .await;
    assert_eq!(wrong["isError"], true);
    assert!(
        wrong["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("`range` must be one of 24h, 7d, 30d")
    );

    let elsewhere = app
        .post(
            "/me/orgs",
            json!({ "name": "Elsewhere" }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut both = builder(&owner.org_id);
    let second = both["orgs"][0].clone();
    both["orgs"].as_array_mut().unwrap().push(second);
    both["orgs"][1]["org"] = json!(elsewhere);
    let two = sign_in(&app, &owner.cookie, both).await;
    let choose = tool(&app, &two.access, "show_usage_stats", json!({})).await;
    assert_eq!(choose["isError"], true);
    let text = choose["content"][0]["text"].as_str().unwrap();
    assert!(text.starts_with("Pass `org`, one of "), "{text}");
    assert!(text.contains(&owner.org_id), "{text}");
}

#[tokio::test]
async fn usage_by_key_names_a_reporting_source_on_any_page_only_for_an_agent_that_may_see_sources()
{
    use kaeso_server::services::observed::{self, Batch, ObservedRequest};
    let (_s, app, owner) = setup().await;
    let project = common::first_project(&app, &owner).await;
    app.state
        .clickhouse
        .as_ref()
        .unwrap()
        .migrate(&app.state.pg)
        .await
        .unwrap();
    let made = app
        .post(
            &format!("/orgs/{}/projects/{project}/sources", owner.org_id),
            json!({ "kind": "claude_code", "name": "Claude Code" }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(made.status, StatusCode::CREATED, "{:?}", made.body);
    let id = made.body["source"]["id"].as_str().unwrap().to_owned();
    // Sources list newest first, 100 to a page, so the one that reports is on the second page.
    for n in 0..100 {
        let r = app
            .post(
                &format!("/orgs/{}/projects/{project}/sources", owner.org_id),
                json!({ "kind": "claude_code", "name": format!("Filler {n}") }),
                Some(&owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    }
    let source =
        kaeso_store::pg::sources::get(&app.state.pg, common::uuid(&project), common::uuid(&id))
            .await
            .unwrap()
            .unwrap();
    let request = ObservedRequest {
        external_id: "req_a".into(),
        model: "claude-haiku-4-5".into(),
        provider: Some("anthropic".into()),
        status: 200,
        ..ObservedRequest::default()
    };
    observed::record(
        &app.state,
        &source,
        Batch {
            requests: vec![request],
            ..Batch::default()
        },
    )
    .await
    .unwrap();
    app.state.in_flight.settled().await;
    kaeso_server::services::usage::flush(&app.state)
        .await
        .unwrap();
    kaeso_server::services::logs::flush_all(&app.state, std::time::Duration::from_secs(10)).await;

    let by_key = json!({ "group_by": "key", "org": owner.org_id, "project": project });
    let mut rights = vec![
        "project.view",
        "models.view",
        "limits.view",
        "usage.view",
        "costs.view",
    ];
    let blind = sign_in(&app, &owner.cookie, builder(&owner.org_id)).await;
    let r = tool(&app, &blind.access, "show_usage_stats", by_key.clone()).await;
    let row = &r["structuredContent"]["groups"][0];
    assert_eq!(row["key"], format!("source:{id}"), "{r:?}");
    assert_eq!(
        (&row["label"], &row["source"]),
        (&json!("A source"), &Value::Null)
    );

    rights.push("sources.view");
    let seeing = sign_in(
        &app,
        &owner.cookie,
        grant(
            &owner.org_id,
            &[
                "org.view",
                "members.view",
                "usage.org.view",
                "costs.org.view",
            ],
            &rights,
        ),
    )
    .await;
    let r = tool(&app, &seeing.access, "show_usage_stats", by_key).await;
    let row = &r["structuredContent"]["groups"][0];
    assert_eq!(row["label"], "Claude Code (source)", "{r:?}");
    assert_eq!(row["source"], "Claude Code");
    let text = r["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("Claude Code (source)"), "{text}");
}

#[tokio::test]
async fn running_requests_answer_at_once_and_big_results_are_cut_to_fit_a_client() {
    let (_s, app, owner) = setup().await;
    let project = common::first_project(&app, &owner).await;
    let at = json!({ "org": owner.org_id, "project": project, "agent_model": "claude" });
    let reader = sign_in(
        &app,
        &owner.cookie,
        grant(&owner.org_id, &["org.view"], &["project.view"]),
    )
    .await;
    let names = tool_names(&app, &reader.access).await;
    assert!(!names.contains(&"get_project_logs_running".to_owned()));
    let refused = tool(&app, &reader.access, "get_project_prompts", at.clone()).await;
    assert_eq!(refused["isError"], true);
    assert_eq!(
        refused["structuredContent"]["error"]["right"], "prompts.view",
        "{refused:?}"
    );

    let a = sign_in(
        &app,
        &owner.cookie,
        grant(
            &owner.org_id,
            &["org.view"],
            &[
                "project.view",
                "logs.metadata.view",
                "prompts.view",
                "prompts.manage",
            ],
        ),
    )
    .await;
    let listed = mcp_at(
        &app,
        &a.access,
        "/mcp?toolsets=logs",
        "tools/list",
        json!({}),
    )
    .await
    .expect_status(StatusCode::OK);
    let running = listed.body["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "get_project_logs_running")
        .unwrap()
        .clone();
    assert!(
        running["description"]
            .as_str()
            .unwrap()
            .contains("As a tool, it answers at once with the data of the stream's first event"),
        "{running:?}"
    );
    let started = std::time::Instant::now();
    let now = tool(&app, &a.access, "get_project_logs_running", at.clone()).await;
    assert!(
        started.elapsed() < std::time::Duration::from_secs(5),
        "the stream lasts two minutes; the tool answers with its first event"
    );
    assert_eq!(now["isError"], false, "{now:?}");
    assert_eq!(
        now["structuredContent"],
        json!({ "kind": "snapshot", "running": [], "progress": [], "ended": [], "total": 0 })
    );
    assert_eq!(
        now["content"][0]["text"],
        r#"{"ended":[],"kind":"snapshot","progress":[],"running":[],"total":0}"#,
        "results are compact JSON"
    );

    let long = "a".repeat(60_000);
    app.post(
        &format!("/orgs/{}/projects/{project}/prompts", owner.org_id),
        json!({
            "name": "long-one",
            "version": { "messages": [{ "role": "system", "content": long }] },
        }),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::CREATED);
    let mut read = at.clone();
    read["prompt"] = json!("long-one");
    read["version"] = json!("latest");
    let version = tool(&app, &a.access, "get_project_prompt_version", read).await;
    assert_eq!(
        version["isError"], true,
        "a tool with an output schema sends a result it has to cut as an error"
    );
    let text = version["content"][0]["text"].as_str().unwrap();
    assert!(text.len() < 48_200, "{}", text.len());
    assert!(
        text.ends_with(
            "… (cut at 48000 bytes; ask for a smaller page with `limit`, or narrow the filters)"
        ),
        "{}",
        &text[text.len() - 200..]
    );
    assert!(
        version.get("structuredContent").is_none(),
        "a result that is cut has no structured content"
    );
}

#[tokio::test]
async fn usage_stats_keep_to_the_agents_rights() {
    let (_s, app, owner) = setup().await;
    let none = sign_in(
        &app,
        &owner.cookie,
        grant(&owner.org_id, &["org.view"], &["project.view"]),
    )
    .await;
    assert!(
        !tool_names(&app, &none.access)
            .await
            .contains(&"show_usage_stats".to_owned())
    );
    let refused = tool(
        &app,
        &none.access,
        "show_usage_stats",
        json!({ "org": owner.org_id }),
    )
    .await;
    assert_eq!(refused["isError"], true);
    let error = &refused["structuredContent"]["error"];
    assert_eq!(error["type"], "insufficient_rights");
    assert_eq!(error["right"], "usage.org.view");
    let approve = error["approve_url"].as_str().unwrap();
    assert!(
        approve.starts_with(&format!(
            "https://kaeso.test/settings/account/agents/{}?add=usage.org.view&org={}",
            none.agent, owner.org_id
        )),
        "{approve}"
    );

    let usage_only = sign_in(
        &app,
        &owner.cookie,
        grant(&owner.org_id, &["org.view", "usage.org.view"], &[]),
    )
    .await;
    assert!(
        tool_names(&app, &usage_only.access)
            .await
            .contains(&"show_usage_stats".to_owned())
    );
    let shown = tool(
        &app,
        &usage_only.access,
        "show_usage_stats",
        json!({ "metric": "requests" }),
    )
    .await;
    assert_eq!(shown["isError"], false, "{shown:?}");
    let project = common::first_project(&app, &owner).await;
    let other_project = tool(
        &app,
        &usage_only.access,
        "show_usage_stats",
        json!({ "project": project }),
    )
    .await;
    assert_eq!(
        other_project["isError"], true,
        "org usage isn't a project's: {other_project:?}"
    );
}

async fn stateless(
    app: &App,
    token: &str,
    method: &str,
    name: Option<&str>,
    params: Value,
) -> common::Resp {
    let mut params = params;
    params["_meta"] = json!({ "io.modelcontextprotocol/protocolVersion": "2026-07-28" });
    let mut req = Request::builder()
        .method(Method::POST)
        .uri("/mcp")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, "application/json")
        .header("mcp-protocol-version", "2026-07-28")
        .header("mcp-method", method);
    if let Some(name) = name {
        req = req.header("mcp-name", name);
    }
    app.raw(
        req.body(Body::from(
            json!({ "jsonrpc": "2.0", "id": 9, "method": method, "params": params }).to_string(),
        ))
        .unwrap(),
    )
    .await
}

#[tokio::test]
async fn mcp_speaks_the_stateless_protocol_and_the_older_ones() {
    let (_s, app, owner) = setup().await;
    let a = sign_in(&app, &owner.cookie, builder(&owner.org_id)).await;

    let discovered = stateless(&app, &a.access, "server/discover", None, json!({}))
        .await
        .expect_status(StatusCode::OK);
    let d = &discovered.body["result"];
    assert_eq!(discovered.body["id"], 9);
    assert_eq!(d["resultType"], "complete");
    assert_eq!(
        d["supportedVersions"],
        json!(["2026-07-28", "2025-11-25", "2025-06-18", "2025-03-26"])
    );
    assert!(d["capabilities"]["tools"].is_object());
    assert!(d["capabilities"]["resources"].is_object());
    assert_eq!(
        d["capabilities"]["extensions"]["io.modelcontextprotocol/ui"],
        json!({}),
        "MCP Apps is negotiated as an extension"
    );
    assert_eq!(
        d["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "kaeso"
    );
    assert!(
        d["instructions"]
            .as_str()
            .unwrap()
            .contains("show_usage_stats")
    );

    let listed = stateless(&app, &a.access, "tools/list", None, json!({}))
        .await
        .expect_status(StatusCode::OK);
    let l = &listed.body["result"];
    assert_eq!(l["resultType"], "complete");
    assert_eq!(l["ttlMs"], 300_000);
    assert_eq!(l["cacheScope"], "private");
    assert!(
        l["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["name"] == "show_usage_stats")
    );

    let resources = stateless(&app, &a.access, "resources/list", None, json!({}))
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(resources.body["result"]["resultType"], "complete");
    assert_eq!(
        resources.body["result"]["resources"][0]["uri"],
        "ui://kaeso/stats"
    );

    let read = stateless(
        &app,
        &a.access,
        "resources/read",
        Some("ui://kaeso/stats"),
        json!({ "uri": "ui://kaeso/stats" }),
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(read.body["result"]["resultType"], "complete");
    assert_eq!(read.body["result"]["ttlMs"], 300_000);
    assert_eq!(read.body["result"]["cacheScope"], "private");
    assert_eq!(
        read.body["result"]["contents"][0]["mimeType"],
        "text/html;profile=mcp-app"
    );
    let missing = stateless(
        &app,
        &a.access,
        "resources/read",
        Some("ui://kaeso/other"),
        json!({ "uri": "ui://kaeso/other" }),
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(missing.body["error"]["code"], -32602);

    let called = stateless(
        &app,
        &a.access,
        "tools/call",
        Some("get_org"),
        json!({ "name": "get_org", "arguments": { "org": owner.org_id } }),
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(called.body["result"]["resultType"], "complete");
    assert_eq!(called.body["result"]["isError"], false, "{:?}", called.body);

    let unknown = stateless(&app, &a.access, "prompts/list", None, json!({}))
        .await
        .expect_status(StatusCode::NOT_FOUND);
    assert_eq!(unknown.body["error"]["code"], -32601);
    assert_eq!(unknown.body["id"], 9);

    let renamed = stateless(
        &app,
        &a.access,
        "tools/call",
        Some("delete_org"),
        json!({ "name": "get_org", "arguments": { "org": owner.org_id } }),
    )
    .await
    .expect_status(StatusCode::BAD_REQUEST);
    assert_eq!(renamed.body["error"]["code"], -32020);

    let newer = app
        .raw(
            Request::builder()
                .method(Method::POST)
                .uri("/mcp")
                .header(header::AUTHORIZATION, format!("Bearer {}", a.access))
                .header("mcp-protocol-version", "2099-01-01")
                .body(Body::from(
                    json!({ "jsonrpc": "2.0", "id": 3, "method": "initialize", "params": {} })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .expect_status(StatusCode::BAD_REQUEST);
    assert_eq!(newer.body["id"], 3);
    assert_eq!(newer.body["error"]["code"], -32022);
    assert_eq!(
        newer.body["error"]["data"]["supported"][0], "2026-07-28",
        "a client picks a version from the list"
    );

    let init = mcp(
        &app,
        &a.access,
        "initialize",
        json!({ "protocolVersion": "2026-07-28", "capabilities": {}, "clientInfo": { "name": "x", "version": "1" } }),
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(init.body["result"]["protocolVersion"], "2025-11-25");
    assert!(init.body["result"].get("resultType").is_none());
    assert_eq!(
        init.body["result"]["capabilities"]["extensions"]["io.modelcontextprotocol/ui"],
        json!({})
    );
    let legacy = mcp(&app, &a.access, "tools/list", json!({}))
        .await
        .expect_status(StatusCode::OK);
    assert!(legacy.body["result"].get("resultType").is_none());
    assert!(legacy.body["result"].get("ttlMs").is_none());
    let legacy_read = mcp(
        &app,
        &a.access,
        "resources/read",
        json!({ "uri": "ui://kaeso/stats" }),
    )
    .await
    .expect_status(StatusCode::OK);
    assert!(legacy_read.body["result"].get("ttlMs").is_none());
}

async fn make_session(
    app: &App,
    user_id: &str,
    method: &str,
    second_factor: bool,
    oidc_org_id: Option<&str>,
) -> String {
    use kaeso_core::clock::Clock;
    let token = kaeso_crypto::random_token();
    let now = app.clock.now();
    kaeso_store::pg::sessions::insert(
        &app.state.pg,
        &kaeso_store::pg::sessions::NewSession {
            id: uuid::Uuid::now_v7(),
            token_hash: &kaeso_core::secret::hash(&token),
            user_id: common::uuid(user_id),
            method,
            second_factor,
            oidc_org_id: oidc_org_id.map(common::uuid),
            signed_in_at: now,
            now,
            expires_at: now + time::Duration::days(7),
            ip: None,
            user_agent: None,
        },
    )
    .await
    .unwrap();
    token
}

#[tokio::test]
async fn agent_views_and_grants_keep_to_the_sessions_open_orgs_and_areas() {
    let (s, app, owner) = setup().await;
    let strict_org = app
        .post(
            "/me/orgs",
            json!({ "name": "VaultOrg" }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let strict_project =
        common::create_project(&app, &strict_org, &owner.cookie, "VaultProject").await;

    let open_project = projects_of(&app, &owner).await[0].clone();
    let open_key = personal_key(&app, &owner, &open_project).await;
    let strict_key = app
        .post(
            &format!("/orgs/{strict_org}/projects/{strict_project}/keys"),
            json!({ "name": "vault-mine" }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();

    let two_factor_cookie = make_session(&app, &owner.user_id, "password", true, None).await;
    let acme_only = sign_in(
        &app,
        &two_factor_cookie,
        grant(&owner.org_id, &["org.view"], &["project.view"]),
    )
    .await;
    let mut both_grant = with_keys(builder(&owner.org_id));
    both_grant["instance"] = json!(["instance.system.view", "instance.users.view"]);
    both_grant["orgs"].as_array_mut().unwrap().push(json!({
        "org": strict_org,
        "included": true,
        "rights": ["org.view"],
        "projects": {
            "all": false,
            "rights": [],
            "selected": [{ "project": strict_project, "rights": ["project.view"] }]
        }
    }));
    let vault_agent = sign_in(&app, &two_factor_cookie, both_grant).await;
    let called = tool(
        &app,
        &vault_agent.access,
        "get_org",
        json!({ "org": strict_org }),
    )
    .await;
    assert_eq!(called["isError"], false, "{called:?}");
    let called_open_key = tool(
        &app,
        &vault_agent.access,
        "get_me_key",
        json!({ "key": open_key }),
    )
    .await;
    assert_eq!(called_open_key["isError"], false, "{called_open_key:?}");
    let called_strict_key = tool(
        &app,
        &vault_agent.access,
        "get_me_key",
        json!({ "key": strict_key }),
    )
    .await;
    assert_eq!(called_strict_key["isError"], false, "{called_strict_key:?}");
    let called_inst_user = tool(
        &app,
        &vault_agent.access,
        "get_instance_user",
        json!({ "user": owner.user_id }),
    )
    .await;
    assert_eq!(called_inst_user["isError"], false, "{called_inst_user:?}");

    sqlx::query("UPDATE organizations SET require_2fa = true WHERE id = $1")
        .bind(common::uuid(&strict_org))
        .execute(&app.state.pg)
        .await
        .unwrap();

    let password_only = make_session(&app, &owner.user_id, "password", false, None).await;
    let grantable = app
        .get("/me/agents/grantable", &password_only)
        .await
        .expect_status(StatusCode::OK);
    let g_text = grantable.body.to_string();
    assert!(!g_text.contains("VaultOrg"), "{g_text}");
    assert!(!g_text.contains("VaultProject"), "{g_text}");
    assert!(!g_text.contains(&strict_org), "{g_text}");
    assert!(!g_text.contains(&strict_project), "{g_text}");
    assert_eq!(grantable.body["orgs"].as_array().unwrap().len(), 1);
    assert_eq!(grantable.body["orgs"][0]["id"], owner.org_id);

    for path in ["/me/agents", &format!("/me/agents/{}", vault_agent.agent)] {
        let viewed = app
            .get(path, &password_only)
            .await
            .expect_status(StatusCode::OK);
        let text = viewed.body.to_string();
        assert!(!text.contains(&strict_org), "{path}: {text}");
        assert!(!text.contains(&strict_project), "{path}: {text}");
    }

    let activity = app
        .get(
            &format!("/me/agents/{}/activity", vault_agent.agent),
            &password_only,
        )
        .await
        .expect_status(StatusCode::OK);
    let act_text = activity.body.to_string();
    assert!(!act_text.contains(&strict_org), "{act_text}");
    assert!(!act_text.contains(&strict_key), "{act_text}");
    assert!(act_text.contains(&open_key), "{act_text}");
    assert!(act_text.contains(&owner.user_id), "{act_text}");
    let org_call = activity.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["tool"] == "get_org")
        .unwrap();
    assert_eq!(org_call["org_id"], Value::Null);
    assert_eq!(org_call["target"], Value::Null);

    let mut add_closed = grant(&owner.org_id, &["org.view"], &["project.view"]);
    add_closed["orgs"].as_array_mut().unwrap().push(json!({
        "org": strict_org,
        "included": true,
        "rights": ["org.view"],
        "projects": { "all": true, "rights": ["project.view"], "selected": [] }
    }));
    let refused_closed = app
        .call(
            Method::PUT,
            &format!("/me/agents/{}/rights", acme_only.agent),
            Some(add_closed),
            Some(&password_only),
        )
        .await;
    assert_eq!(
        refused_closed.status,
        StatusCode::NOT_FOUND,
        "{:?}",
        refused_closed.body
    );

    let mut add_future = grant(&owner.org_id, &["org.view"], &["project.view"]);
    add_future["future_orgs"] =
        json!({ "rights": ["org.view"], "project_rights": ["project.view"] });
    let refused_future = app
        .call(
            Method::PUT,
            &format!("/me/agents/{}/rights", acme_only.agent),
            Some(add_future.clone()),
            Some(&password_only),
        )
        .await;
    assert_eq!(
        refused_future.status,
        StatusCode::FORBIDDEN,
        "{:?}",
        refused_future.body
    );

    let no_2fa_future = sign_in(&app, &password_only, add_future).await;
    sqlx::query("UPDATE organizations SET require_2fa = false WHERE id = $1")
        .bind(common::uuid(&strict_org))
        .execute(&app.state.pg)
        .await
        .unwrap();
    let still_closed = tool(
        &app,
        &no_2fa_future.access,
        "get_org",
        json!({ "org": strict_org }),
    )
    .await;
    assert_eq!(still_closed["isError"], true, "{still_closed:?}");
    assert_eq!(
        still_closed["structuredContent"]["error"]["type"],
        "not_found"
    );
    sqlx::query("UPDATE organizations SET require_2fa = true WHERE id = $1")
        .bind(common::uuid(&strict_org))
        .execute(&app.state.pg)
        .await
        .unwrap();

    let mut keep_open = grant(
        &owner.org_id,
        &["org.view", "members.view"],
        &["project.view"],
    );
    keep_open["instance"] = json!(["instance.system.view", "instance.users.view"]);
    app.call(
        Method::PUT,
        &format!("/me/agents/{}/rights", vault_agent.agent),
        Some(keep_open),
        Some(&password_only),
    )
    .await
    .expect_status(StatusCode::OK);
    let kept = tool(
        &app,
        &vault_agent.access,
        "get_org",
        json!({ "org": strict_org }),
    )
    .await;
    assert_eq!(kept["isError"], false, "{kept:?}");

    let guest_sso = make_session(&app, &owner.user_id, "oidc", false, Some(&owner.org_id)).await;
    let guest_g = app
        .get("/me/agents/grantable", &guest_sso)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(guest_g.body["instance"], json!([]));
    assert_eq!(
        guest_g.body["account"],
        json!(["account.view", "account.keys.view"])
    );
    assert_eq!(guest_g.body["orgs"].as_array().unwrap().len(), 1);
    assert_eq!(guest_g.body["orgs"][0]["id"], owner.org_id);

    let client = register(&app, "Guest tool").await;
    for bad_grant in [
        {
            let mut g = grant(&owner.org_id, &["org.view"], &["project.view"]);
            g["instance"] = json!(["instance.system.view"]);
            g
        },
        {
            let mut g = grant(&owner.org_id, &["org.view"], &["project.view"]);
            g["account"] = json!(["account.view", "account.update"]);
            g
        },
        {
            let mut g = grant(&owner.org_id, &["org.view"], &["project.view"]);
            g["future_orgs"] =
                json!({ "rights": ["org.view"], "project_rights": ["project.view"] });
            g
        },
    ] {
        let req_tok = request_token(&app, &client).await;
        let r = approve(&app, &guest_sso, &req_tok, bad_grant.clone()).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{bad_grant}: {:?}", r.body);
        assert_eq!(r.error_type(), "other_sign_in_required");
    }

    for r in [
        app.call(
            Method::PUT,
            &format!("/me/agents/{}/rights", acme_only.agent),
            Some(grant(&owner.org_id, &["org.view"], &["project.view"])),
            Some(&guest_sso),
        )
        .await,
        app.call(
            Method::PATCH,
            &format!("/me/agents/{}", acme_only.agent),
            Some(json!({ "name": "Renamed" })),
            Some(&guest_sso),
        )
        .await,
        app.call(
            Method::DELETE,
            &format!("/me/agents/{}", acme_only.agent),
            None,
            Some(&guest_sso),
        )
        .await,
    ] {
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
        assert_eq!(r.error_type(), "other_sign_in_required");
    }

    let guest_activity = app
        .get(
            &format!("/me/agents/{}/activity", vault_agent.agent),
            &guest_sso,
        )
        .await
        .expect_status(StatusCode::OK);
    let guest_act_text = guest_activity.body.to_string();
    assert!(!guest_act_text.contains(&strict_org), "{guest_act_text}");
    assert!(!guest_act_text.contains(&strict_key), "{guest_act_text}");
    assert!(!guest_act_text.contains(&owner.user_id), "{guest_act_text}");
    assert!(guest_act_text.contains(&open_key), "{guest_act_text}");

    let orphan_sso = make_session(&app, &owner.user_id, "oidc", false, None).await;
    for r in [
        app.call(
            Method::PUT,
            &format!("/me/agents/{}/rights", acme_only.agent),
            Some(grant(&owner.org_id, &["org.view"], &["project.view"])),
            Some(&orphan_sso),
        )
        .await,
        app.call(
            Method::PATCH,
            &format!("/me/agents/{}", acme_only.agent),
            Some(json!({ "name": "OrphanRename" })),
            Some(&orphan_sso),
        )
        .await,
        app.call(
            Method::DELETE,
            &format!("/me/agents/{}", acme_only.agent),
            None,
            Some(&orphan_sso),
        )
        .await,
    ] {
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
        assert_eq!(r.error_type(), "other_sign_in_required");
    }

    sqlx::query(
        "INSERT INTO org_oidc (org_id, issuer, client_id, secret_ciphertext, secret_nonce, \
         wrapped_key, key_id, verification_token) \
         VALUES ($1, 'https://idp.example.com', 'client', '', '', '', 'k1', 'tok')",
    )
    .bind(common::uuid(&owner.org_id))
    .execute(&app.state.pg)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO org_oidc_domains (org_id, domain, verified_at) \
         VALUES ($1, 'example.com', now())",
    )
    .bind(common::uuid(&owner.org_id))
    .execute(&app.state.pg)
    .await
    .unwrap();

    let managed_sso = make_session(&app, &owner.user_id, "oidc", false, Some(&owner.org_id)).await;
    let sso_agent = sign_in(
        &app,
        &managed_sso,
        grant(&owner.org_id, &["org.view"], &["project.view"]),
    )
    .await;
    let mut sso_future = grant(&owner.org_id, &["org.view"], &["project.view"]);
    sso_future["future_orgs"] =
        json!({ "rights": ["org.view"], "project_rights": ["project.view"] });
    let no_2fa_on_sso_agent = app
        .call(
            Method::PUT,
            &format!("/me/agents/{}/rights", sso_agent.agent),
            Some(sso_future),
            Some(&password_only),
        )
        .await;
    assert_eq!(
        no_2fa_on_sso_agent.status,
        StatusCode::FORBIDDEN,
        "{:?}",
        no_2fa_on_sso_agent.body
    );

    let viewed_from_managed_sso = app
        .get(&format!("/me/agents/{}", vault_agent.agent), &managed_sso)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(viewed_from_managed_sso.body["grant"]["instance"], json!([]));

    let mut try_inst = grant(&owner.org_id, &["org.view"], &["project.view"]);
    try_inst["instance"] = json!(["instance.system.view"]);
    let refused_inst = app
        .call(
            Method::PUT,
            &format!("/me/agents/{}/rights", vault_agent.agent),
            Some(try_inst),
            Some(&managed_sso),
        )
        .await;
    assert_eq!(refused_inst.status, StatusCode::FORBIDDEN);
    assert_eq!(refused_inst.error_type(), "other_sign_in_required");

    app.call(
        Method::PUT,
        &format!("/me/agents/{}/rights", vault_agent.agent),
        Some(grant(
            &owner.org_id,
            &["org.view", "usage.org.view"],
            &["project.view"],
        )),
        Some(&managed_sso),
    )
    .await
    .expect_status(StatusCode::OK);
    let kept_inst = tool(&app, &vault_agent.access, "get_instance_system", json!({})).await;
    assert_eq!(kept_inst["isError"], false, "{kept_inst:?}");

    s.cleanup().await;
}

#[tokio::test]
async fn an_agent_shares_only_what_its_grant_lets_it_see() {
    let (_s, app, owner) = setup().await;
    app.call(
        Method::PUT,
        &format!("/orgs/{}/security/shared-links", owner.org_id),
        Some(json!({ "allow": "anyone", "max_days": null })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    let a = sign_in(
        &app,
        &owner.cookie,
        grant(&owner.org_id, &["org.view", "usage.share"], &[]),
    )
    .await;
    let usage = tool(
        &app,
        &a.access,
        "get_org_usage",
        json!({ "org": owner.org_id }),
    )
    .await;
    assert_eq!(
        usage["structuredContent"]["error"]["right"], "usage.org.view",
        "{usage:?}"
    );

    let share = |token: String, body: Value| {
        let (app, org) = (&app, owner.org_id.clone());
        async move {
            tool(
                app,
                &token,
                "post_org_shared_links",
                json!({ "org": org, "body": body }),
            )
            .await
        }
    };
    let org_usage = json!({ "kind": "analytics", "audience": "anyone" });
    let unseen = share(a.access.clone(), org_usage.clone()).await;
    assert_eq!(
        unseen["structuredContent"]["error"]["type"], "permission_denied",
        "{unseen:?}"
    );

    let b = sign_in(
        &app,
        &owner.cookie,
        grant(
            &owner.org_id,
            &["org.view", "usage.share", "usage.org.view"],
            &[],
        ),
    )
    .await;
    let costs = share(
        b.access.clone(),
        json!({ "kind": "analytics", "audience": "anyone", "show_costs": true }),
    )
    .await;
    assert_eq!(
        costs["structuredContent"]["error"]["param"], "show_costs",
        "{costs:?}"
    );
    let project = projects_of(&app, &owner).await.remove(0);
    let of_project = share(
        b.access.clone(),
        json!({ "kind": "analytics", "audience": "anyone", "project": project }),
    )
    .await;
    assert_eq!(
        of_project["structuredContent"]["error"]["type"], "permission_denied",
        "{of_project:?}"
    );
    let seen = share(b.access.clone(), org_usage).await;
    assert_eq!(seen["isError"], false, "{seen:?}");
    assert_eq!(
        seen["structuredContent"]["link"]["hide_members"], true,
        "the grant has no `members.view`"
    );
}

fn reader(grant_org: &str) -> Value {
    grant(
        grant_org,
        &["org.view", "usage.org.view"],
        &[
            "project.view",
            "usage.view",
            "logs.metadata.view",
            "models.view",
            "keys.all.view",
        ],
    )
}

fn sse_messages(bytes: &[u8]) -> Vec<Value> {
    String::from_utf8_lossy(bytes)
        .split("\n\n")
        .filter_map(|block| block.strip_prefix("data: "))
        .map(|data| serde_json::from_str(data).unwrap())
        .collect()
}

#[tokio::test]
async fn an_agent_lists_the_core_tools_and_reaches_every_other_one_through_toolsets() {
    let (_s, app, owner) = setup().await;
    let project = projects_of(&app, &owner).await.remove(0);
    let a = sign_in(&app, &owner.cookie, reader(&owner.org_id)).await;

    let listed = listed_at(&app, &a.access, "/mcp").await;
    for core in [
        "get_me_memberships",
        "get_project_logs",
        "get_project_keys",
        "show_usage_stats",
        "search_tools",
        "describe_tools",
        "enable_toolsets",
        "call_tool",
    ] {
        assert!(listed.contains(&core.to_owned()), "{core}: {listed:?}");
    }
    assert!(
        listed.contains(&"get_project_logs_running".to_owned()),
        "what runs now is in the core list"
    );
    assert!(!listed.contains(&"get_project_logs_errors".to_owned()));
    let everything = tool_names(&app, &a.access).await;
    assert!(everything.contains(&"get_project_logs_errors".to_owned()));
    assert!(everything.len() > listed.len());
    let with_logs = listed_at(&app, &a.access, "/mcp?toolsets=logs,nope").await;
    assert!(with_logs.contains(&"get_project_logs_errors".to_owned()));
    assert!(!with_logs.contains(&"get_project_key".to_owned()));

    let found = tool(
        &app,
        &a.access,
        "search_tools",
        json!({ "query": "requests running now" }),
    )
    .await;
    let first = &found["structuredContent"]["tools"][0];
    assert_eq!(first["name"], "get_project_logs_running", "{found}");
    assert_eq!(first["listed"], true);
    assert_eq!(first["toolset"], "core");
    let live = tool(&app, &a.access, "search_tools", json!({ "query": "live" })).await;
    assert_eq!(
        live["structuredContent"]["tools"][0]["name"], "get_project_logs_running",
        "{live}"
    );
    let failures = tool(
        &app,
        &a.access,
        "search_tools",
        json!({ "query": "most common failures" }),
    )
    .await;
    let first = &failures["structuredContent"]["tools"][0];
    assert_eq!(first["name"], "get_project_logs_errors", "{failures}");
    assert_eq!(first["listed"], false);
    assert_eq!(first["toolset"], "logs");
    let rotate = tool(
        &app,
        &a.access,
        "search_tools",
        json!({ "query": "rotate" }),
    )
    .await;
    assert!(
        rotate["structuredContent"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .all(|t| !t["name"].as_str().unwrap().contains("rotate")),
        "a tool the agent may not use isn't found: {rotate}"
    );
    let described = tool(
        &app,
        &a.access,
        "describe_tools",
        json!({ "names": ["get_project_logs_running", "post_project_key_rotate"] }),
    )
    .await;
    assert_eq!(
        described["structuredContent"]["tools"][0]["inputSchema"]["required"],
        json!(["org", "project", "agent_model"])
    );
    assert_eq!(
        described["structuredContent"]["unknown"],
        json!(["post_project_key_rotate"])
    );
    let called = tool(
        &app,
        &a.access,
        "call_tool",
        json!({ "name": "get_project_logs_running", "arguments": { "org": owner.org_id, "project": project, "agent_model": "claude" } }),
    )
    .await;
    assert_eq!(called["isError"], false, "{called}");
    assert!(
        called["structuredContent"]["running"].is_array(),
        "{called}"
    );
    let by_old_name = mcp(
        &app,
        &a.access,
        "tools/call",
        json!({
            "name": "call_tool",
            "arguments": { "name": "get_orgs_org", "arguments": { "org": owner.org_id } },
        }),
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(by_old_name.body["error"]["code"], -32602);
    let nested = tool(
        &app,
        &a.access,
        "call_tool",
        json!({ "name": "call_tool", "arguments": {} }),
    )
    .await;
    assert_eq!(nested["isError"], true);
    let searched = tool(
        &app,
        &a.access,
        "call_tool",
        json!({ "name": "search_tools", "arguments": { "query": "running" } }),
    )
    .await;
    assert_eq!(
        searched["structuredContent"]["tools"][0]["name"], "get_project_logs_running",
        "call_tool reaches the other meta tools too: {searched}"
    );

    let enabled = mcp_at(
        &app,
        &a.access,
        "/mcp",
        "tools/call",
        json!({ "name": "enable_toolsets", "arguments": { "toolsets": ["logs"] } }),
    )
    .await;
    assert_eq!(
        enabled.headers[header::CONTENT_TYPE],
        "text/event-stream",
        "a client that takes a stream hears the list changed first"
    );
    let (_, _, raw) = app
        .raw_bytes(
            Request::builder()
                .method(Method::POST)
                .uri("/mcp")
                .header(header::AUTHORIZATION, format!("Bearer {}", a.access))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::ACCEPT, "application/json, text/event-stream")
                .body(Body::from(
                    json!({ "jsonrpc": "2.0", "id": 8, "method": "tools/call", "params": { "name": "enable_toolsets", "arguments": { "toolsets": ["logs", "keys"] } } })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await;
    let messages = sse_messages(&raw);
    assert_eq!(messages.len(), 2, "{messages:?}");
    assert_eq!(messages[0]["method"], "notifications/tools/list_changed");
    assert_eq!(messages[1]["id"], 8);
    let result = &messages[1]["result"];
    assert_eq!(
        result["structuredContent"]["toolsets"],
        json!(["keys", "logs"])
    );
    assert!(
        result["structuredContent"]["added"]
            .as_array()
            .unwrap()
            .contains(&json!("get_project_key")),
        "{result}"
    );
    let listed = listed_at(&app, &a.access, "/mcp").await;
    assert!(listed.contains(&"get_project_logs_errors".to_owned()));
    assert!(listed.contains(&"get_project_key".to_owned()));
    let again = mcp(
        &app,
        &a.access,
        "tools/call",
        json!({ "name": "enable_toolsets", "arguments": { "toolsets": ["logs"] } }),
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(
        again.body["result"]["structuredContent"]["added"],
        json!([])
    );
    let wrong = tool(
        &app,
        &a.access,
        "enable_toolsets",
        json!({ "toolsets": ["everything"] }),
    )
    .await;
    assert_eq!(wrong["isError"], true);

    let other = sign_in(&app, &owner.cookie, reader(&owner.org_id)).await;
    assert!(
        !listed_at(&app, &other.access, "/mcp")
            .await
            .contains(&"get_project_logs_errors".to_owned()),
        "toolsets belong to the agent that turned them on"
    );
    let activity = app
        .get(&format!("/me/agents/{}/activity", a.agent), &owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    let tools: Vec<&str> = activity.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["tool"].as_str().unwrap())
        .collect();
    assert!(tools.contains(&"enable_toolsets"), "{tools:?}");
    assert!(tools.contains(&"get_project_logs_running"), "{tools:?}");
    assert!(!tools.contains(&"search_tools"), "{tools:?}");
}

#[tokio::test]
async fn a_subscription_hears_when_its_agent_turns_on_a_toolset() {
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let (_s, app, owner) = setup().await;
    let a = sign_in(&app, &owner.cookie, reader(&owner.org_id)).await;
    let b = sign_in(&app, &owner.cookie, reader(&owner.org_id)).await;
    let discovered = stateless(&app, &a.access, "server/discover", None, json!({}))
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(
        discovered.body["result"]["capabilities"]["tools"]["listChanged"],
        true
    );
    let listen = |token: &str, notifications: Value| {
        Request::builder()
            .method(Method::POST)
            .uri("/mcp")
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ACCEPT, "application/json, text/event-stream")
            .header("mcp-protocol-version", "2026-07-28")
            .header("mcp-method", "subscriptions/listen")
            .body(Body::from(
                json!({ "jsonrpc": "2.0", "id": "sub-1", "method": "subscriptions/listen", "params": { "_meta": { "io.modelcontextprotocol/protocolVersion": "2026-07-28" }, "notifications": notifications } })
                    .to_string(),
            ))
            .unwrap()
    };
    async fn next(body: &mut Body) -> Value {
        loop {
            let frame = tokio::time::timeout(std::time::Duration::from_secs(10), body.frame())
                .await
                .unwrap()
                .unwrap()
                .unwrap();
            if let Ok(data) = frame.into_data()
                && let Some(m) = sse_messages(&data).into_iter().next()
            {
                return m;
            }
        }
    }
    let res = app
        .router
        .clone()
        .oneshot(listen(
            &a.access,
            json!({ "toolsListChanged": true, "promptsListChanged": true }),
        ))
        .await
        .unwrap();
    assert_eq!(res.headers()[header::CONTENT_TYPE], "text/event-stream");
    let mut body = res.into_body();
    let ack = next(&mut body).await;
    assert_eq!(ack["method"], "notifications/subscriptions/acknowledged");
    assert_eq!(
        ack["params"]["_meta"]["io.modelcontextprotocol/subscriptionId"],
        "sub-1"
    );
    assert_eq!(
        ack["params"]["notifications"],
        json!({ "toolsListChanged": true })
    );

    let by_b = stateless(
        &app,
        &b.access,
        "tools/call",
        Some("enable_toolsets"),
        json!({ "name": "enable_toolsets", "arguments": { "toolsets": ["models"] } }),
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(by_b.body["result"]["isError"], false, "{:?}", by_b.body);
    let by_a = stateless(
        &app,
        &a.access,
        "tools/call",
        Some("enable_toolsets"),
        json!({ "name": "enable_toolsets", "arguments": { "toolsets": ["logs"] } }),
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(
        by_a.headers[header::CONTENT_TYPE],
        "application/json",
        "2026-07-28 tells listeners, not the response"
    );
    let changed = next(&mut body).await;
    assert_eq!(
        changed["method"], "notifications/tools/list_changed",
        "only a's own change: {changed}"
    );
    assert_eq!(
        changed["params"]["_meta"]["io.modelcontextprotocol/subscriptionId"],
        "sub-1"
    );
    let mut more = reader(&owner.org_id);
    more["orgs"][0]["projects"]["rights"]
        .as_array_mut()
        .unwrap()
        .push(json!("limits.view"));
    app.call(
        Method::PUT,
        &format!("/me/agents/{}/rights", a.agent),
        Some(more),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    let regranted = next(&mut body).await;
    assert_eq!(
        regranted["method"], "notifications/tools/list_changed",
        "approving a right changes the list too"
    );

    let nothing = app
        .router
        .clone()
        .oneshot(listen(
            &a.access,
            json!({ "resourceSubscriptions": ["ui://kaeso/stats"] }),
        ))
        .await
        .unwrap();
    let all = axum::body::to_bytes(nothing.into_body(), 1 << 20)
        .await
        .unwrap();
    let messages = sse_messages(&all);
    assert_eq!(messages.len(), 2, "{messages:?}");
    assert_eq!(messages[0]["params"]["notifications"], json!({}));
    assert_eq!(messages[1]["id"], "sub-1");
    assert_eq!(messages[1]["result"]["resultType"], "complete");

    let legacy = mcp(&app, &a.access, "subscriptions/listen", json!({}))
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(legacy.body["error"]["code"], -32601);
}

async fn call_2026(app: &App, token: &str, name: &str, params: Value, elicitation: bool) -> Value {
    let mut params = params;
    let mut meta = json!({ "io.modelcontextprotocol/protocolVersion": "2026-07-28" });
    if elicitation {
        meta["io.modelcontextprotocol/clientCapabilities"] = json!({ "elicitation": {} });
    }
    params["_meta"] = meta;
    params["name"] = json!(name);
    let r = app
        .raw(
            Request::builder()
                .method(Method::POST)
                .uri("/mcp")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header("mcp-protocol-version", "2026-07-28")
                .header("mcp-method", "tools/call")
                .header("mcp-name", name)
                .body(Body::from(
                    json!({ "jsonrpc": "2.0", "id": 11, "method": "tools/call", "params": params })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .expect_status(StatusCode::OK);
    r.body["result"].clone()
}

#[tokio::test]
async fn results_name_the_server_and_destructive_tools_ask_the_user_first() {
    let (_s, app, owner) = setup().await;
    let project = common::first_project(&app, &owner).await;
    let a = sign_in(
        &app,
        &owner.cookie,
        grant(
            &owner.org_id,
            &["org.view"],
            &["project.view", "keys.all.view", "keys.all.manage"],
        ),
    )
    .await;
    let keys = format!("/orgs/{}/projects/{project}/keys", owner.org_id);
    let new_key = |name: &'static str| {
        let app = &app;
        let keys = keys.clone();
        let cookie = owner.cookie.clone();
        async move {
            app.post(&keys, json!({ "name": name }), Some(&cookie))
                .await
                .expect_status(StatusCode::CREATED)
                .body["id"]
                .as_str()
                .unwrap()
                .to_owned()
        }
    };
    let state_of = |key: String| {
        let app = &app;
        let keys = keys.clone();
        let cookie = owner.cookie.clone();
        async move {
            app.get(&format!("{keys}/{key}"), &cookie)
                .await
                .expect_status(StatusCode::OK)
                .body["state"]
                .clone()
        }
    };
    let first = new_key("first").await;
    let args = |key: &str| json!({ "org": owner.org_id, "project": project, "key": key, "agent_model": "claude" });

    let listed = mcp_at(
        &app,
        &a.access,
        "/mcp?toolsets=all",
        "tools/list",
        json!({}),
    )
    .await
    .expect_status(StatusCode::OK);
    let find = |name: &str| {
        listed.body["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == name)
            .cloned()
            .unwrap()
    };
    assert_eq!(
        find("post_project_key_disable")["annotations"]["destructiveHint"],
        true
    );
    assert_eq!(
        find("post_project_key_enable")["annotations"]["destructiveHint"],
        false
    );
    let key_schema = &find("get_project_key")["outputSchema"];
    assert_eq!(key_schema["type"], "object");
    assert!(
        key_schema["properties"]["state"].is_object(),
        "{key_schema}"
    );
    let read = call_2026(
        &app,
        &a.access,
        "get_project_key",
        json!({ "arguments": args(&first) }),
        true,
    )
    .await;
    assert_eq!(
        read["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "kaeso"
    );
    meets_output_schema("get_project_key", &read);

    let asked = call_2026(
        &app,
        &a.access,
        "post_project_key_disable",
        json!({ "arguments": args(&first) }),
        true,
    )
    .await;
    assert_eq!(asked["resultType"], "input_required", "{asked}");
    let request = &asked["inputRequests"]["confirm"];
    assert_eq!(request["method"], "elicitation/create");
    assert_eq!(request["params"]["mode"], "form");
    let message = request["params"]["message"].as_str().unwrap();
    assert!(
        message.starts_with("Release helper asks to call post_project_key_disable on ")
            && message.ends_with("Allow it?"),
        "{message}"
    );
    let state = asked["requestState"].as_str().unwrap().to_owned();
    assert_eq!(state_of(first.clone()).await, "active");

    let answered = |action: &'static str, state: String, key: String| {
        let app = &app;
        let access = a.access.clone();
        let arguments = args(&key);
        async move {
            call_2026(
                app,
                &access,
                "post_project_key_disable",
                json!({ "arguments": arguments, "inputResponses": { "confirm": { "action": action } }, "requestState": state }),
                true,
            )
            .await
        }
    };
    let declined = answered("decline", state.clone(), first.clone()).await;
    assert_eq!(declined["isError"], true, "{declined}");
    assert!(
        declined["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("didn't allow")
    );
    assert_eq!(state_of(first.clone()).await, "active");
    let tampered = answered("accept", format!("{state}x"), first.clone()).await;
    assert_eq!(
        tampered["resultType"], "input_required",
        "a changed state asks again"
    );
    let second = new_key("second").await;
    let other_key = answered("accept", state.clone(), second.clone()).await;
    assert_eq!(
        other_key["resultType"], "input_required",
        "an answer holds only for the call it was asked for"
    );
    assert_eq!(state_of(second.clone()).await, "active");
    let allowed = answered("accept", state.clone(), first.clone()).await;
    assert_eq!(allowed["resultType"], "complete", "{allowed}");
    assert_eq!(allowed["isError"], false, "{allowed}");
    assert_eq!(
        allowed["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "kaeso"
    );
    assert_eq!(state_of(first.clone()).await, "disabled");
    let through_call_tool = call_2026(
        &app,
        &a.access,
        "call_tool",
        json!({ "arguments": { "name": "post_project_key_disable", "arguments": args(&second) } }),
        true,
    )
    .await;
    assert_eq!(through_call_tool["resultType"], "input_required");

    let without = call_2026(
        &app,
        &a.access,
        "post_project_key_disable",
        json!({ "arguments": args(&second) }),
        false,
    )
    .await;
    assert_eq!(
        without["isError"], false,
        "a client that can't answer gets the hint only: {without}"
    );
    assert_eq!(state_of(second).await, "disabled");
    let third = new_key("third").await;
    let legacy = tool(&app, &a.access, "post_project_key_disable", args(&third)).await;
    assert_eq!(legacy["isError"], false, "{legacy}");
    assert!(
        legacy.get("_meta").is_none(),
        "older versions name the server in initialize"
    );
}

async fn device_start(app: &App, client: &str) -> Value {
    oauth_post(
        app,
        "/oauth/device_authorization",
        form(&[("client_id", client), ("scope", "kaeso")]),
    )
    .await
    .expect_status(StatusCode::OK)
    .body
}

async fn device_poll(app: &App, client: &str, device_code: &str) -> common::Resp {
    oauth_post(
        app,
        "/oauth/token",
        form(&[
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ("device_code", device_code),
            ("client_id", client),
        ]),
    )
    .await
}

async fn device_request(app: &App, cookie: &str, user_code: &str) -> common::Resp {
    app.post(
        "/me/agent-requests/device",
        json!({ "user_code": user_code }),
        Some(cookie),
    )
    .await
}

#[tokio::test]
async fn a_device_signs_in_with_the_code_its_user_types_into_the_console() {
    let (_s, app, owner) = setup().await;
    let meta = app
        .raw(
            Request::builder()
                .uri("/.well-known/oauth-authorization-server")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(
        meta.body["device_authorization_endpoint"],
        "https://kaeso.test/oauth/device_authorization"
    );
    assert!(
        meta.body["grant_types_supported"]
            .as_array()
            .unwrap()
            .contains(&json!("urn:ietf:params:oauth:grant-type:device_code"))
    );
    let client = register(&app, "Kaeso CLI").await;
    let started = device_start(&app, &client).await;
    let device_code = started["device_code"].as_str().unwrap();
    let user_code = started["user_code"].as_str().unwrap();
    assert!(device_code.starts_with("kso_dc_"));
    assert_eq!(user_code.len(), 9);
    assert_eq!(user_code.as_bytes()[4], b'-');
    assert!(
        user_code
            .chars()
            .all(|c| c == '-' || "BCDFGHJKLMNPQRSTVWXZ".contains(c))
    );
    assert_eq!(started["verification_uri"], "https://kaeso.test/device");
    assert_eq!(
        started["verification_uri_complete"],
        format!("https://kaeso.test/device#user_code={user_code}")
    );
    assert_eq!(started["expires_in"], 900);
    assert_eq!(started["interval"], 5);

    let waiting = device_poll(&app, &client, device_code).await;
    assert_eq!(waiting.status, StatusCode::BAD_REQUEST);
    assert_eq!(waiting.body["error"], "authorization_pending");
    let hasty = device_poll(&app, &client, device_code).await;
    assert_eq!(hasty.body["error"], "slow_down");
    app.clock.advance(time::Duration::seconds(5));

    let typed = user_code.to_lowercase().replace('-', " ");
    let found = device_request(&app, &owner.cookie, &typed)
        .await
        .expect_status(StatusCode::OK);
    let request = found.body["request"].as_str().unwrap();
    let view = app
        .post(
            "/me/agent-requests/view",
            json!({ "request": request }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(view.body["client"], "Kaeso CLI");
    assert_eq!(view.body["device"], true);
    assert_eq!(view.body["redirect_host"], "");
    assert_eq!(view.body["portal"], Value::Null);

    let approved = approve(&app, &owner.cookie, request, builder(&owner.org_id))
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(approved.body["redirect_to"], Value::Null);
    let agent = approved.body["agent"].as_str().unwrap();

    let tokens = device_poll(&app, &client, device_code)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(tokens.body["token_type"], "Bearer");
    let access = tokens.body["access_token"].as_str().unwrap();
    let me = app
        .raw(
            Request::builder()
                .uri("/platform/v1/me")
                .header(header::AUTHORIZATION, format!("Bearer {access}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(me.body["id"], owner.user_id);

    let again = device_poll(&app, &client, device_code).await;
    assert_eq!(again.status, StatusCode::BAD_REQUEST);
    assert_eq!(again.body["error"], "invalid_grant");
    let gone = device_request(&app, &owner.cookie, user_code).await;
    assert_eq!(gone.status, StatusCode::BAD_REQUEST);

    let audit = app
        .get("/instance/audit-log?action=agent.", &owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    let entry = &audit.body["data"][0];
    assert_eq!(entry["target_id"], agent);
    assert_eq!(entry["after"]["device"], true);
    assert_eq!(entry["after"]["client"], "Kaeso CLI");
}

#[tokio::test]
async fn a_denied_or_expired_device_sign_in_tells_the_device_and_gives_no_tokens() {
    let (_s, app, owner) = setup().await;
    let client = register(&app, "Kaeso CLI").await;

    let started = device_start(&app, &client).await;
    let device_code = started["device_code"].as_str().unwrap();
    let found = device_request(&app, &owner.cookie, started["user_code"].as_str().unwrap())
        .await
        .expect_status(StatusCode::OK);
    let denied = app
        .post(
            "/me/agent-requests/deny",
            json!({ "request": found.body["request"] }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(denied.body["redirect_to"], Value::Null);
    let told = device_poll(&app, &client, device_code).await;
    assert_eq!(told.status, StatusCode::BAD_REQUEST);
    assert_eq!(told.body["error"], "access_denied");
    assert_eq!(
        device_poll(&app, &client, device_code).await.body["error"],
        "invalid_grant"
    );

    let late = device_start(&app, &client).await;
    app.clock.advance(time::Duration::minutes(16));
    let unknown = device_request(&app, &owner.cookie, late["user_code"].as_str().unwrap()).await;
    assert_eq!(unknown.status, StatusCode::BAD_REQUEST);
    assert_eq!(unknown.body["error"]["param"], "user_code");
    assert_eq!(
        unknown.body["error"]["message"],
        "No sign-in is waiting for this code; check it or start the sign-in again."
    );
    let expired = device_poll(&app, &client, late["device_code"].as_str().unwrap()).await;
    assert_eq!(expired.body["error"], "expired_token");
}

#[tokio::test]
async fn device_codes_belong_to_their_client_and_guesses_are_limited() {
    let (_s, app, owner) = setup().await;
    let client = register(&app, "Kaeso CLI").await;
    let other = register(&app, "Another CLI").await;
    let started = device_start(&app, &client).await;
    let device_code = started["device_code"].as_str().unwrap();

    let stolen = device_poll(&app, &other, device_code).await;
    assert_eq!(stolen.body["error"], "invalid_grant");
    let stranger = oauth_post(
        &app,
        "/oauth/device_authorization",
        form(&[("client_id", "agc_00000000000000000000000000")]),
    )
    .await;
    assert_eq!(stranger.status, StatusCode::UNAUTHORIZED);
    assert_eq!(stranger.body["error"], "invalid_client");
    let portal = oauth_post(
        &app,
        "/oauth/device_authorization",
        form(&[("client_id", &client), ("scope", "everything")]),
    )
    .await;
    assert_eq!(portal.body["error"], "invalid_scope");
    let signed_out = app
        .post(
            "/me/agent-requests/device",
            json!({ "user_code": "BCDF-GHJK" }),
            None,
        )
        .await;
    assert_eq!(signed_out.status, StatusCode::UNAUTHORIZED);

    for _ in 0..10 {
        let wrong = device_request(&app, &owner.cookie, "BBBB-BBBB").await;
        assert_eq!(wrong.status, StatusCode::BAD_REQUEST);
    }
    let throttled =
        device_request(&app, &owner.cookie, started["user_code"].as_str().unwrap()).await;
    assert_eq!(throttled.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(
        throttled.body["error"]["message"],
        "Too many codes tried; try again in 15 minutes."
    );
}

#[tokio::test]
async fn an_agent_cant_stop_a_session_kaeso_doesnt_carry_and_hears_why() {
    let (_s, app, owner) = setup().await;
    app.state
        .clickhouse
        .as_ref()
        .unwrap()
        .migrate(&app.state.pg)
        .await
        .unwrap();
    let project = common::first_project(&app, &owner).await;
    let a = sign_in(
        &app,
        &owner.cookie,
        grant(
            &owner.org_id,
            &["org.view"],
            &["project.view", "logs.metadata.view", "sessions.stop"],
        ),
    )
    .await;
    let refused = tool(
        &app,
        &a.access,
        "post_project_session_stop",
        json!({
            "org": owner.org_id, "project": project, "agent_model": "claude",
            "session": "4e1f7a1c-2b3d-4c5e-8f9a-0b1c2d3e4f5a", "body": {}
        }),
    )
    .await;
    assert_eq!(refused["isError"], true, "{refused:?}");
    let error = &refused["structuredContent"]["error"];
    assert_eq!(error["type"], "session_not_carried", "{refused:?}");
    assert_eq!(
        error["message"],
        "No request of this session goes through Kaeso, so it can't stop it."
    );
}
