#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::time::Duration;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::v1::{Answer, Env, chat, messages};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

async fn env() -> Env {
    let e = common::v1::env(None, Some(&[])).await;
    e.app
        .state
        .clickhouse
        .as_ref()
        .unwrap()
        .migrate(&e.app.state.pg)
        .await
        .unwrap();
    e
}

fn base(env: &Env) -> String {
    format!("/orgs/{}/projects/{}", env.owner.org_id, env.project)
}

async fn flush(env: &Env) {
    env.app.state.in_flight.settled().await;
    kaeso_server::services::logs::flush_all(&env.app.state, Duration::from_secs(10)).await;
}

async fn send(env: &Env, path: &str, headers: &[(&str, &str)], body: Value) -> Answer {
    let mut req = Request::builder()
        .uri(path)
        .method("POST")
        .header("authorization", format!("Bearer {}", env.key))
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json");
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    let resp = env
        .app
        .router
        .clone()
        .oneshot(
            req.body(Body::from(serde_json::to_vec(&body).unwrap()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = resp.status();
    let headers = resp.headers().clone();
    let body = resp
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec();
    Answer {
        status,
        headers,
        body,
    }
}

/// A request with a raw body and the owner's session, for uploads and exports.
async fn raw(env: &Env, method: Method, path: &str, body: &str) -> (StatusCode, Vec<u8>) {
    let req = Request::builder()
        .method(method)
        .uri(format!("/platform/v1{}{path}", base(env)))
        .header(
            "cookie",
            format!("__Host-kaeso_session={}", env.owner.cookie),
        )
        .header("origin", common::ORIGIN)
        .header("content-type", "application/x-ndjson")
        .body(Body::from(body.to_owned()))
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    (
        status,
        resp.into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
}

async fn dataset(env: &Env, name: &str) -> String {
    env.app
        .post(
            &format!("{}/datasets", base(env)),
            json!({ "name": name, "description": "Mail the support team answered." }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn items(env: &Env, id: &str) -> Vec<Value> {
    env.app
        .get(
            &format!("{}/datasets/{id}/items?limit=100", base(env)),
            &env.owner.cookie,
        )
        .await
        .expect_status(StatusCode::OK)
        .body["data"]
        .as_array()
        .unwrap()
        .clone()
}

fn item(text: &str) -> Value {
    json!({ "input": { "messages": [{ "role": "user", "content": text }] }, "expected": "Tomorrow." })
}

#[tokio::test]
async fn a_dataset_holds_items_written_as_chat_requests_and_counts_them() {
    let env = env().await;
    let id = dataset(&env, "Support mail").await;
    let added = env
        .app
        .post(
            &format!("{}/datasets/{id}/items", base(&env)),
            json!({
                "input": {
                    "messages": [{ "role": "system", "content": "Be brief." }, { "role": "user", "content": "When?" }],
                    "stream": true,
                    "temperature": 0.2
                },
                "expected": { "answer": "tomorrow" },
                "variables": { "company": "Acme" },
                "metadata": { "ticket": 4471 }
            }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body;
    assert!(added["id"].as_str().unwrap().starts_with("ditem_"));
    assert_eq!(added["input"]["temperature"], 0.2);
    assert!(added["input"].get("stream").is_none(), "{added}");
    assert!(added["input"].get("model").is_none(), "{added}");
    assert_eq!(added["expected"], json!({ "answer": "tomorrow" }));
    assert_eq!(added["variables"], json!({ "company": "Acme" }));
    assert!(added["bytes"].as_i64().unwrap() > 0);
    env.app
        .post(
            &format!("{}/datasets/{id}/items", base(&env)),
            item("Where?"),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);

    let listed = items(&env, &id).await;
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[1]["input"]["messages"][0]["content"], "Where?");
    let one = env
        .app
        .get(&format!("{}/datasets/{id}", base(&env)), &env.owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(one.body["item_count"], 2);

    let item_id = added["id"].as_str().unwrap();
    let changed = env
        .app
        .call(
            Method::PATCH,
            &format!("{}/datasets/{id}/items/{item_id}", base(&env)),
            Some(json!({ "expected": null, "metadata": { "ticket": 1 } })),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK)
        .body;
    assert_eq!(changed["expected"], Value::Null);
    assert_eq!(changed["metadata"], json!({ "ticket": 1 }));
    assert_eq!(changed["variables"], json!({ "company": "Acme" }));

    env.app
        .call(
            Method::DELETE,
            &format!("{}/datasets/{id}/items/{item_id}", base(&env)),
            None,
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::NO_CONTENT);
    let one = env
        .app
        .get(&format!("{}/datasets/{id}", base(&env)), &env.owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(one.body["item_count"], 1);

    let renamed = env
        .app
        .call(
            Method::PATCH,
            &format!("{}/datasets/{id}", base(&env)),
            Some(json!({ "name": "Support mail, December" })),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(renamed.body["name"], "Support mail, December");
    assert_eq!(
        renamed.body["description"],
        "Mail the support team answered."
    );

    let audit = env
        .app
        .get(
            &format!("/orgs/{}/audit-log?action=dataset", env.owner.org_id),
            &env.owner.cookie,
        )
        .await
        .expect_status(StatusCode::OK);
    let actions: Vec<&str> = audit.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["action"].as_str().unwrap())
        .collect();
    assert_eq!(
        actions,
        [
            "dataset.update",
            "dataset.item_delete",
            "dataset.item_update",
            "dataset.items_add",
            "dataset.items_add",
            "dataset.create"
        ]
    );
}

#[tokio::test]
async fn an_item_that_isnt_a_chat_request_is_refused_with_its_field() {
    let env = env().await;
    let id = dataset(&env, "Support mail").await;
    for (body, param) in [
        (json!({ "input": "Hi" }), "input"),
        (
            json!({ "input": { "model": "gpt-4o", "messages": [] } }),
            "input.model",
        ),
        (json!({ "input": { "messages": [] } }), "input"),
        (
            json!({ "input": { "messages": [{ "role": "user", "content": "x" }] }, "variables": { "a": 1 } }),
            "variables",
        ),
        (
            json!({ "input": { "messages": [{ "role": "user", "content": "x" }] }, "metadata": [1] }),
            "metadata",
        ),
        (
            json!({ "input": { "messages": [{ "role": "user", "content": "x".repeat(300 * 1024) }] } }),
            "input",
        ),
    ] {
        let r = env
            .app
            .post(
                &format!("{}/datasets/{id}/items", base(&env)),
                body.clone(),
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{param}: {:?}", r.body);
        assert!(
            r.body["error"]["param"]
                .as_str()
                .unwrap()
                .starts_with(param),
            "{param}: {:?}",
            r.body
        );
    }
    let r = env
        .app
        .post(
            &format!("{}/datasets/{id}/items", base(&env)),
            json!({ "input": { "messages": [{ "role": "robot", "content": "x" }] } }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert!(
        r.body["error"]["param"]
            .as_str()
            .unwrap()
            .starts_with("input.messages"),
        "{:?}",
        r.body
    );
    assert_eq!(items(&env, &id).await.len(), 0);
}

#[tokio::test]
async fn an_upload_adds_every_line_or_none_and_the_export_reads_back_the_same() {
    let env = env().await;
    let id = dataset(&env, "Support mail").await;
    let good = [item("One"), item("Two"), json!({ "input": { "messages": [{ "role": "user", "content": "Three" }] }, "variables": { "company": "Acme" } })]
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    let bad = format!("{good}\n\n{{\"input\": {{\"messages\": []}}}}\n");
    let (status, body) = raw(
        &env,
        Method::POST,
        &format!("/datasets/{id}/items/upload"),
        &bad,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let body: Value = serde_json::from_slice(&body).unwrap();
    assert!(
        body["error"]["param"]
            .as_str()
            .unwrap()
            .starts_with("lines[4].input"),
        "{body}"
    );
    assert!(items(&env, &id).await.is_empty());
    for nothing in ["", "\n\n", "not json"] {
        let (status, _) = raw(
            &env,
            Method::POST,
            &format!("/datasets/{id}/items/upload"),
            nothing,
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{nothing:?}");
    }

    let (status, body) = raw(
        &env,
        Method::POST,
        &format!("/datasets/{id}/items/upload"),
        &good,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    assert_eq!(serde_json::from_slice::<Value>(&body).unwrap()["added"], 3);

    let (status, exported) = raw(&env, Method::GET, &format!("/datasets/{id}/export"), "").await;
    assert_eq!(status, StatusCode::OK);
    let exported = String::from_utf8(exported).unwrap();
    let lines: Vec<Value> = exported
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[2]["variables"], json!({ "company": "Acme" }));
    assert_eq!(lines[0]["expected"], "Tomorrow.");

    let copy = dataset(&env, "Copy").await;
    let (status, _) = raw(
        &env,
        Method::POST,
        &format!("/datasets/{copy}/items/upload"),
        &exported,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let strip = |v: Vec<Value>| -> Vec<Value> {
        v.into_iter()
            .map(|i| json!([i["input"], i["expected"], i["variables"], i["metadata"]]))
            .collect()
    };
    assert_eq!(
        strip(items(&env, &copy).await),
        strip(items(&env, &id).await)
    );
}

#[tokio::test]
async fn logged_requests_become_items_with_their_reply_and_prompt_variables() {
    let env = env().await;
    env.app
        .post(
            &format!("{}/prompts", base(&env)),
            json!({ "name": "support-reply", "version": {
                "messages": [{ "role": "system", "content": "You answer for {{company}}." }],
                "labels": ["production"]
            } }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let prompted = send(
        &env,
        "/v1/chat/completions",
        &[
            ("kaeso-prompt", "support-reply"),
            ("kaeso-prompt-variables", r#"{"company":"Acme"}"#),
        ],
        chat("gpt-4o", "Where is my parcel?"),
    )
    .await;
    assert_eq!(prompted.status, StatusCode::OK, "{}", prompted.text());
    let anthropic = send(
        &env,
        "/v1/messages",
        &[],
        messages("claude-haiku-4-5", "When?"),
    )
    .await;
    let embedding = send(
        &env,
        "/v1/embeddings",
        &[],
        json!({ "model": "text-embedding-3-small", "input": "x" }),
    )
    .await;
    flush(&env).await;
    let id = dataset(&env, "From the log").await;
    let request_id = |a: &Answer| a.header("kaeso-request-id").unwrap().to_owned();
    let r = env
        .app
        .post(
            &format!("{}/datasets/{id}/items/from-logs", base(&env)),
            json!({ "request_ids": [
                request_id(&prompted),
                request_id(&anthropic),
                request_id(&embedding),
                "req_01m7h88803ep3sk3rt84ynzy2c"
            ] }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(
        r.body,
        json!({ "added": 2, "no_content": 0, "not_text": 1, "unwritable": 0, "too_large": 0, "not_found": 1, "capped": false })
    );
    let all = items(&env, &id).await;
    let from_prompt = all
        .iter()
        .find(|i| i["metadata"]["prompt"] == "support-reply")
        .unwrap();
    assert_eq!(from_prompt["variables"], json!({ "company": "Acme" }));
    assert_eq!(
        from_prompt["input"]["messages"],
        json!([{ "role": "user", "content": "Where is my parcel?" }]),
        "the app's own request, without the prompt"
    );
    assert_eq!(from_prompt["metadata"]["prompt_version"], 1);
    assert_eq!(from_prompt["metadata"]["request_id"], request_id(&prompted));
    assert_eq!(from_prompt["source_request_id"], request_id(&prompted));
    assert!(from_prompt["expected"].is_string(), "{from_prompt}");
    let from_messages = all
        .iter()
        .find(|i| i["metadata"]["model"] == "anthropic/claude-haiku-4-5")
        .unwrap();
    assert_eq!(from_messages["input"]["max_completion_tokens"], 256);

    let r = env
        .app
        .post(
            &format!("{}/datasets/{id}/items/from-logs?model=gpt-4o", base(&env)),
            json!({}),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(r.body["added"], 1);
    assert_eq!(items(&env, &id).await.len(), 3);

    env.app
        .call(
            Method::PATCH,
            &format!("{}/logs/settings", base(&env)),
            Some(json!({ "content_logging": false })),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    let unkept = send(
        &env,
        "/v1/messages",
        &[],
        messages("claude-haiku-4-5", "No content"),
    )
    .await;
    flush(&env).await;
    let r = env
        .app
        .post(
            &format!("{}/datasets/{id}/items/from-logs", base(&env)),
            json!({ "request_ids": [request_id(&unkept)] }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(
        (&r.body["added"], &r.body["no_content"]),
        (&json!(0), &json!(1))
    );
    let r = env
        .app
        .post(
            &format!("{}/datasets/{id}/items/from-logs", base(&env)),
            json!({ "request_ids": [] }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.body["error"]["param"], "request_ids");
}

#[tokio::test]
async fn an_archived_dataset_keeps_its_items_and_takes_no_more() {
    let env = env().await;
    let id = dataset(&env, "Old").await;
    env.app
        .post(
            &format!("{}/datasets/{id}/items", base(&env)),
            item("One"),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let archived = env
        .app
        .call(
            Method::DELETE,
            &format!("{}/datasets/{id}", base(&env)),
            None,
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    assert!(archived.body["archived_at"].is_string());
    let r = env
        .app
        .post(
            &format!("{}/datasets/{id}/items", base(&env)),
            item("Two"),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(items(&env, &id).await.len(), 1);
    let listed = env
        .app
        .get(&format!("{}/datasets", base(&env)), &env.owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    assert!(listed.body["data"].as_array().unwrap().is_empty());
    let all = env
        .app
        .get(
            &format!("{}/datasets?include_archived=true", base(&env)),
            &env.owner.cookie,
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(all.body["data"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn a_full_dataset_takes_no_more_items() {
    let env = env().await;
    let id = dataset(&env, "Full").await;
    sqlx::query("UPDATE datasets SET item_count = 9999")
        .execute(&env.app.state.pg)
        .await
        .unwrap();
    let two = format!("{}\n{}", item("One"), item("Two"));
    let (status, _) = raw(
        &env,
        Method::POST,
        &format!("/datasets/{id}/items/upload"),
        &two,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    env.app
        .post(
            &format!("{}/datasets/{id}/items", base(&env)),
            item("One"),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
}

#[tokio::test]
async fn datasets_hold_prompts_and_replies_so_viewers_dont_see_them() {
    let env = env().await;
    let id = dataset(&env, "Private").await;
    let (viewer, _) = common::join_first_project(
        &env.app,
        &env.owner,
        json!({ "email": "viewer@example.com", "role": "member" }),
        "Viewer",
    )
    .await;
    let r = env
        .app
        .get(&format!("{}/datasets", base(&env)), &viewer)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let (developer, _) = common::join_first_project(
        &env.app,
        &env.owner,
        json!({ "email": "dev@example.com", "role": "developer" }),
        "Dev",
    )
    .await;
    env.app
        .get(&format!("{}/datasets/{id}/items", base(&env)), &developer)
        .await
        .expect_status(StatusCode::OK);
    env.app
        .post(
            &format!("{}/datasets/{id}/items", base(&env)),
            item("One"),
            Some(&developer),
        )
        .await
        .expect_status(StatusCode::CREATED);
}
