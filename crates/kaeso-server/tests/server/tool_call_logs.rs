#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use crate::common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use common::{App, Owner};
use kaeso_testkit::mcp::{MockMcp, Options};
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};

const LOOPBACK: (&str, &str) = ("KAESO_MCP_SERVERS_ALLOWED_NETWORKS", "127.0.0.0/8");

struct Env {
    app: App,
    owner: Owner,
    project: String,
    key: String,
    key_id: String,
}

impl Env {
    fn at(&self) -> String {
        format!("/orgs/{}/projects/{}", self.owner.org_id, self.project)
    }
}

async fn env(s: &TestServices, mock: &MockMcp) -> Env {
    let app = App::start_with(s, &[LOOPBACK]).await;
    app.state
        .clickhouse
        .as_ref()
        .unwrap()
        .migrate(&app.state.pg)
        .await
        .unwrap();
    let owner = app.setup().await;
    let project = common::first_project(&app, &owner).await;
    app.post(
        &format!("/orgs/{}/mcp-servers", owner.org_id),
        json!({ "handle": "x", "name": "X", "url": mock.url(), "auth_method": "none", "projects": [project] }),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::CREATED);
    app.state.in_flight.settled().await;
    let at = format!("/orgs/{}/projects/{project}", owner.org_id);
    let tools = app.get(&format!("{at}/tools"), &owner.cookie).await;
    let post = tools.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "create_post")
        .unwrap()["id"]
        .clone();
    app.call(
        Method::PATCH,
        &format!("{at}/tools"),
        Some(json!({ "tools": [{ "id": post, "enabled": true }] })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    let key = app
        .post(
            &format!("{at}/keys"),
            json!({ "name": "claude", "tools": true }),
            Some(&owner.cookie),
        )
        .await;
    Env {
        key: key.body["secret"].as_str().unwrap().to_owned(),
        key_id: key.body["id"].as_str().unwrap().to_owned(),
        app,
        owner,
        project,
    }
}

async fn call(e: &Env, tool: &str) -> common::Resp {
    e.app
        .raw(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/mcp/{}", e.project))
                .header(header::AUTHORIZATION, format!("Bearer {}", e.key))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::ACCEPT, "application/json, text/event-stream")
                .header("mcp-protocol-version", "2025-11-25")
                .body(Body::from(
                    json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": { "text": "Hello" } } })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
}

async fn flushed(e: &Env) {
    e.app.state.in_flight.settled().await;
    kaeso_server::services::logs::flush_once(&e.app.state)
        .await
        .unwrap();
    kaeso_server::services::usage::flush(&e.app.state)
        .await
        .unwrap();
}

async fn calls(e: &Env, query: &str) -> Value {
    let r = e
        .app
        .get(
            &format!("{}/logs/tool-calls{query}", e.at()),
            &e.owner.cookie,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body
}

#[tokio::test]
async fn tool_calls_are_logged_with_their_content_where_content_is_kept() {
    let s = TestServices::start().await;
    let mock = MockMcp::start(Options::default()).await;
    let e = env(&s, &mock).await;
    assert_eq!(
        call(&e, "x__create_post").await.body["result"]["isError"],
        false
    );
    assert_eq!(call(&e, "x__get_me").await.body["error"]["code"], -32602);
    flushed(&e).await;

    let all = calls(&e, "").await;
    assert_eq!(all["data"].as_array().unwrap().len(), 2);
    let refused = calls(&e, "?status=refused").await;
    let off = &refused["data"][0];
    assert_eq!(
        (off["tool"].as_str(), off["error_type"].as_str()),
        (Some("x__get_me"), Some("tool_off"))
    );
    let ok = &calls(&e, "?status=ok").await["data"][0];
    assert_eq!(ok["tool"], "x__create_post");
    assert_eq!(ok["upstream_tool"], "create_post");
    assert_eq!(ok["caller"]["kind"], "user");
    assert_eq!(ok["caller"]["id"], e.owner.user_id);
    assert_eq!(ok["key_id"], e.key_id);
    assert_eq!(ok["source"], "portal");
    assert_eq!(ok["has_content"], true);
    assert!(ok["upstream_ms"].is_number());
    let one = e
        .app
        .get(
            &format!("{}/logs/tool-calls/{}", e.at(), ok["id"].as_str().unwrap()),
            &e.owner.cookie,
        )
        .await;
    assert_eq!(one.body["content"]["arguments"], json!({ "text": "Hello" }));
    assert_eq!(one.body["content"]["result"]["result"]["isError"], false);
    assert_eq!(
        calls(&e, &format!("?key={}&tool=x__create_post", e.key_id)).await["data"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let r = e
        .app
        .get(
            &format!("{}/logs/tool-calls?status=maybe", e.at()),
            &e.owner.cookie,
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);

    let tools = e
        .app
        .get(&format!("{}/tools", e.at()), &e.owner.cookie)
        .await;
    let counted: Vec<(&str, &Value)> = tools.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| (t["name"].as_str().unwrap(), &t["calls_7d"]))
        .collect();
    assert!(counted.contains(&("create_post", &json!(1))), "{counted:?}");
    assert!(counted.contains(&("get_me", &json!(1))), "{counted:?}");
    assert!(
        counted.contains(&("search_posts", &json!(0))),
        "{counted:?}"
    );
    let servers = e
        .app
        .get(&format!("{}/mcp-servers", e.at()), &e.owner.cookie)
        .await;
    let x = &servers.body["data"][0];
    assert_eq!(x["calls_7d"], 2);
    assert!(x["last_call_at"].is_string());
    assert!(x["url"].as_str().unwrap().starts_with("http://127.0.0.1"));

    e.app
        .call(
            Method::PATCH,
            &format!("{}/logs/settings", e.at()),
            Some(json!({ "content_logging": false })),
            Some(&e.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    e.app.clock.advance(time::Duration::seconds(1));
    call(&e, "x__create_post").await;
    flushed(&e).await;
    let listed = calls(&e, "?status=ok").await;
    let contents: Vec<&Value> = listed["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| &c["has_content"])
        .collect();
    assert_eq!(contents, [&json!(false), &json!(true)], "{listed:#?}");
    let r = e
        .app
        .get(
            &format!("{}/logs/tool-calls/call_00000000000000000000000000", e.at()),
            &e.owner.cookie,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(
        r.body["error"]["message"],
        "No such tool call, or you cannot see it."
    );
}

#[tokio::test]
async fn a_tool_call_rate_stops_calls_with_retry_after_and_usage_counts_them() {
    let s = TestServices::start().await;
    let mock = MockMcp::start(Options::default()).await;
    let e = env(&s, &mock).await;
    let r = e
        .app
        .post(
            &format!("{}/limits", e.at()),
            json!({ "level": "key", "key": e.key_id, "kind": "tool_call_rate", "period": "minute", "amount": "2" }),
            Some(&e.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let r = e
        .app
        .post(
            &format!("{}/limits", e.at()),
            json!({ "level": "project", "kind": "tool_call_rate", "period": "day", "amount": "2" }),
            Some(&e.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.body["error"]["message"], "Rates are per `minute`.");

    for _ in 0..2 {
        assert_eq!(
            call(&e, "x__create_post").await.body["result"]["isError"],
            false
        );
    }
    let limited = call(&e, "x__create_post").await;
    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(limited.headers.contains_key(header::RETRY_AFTER));
    assert_eq!(limited.body["error"]["code"], -32000);
    assert!(
        limited.body["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with(
                "Rate limit reached: this key's tool call rate of 2 tool calls per minute; retry in"
            ),
        "{:?}",
        limited.body
    );
    flushed(&e).await;
    let rows = calls(&e, "?error_type=limited").await;
    assert_eq!(rows["data"].as_array().unwrap().len(), 1);

    let usage = e
        .app
        .get(&format!("{}/usage?group_by=day", e.at()), &e.owner.cookie)
        .await;
    let today = &usage.body["data"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    assert_eq!(
        (
            today["tool_calls"].clone(),
            today["tool_call_errors"].clone()
        ),
        (json!(3), json!(1))
    );
    assert_eq!(today["requests"], 0, "tool calls aren't model requests");
    let by_model = e
        .app
        .get(&format!("{}/usage?group_by=model", e.at()), &e.owner.cookie)
        .await;
    assert_eq!(by_model.body["data"], json!([]));
}

#[tokio::test]
async fn the_playground_calls_a_tool_as_the_person_and_logs_it() {
    let s = TestServices::start().await;
    let mock = MockMcp::start(Options::default()).await;
    let e = env(&s, &mock).await;
    let tools = e
        .app
        .get(&format!("{}/tools", e.at()), &e.owner.cookie)
        .await;
    let id = |name: &str| {
        tools.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == name)
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let call = |tool: String| {
        let at = e.at();
        let cookie = e.owner.cookie.clone();
        let app = &e.app;
        async move {
            app.post(
                &format!("{at}/tools/{tool}/call"),
                json!({ "arguments": { "text": "Hello" } }),
                Some(&cookie),
            )
            .await
        }
    };
    let ran = call(id("create_post")).await;
    assert_eq!(ran.status, StatusCode::OK, "{:?}", ran.body);
    assert_eq!(ran.body["result"]["isError"], false);
    assert_eq!(ran.body["error"], Value::Null);
    let off = call(id("get_me")).await;
    assert_eq!(off.status, StatusCode::OK);
    assert_eq!(off.body["error"]["code"], -32602);
    assert_eq!(
        call("tool_00000000000000000000000000".to_owned())
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(call("nope".to_owned()).await.status, StatusCode::NOT_FOUND);

    flushed(&e).await;
    let logged = calls(&e, "?status=ok").await;
    assert_eq!(logged["data"][0]["source"], "playground");
    assert_eq!(logged["data"][0]["client"], "Kaeso Playground");
    assert_eq!(logged["data"][0]["caller"]["id"], e.owner.user_id);
}

#[tokio::test]
async fn the_playground_reads_a_tool_answer_that_arrives_as_a_stream() {
    let s = TestServices::start().await;
    let mock = MockMcp::start(Options {
        stream_calls: true,
        ..Options::default()
    })
    .await;
    let e = env(&s, &mock).await;
    let tools = e
        .app
        .get(&format!("{}/tools", e.at()), &e.owner.cookie)
        .await;
    let post = tools.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "create_post")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let r = e
        .app
        .post(
            &format!("{}/tools/{post}/call", e.at()),
            json!({ "arguments": { "text": "Hello" } }),
            Some(&e.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["result"]["isError"], false);
}

async fn export(e: &Env, query: &str) -> (StatusCode, String, String) {
    let resp = tower::ServiceExt::oneshot(
        e.app.router.clone(),
        Request::builder()
            .uri(format!(
                "/platform/v1{}/logs/tool-calls/export{query}",
                e.at()
            ))
            .header(
                header::COOKIE,
                format!("__Host-kaeso_session={}", e.owner.cookie),
            )
            .body(Body::empty())
            .unwrap(),
    )
    .await
    .unwrap();
    let status = resp.status();
    let kind = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .map(|v| v.to_str().unwrap().to_owned())
        .unwrap_or_default();
    let body = http_body_util::BodyExt::collect(resp.into_body())
        .await
        .unwrap()
        .to_bytes();
    (status, kind, String::from_utf8(body.to_vec()).unwrap())
}

#[tokio::test]
async fn tool_calls_export_as_csv_or_json_lines_with_their_arguments_and_results() {
    let s = TestServices::start().await;
    let mock = MockMcp::start(Options::default()).await;
    let e = env(&s, &mock).await;
    call(&e, "x__create_post").await;
    e.app.clock.advance(time::Duration::seconds(1));
    call(&e, "x__get_me").await;
    flushed(&e).await;

    let (status, kind, csv) = export(&e, "?format=csv").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(kind, "text/csv; charset=utf-8");
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), 3, "{csv}");
    assert!(lines[0].starts_with("id,started_at,tool,upstream_tool,server,"));
    assert!(lines[1].contains("\"x__get_me\"") && lines[1].contains("\"tool_off\""));
    assert!(lines[2].contains("\"x__create_post\",\"create_post\"") && lines[2].ends_with(",true"));

    let (status, kind, jsonl) = export(&e, "?include_content=true&status=ok").await;
    assert_eq!(
        (status, kind.as_str()),
        (StatusCode::OK, "application/x-ndjson")
    );
    let rows: Vec<Value> = jsonl
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["tool"], "x__create_post");
    assert_eq!(rows[0]["content"]["arguments"], json!({ "text": "Hello" }));
    assert_eq!(rows[0]["content"]["result"]["result"]["isError"], false);

    let (_, _, plain) = export(&e, "").await;
    let first: Value = serde_json::from_str(plain.lines().next().unwrap()).unwrap();
    assert!(first.get("content").is_none());

    let (status, _, refused) = export(&e, "?format=csv&include_content=true").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{refused}");
    let (status, _, _) = export(&e, "?format=xml").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn tool_calls_are_counted_by_source_status_and_error_type() {
    let recorder = metrics_exporter_prometheus::PrometheusBuilder::new().build_recorder();
    let handle = recorder.handle();
    let _local = metrics::set_default_local_recorder(&recorder);
    let s = TestServices::start().await;
    let mock = MockMcp::start(Options::default()).await;
    let e = env(&s, &mock).await;
    assert_eq!(
        call(&e, "x__create_post").await.body["result"]["isError"],
        false
    );
    assert_eq!(call(&e, "x__get_me").await.body["error"]["code"], -32602);
    mock.set_tools(Vec::new());
    call(&e, "x__create_post").await;
    let text = handle.render();
    let count = |labels: &str| -> u64 {
        text.lines()
            .find_map(|l| l.strip_prefix(&format!("kaeso_tool_calls_total{{{labels}}} ")))
            .unwrap_or_else(|| panic!("no {labels} in {text}"))
            .parse()
            .unwrap()
    };
    assert_eq!(count("source=\"portal\",status=\"ok\",error_type=\"\""), 1);
    assert_eq!(
        count("source=\"portal\",status=\"refused\",error_type=\"tool_off\""),
        1
    );
    let failed: Vec<&str> = text
        .lines()
        .filter(|l| l.starts_with("kaeso_tool_calls_total{source=\"portal\",status=\"error\""))
        .collect();
    assert_eq!(failed.len(), 1, "{text}");
    assert!(
        text.contains("kaeso_tool_call_duration_seconds_count{source=\"portal\",status=\"ok\"} 1"),
        "{text}"
    );
}

#[tokio::test]
async fn a_key_calls_a_tool_with_its_own_tool_access_not_its_owners() {
    let s = TestServices::start().await;
    let mock = MockMcp::start(Options::default()).await;
    let e = env(&s, &mock).await;
    let tools = e
        .app
        .get(&format!("{}/tools", e.at()), &e.owner.cookie)
        .await;
    let post = tools.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "create_post")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let call = |secret: String| {
        let app = &e.app;
        let path = format!("{}/tools/{post}/call", e.at());
        async move {
            app.with_key(
                Method::POST,
                &path,
                Some(json!({ "arguments": { "text": "Hello" } })),
                &secret,
            )
            .await
        }
    };

    let platform = e
        .app
        .post(
            &format!("{}/keys", e.at()),
            json!({ "name": "ci", "access": "platform" }),
            Some(&e.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    assert_eq!(platform.body["tools"], false);
    let r = call(platform.body["secret"].as_str().unwrap().to_owned()).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    assert_eq!(
        r.body["error"]["message"],
        "This key has no tool access; use a key with tool access to call tools."
    );

    let narrow = e
        .app
        .post(
            &format!("{}/keys", e.at()),
            json!({ "name": "narrow", "access": "platform", "tools": true }),
            Some(&e.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    e.app
        .call(
            Method::PUT,
            &format!(
                "{}/tool-access/{}",
                e.at(),
                narrow.body["id"].as_str().unwrap()
            ),
            Some(json!({ "tools": [] })),
            Some(&e.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    let r = call(narrow.body["secret"].as_str().unwrap().to_owned()).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["result"], Value::Null, "{:?}", r.body);
    assert_eq!(
        r.body["error"]["message"],
        "You may not call `x__create_post`; ask a project admin for access to it."
    );

    let r = e
        .app
        .post(
            &format!("{}/tools/{post}/call", e.at()),
            json!({ "arguments": { "text": "Hello" } }),
            Some(&e.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        r.body["error"],
        Value::Null,
        "the key's list doesn't narrow its owner: {:?}",
        r.body
    );
}
