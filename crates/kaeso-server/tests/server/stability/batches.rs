use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{Value, json};
use tower::ServiceExt;

use super::{env, settle, settle_app, usage_requests};
use crate::common::App;
use crate::common::v1::Env;

const MODEL: &str = "anthropic/claude-haiku-4-5";

async fn send(app: &App, key: &str, method: &str, path: &str, body: Option<Value>) -> Value {
    let mut req = Request::builder()
        .uri(path)
        .method(method)
        .header("x-api-key", key)
        .header("anthropic-version", "2023-06-01");
    if body.is_some() {
        req = req.header("content-type", "application/json");
    }
    let body = body.map_or_else(Body::empty, |b| Body::from(b.to_string()));
    let resp = app
        .router
        .clone()
        .oneshot(req.body(body).unwrap())
        .await
        .unwrap();
    let status = resp.status();
    let bytes = http_body_util::BodyExt::collect(resp.into_body())
        .await
        .unwrap()
        .to_bytes();
    assert_eq!(
        status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&bytes)
    );
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}

fn requests(n: usize) -> Value {
    let lines: Vec<Value> = (0..n)
        .map(|i| {
            json!({
                "custom_id": format!("line-{i}"),
                "params": { "model": MODEL, "max_tokens": 50, "messages": [{ "role": "user", "content": format!("Line {i}") }] }
            })
        })
        .collect();
    json!({ "requests": lines })
}

async fn batches_job(app: &App) {
    let job = kaeso_server::jobs::all()
        .into_iter()
        .find(|j| j.name == "batches")
        .unwrap();
    let _ = kaeso_server::jobs::run_once(&app.state, job).await.unwrap();
}

async fn settled(env: &Env) -> bool {
    sqlx::query_scalar::<_, bool>(
        "SELECT bool_and(accounted_at IS NOT NULL AND settling_until IS NULL) FROM batches",
    )
    .fetch_one(&env.services.pg)
    .await
    .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_ended_message_batch_that_two_gateways_settle_at_once_is_billed_once() {
    let env = env(&[]).await;
    let other = env.second_gateway().await;
    let created = send(
        &env.app,
        &env.key,
        "POST",
        "/v1/messages/batches",
        Some(requests(40)),
    )
    .await;
    let id = created["id"].as_str().unwrap().to_owned();
    let path = format!("/v1/messages/batches/{id}");
    tokio::join!(
        send(&env.app, &env.key, "GET", &path, None),
        send(&other, &env.key, "GET", &path, None),
        batches_job(&env.app),
        batches_job(&other),
    );
    settle(&env).await;
    settle_app(&other).await;
    batches_job(&env.app).await;
    settle(&env).await;
    assert!(settled(&env).await);
    assert_eq!(usage_requests(&env).await, 40, "each result is billed once");
}
