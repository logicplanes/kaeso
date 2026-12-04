use std::time::Duration;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use serde_json::{Value, json};

use super::{Isolated, env, postgres_count, settle, usage_requests, within};
use crate::common::v1::Env;

fn base(env: &Env) -> String {
    format!("/orgs/{}/projects/{}", env.owner.org_id, env.project)
}

fn item(text: &str) -> Value {
    json!({ "input": { "messages": [{ "role": "user", "content": text }] } })
}

async fn dataset(env: &Env, items: &[Value]) -> String {
    let id = env
        .app
        .post(
            &format!("{}/datasets", base(env)),
            json!({ "name": "Support mail" }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let lines: String = items.iter().map(|i| format!("{i}\n")).collect();
    let req = Request::builder()
        .method(Method::POST)
        .uri(format!(
            "/platform/v1{}/datasets/{id}/items/upload",
            base(env)
        ))
        .header(
            "cookie",
            format!("__Host-kaeso_session={}", env.owner.cookie),
        )
        .header("origin", crate::common::ORIGIN)
        .header("content-type", "application/x-ndjson")
        .body(Body::from(lines))
        .unwrap();
    let (status, _, body) = env.app.raw_bytes(req).await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    id
}

async fn start(env: &Env, set: &str, model: &str, concurrency: u32) -> String {
    env.app
        .post(
            &format!("{}/evals", base(env)),
            json!({ "name": "Stability", "dataset_id": set, "candidates": [{ "model": model }], "concurrency": concurrency }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn get(env: &Env, id: &str) -> Value {
    env.app
        .get(&format!("{}/evals/{id}", base(env)), &env.owner.cookie)
        .await
        .expect_status(StatusCode::OK)
        .body
}

fn open(v: &Value) -> bool {
    matches!(v["state"].as_str(), Some("queued" | "running"))
}

async fn step_until_ended(env: &Env, id: &str, by: time::Duration, steps: usize) -> Value {
    for _ in 0..steps {
        kaeso_server::services::evals::step(&env.app.state)
            .await
            .unwrap();
        settle(env).await;
        let v = get(env, id).await;
        if !open(&v) {
            return v;
        }
        env.app.clock.advance(by);
    }
    get(env, id).await
}

fn sent(env: &Env) -> usize {
    env.mock
        .received()
        .iter()
        .filter(|r| r.method == "POST" && r.path == "/v1/responses")
        .count()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_eval_whose_gateway_crashed_mid_call_is_taken_up_after_its_lease_and_ends_once() {
    let env = env(&[]).await;
    let mut gate = env.mock.gate();
    let set = dataset(
        &env,
        &[
            item(&format!("One {}", gate.marker())),
            item(&format!("Two {}", gate.marker())),
        ],
    )
    .await;
    let id = start(&env, &set, "gpt-4o", 2).await;
    let mut crashing = Isolated::beside(&env).await;
    let app = crashing.app.clone();
    let stepping = crashing.spawn(async move {
        kaeso_server::services::evals::step(&app.state)
            .await
            .map(|r| r.summary)
    });
    within(Duration::from_secs(10), "both calls", gate.wait_for(2)).await;
    crashing.crash();
    let _ = stepping.await;

    let v = get(&env, &id).await;
    assert_eq!(v["state"], "running");
    kaeso_server::services::evals::step(&env.app.state)
        .await
        .unwrap();
    assert_eq!(sent(&env), 2, "nothing is sent again while the lease holds");

    gate.open();
    env.app.clock.advance(time::Duration::minutes(2));
    let v = step_until_ended(&env, &id, time::Duration::seconds(5), 5).await;
    assert_eq!(v["state"], "completed", "{v}");
    assert_eq!(v["candidates"][0]["done"], 2, "{v}");
    assert_eq!(sent(&env), 4, "each lost call is sent once more");
    assert_eq!(
        postgres_count(
            &env,
            "SELECT count(*) FROM eval_results WHERE state = 'done' AND request_id IS NOT NULL"
        )
        .await,
        2
    );
    assert_eq!(
        usage_requests(&env).await,
        2,
        "only the calls that answered are billed"
    );
}

#[tokio::test]
#[ignore = "stability: nightly"]
async fn an_eval_of_ten_thousand_items_runs_to_the_end_with_each_item_sent_once() {
    let env = env(&[]).await;
    let items: Vec<Value> = (0..10_000).map(|n| item(&format!("Item {n}"))).collect();
    let set = dataset(&env, &items).await;
    let id = start(&env, &set, "claude-haiku-4-5", 16).await;
    let mut v = get(&env, &id).await;
    for _ in 0..2_000 {
        kaeso_server::services::evals::step(&env.app.state)
            .await
            .unwrap();
        env.app.state.evals.idle().await;
        v = get(&env, &id).await;
        if !open(&v) {
            break;
        }
        env.app.clock.advance(time::Duration::seconds(5));
    }
    settle(&env).await;
    assert_eq!(v["state"], "completed", "{v}");
    assert_eq!(v["candidates"][0]["done"], 10_000);
    assert_eq!(
        usage_requests(&env).await,
        10_000,
        "each item is sent and billed once"
    );
}
