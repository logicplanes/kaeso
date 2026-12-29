#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::io::Write;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::v1::{Answer, Capture, Env};
use kaeso_core::clock::Clock;
use serde_json::{Value, json};
use tower::ServiceExt;

const MODEL: &str = "anthropic/claude-haiku-4-5";

async fn env() -> Env {
    common::v1::env(Some(Arc::new(Capture::default())), None).await
}

async fn env_with(extra: &[(&str, &str)]) -> Env {
    common::v1::env(Some(Arc::new(Capture::default())), Some(extra)).await
}

async fn send_bytes(
    env: &Env,
    key: &str,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: Vec<u8>,
) -> Answer {
    let mut req = Request::builder()
        .uri(path)
        .method(method)
        .header("x-api-key", key)
        .header("anthropic-version", "2023-06-01");
    for (name, value) in headers {
        req = req.header(*name, *value);
    }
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

async fn send(env: &Env, key: &str, method: &str, path: &str, body: Option<Value>) -> Answer {
    let headers: &[(&str, &str)] = if body.is_some() {
        &[("content-type", "application/json")]
    } else {
        &[]
    };
    let body = body.map_or_else(Vec::new, |b| b.to_string().into_bytes());
    send_bytes(env, key, method, path, headers, body).await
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

async fn created(env: &Env, requests: Vec<Value>) -> String {
    let r = create(env, &env.key, requests).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    r.json()["id"].as_str().unwrap().to_owned()
}

async fn get(env: &Env, path: &str) -> Answer {
    send(env, &env.key, "GET", path, None).await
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

fn uuid_of(id: &str) -> uuid::Uuid {
    uuid::Uuid::parse_str(id.strip_prefix("msgbatch_").unwrap()).unwrap()
}

async fn accounted(env: &Env, id: &str) -> bool {
    sqlx::query_scalar::<_, bool>(
        "SELECT accounted_at IS NOT NULL AND settling_until IS NULL FROM batches WHERE id = $1",
    )
    .bind(uuid_of(id))
    .fetch_one(&env.app.state.pg)
    .await
    .unwrap()
}

async fn run_job(env: &Env, name: &str) -> kaeso_server::jobs::Ran {
    let job = kaeso_server::jobs::all()
        .into_iter()
        .find(|j| j.name == name)
        .unwrap();
    kaeso_server::jobs::run_once(&env.app.state, job)
        .await
        .unwrap()
        .unwrap()
}

fn sent_to_provider(env: &Env, method: &str, path: &str) -> usize {
    env.mock
        .received()
        .iter()
        .filter(|r| r.method == method && r.path == path)
        .count()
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
            request("msg-3", MODEL, "Say red. [mock:batch-expired]"),
        ],
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-model"), Some("claude-haiku-4-5"));
    assert_eq!(r.header("kaeso-provider"), Some("anthropic"));
    assert_eq!(r.header("kaeso-left-out"), None);
    let batch = r.json();
    let id = batch["id"].as_str().unwrap().to_owned();
    assert!(
        id.starts_with("msgbatch_") && id != "msgbatch_mock1",
        "{batch}"
    );
    assert_eq!(batch["type"], "message_batch");
    assert_eq!(batch["processing_status"], "in_progress");
    assert_eq!(batch["request_counts"]["processing"], 3);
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

    let r = get(&env, &format!("/v1/messages/batches/{id}")).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let done = r.json();
    assert_eq!(done["id"], id);
    assert_eq!(done["processing_status"], "ended");
    assert_eq!(
        done["request_counts"],
        json!({ "processing": 0, "succeeded": 1, "errored": 1, "canceled": 0, "expired": 1 })
    );
    let results_url = done["results_url"].as_str().unwrap();
    assert_eq!(
        results_url,
        format!(
            "{}/v1/messages/batches/{id}/results",
            env.app.state.config.public_origin()
        )
    );

    let lines = recorded(&env, "msg-").await;
    assert_eq!(
        lines.len(),
        2,
        "one recorded request per result that ran: {lines:?}"
    );
    let ok = lines.iter().find(|o| o.status == 200).unwrap();
    assert_eq!(ok.model_id.as_deref(), Some("claude-haiku-4-5"));
    assert_eq!(ok.requested_model.as_deref(), Some(MODEL));
    assert_eq!(ok.upstream_request_id.as_deref(), Some("msg-1"));
    assert!(ok.credential_id.is_some(), "the key that paid is recorded");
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
    let failed = lines.iter().find(|o| o.status == 400).unwrap();
    assert_eq!(failed.upstream_request_id.as_deref(), Some("msg-2"));
    assert!(failed.usage.is_none());
    assert!(accounted(&env, &id).await);

    let r = get(&env, &format!("/v1/messages/batches/{id}/results")).await;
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
    assert_eq!(results.len(), 3);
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
    assert_eq!(results[2]["result"], json!({ "type": "expired" }));
    assert_eq!(
        recorded(&env, "msg-").await.len(),
        2,
        "a batch is charged once"
    );

    let r = get(&env, "/v1/messages/batches?limit=10").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let list = r.json();
    assert_eq!(list["data"].as_array().unwrap().len(), 1);
    assert_eq!(list["data"][0]["id"], id);
    assert_eq!(list["data"][0]["results_url"], results_url);
    assert_eq!(
        (&list["first_id"], &list["last_id"]),
        (&json!(id), &json!(id))
    );
    assert_eq!(list["has_more"], false);

    let r = get(&env, "/v1/batches").await;
    assert_eq!(
        r.json()["data"],
        json!([]),
        "OpenAI's list has no Message Batches"
    );
    let r = get(&env, &format!("/v1/batches/{id}")).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_message_batch_is_refused_by_the_request_that_breaks_the_rules() {
    let env = env().await;
    let tool_result_without_call = json!({ "custom_id": "b", "params": {
        "model": MODEL, "max_tokens": 5,
        "messages": [{ "role": "user", "content": [
            { "type": "tool_result", "tool_use_id": "toolu_none", "content": "42" }
        ] }]
    } });
    let threaded = json!({ "custom_id": "b", "params": {
        "model": MODEL, "max_tokens": 5, "thread": { "id": "thread_1" },
        "messages": [{ "role": "user", "content": "Hi" }]
    } });
    // Anthropic's error body has no `param`, so the message names the request.
    let cases = [
        (vec![], "`requests` is required", StatusCode::BAD_REQUEST),
        (
            vec![request("a", MODEL, "Hi"), request("a", MODEL, "Hi")],
            "`requests.1`: The `custom_id` `a` is used more than once",
            StatusCode::BAD_REQUEST,
        ),
        (
            vec![
                request("a", MODEL, "Hi"),
                request("b", "openai/gpt-4o", "Hi"),
            ],
            "`requests.1`: It names another model than the first request",
            StatusCode::BAD_REQUEST,
        ),
        (
            vec![request("a", "openai/gpt-4o", "Hi")],
            "OpenAI runs no Message Batches",
            StatusCode::BAD_REQUEST,
        ),
        (
            vec![request("a", "anthropic/claude-none", "Hi")],
            "No model `anthropic/claude-none` is available to this key.",
            StatusCode::NOT_FOUND,
        ),
        (
            vec![json!({ "custom_id": "a", "params": { "model": MODEL, "messages": [] } })],
            "`requests.0`: ",
            StatusCode::BAD_REQUEST,
        ),
        (
            vec![json!({ "custom_id": "a", "params": {
                "model": MODEL, "max_tokens": 5, "stream": true,
                "messages": [{ "role": "user", "content": "Hi" }]
            } })],
            "`requests.0`: A batch request can't stream",
            StatusCode::BAD_REQUEST,
        ),
        (
            vec![request("a", MODEL, "Hi"), tool_result_without_call],
            "`requests.1`: ",
            StatusCode::BAD_REQUEST,
        ),
        (
            vec![request("a", MODEL, "Hi"), threaded],
            "`requests.1`: Kaeso keeps no message threads",
            StatusCode::BAD_REQUEST,
        ),
    ];
    for (requests, says, status) in cases {
        let r = create(&env, &env.key, requests.clone()).await;
        assert_eq!(r.status, status, "{requests:?}: {}", r.text());
        let body = r.json();
        assert_eq!(body["type"], "error", "{body}");
        assert!(
            body["error"]["message"]
                .as_str()
                .is_some_and(|m| m.starts_with(says)),
            "{says}: {body}"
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

#[tokio::test]
async fn the_model_of_a_message_batchs_tool_is_held_to_the_projects_models() {
    let env = env().await;
    let r = create(
        &env,
        &env.key,
        vec![json!({ "custom_id": "a", "params": {
            "model": "claude-haiku-4-5",
            "max_tokens": 50,
            "messages": [{ "role": "user", "content": "Hi" }],
            "tools": [{ "type": "advisor_20260301", "name": "advisor", "model": "claude-opus-4-7" }],
        } })],
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.text());
    assert!(
        r.text()
            .contains("You can't use `claude-opus-4-7` in `tools.0.model`;"),
        "{}",
        r.text()
    );
    assert!(env.mock.received().is_empty());
}

#[tokio::test]
async fn a_message_batch_names_what_it_left_out_of_its_requests() {
    let env = env().await;
    env.app
        .post(
            &format!("/orgs/{}/projects/{}/models", env.owner.org_id, env.project),
            json!({ "provider": "anthropic", "model_id": "claude-opus-5-5" }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let warm = |id: &str| {
        json!({ "custom_id": id, "params": {
            "model": "anthropic/claude-opus-5-5", "max_tokens": 50, "temperature": 0.2,
            "messages": [{ "role": "user", "content": "Hi" }]
        } })
    };
    let r = create(
        &env,
        &env.key,
        vec![
            warm("a"),
            warm("b"),
            request("c", "anthropic/claude-opus-5-5", "Hi"),
        ],
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        r.header("kaeso-left-out"),
        Some("temperature"),
        "named once for the batch"
    );
    let sent = env.mock.last().unwrap().json();
    assert!(sent["requests"][0]["params"].get("temperature").is_none());
}

#[tokio::test]
async fn a_message_batch_larger_than_two_megabytes_or_compressed_is_read_whole() {
    let env = env().await;
    let long = "word ".repeat(16_000);
    let requests: Vec<Value> = (0..30)
        .map(|n| request(&format!("big-{n}"), MODEL, &long))
        .collect();
    assert!(json!({ "requests": requests }).to_string().len() > 2 * 1024 * 1024);
    let r = create(&env, &env.key, requests).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let sent = env.mock.last().unwrap().json();
    assert_eq!(sent["requests"].as_array().unwrap().len(), 30);
    assert_eq!(
        sent["requests"][29]["params"]["messages"][0]["content"]
            .as_str()
            .unwrap()
            .len(),
        long.len()
    );

    let body = json!({ "requests": [request("gz-1", MODEL, "Say blue.")] }).to_string();
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(body.as_bytes()).unwrap();
    let r = send_bytes(
        &env,
        &env.key,
        "POST",
        "/v1/messages/batches",
        &[
            ("content-type", "application/json"),
            ("content-encoding", "gzip"),
        ],
        gz.finish().unwrap(),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        env.mock.last().unwrap().json()["requests"][0]["custom_id"],
        "gz-1"
    );

    let r = send_bytes(
        &env,
        &env.key,
        "POST",
        "/v1/messages/batches",
        &[
            ("content-type", "application/json"),
            ("content-encoding", "br"),
        ],
        body.into_bytes(),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNSUPPORTED_MEDIA_TYPE, "{}", r.text());
    assert_eq!(r.json()["type"], "error");
}

#[tokio::test]
async fn a_message_batch_over_the_body_limit_is_refused_in_anthropics_format() {
    let env = env_with(&[("KAESO_BODY_LIMITS_MODEL_API", "4KiB")]).await;
    let r = create(
        &env,
        &env.key,
        vec![request("big-1", MODEL, &"word ".repeat(2_000))],
    )
    .await;
    assert_eq!(r.status, StatusCode::PAYLOAD_TOO_LARGE, "{}", r.text());
    assert_eq!(r.json()["error"]["type"], "request_too_large");
}

#[tokio::test]
async fn results_larger_than_a_provider_answer_stream_through_and_are_each_recorded_once() {
    let env = env_with(&[("KAESO_BODY_LIMITS_PROVIDER_RESPONSE", "16KiB")]).await;
    let requests: Vec<Value> = (0..1_100)
        .map(|n| request(&format!("many-{n}"), MODEL, "Say blue."))
        .collect();
    let id = created(&env, requests).await;
    let r = get(&env, &format!("/v1/messages/batches/{id}")).await;
    assert_eq!(r.json()["processing_status"], "ended", "{}", r.text());
    assert_eq!(recorded(&env, "many-").await.len(), 1_100);
    assert!(accounted(&env, &id).await);

    let r = get(&env, &format!("/v1/messages/batches/{id}/results")).await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(r.body.len() > 16 * 1024, "{}", r.body.len());
    let ids: std::collections::HashSet<String> = r
        .text()
        .lines()
        .map(|l| {
            serde_json::from_str::<Value>(l).unwrap()["custom_id"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(ids.len(), 1_100);
}

#[tokio::test]
async fn settling_that_stopped_halfway_records_only_the_rest() {
    let env = env().await;
    let id = created(
        &env,
        vec![
            request("half-1", MODEL, "One."),
            request("half-2", MODEL, "Two."),
            request("half-3", MODEL, "Three."),
        ],
    )
    .await;
    let pg = &env.app.state.pg;
    let now = env.app.state.clock.now();
    sqlx::query("INSERT INTO batch_results_recorded (batch_id, custom_id) VALUES ($1, 'half-1')")
        .bind(uuid_of(&id))
        .execute(pg)
        .await
        .unwrap();
    let lease = |until: time::OffsetDateTime| {
        sqlx::query("UPDATE batches SET settling_until = $2 WHERE id = $1")
            .bind(uuid_of(&id))
            .bind(until)
            .execute(pg)
    };
    lease(now + time::Duration::hours(1)).await.unwrap();
    let r = get(&env, &format!("/v1/messages/batches/{id}")).await;
    assert_eq!(r.json()["processing_status"], "ended");
    assert!(
        recorded(&env, "half-").await.is_empty(),
        "another gateway is recording them"
    );
    assert!(!accounted(&env, &id).await);

    lease(now - time::Duration::seconds(1)).await.unwrap();
    let ran = run_job(&env, "batches").await;
    assert!(!ran.idle, "{ran:?}");
    let lines = recorded(&env, "half-").await;
    let mut ids: Vec<_> = lines
        .iter()
        .map(|o| o.upstream_request_id.clone().unwrap())
        .collect();
    ids.sort();
    assert_eq!(ids, ["half-2", "half-3"]);
    assert!(accounted(&env, &id).await);

    run_job(&env, "cleanup").await;
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM batch_results_recorded")
        .fetch_one(pg)
        .await
        .unwrap();
    assert_eq!(left, 0, "a settled batch's notes go");
}

#[tokio::test]
async fn an_older_answer_never_takes_an_ended_batch_back() {
    let env = env().await;
    let id = created(&env, vec![request("late-1", MODEL, "Hi")]).await;
    let r = get(&env, &format!("/v1/messages/batches/{id}")).await;
    assert_eq!(r.json()["processing_status"], "ended");
    recorded(&env, "late-").await;
    let written = kaeso_store::pg::batches::update(
        &env.app.state.pg,
        uuid_of(&id),
        ("in_progress", &["ended"][..]),
        &json!({ "processing_status": "in_progress" }),
        None,
        None,
    )
    .await
    .unwrap();
    assert!(!written);
    let r = get(&env, &format!("/v1/messages/batches/{id}/results")).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.text().lines().count(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn another_projects_message_batch_answers_404_and_a_running_one_can_be_canceled() {
    let env = env().await;
    let id = created(
        &env,
        vec![
            request("stop-1", MODEL, "Hi [mock:batch-running]"),
            request("stop-2", MODEL, "Hi"),
        ],
    )
    .await;
    let path = format!("/v1/messages/batches/{id}");
    let r = get(&env, &path).await;
    assert_eq!(r.json()["processing_status"], "in_progress");
    let r = get(&env, &format!("{path}/results")).await;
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
    let r = get(&env, &path).await;
    assert_eq!(r.json()["processing_status"], "ended");
    assert_eq!(r.json()["request_counts"]["canceled"], 2);
    assert!(
        recorded(&env, "stop-").await.is_empty(),
        "canceled requests never ran"
    );
    assert!(accounted(&env, &id).await);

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
        ("DELETE", path.clone()),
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
}

#[tokio::test]
async fn a_message_batch_is_deleted_once_it_has_ended_and_its_results_are_recorded() {
    let env = env().await;
    let id = created(
        &env,
        vec![request("del-1", MODEL, "Hi [mock:batch-running]")],
    )
    .await;
    let path = format!("/v1/messages/batches/{id}");
    let r = send(&env, &env.key, "DELETE", &path, None).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(
        sent_to_provider(&env, "DELETE", "/v1/messages/batches/msgbatch_mock1"),
        0
    );

    let id = created(&env, vec![request("del-2", MODEL, "Hi")]).await;
    let path = format!("/v1/messages/batches/{id}");
    let r = send(&env, &env.key, "DELETE", &path, None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        r.json(),
        json!({ "id": id, "type": "message_batch_deleted" })
    );
    assert_eq!(
        sent_to_provider(&env, "DELETE", "/v1/messages/batches/msgbatch_mock2"),
        1
    );
    let lines = recorded(&env, "del-").await;
    assert_eq!(lines.len(), 1, "recorded before its results went");
    assert_eq!(lines[0].upstream_request_id.as_deref(), Some("del-2"));
    let r = get(&env, &path).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.text());
    let r = send(&env, &env.key, "DELETE", &path, None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.text());
}

#[tokio::test]
async fn a_message_batch_still_being_recorded_is_deleted_on_a_later_try() {
    let env = env().await;
    let id = created(&env, vec![request("busy-1", MODEL, "Hi")]).await;
    let path = format!("/v1/messages/batches/{id}");
    let now = env.app.clock.now();
    assert!(
        kaeso_store::pg::batches::lease_settling(
            &env.app.state.pg,
            uuid_of(&id),
            now,
            now + time::Duration::minutes(5),
        )
        .await
        .unwrap()
    );

    let busy = send(&env, &env.key, "DELETE", &path, None).await;
    assert_eq!(busy.status, StatusCode::CONFLICT, "{}", busy.text());
    assert_eq!(busy.json()["error"]["type"], "conflict_error");
    assert!(
        busy.header("x-should-retry").is_none(),
        "clients retry a 409 by themselves"
    );

    kaeso_store::pg::batches::hold_settling(&env.app.state.pg, uuid_of(&id), now)
        .await
        .unwrap();
    let r = send(&env, &env.key, "DELETE", &path, None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(recorded(&env, "busy-").await.len(), 1);
}

#[tokio::test]
async fn the_list_pages_both_ways() {
    let env = env().await;
    let mut ids = Vec::new();
    for n in 0..3 {
        ids.push(created(&env, vec![request(&format!("page-{n}"), MODEL, "Hi")]).await);
    }
    let [first, second, third] = [&ids[0], &ids[1], &ids[2]];
    let page = |query: String| {
        let env = &env;
        async move {
            let r = get(env, &format!("/v1/messages/batches?{query}")).await;
            assert_eq!(r.status, StatusCode::OK, "{query}: {}", r.text());
            let list = r.json();
            let data: Vec<String> = list["data"]
                .as_array()
                .unwrap()
                .iter()
                .map(|b| b["id"].as_str().unwrap().to_owned())
                .collect();
            (data, list["has_more"].as_bool().unwrap(), list)
        }
    };
    let (data, more, list) = page("limit=2".into()).await;
    assert_eq!((data, more), (vec![third.clone(), second.clone()], true));
    assert_eq!(
        (&list["first_id"], &list["last_id"]),
        (&json!(third), &json!(second))
    );
    let (data, more, _) = page(format!("limit=2&after_id={second}")).await;
    assert_eq!((data, more), (vec![first.clone()], false));
    let (data, more, _) = page(format!("limit=1&before_id={first}")).await;
    assert_eq!(
        (data, more),
        (vec![second.clone()], true),
        "the page closest to the cursor"
    );
    let (data, more, _) = page(format!("limit=5&before_id={first}")).await;
    assert_eq!((data, more), (vec![third.clone(), second.clone()], false));
    let (data, more, _) = page(format!("before_id={third}")).await;
    assert_eq!((data, more), (vec![], false));

    let r = send(
        &env,
        &env.key,
        "DELETE",
        &format!("/v1/messages/batches/{second}"),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let (data, _, _) = page(format!("limit=5&after_id={second}")).await;
    assert_eq!(
        data,
        vec![first.clone()],
        "a deleted cursor still marks its place"
    );
    let (data, _, _) = page(format!("limit=5&before_id={second}")).await;
    assert_eq!(data, vec![third.clone()]);

    for query in [
        "before_id=x",
        "after_id=msgbatch_x",
        "limit=0",
        "after_id=a&before_id=b",
    ] {
        let r = get(&env, &format!("/v1/messages/batches?{query}")).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{query}: {}", r.text());
        assert_eq!(r.json()["error"]["type"], "invalid_request_error");
    }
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

    let id = created(&env, vec![request("fit-1", MODEL, "Hi")]).await;
    assert_eq!(
        noted_holds(&env).await.len(),
        1,
        "the budget holds the batch's worst case"
    );

    let r = get(&env, &format!("/v1/messages/batches/{id}")).await;
    assert_eq!(r.json()["processing_status"], "ended", "{}", r.text());
    assert_eq!(recorded(&env, "fit-").await.len(), 1);
    assert!(
        noted_holds(&env).await.is_empty(),
        "the hold is let go once the results are charged"
    );
}

#[tokio::test]
async fn creating_a_message_batch_counts_once_against_the_request_rate() {
    let env = env().await;
    let limits_path = format!("/orgs/{}/projects/{}/limits", env.owner.org_id, env.project);
    env.app
        .post(
            &limits_path,
            json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": 1 }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    created(&env, vec![request("rate-1", MODEL, "Hi")]).await;
    let r = create(&env, &env.key, vec![request("rate-2", MODEL, "Hi")]).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert_eq!(r.json()["error"]["type"], "rate_limit_error");
}

#[tokio::test]
async fn a_project_with_guardrails_runs_no_message_batches() {
    let env = env().await;
    let guardrails = format!("/orgs/{}/guardrails", env.owner.org_id);
    let r = env
        .app
        .post(
            &guardrails,
            json!({ "kind": "rules", "name": "Built-in", "rules": { "detectors": { "ip": "flag" } } }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let guardrail = r.body["guardrail"]["id"].as_str().unwrap().to_owned();
    let r = env
        .app
        .call(
            Method::PUT,
            &format!("{guardrails}/projects"),
            Some(json!({ "project": env.project, "guardrails": [guardrail] })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let r = create(&env, &env.key, vec![request("guarded-1", MODEL, "Hi")]).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "This project's guardrails can't check a batch; send its requests one by one."
    );
    assert!(
        env.mock
            .received()
            .iter()
            .all(|r| !r.path.starts_with("/v1/messages/batches"))
    );
}

#[tokio::test]
async fn a_message_batch_is_recorded_whole_when_the_app_that_deletes_it_leaves() {
    let (env, charging) = common::v1::env_waiting(|o| {
        o.upstream_request_id
            .as_deref()
            .is_some_and(|id| id.starts_with("gone-"))
    })
    .await;
    let requests = ["gone-1", "gone-2", "gone-3"].map(|id| request(id, MODEL, "Say blue."));
    let id = created(&env, requests.to_vec()).await;
    let path = format!("/v1/messages/batches/{id}");
    let asked = send(&env, &env.key, "DELETE", &path, None);
    common::v1::leaves(asked, charging.holds_one()).await;
    charging.let_go();
    assert_eq!(recorded(&env, "gone-").await.len(), 3);
    assert!(accounted(&env, &id).await);
}

#[tokio::test]
async fn a_message_batch_is_kept_when_the_app_leaves_while_anthropic_starts_it() {
    let env = env().await;
    let mut gate = env.mock.gate();
    let requests = vec![request("a", MODEL, &format!("Hi {}", gate.marker()))];
    common::v1::leaves(create(&env, &env.key, requests), gate.wait_for(1)).await;
    gate.open();
    env.app.state.in_flight.settled().await;
    let listed = get(&env, "/v1/messages/batches").await;
    assert_eq!(
        listed.json()["data"].as_array().unwrap().len(),
        1,
        "{}",
        listed.text()
    );
}
