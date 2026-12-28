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

/// A model request with extra headers, sent with the project's key.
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

fn sent(env: &Env) -> String {
    env.mock.last().unwrap().json().to_string()
}

fn version(system: &str, user: &str) -> Value {
    json!({
        "messages": [
            { "role": "system", "content": system },
            { "role": "user", "content": user },
            { "role": "assistant", "content": "Understood." }
        ]
    })
}

async fn add_prompt(env: &Env, name: &str, first: Value) -> Value {
    env.app
        .post(
            &format!("{}/prompts", base(env)),
            json!({ "name": name, "description": "Replies to support mail.", "version": first }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body
}

async fn add_version(env: &Env, prompt: &str, body: Value) -> Value {
    env.app
        .post(
            &format!("{}/prompts/{prompt}/versions", base(env)),
            body,
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body
}

async fn label(env: &Env, prompt: &str, label: &str, version: i32) -> Value {
    env.app
        .call(
            Method::PUT,
            &format!("{}/prompts/{prompt}/labels/{label}", base(env)),
            Some(json!({ "version": version })),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK)
        .body
}

const ACME: &[(&str, &str)] = &[
    ("kaeso-prompt", "support-reply"),
    ("kaeso-prompt-variables", r#"{"company":"Acme"}"#),
];

#[tokio::test]
async fn a_request_names_a_prompt_and_gets_the_version_its_label_points_to() {
    let env = env().await;
    let mut first = version("You answer mail for {{company}}.", "Example: {{example}}");
    first["variables"] = json!([{ "name": "example", "default": "a late parcel" }]);
    first["labels"] = json!(["production"]);
    first["note"] = json!("First draft");
    let prompt = add_prompt(&env, "support-reply", first).await;
    assert_eq!(prompt["name"], "support-reply");
    assert_eq!(prompt["latest_version"], 1);
    assert_eq!(
        prompt["labels"],
        json!([{ "label": "production", "version": 1 }])
    );

    let r = send(
        &env,
        "/v1/messages",
        ACME,
        messages("claude-haiku-4-5", "Where is my order?"),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let body = env.mock.last().unwrap().json();
    assert_eq!(body["system"][0]["text"], "You answer mail for Acme.");
    assert_eq!(
        body["messages"][0]["content"][0]["text"],
        "Example: a late parcel"
    );
    assert_eq!(body["messages"][1]["content"][0]["text"], "Understood.");
    assert_eq!(body["messages"][2]["content"], "Where is my order?");

    add_version(
        &env,
        "support-reply",
        json!({ "messages": [{ "role": "system", "content": "Version two for {{company}}." }] }),
    )
    .await;
    let latest = [
        ("kaeso-prompt", "support-reply@latest"),
        ("kaeso-prompt-variables", r#"{"company":"Acme"}"#),
    ];
    send(
        &env,
        "/v1/messages",
        &latest,
        messages("claude-haiku-4-5", "Hi"),
    )
    .await;
    assert!(sent(&env).contains("Version two for Acme."));
    send(
        &env,
        "/v1/messages",
        ACME,
        messages("claude-haiku-4-5", "Hi"),
    )
    .await;
    assert!(
        sent(&env).contains("You answer mail for Acme."),
        "production is still 1"
    );

    // A moved label is seen by the next request: the change forgets what gateways hold.
    let moved = label(&env, "support-reply", "production", 2).await;
    assert_eq!(
        moved["labels"],
        json!([{ "label": "production", "version": 2 }])
    );
    send(
        &env,
        "/v1/messages",
        ACME,
        messages("claude-haiku-4-5", "Hi"),
    )
    .await;
    assert!(sent(&env).contains("Version two for Acme."));
    let pinned = [
        ("kaeso-prompt", "support-reply@1"),
        ("kaeso-prompt-variables", r#"{"company":"Acme"}"#),
    ];
    send(
        &env,
        "/v1/messages",
        &pinned,
        messages("claude-haiku-4-5", "Hi"),
    )
    .await;
    assert!(sent(&env).contains("You answer mail for Acme."));

    env.app
        .call(
            Method::DELETE,
            &format!("{}/prompts/support-reply/labels/production", base(&env)),
            None,
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    let before = env.mock.received().len();
    let r = send(
        &env,
        "/v1/messages",
        ACME,
        messages("claude-haiku-4-5", "Hi"),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert!(r.text().contains("labelled `production`"), "{}", r.text());
    assert_eq!(env.mock.received().len(), before, "nothing was sent");
}

#[tokio::test]
async fn chat_and_gemini_requests_take_a_prompt_from_the_headers_too() {
    let env = env().await;
    let mut first = version("You answer mail for {{company}}.", "Be kind.");
    first["labels"] = json!(["production"]);
    first["settings"] = json!({ "temperature": 0.2, "max_output_tokens": 300 });
    add_prompt(&env, "support-reply", first).await;

    let r = send(&env, "/v1/chat/completions", ACME, chat("gpt-4o", "Hi")).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let body = env.mock.last().unwrap().json();
    let text = body.to_string();
    assert!(text.contains("You answer mail for Acme."), "{text}");
    assert!(text.contains("Be kind."), "{text}");
    assert_eq!(body["temperature"], 0.2, "{text}");
    assert_eq!(body["max_output_tokens"], 300, "{text}");

    let mut own = chat("gpt-4o", "Hi");
    own["temperature"] = json!(0.9);
    send(&env, "/v1/chat/completions", ACME, own).await;
    assert_eq!(
        env.mock.last().unwrap().json()["temperature"],
        0.9,
        "the request's setting wins"
    );

    let r = send(
        &env,
        "/v1/models/claude-haiku-4-5:generateContent",
        ACME,
        json!({ "contents": [{ "role": "user", "parts": [{ "text": "Hi" }] }] }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(sent(&env).contains("You answer mail for Acme."));
}

#[tokio::test]
async fn a_responses_prompt_that_names_a_library_prompt_is_filled_in_and_any_other_goes_on() {
    let env = env().await;
    let mut first = version("You answer mail for {{company}}.", "Be kind.");
    first["labels"] = json!(["production", "staging"]);
    first["settings"] = json!({ "model": "gpt-4o" });
    let prompt = add_prompt(&env, "support-reply", first).await;
    let id = prompt["id"].as_str().unwrap();

    for named in ["support-reply", id] {
        let r = send(
            &env,
            "/v1/responses",
            &[],
            json!({
                "prompt": { "id": named, "version": "staging", "variables": { "company": "Acme" } },
                "input": "Where is my order?"
            }),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{named}: {}", r.text());
        let body = env.mock.last().unwrap().json();
        assert_eq!(body["model"], "gpt-4o", "the prompt's model");
        assert!(body.get("prompt").is_none(), "{body}");
        assert!(
            body.to_string().contains("You answer mail for Acme."),
            "{body}"
        );
    }

    let r = send(
        &env,
        "/v1/responses",
        &[],
        json!({ "model": "gpt-4o", "prompt": { "id": "pmpt_abc123", "version": "2" }, "input": "x" }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        env.mock.last().unwrap().json()["prompt"],
        json!({ "id": "pmpt_abc123", "version": "2" }),
        "OpenAI's own prompts reach OpenAI"
    );

    let r = send(
        &env,
        "/v1/responses",
        ACME,
        json!({ "prompt": { "id": "support-reply", "variables": { "company": "Acme" } }, "input": "x" }),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(r.json()["error"]["param"], "kaeso-prompt");
}

/// A path, the prompt headers sent to it and the field the refusal names.
type Case<'a> = (&'a str, &'a [(&'a str, &'a str)], &'a str);

#[tokio::test]
async fn a_request_that_fills_a_prompt_in_wrongly_is_refused_before_anything_is_sent() {
    let env = env().await;
    let mut first = version("You answer mail for {{company}}.", "Be kind.");
    first["labels"] = json!(["production"]);
    add_prompt(&env, "support-reply", first).await;
    add_prompt(&env, "empty", Value::Null).await;

    let cases: &[Case] = &[
        (
            "/v1/chat/completions",
            &[("kaeso-prompt", "support-reply")],
            "kaeso-prompt-variables.company",
        ),
        (
            "/v1/chat/completions",
            &[
                ("kaeso-prompt", "support-reply"),
                ("kaeso-prompt-variables", r#"{"company":"A","tone":"warm"}"#),
            ],
            "kaeso-prompt-variables.tone",
        ),
        (
            "/v1/chat/completions",
            &[
                ("kaeso-prompt", "support-reply"),
                ("kaeso-prompt-variables", r#"{"company":1}"#),
            ],
            "kaeso-prompt-variables.company",
        ),
        (
            "/v1/chat/completions",
            &[
                ("kaeso-prompt", "support-reply"),
                ("kaeso-prompt-variables", "[]"),
            ],
            "kaeso-prompt-variables",
        ),
        (
            "/v1/chat/completions",
            &[("kaeso-prompt", "Support Reply")],
            "kaeso-prompt",
        ),
        (
            "/v1/chat/completions",
            &[("kaeso-prompt", "nobody")],
            "kaeso-prompt",
        ),
        (
            "/v1/chat/completions",
            &[("kaeso-prompt", "support-reply@9")],
            "kaeso-prompt",
        ),
        (
            "/v1/chat/completions",
            &[("kaeso-prompt", "support-reply@beta")],
            "kaeso-prompt",
        ),
        (
            "/v1/chat/completions",
            &[("kaeso-prompt", "empty@latest")],
            "kaeso-prompt",
        ),
        (
            "/v1/chat/completions",
            &[("kaeso-prompt-variables", r#"{"company":"A"}"#)],
            "kaeso-prompt-variables",
        ),
    ];
    let before = env.mock.received().len();
    for (path, headers, param) in cases {
        let r = send(&env, path, headers, chat("claude-haiku-4-5", "Hi")).await;
        assert_eq!(
            r.status,
            StatusCode::BAD_REQUEST,
            "{headers:?}: {}",
            r.text()
        );
        assert_eq!(
            r.json()["error"]["type"],
            "invalid_request_error",
            "{}",
            r.text()
        );
        assert_eq!(
            r.json()["error"]["param"],
            *param,
            "{headers:?}: {}",
            r.text()
        );
    }
    let r = send(
        &env,
        "/v1/messages",
        &[("kaeso-prompt", "support-reply")],
        messages("claude-haiku-4-5", "Hi"),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());

    let r = send(
        &env,
        "/v1/embeddings",
        ACME,
        json!({ "model": "text-embedding-3-small", "input": "x" }),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(r.json()["error"]["param"], "kaeso-prompt");

    let r = send(
        &env,
        "/v1/responses",
        &[],
        json!({ "prompt": { "id": "support-reply", "version": "Beta" }, "input": "x" }),
    )
    .await;
    assert_eq!(r.json()["error"]["param"], "prompt.version", "{}", r.text());
    let r = send(
        &env,
        "/v1/responses",
        &[],
        json!({ "prompt": { "id": "support-reply", "variables": { "company": ["A"] } }, "input": "x" }),
    )
    .await;
    assert_eq!(
        r.json()["error"]["param"],
        "prompt.variables.company",
        "{}",
        r.text()
    );
    let r = send(
        &env,
        "/v1/responses",
        &[],
        json!({ "prompt": { "id": "pmpt_abc123" }, "input": "x" }),
    )
    .await;
    assert_eq!(r.json()["error"]["param"], "model", "{}", r.text());
    assert_eq!(env.mock.received().len(), before, "nothing was sent");
}

#[tokio::test]
async fn the_log_names_the_prompt_and_version_and_filters_and_exports_by_them() {
    let env = env().await;
    let mut first = version("You answer mail for {{company}}.", "Be kind.");
    first["labels"] = json!(["production"]);
    let prompt = add_prompt(&env, "support-reply", first).await;
    let id = prompt["id"].as_str().unwrap().to_owned();
    add_version(
        &env,
        "support-reply",
        json!({ "messages": [{ "role": "system", "content": "Two for {{company}}." }] }),
    )
    .await;
    let v2 = [
        ("kaeso-prompt", "support-reply@2"),
        ("kaeso-prompt-variables", r#"{"company":"Acme"}"#),
    ];
    let first_id = send(
        &env,
        "/v1/messages",
        ACME,
        messages("claude-haiku-4-5", "a"),
    )
    .await
    .header("kaeso-request-id")
    .unwrap()
    .to_owned();
    send(&env, "/v1/messages", &v2, messages("claude-haiku-4-5", "b")).await;
    send(&env, "/v1/messages", &v2, messages("claude-haiku-4-5", "c")).await;
    send(&env, "/v1/messages", &[], messages("claude-haiku-4-5", "d")).await;
    let r = common::v1::call(
        &env,
        "/v1/feedback",
        Some(&env.key),
        false,
        Some(json!({ "request_id": first_id, "score": 0.5, "name": "helpful" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    flush(&env).await;

    let list = |q: String| {
        let env = &env;
        async move {
            env.app
                .get(&format!("{}/logs{q}", base(env)), &env.owner.cookie)
                .await
                .expect_status(StatusCode::OK)
                .body["data"]
                .as_array()
                .unwrap()
                .clone()
        }
    };
    let all = list(String::new()).await;
    assert_eq!(all.len(), 4);
    let prompts: Vec<&Value> = all.iter().map(|l| &l["prompt"]).collect();
    assert_eq!(prompts.iter().filter(|p| p.is_null()).count(), 1);
    let v2 = json!({ "id": id, "name": "support-reply", "version": 2 });
    assert_eq!(prompts.iter().filter(|p| ***p == v2).count(), 2);
    assert_eq!(list("?prompt=support-reply".into()).await.len(), 3);
    assert_eq!(
        list(format!("?prompt={id}&prompt_version=2")).await.len(),
        2
    );
    let r = env
        .app
        .get(
            &format!("{}/logs?prompt_version=2", base(&env)),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.body["error"]["param"], "prompt_version");

    let csv = export(&env).await;
    let header = csv.lines().next().unwrap();
    assert!(
        header.ends_with(",feedback,prompt,prompt_version,eval_run,route_labels,routed_for,client_session,client_prompt,client_agent,client_parent_agent,client_agent_type,client_request_class,repository,branch,price_source,price_id,groups,chosen_model"),
        "{header}"
    );
    // Lines that end so before their price source, price version, groups and chosen model.
    let ending = |end: &str| {
        csv.lines()
            .filter(|l| l.rsplitn(5, ',').last().unwrap().ends_with(end))
            .count()
    };
    assert_eq!(
        ending(",\"support-reply\",2,\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\""),
        2,
        "{csv}"
    );
    assert_eq!(
        ending(",\"\",,\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\""),
        1,
        "{csv}"
    );

    env.app.clock.advance(time::Duration::seconds(1));
    let usage = env
        .app
        .get(
            &format!("{}/prompts/{id}/usage", base(&env)),
            &env.owner.cookie,
        )
        .await
        .expect_status(StatusCode::OK)
        .body;
    let versions = usage["versions"].as_array().unwrap();
    assert_eq!(versions.len(), 2);
    assert_eq!(
        (&versions[0]["version"], &versions[0]["requests"]),
        (&json!(2), &json!(2))
    );
    assert_eq!(
        (&versions[1]["version"], &versions[1]["requests"]),
        (&json!(1), &json!(1))
    );
    assert_eq!(versions[1]["failed"], 0);
    assert_eq!(versions[1]["currency"], "USD");
    assert_eq!(
        versions[1]["feedback"],
        json!([{ "name": "helpful", "count": 1, "mean": 0.5 }])
    );
    assert!(versions[0]["input_tokens"].as_u64().unwrap() > 0);
    let r = env
        .app
        .get(
            &format!(
                "{}/prompts/{id}/usage?from=2026-01-02T00:00:00Z&to=2026-01-01T00:00:00Z",
                base(&env)
            ),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}

async fn export(env: &Env) -> String {
    let req = axum::http::Request::builder()
        .uri(format!("/platform/v1{}/logs/export?format=csv", base(env)))
        .header(
            "cookie",
            format!("__Host-kaeso_session={}", env.owner.cookie),
        )
        .body(Body::empty())
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    String::from_utf8(body.to_vec()).unwrap()
}

#[tokio::test]
async fn versions_never_change_and_labels_move_between_them() {
    let env = env().await;
    let created = add_prompt(&env, "support-reply", version("A {{x}}", "B")).await;
    assert_eq!(created["latest_version"], 1);
    let two = add_version(
        &env,
        "support-reply",
        json!({
            "messages": [{ "role": "user", "content": "{{x}} and {{y}}" }],
            "variables": [{ "name": "y", "default": "why" }],
            "settings": { "model": "gpt-4o", "reasoning_effort": "low" },
            "note": "Shorter",
            "labels": ["production", "production"]
        }),
    )
    .await;
    assert_eq!(two["version"], 2);
    assert_eq!(
        two["variables"],
        json!([{ "name": "x" }, { "name": "y", "default": "why" }])
    );
    assert_eq!(two["labels"], json!(["production"]));
    assert_eq!(
        two["settings"],
        json!({ "model": "gpt-4o", "reasoning_effort": "low" })
    );

    let get = |path: String| {
        let env = &env;
        async move {
            env.app
                .get(
                    &format!("{}/prompts/support-reply{path}", base(env)),
                    &env.owner.cookie,
                )
                .await
        }
    };
    for pick in ["2", "production", "latest"] {
        let r = get(format!("/versions/{pick}"))
            .await
            .expect_status(StatusCode::OK);
        assert_eq!(r.body["version"], 2, "{pick}");
        assert_eq!(r.body["note"], "Shorter");
    }
    get("/versions/3".into())
        .await
        .expect_status(StatusCode::NOT_FOUND);
    get("/versions/Prod".into())
        .await
        .expect_status(StatusCode::NOT_FOUND);
    let page = get("/versions?limit=1".into())
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(page.body["data"][0]["version"], 2);
    let next = page.body["next_cursor"].as_str().unwrap();
    let rest = get(format!("/versions?limit=1&after={next}"))
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(rest.body["data"][0]["version"], 1);
    assert_eq!(rest.body["has_more"], false);

    let changed = sqlx::query("UPDATE prompt_versions SET note = 'x'")
        .execute(&env.app.state.pg)
        .await;
    assert!(changed.is_err(), "a version never changes");

    let r = env
        .app
        .call(
            Method::PUT,
            &format!("{}/prompts/support-reply/labels/latest", base(&env)),
            Some(json!({ "version": 1 })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.body["error"]["param"], "label");
    let r = env
        .app
        .call(
            Method::PUT,
            &format!("{}/prompts/support-reply/labels/staging", base(&env)),
            Some(json!({ "version": 7 })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.body["error"]["param"], "version");
    let moved = label(&env, "support-reply", "production", 1).await;
    assert_eq!(
        moved["labels"],
        json!([{ "label": "production", "version": 1 }])
    );

    let audit = env
        .app
        .get(
            &format!("/orgs/{}/audit-log?action=prompt", env.owner.org_id),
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
            "prompt.label_move",
            "prompt.version_create",
            "prompt.create"
        ]
    );
}

#[tokio::test]
async fn a_new_prompt_or_version_is_refused_with_the_field_that_is_wrong() {
    let env = env().await;
    let post = |path: &'static str, body: Value| {
        let env = &env;
        async move {
            env.app
                .post(
                    &format!("{}{path}", base(env)),
                    body,
                    Some(&env.owner.cookie),
                )
                .await
        }
    };
    for (body, status, param) in [
        (json!({ "name": "Support" }), 400, Some("name")),
        (json!({ "name": "a_b" }), 400, Some("name")),
        (
            json!({ "name": "ok", "description": "x".repeat(301) }),
            400,
            Some("description"),
        ),
        (
            json!({ "name": "ok", "version": { "messages": [] } }),
            400,
            Some("version.messages"),
        ),
        (
            json!({ "name": "ok", "version": { "messages": [{ "role": "user", "content": "a" }, { "role": "system", "content": "b" }] } }),
            400,
            Some("version.messages[1].role"),
        ),
        (
            json!({ "name": "ok", "version": { "messages": [{ "role": "user", "content": "a" }], "variables": [{ "name": "b" }] } }),
            400,
            Some("version.variables[0].name"),
        ),
        (
            json!({ "name": "ok", "version": { "messages": [{ "role": "user", "content": "a" }], "settings": { "temperature": 3 } } }),
            400,
            Some("version.settings.temperature"),
        ),
        (
            json!({ "name": "ok", "version": { "messages": [{ "role": "user", "content": "a" }], "labels": ["latest"] } }),
            400,
            Some("version.labels[0]"),
        ),
        (json!({ "name": "ok", "extra": 1 }), 400, None),
    ] {
        let r = post("/prompts", body.clone()).await;
        assert_eq!(r.status.as_u16(), status, "{body}: {:?}", r.body);
        if let Some(p) = param {
            assert_eq!(r.body["error"]["param"], p, "{body}");
        }
    }
    post("/prompts", json!({ "name": "support-reply" }))
        .await
        .expect_status(StatusCode::CREATED);
    post("/prompts", json!({ "name": "support-reply" }))
        .await
        .expect_status(StatusCode::CONFLICT);
}

#[tokio::test]
async fn an_archived_prompt_serves_no_request_and_frees_its_name() {
    let env = env().await;
    let mut first = version("Old {{company}}.", "x");
    first["labels"] = json!(["production"]);
    let old = add_prompt(&env, "support-reply", first).await;
    let old_id = old["id"].as_str().unwrap();
    let r = env
        .app
        .call(
            Method::DELETE,
            &format!("{}/prompts/support-reply", base(&env)),
            None,
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    assert!(r.body["archived_at"].is_string());
    let r = send(
        &env,
        "/v1/messages",
        ACME,
        messages("claude-haiku-4-5", "Hi"),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());

    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("{}/prompts/{old_id}", base(&env)),
            Some(json!({ "description": "x" })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);

    let mut first = version("New {{company}}.", "x");
    first["labels"] = json!(["production"]);
    add_prompt(&env, "support-reply", first).await;
    let r = send(
        &env,
        "/v1/messages",
        ACME,
        messages("claude-haiku-4-5", "Hi"),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(sent(&env).contains("New Acme."));

    let listed = env
        .app
        .get(&format!("{}/prompts", base(&env)), &env.owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(listed.body["data"].as_array().unwrap().len(), 1);
    let all = env
        .app
        .get(
            &format!("{}/prompts?include_archived=true", base(&env)),
            &env.owner.cookie,
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(all.body["data"].as_array().unwrap().len(), 2);
    env.app
        .get(
            &format!("{}/prompts/{old_id}/versions/1", base(&env)),
            &env.owner.cookie,
        )
        .await
        .expect_status(StatusCode::OK);
}

#[tokio::test]
async fn viewers_read_prompts_and_only_managers_change_them() {
    let env = env().await;
    add_prompt(&env, "support-reply", version("A {{x}}", "B")).await;
    let (viewer, _) = common::join_first_project(
        &env.app,
        &env.owner,
        json!({ "email": "viewer@example.com", "role": "member" }),
        "Viewer",
    )
    .await;
    env.app
        .get(&format!("{}/prompts/support-reply", base(&env)), &viewer)
        .await
        .expect_status(StatusCode::OK);
    env.app
        .get(
            &format!("{}/prompts/support-reply/versions/1", base(&env)),
            &viewer,
        )
        .await
        .expect_status(StatusCode::OK);
    for (method, path, body) in [
        (Method::POST, "/prompts", Some(json!({ "name": "other" }))),
        (
            Method::POST,
            "/prompts/support-reply/versions",
            Some(json!({ "messages": [{ "role": "user", "content": "x" }] })),
        ),
        (
            Method::PUT,
            "/prompts/support-reply/labels/production",
            Some(json!({ "version": 1 })),
        ),
        (Method::DELETE, "/prompts/support-reply", None),
    ] {
        let r = env
            .app
            .call(
                method.clone(),
                &format!("{}{path}", base(&env)),
                body,
                Some(&viewer),
            )
            .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{method} {path}");
    }
}
