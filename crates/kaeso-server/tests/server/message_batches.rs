#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::v1::{Answer, Capture, Env};
use serde_json::{Value, json};
use tower::ServiceExt;

const MODEL: &str = "anthropic/claude-haiku-4-5";

async fn env() -> Env {
    common::v1::env(Some(Arc::new(Capture::default())), None).await
}

async fn send(env: &Env, key: &str, method: &str, path: &str, body: Option<Value>) -> Answer {
    let mut req = Request::builder()
        .uri(path)
        .method(method)
        .header("x-api-key", key)
        .header("anthropic-version", "2023-06-01");
    if body.is_some() {
        req = req.header("content-type", "application/json");
    }
    let body = body.map_or_else(Vec::new, |b| b.to_string().into_bytes());
    let resp = env
        .app
        .router
        .clone()
        .oneshot(req.body(Body::from(body)).unwrap())
        .await
        .unwrap();
    let status = resp.status();
    let headers = resp.headers().clone();
    let body = http_body_util::BodyExt::collect(resp.into_body())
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

fn request(id: &str, model: &str, text: &str) -> Value {
    json!({
        "custom_id": id,
        "params": {
            "model": model,
            "max_tokens": 50,
            "messages": [{ "role": "user", "content": text }]
        }
    })
}

async fn create(env: &Env, key: &str, requests: Vec<Value>) -> Answer {
    send(
        env,
        key,
        "POST",
        "/v1/messages/batches",
        Some(json!({ "requests": requests })),
    )
    .await
}

async fn recorded(env: &Env, prefix: &str) -> Vec<kaeso_server::model_api::hooks::Outcome> {
    env.outcomes()
        .await
        .into_iter()
        .filter(|o| {
            o.upstream_request_id
                .as_deref()
                .is_some_and(|i| i.starts_with(prefix))
        })
        .collect()
}

#[tokio::test]
async fn a_message_batch_runs_at_anthropic_and_each_result_is_charged_at_the_batch_price() {
    let env = env().await;
    let r = create(
        &env,
        &env.key,
        vec![
            request("msg-1", MODEL, "Say blue."),
            request("msg-2", MODEL, "Say green. [mock:batch-fail]"),
        ],
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let batch = r.json();
    let id = batch["id"].as_str().unwrap().to_owned();
    assert!(
        id.starts_with("msgbatch_") && id != "msgbatch_mock1",
        "{batch}"
    );
    assert_eq!(batch["type"], "message_batch");
    assert_eq!(batch["processing_status"], "in_progress");
    assert_eq!(batch["request_counts"]["processing"], 2);
    assert_eq!(batch["results_url"], Value::Null);

    let sent = env.mock.last().unwrap();
    assert_eq!(sent.path, "/v1/messages/batches");
    let sent = sent.json();
    assert_eq!(sent["requests"][0]["custom_id"], "msg-1");
    assert_eq!(
        sent["requests"][0]["params"]["model"], "claude-haiku-4-5",
        "the provider's model id goes to Anthropic"
    );
    assert_eq!(sent["requests"][1]["params"]["max_tokens"], 50);
    assert!(recorded(&env, "msg-").await.is_empty());

    let r = send(
        &env,
        &env.key,
        "GET",
        &format!("/v1/messages/batches/{id}"),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let done = r.json();
    assert_eq!(done["id"], id);
    assert_eq!(done["processing_status"], "ended");
    assert_eq!(
        done["request_counts"],
        json!({ "processing": 0, "succeeded": 1, "errored": 1, "canceled": 0, "expired": 0 })
    );
    let results_url = done["results_url"].as_str().unwrap();
    assert!(
        results_url.ends_with(&format!("/v1/messages/batches/{id}/results"))
            && !results_url.contains("anthropic.com"),
        "{results_url}"
    );

    let lines = recorded(&env, "msg-").await;
    assert_eq!(lines.len(), 2, "one recorded request per result");
    let ok = lines.iter().find(|o| o.status == 200).unwrap();
    assert_eq!(ok.model_id.as_deref(), Some("claude-haiku-4-5"));
    assert_eq!(ok.requested_model.as_deref(), Some(MODEL));
    assert_eq!(
        ok.usage.as_ref().map(|u| (u.input_tokens, u.output_tokens)),
        Some((10, 18))
    );
    let prices = ok.prices.as_ref().unwrap();
    assert_eq!(
        (prices.input_price, prices.output_price),
        (Some("0.5".parse().unwrap()), Some("2.5".parse().unwrap())),
        "half of Claude Haiku 4.5's price"
    );
    assert!(lines.iter().any(|o| o.status == 400 && o.usage.is_none()));

    let r = send(
        &env,
        &env.key,
        "GET",
        &format!("/v1/messages/batches/{id}/results"),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        r.headers.get("content-type").unwrap(),
        "application/x-jsonl"
    );
    let results: Vec<Value> = r
        .text()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(results.len(), 2);
    assert_eq!(results[0]["custom_id"], "msg-1");
    assert_eq!(results[0]["result"]["type"], "succeeded");
    assert_eq!(
        results[0]["result"]["message"]["usage"]["output_tokens"],
        18
    );
    assert_eq!(results[1]["result"]["type"], "errored");
    assert_eq!(
        results[1]["result"]["error"]["error"]["type"],
        "invalid_request_error"
    );
    assert_eq!(
        recorded(&env, "msg-").await.len(),
        2,
        "a batch is charged once"
    );

    let r = send(&env, &env.key, "GET", "/v1/messages/batches?limit=10", None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let list = r.json();
    assert_eq!(list["data"].as_array().unwrap().len(), 1);
    assert_eq!(list["data"][0]["id"], id);
    assert_eq!(
        (&list["first_id"], &list["last_id"]),
        (&json!(id), &json!(id))
    );
    assert_eq!(list["has_more"], false);

    let r = send(&env, &env.key, "GET", "/v1/batches", None).await;
    assert_eq!(
        r.json()["data"],
        json!([]),
        "OpenAI's list has no Message Batches"
    );
    let r = send(&env, &env.key, "GET", &format!("/v1/batches/{id}"), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_message_batch_is_refused_by_the_request_that_breaks_the_rules() {
    let env = env().await;
    let cases = [
        (vec![], "requests"),
        (
            vec![request("a", MODEL, "Hi"), request("a", MODEL, "Hi")],
            "requests.1.custom_id",
        ),
        (
            vec![
                request("a", MODEL, "Hi"),
                request("b", "openai/gpt-4o", "Hi"),
            ],
            "requests.1.params.model",
        ),
        (
            vec![request("a", "openai/gpt-4o", "Hi")],
            "requests.0.params.model",
        ),
        (
            vec![request("a", "anthropic/claude-none", "Hi")],
            "requests.0.params.model",
        ),
        (
            vec![json!({ "custom_id": "a", "params": { "model": MODEL, "messages": [] } })],
            "requests.0.params.max_tokens",
        ),
        (
            vec![json!({ "custom_id": "a", "params": {
                "model": MODEL, "max_tokens": 5, "stream": true,
                "messages": [{ "role": "user", "content": "Hi" }]
            } })],
            "requests.0.params.stream",
        ),
    ];
    for (requests, param) in cases {
        let r = create(&env, &env.key, requests.clone()).await;
        assert!(
            r.status == StatusCode::BAD_REQUEST || r.status == StatusCode::NOT_FOUND,
            "{requests:?}: {}",
            r.text()
        );
        let body = r.json();
        assert_eq!(body["type"], "error", "{body}");
        assert!(
            body["error"]["message"]
                .as_str()
                .is_some_and(|m| !m.is_empty()),
            "{param}: {body}"
        );
    }
    let base = format!("/orgs/{}/projects/{}", env.owner.org_id, env.project);
    let models = env
        .app
        .get(&format!("{base}/models"), &env.owner.cookie)
        .await;
    let gpt = models.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["model_id"] == "gpt-4o")
        .unwrap()["id"]
        .clone();
    let limited = env
        .app
        .post(
            &format!("{base}/keys"),
            json!({ "name": "one model", "models": [gpt] }),
            Some(&env.owner.cookie),
        )
        .await
        .body["secret"]
        .as_str()
        .unwrap()
        .to_owned();
    let r = create(&env, &limited, vec![request("a", MODEL, "Hi")]).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        format!("No model `{MODEL}` is available to this key.")
    );
    assert!(
        env.mock
            .received()
            .iter()
            .all(|r| !r.path.starts_with("/v1/messages/batches")),
        "a refused batch never reaches the provider"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn another_projects_message_batch_answers_404_and_a_running_one_can_be_canceled() {
    let env = env().await;
    let r = create(
        &env,
        &env.key,
        vec![request("a", MODEL, "Hi [mock:batch-running]")],
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let id = r.json()["id"].as_str().unwrap().to_owned();
    let path = format!("/v1/messages/batches/{id}");
    let r = send(&env, &env.key, "GET", &path, None).await;
    assert_eq!(r.json()["processing_status"], "in_progress");
    let r = send(&env, &env.key, "GET", &format!("{path}/results"), None).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(r.json()["error"]["type"], "invalid_request_error");

    let r = send(&env, &env.key, "POST", &format!("{path}/cancel"), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.json()["processing_status"], "canceling");
    assert_eq!(r.json()["id"], id);
    assert_eq!(
        env.mock.last().unwrap().path,
        "/v1/messages/batches/msgbatch_mock1/cancel"
    );

    let other =
        common::create_project(&env.app, &env.owner.org_id, &env.owner.cookie, "Other").await;
    let key = env
        .app
        .post(
            &format!("/orgs/{}/projects/{other}/keys", env.owner.org_id),
            json!({ "name": "other" }),
            Some(&env.owner.cookie),
        )
        .await
        .body["secret"]
        .as_str()
        .unwrap()
        .to_owned();
    for (method, path) in [
        ("GET", path.clone()),
        ("POST", format!("{path}/cancel")),
        ("GET", format!("{path}/results")),
        ("GET", "/v1/messages/batches/msgbatch_unknown".to_owned()),
    ] {
        let r = send(&env, &key, method, &path, None).await;
        assert_eq!(
            r.status,
            StatusCode::NOT_FOUND,
            "{method} {path}: {}",
            r.text()
        );
        assert_eq!(r.json()["error"]["type"], "not_found_error");
    }
    let r = send(&env, &key, "GET", "/v1/messages/batches", None).await;
    assert_eq!(r.json()["data"], json!([]));
    let r = send(
        &env,
        &env.key,
        "GET",
        "/v1/messages/batches?before_id=x",
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
}

async fn noted_holds(env: &Env) -> Vec<String> {
    let mut conn = env.app.state.valkey.conn();
    let noted: Vec<String> = redis::cmd("KEYS")
        .arg(env.app.state.valkey.key("batchhold:*"))
        .query_async(&mut conn)
        .await
        .unwrap();
    let mut holds = Vec::new();
    for key in noted {
        let mut members: Vec<String> = redis::cmd("SMEMBERS")
            .arg(&key)
            .query_async(&mut conn)
            .await
            .unwrap();
        holds.append(&mut members);
    }
    holds
}

#[tokio::test]
async fn a_message_batch_holds_its_budget_until_it_ends_and_is_refused_when_it_cannot_fit() {
    let env = env().await;
    let limits_path = format!("/orgs/{}/projects/{}/limits", env.owner.org_id, env.project);
    env.app
        .post(
            &limits_path,
            json!({ "level": "project", "kind": "token_budget", "period": "day", "amount": 250, "hard": true, "providers": ["anthropic"] }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);

    let too_much = json!({
        "custom_id": "big",
        "params": { "model": MODEL, "max_tokens": 5000, "messages": [{ "role": "user", "content": "Hi" }] }
    });
    let r = create(&env, &env.key, vec![too_much]).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert_eq!(r.json()["error"]["type"], "rate_limit_error");
    assert!(noted_holds(&env).await.is_empty());

    let r = create(&env, &env.key, vec![request("fit-1", MODEL, "Hi")]).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let id = r.json()["id"].as_str().unwrap().to_owned();
    assert_eq!(
        noted_holds(&env).await.len(),
        1,
        "the budget holds the batch's worst case"
    );

    let r = send(
        &env,
        &env.key,
        "GET",
        &format!("/v1/messages/batches/{id}"),
        None,
    )
    .await;
    assert_eq!(r.json()["processing_status"], "ended", "{}", r.text());
    assert!(
        noted_holds(&env).await.is_empty(),
        "the hold is let go once the results are charged"
    );
    assert_eq!(recorded(&env, "fit-").await.len(), 1);
}
