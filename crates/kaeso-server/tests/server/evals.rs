#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::time::{Duration, Instant};

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::App;
use common::v1::Env;
use http_body_util::BodyExt;
use kaeso_testkit::mock_provider::Gate;
use serde_json::{Value, json};
use tower::ServiceExt;

// The mock's Anthropic reply; gpt-4o's, through the Responses API, is a short story.
const HAIKU_REPLY: &str = "Hello! It's nice to meet you. How can I help you today?";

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

/// Waits for the calls this gateway's steps started, then writes their usage, as a gateway's
/// background work would.
async fn settle(env: &Env) {
    env.app.state.evals.idle().await;
    env.app.state.in_flight.settled().await;
    kaeso_server::services::usage::flush(&env.app.state)
        .await
        .unwrap();
}

async fn flush(env: &Env) {
    env.app.state.in_flight.settled().await;
    kaeso_server::services::logs::flush_all(&env.app.state, Duration::from_secs(10)).await;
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
    for item in items {
        env.app
            .post(
                &format!("{}/datasets/{id}/items", base(env)),
                item.clone(),
                Some(&env.owner.cookie),
            )
            .await
            .expect_status(StatusCode::CREATED);
    }
    id
}

fn item(text: &str, expected: Option<&str>) -> Value {
    let mut v = json!({ "input": { "messages": [{ "role": "user", "content": text }] } });
    if let Some(e) = expected {
        v["expected"] = json!(e);
    }
    v
}

async fn start(env: &Env, body: Value) -> Value {
    env.app
        .post(
            &format!("{}/evals", base(env)),
            body,
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body
}

async fn get(env: &Env, id: &str) -> Value {
    env.app
        .get(&format!("{}/evals/{id}", base(env)), &env.owner.cookie)
        .await
        .expect_status(StatusCode::OK)
        .body
}

/// One run of the eval job on a gateway. It starts calls and returns: a step never waits for a
/// provider, which a cancel would then wait for too.
async fn step(app: &App) {
    let ran = tokio::time::timeout(
        Duration::from_secs(10),
        kaeso_server::services::evals::step(&app.state),
    )
    .await;
    assert!(ran.is_ok(), "a step returns without waiting for its calls");
    ran.unwrap().unwrap();
}

fn ended(v: &Value) -> bool {
    !matches!(v["state"].as_str(), Some("queued" | "running"))
}

fn calls_running(v: &Value) -> i64 {
    v["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["running"].as_i64().unwrap_or(0))
        .sum()
}

async fn run(env: &Env, id: &str) -> Value {
    run_on(&env.app, env, id).await
}

/// Runs the eval job on a gateway until the run ends, settling usage between steps as the
/// gateway's background work would.
async fn run_on(app: &App, env: &Env, id: &str) -> Value {
    for _ in 0..20 {
        step(app).await;
        let mut v = get(env, id).await;
        let deadline = Instant::now() + Duration::from_secs(10);
        while !ended(&v) && calls_running(&v) > 0 && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(10)).await;
            v = get(env, id).await;
        }
        app.state.in_flight.settled().await;
        kaeso_server::services::usage::flush(&app.state)
            .await
            .unwrap();
        if ended(&v) {
            return v;
        }
    }
    let v = get(env, id).await;
    assert!(ended(&v), "the eval didn't end: {v}");
    v
}

async fn results(env: &Env, id: &str) -> Vec<Value> {
    env.app
        .get(
            &format!("{}/evals/{id}/results", base(env)),
            &env.owner.cookie,
        )
        .await
        .expect_status(StatusCode::OK)
        .body["data"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|item| item["results"].as_array().unwrap().clone())
        .collect()
}

async fn cancel(app: &App, env: &Env, id: &str) -> Value {
    app.post(
        &format!("{}/evals/{id}/cancel", base(env)),
        json!({}),
        Some(&env.owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK)
    .body
}

/// Waits until the mock provider saw `n` calls give up on their answer, and says how long that
/// took.
async fn abandoned(env: &Env, n: usize, since: Instant) -> Duration {
    common::eventually("the calls in flight to end", || {
        let gone = env.mock.abandoned();
        async move { gone >= n }
    })
    .await;
    since.elapsed()
}

fn held(gate: &Gate, text: &str) -> Value {
    item(&format!("{text} {}", gate.marker()), None)
}

// How soon a cancel must reach the calls in flight, on any gateway.
const STOPS_WITHIN: Duration = Duration::from_secs(5);

async fn raw(env: &Env, path: &str) -> (StatusCode, String) {
    let req = Request::builder()
        .uri(format!("/platform/v1{}{path}", base(env)))
        .header(
            "cookie",
            format!("__Host-kaeso_session={}", env.owner.cookie),
        )
        .body(Body::empty())
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

#[tokio::test]
async fn an_eval_sends_each_item_to_each_candidate_and_scores_the_replies() {
    let env = env().await;
    let set = dataset(
        &env,
        &[
            item("Where is my parcel?", Some(HAIKU_REPLY)),
            item("Hi", None),
        ],
    )
    .await;
    let estimate = env
        .app
        .post(
            &format!("{}/evals/estimate", base(&env)),
            json!({ "dataset_id": set, "candidates": [{ "model": "gpt-4o" }, { "model": "claude-haiku-4-5" }] }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK)
        .body;
    assert_eq!(estimate["calls"], 4);
    assert_eq!(estimate["currency"], "USD");
    let created = start(
        &env,
        json!({
            "name": "GPT against Haiku",
            "dataset_id": set,
            "candidates": [{ "model": "gpt-4o" }, { "model": "claude-haiku-4-5" }],
            "scorers": [
                { "type": "exact_match" },
                { "type": "contains", "text": "Hello" },
                { "type": "regex", "pattern": "^In a" },
                { "type": "valid_json" }
            ],
            "concurrency": 2
        }),
    )
    .await;
    assert_eq!(created["state"], "queued");
    assert_eq!(created["item_count"], 2);
    assert_eq!(created["concurrency"], 2);
    assert!(created["estimate"].is_string(), "{created}");
    assert_eq!(created["candidates"].as_array().unwrap().len(), 2);
    assert_eq!(created["candidates"][0]["open"], 2);
    let id = created["id"].as_str().unwrap().to_owned();
    assert!(id.starts_with("eval_"));

    let done = run(&env, &id).await;
    assert_eq!(done["state"], "completed", "{done}");
    assert!(done["started_at"].is_string() && done["finished_at"].is_string());
    let gpt = &done["candidates"][0];
    let haiku = &done["candidates"][1];
    assert_eq!(
        (&gpt["model"], &gpt["done"], &gpt["failed"]),
        (&json!("gpt-4o"), &json!(2), &json!(0))
    );
    let summary = |c: &Value, i: usize| {
        (
            c["scorers"][i]["scored"].clone(),
            c["scorers"][i]["passed"].clone(),
        )
    };
    assert_eq!(
        summary(haiku, 0),
        (json!(1), json!(1)),
        "exact match scores only the item that expects something"
    );
    assert_eq!(summary(gpt, 0), (json!(1), json!(0)));
    assert_eq!(summary(haiku, 1), (json!(2), json!(2)));
    assert_eq!(summary(gpt, 1), (json!(2), json!(0)));
    assert_eq!(summary(gpt, 2), (json!(2), json!(2)));
    assert_eq!(summary(haiku, 2), (json!(2), json!(0)));
    assert_eq!(summary(gpt, 3), (json!(2), json!(0)));
    assert!(gpt["input_tokens"].as_i64().unwrap() > 0);
    assert!(gpt["mean_latency_ms"].is_u64());

    let results = env
        .app
        .get(
            &format!("{}/evals/{id}/results", base(&env)),
            &env.owner.cookie,
        )
        .await
        .expect_status(StatusCode::OK)
        .body;
    let items = results["data"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    let first = &items[0];
    assert_eq!(
        first["input"]["messages"][0]["content"],
        "Where is my parcel?"
    );
    assert_eq!(first["expected"], HAIKU_REPLY);
    assert!(
        first["results"][0]["text"]
            .as_str()
            .unwrap()
            .starts_with("In a peaceful grove")
    );
    assert_eq!(first["results"][0]["state"], "done");
    assert_eq!(first["results"][1]["text"], HAIKU_REPLY);
    assert_eq!(first["results"][0]["scores"][0]["passed"], false);
    assert_eq!(first["results"][1]["scores"][0]["passed"], true);
    let request = first["results"][0]["request_id"]
        .as_str()
        .unwrap()
        .to_owned();

    flush(&env).await;
    let logs = env
        .app
        .get(&format!("{}/logs?eval={id}", base(&env)), &env.owner.cookie)
        .await
        .expect_status(StatusCode::OK)
        .body;
    let entries = logs["data"].as_array().unwrap();
    assert_eq!(entries.len(), 4);
    assert!(
        entries
            .iter()
            .all(|e| e["source"] == "eval" && e["eval_run_id"] == id.as_str())
    );
    assert!(
        entries
            .iter()
            .all(|e| e["client"] == "kaeso" && e["user_agent"] == ""),
        "Kaeso sent them itself, and no user agent"
    );
    assert!(entries.iter().any(|e| e["id"] == request.as_str()));
    let by_source = env
        .app
        .get(
            &format!("{}/logs?source=eval", base(&env)),
            &env.owner.cookie,
        )
        .await
        .expect_status(StatusCode::OK)
        .body;
    assert_eq!(by_source["data"].as_array().unwrap().len(), 4);

    let (status, csv) = raw(&env, &format!("/evals/{id}/export")).await;
    assert_eq!(status, StatusCode::OK);
    let mut lines = csv.lines();
    assert!(lines.next().unwrap().ends_with(",exact_match_0_score,exact_match_0_passed,contains_1_score,contains_1_passed,regex_2_score,regex_2_passed,valid_json_3_score,valid_json_3_passed"));
    assert_eq!(lines.count(), 4);

    let listed = env
        .app
        .get(&format!("{}/evals", base(&env)), &env.owner.cookie)
        .await
        .expect_status(StatusCode::OK)
        .body;
    assert_eq!(listed["data"][0]["id"], id.as_str());
    assert_eq!(listed["data"][0]["candidates"][0]["done"], 2);

    let audit = env
        .app
        .get(
            &format!("/orgs/{}/audit-log?action=eval", env.owner.org_id),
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
    assert_eq!(actions, ["eval.export", "eval.start"]);
}

#[tokio::test]
async fn a_prompt_candidate_fills_in_its_version_with_each_items_variables() {
    let env = env().await;
    env.app
        .post(
            &format!("{}/prompts", base(&env)),
            json!({ "name": "support-reply", "version": {
                "messages": [{ "role": "system", "content": "You answer mail for {{company}}." }],
                "labels": ["production"]
            } }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let mut with_vars = item("Where is my parcel?", None);
    with_vars["variables"] = json!({ "company": "Zoë & Söhne" });
    let set = dataset(&env, &[with_vars]).await;
    let created = start(
        &env,
        json!({
            "name": "Prompt v1",
            "dataset_id": set,
            "candidates": [{ "model": "gpt-4o", "prompt": "support-reply" }]
        }),
    )
    .await;
    assert_eq!(
        created["candidates"][0]["prompt"]["version"], 1,
        "no version means the one labelled production, kept as its number"
    );
    let id = created["id"].as_str().unwrap();
    env.mock.clear();
    let done = run(&env, id).await;
    assert_eq!(done["candidates"][0]["done"], 1, "{done}");
    // gpt-4o is asked through the Responses API: the system message becomes `instructions`.
    let sent = env.mock.last().unwrap().json();
    assert_eq!(
        sent["instructions"], "You answer mail for Zoë & Söhne.",
        "{sent}"
    );
    assert_eq!(sent["input"][0]["content"], "Where is my parcel?", "{sent}");
}

#[tokio::test]
async fn a_judge_scores_with_a_model_and_says_when_its_answer_is_no_score() {
    let env = env().await;
    let set = dataset(
        &env,
        &[item(
            "[mock:fixture=judge-score] When will it come?",
            Some("Tomorrow."),
        )],
    )
    .await;
    let created = start(
        &env,
        json!({
            "name": "Judged",
            "dataset_id": set,
            "candidates": [{ "model": "gpt-4o" }],
            "scorers": [
                { "type": "judge", "model": "gpt-4o", "rubric": "Says when the parcel comes." },
                { "type": "judge", "model": "claude-haiku-4-5", "rubric": "[mock:fixture=text-simple] Says when.", "threshold": 0.9 }
            ]
        }),
    )
    .await;
    let id = created["id"].as_str().unwrap();
    let done = run(&env, id).await;
    assert_eq!(done["state"], "completed");
    let results = env
        .app
        .get(
            &format!("{}/evals/{id}/results", base(&env)),
            &env.owner.cookie,
        )
        .await
        .expect_status(StatusCode::OK)
        .body;
    let scores = &results["data"][0]["results"][0]["scores"];
    assert_eq!(scores[0]["score"], 0.8);
    assert_eq!(scores[0]["passed"], true);
    assert_eq!(scores[0]["reason"], "Friendly, but it doesn't say when.");
    assert_eq!(scores[1]["score"], Value::Null);
    assert_eq!(scores[1]["reason"], "The judge's answer wasn't a score.");
    flush(&env).await;
    let logs = env
        .app
        .get(&format!("{}/logs?eval={id}", base(&env)), &env.owner.cookie)
        .await
        .expect_status(StatusCode::OK)
        .body;
    assert_eq!(
        logs["data"].as_array().unwrap().len(),
        3,
        "the judges' calls are logged too"
    );
}

#[tokio::test]
async fn a_used_up_budget_ends_the_run_and_keeps_its_results() {
    let env = env().await;
    let set = dataset(
        &env,
        &[item("One", None), item("Two", None), item("Three", None)],
    )
    .await;
    crate::limits::limit(
        &env,
        json!({ "level": "project", "kind": "request_budget", "period": "month", "amount": 1 }),
    )
    .await;
    let created = start(
        &env,
        json!({
            "name": "Over budget",
            "dataset_id": set,
            "candidates": [{ "model": "claude-haiku-4-5" }],
            "concurrency": 1
        }),
    )
    .await;
    let done = run(&env, created["id"].as_str().unwrap()).await;
    assert_eq!(done["state"], "budget_exhausted", "{done}");
    assert!(!done["state_reason"].as_str().unwrap().is_empty());
    assert_eq!(done["candidates"][0]["done"], 1);
    assert_eq!(
        (
            &done["candidates"][0]["open"],
            &done["candidates"][0]["skipped"]
        ),
        (&json!(0), &json!(2))
    );
}

#[tokio::test]
async fn a_cancelled_eval_stops_and_frees_its_dataset() {
    let env = env().await;
    let set = dataset(&env, &[item("One", None)]).await;
    let created = start(
        &env,
        json!({ "name": "Soon cancelled", "dataset_id": set, "candidates": [{ "model": "gpt-4o" }] }),
    )
    .await;
    let id = created["id"].as_str().unwrap();
    let refused = env
        .app
        .post(
            &format!("{}/datasets/{set}/items", base(&env)),
            item("Two", None),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(refused.status, StatusCode::CONFLICT);
    assert_eq!(
        refused.body["error"]["message"],
        "An eval runs on this dataset; wait for it to end or cancel it."
    );
    let cancelled = cancel(&env.app, &env, id).await;
    assert_eq!(cancelled["state"], "cancelled");
    assert!(cancelled["cancel_requested_at"].is_string() && cancelled["finished_at"].is_string());
    let again = env
        .app
        .post(
            &format!("{}/evals/{id}/cancel", base(&env)),
            json!({}),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    let sent = env.mock.received().len();
    step(&env.app).await;
    let after = get(&env, id).await;
    assert_eq!(
        (
            &after["candidates"][0]["open"],
            &after["candidates"][0]["skipped"]
        ),
        (&json!(0), &json!(1)),
        "nothing was sent: {after}"
    );
    assert_eq!(env.mock.received().len(), sent);
    assert_eq!(results(&env, id).await[0]["state"], "skipped");
    env.app
        .post(
            &format!("{}/datasets/{set}/items", base(&env)),
            item("Two", None),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
}

#[tokio::test]
async fn a_cancel_stops_the_calls_in_flight_within_seconds_and_sends_no_more() {
    let env = env().await;
    let mut gate = env.mock.gate();
    // The first item is answered at once; the others hang at the provider until the gate opens.
    let set = dataset(
        &env,
        &[
            item("Answered", None),
            held(&gate, "Two"),
            held(&gate, "Three"),
            held(&gate, "Four"),
        ],
    )
    .await;
    let created = start(
        &env,
        json!({ "name": "Hangs", "dataset_id": set, "candidates": [{ "model": "gpt-4o" }], "concurrency": 2 }),
    )
    .await;
    let id = created["id"].as_str().unwrap();
    let sent = env.mock.received().len();
    step(&env.app).await;
    gate.wait_for(2).await;

    let running = get(&env, id).await;
    assert_eq!(running["state"], "running");
    assert_eq!(
        (
            &running["candidates"][0]["done"],
            &running["candidates"][0]["running"]
        ),
        (&json!(1), &json!(2)),
        "{running}"
    );
    let in_flight: Vec<String> = results(&env, id)
        .await
        .iter()
        .filter(|r| r["state"] == "running")
        .filter_map(|r| r["request_id"].as_str().map(str::to_owned))
        .collect();
    assert_eq!(in_flight.len(), 2, "each call in flight names its request");
    let live: Vec<String> = env
        .app
        .state
        .running
        .project(
            common::uuid(&env.owner.org_id),
            common::uuid(&env.project),
            std::time::Instant::now(),
        )
        .iter()
        .filter(|s| s.source == "eval")
        .map(|s| kaeso_core::id::RequestId::from_uuid(s.id).to_string())
        .collect();
    for request in &in_flight {
        assert!(live.contains(request), "{request} runs: {live:?}");
    }

    let asked = Instant::now();
    let cancelled = cancel(&env.app, &env, id).await;
    assert_eq!(cancelled["state"], "cancelled", "the run ends at once");
    assert!(cancelled["finished_at"].is_string());
    let took = abandoned(&env, 2, asked).await;
    assert!(took < STOPS_WITHIN, "the calls stopped after {took:?}");

    gate.open();
    step(&env.app).await;
    assert_eq!(gate.arrived(), 2, "no further call went out");
    assert_eq!(env.mock.received().len(), sent + 3);

    let ended = get(&env, id).await;
    let c = &ended["candidates"][0];
    assert_eq!(
        (
            &c["done"],
            &c["failed"],
            &c["running"],
            &c["open"],
            &c["skipped"]
        ),
        (&json!(1), &json!(0), &json!(0), &json!(0), &json!(3)),
        "{ended}"
    );
    assert!(
        c["cost"].as_str().unwrap().parse::<f64>().unwrap() > 0.0,
        "the answered call keeps its cost"
    );
    common::eventually("the stopped calls to say why", || async {
        results(&env, id)
            .await
            .iter()
            .filter(|r| r["error"] == "The eval was cancelled before this call ended.")
            .count()
            == 2
    })
    .await;
    let after = results(&env, id).await;
    assert_eq!(
        after
            .iter()
            .map(|r| r["state"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["done", "skipped", "skipped", "skipped"]
    );
    for r in after.iter().filter(|r| r["error"].is_string()) {
        assert!(in_flight.contains(&r["request_id"].as_str().unwrap().to_owned()));
    }

    flush(&env).await;
    let logs = env
        .app
        .get(&format!("{}/logs?eval={id}", base(&env)), &env.owner.cookie)
        .await
        .expect_status(StatusCode::OK)
        .body;
    let stopped: Vec<&Value> = logs["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| in_flight.contains(&e["id"].as_str().unwrap().to_owned()))
        .collect();
    assert_eq!(stopped.len(), 2, "{logs}");
    for e in stopped {
        assert_eq!(e["status"], 499);
        assert_eq!(
            e["error_message"],
            "The eval was cancelled before the reply was complete."
        );
    }
}

#[tokio::test]
async fn a_cancel_another_gateway_takes_stops_this_gateways_calls() {
    let env = env().await;
    let other = env.second_gateway().await;
    let mut gate = env.mock.gate();
    let set = dataset(
        &env,
        &[held(&gate, "One"), held(&gate, "Two"), held(&gate, "Three")],
    )
    .await;
    let created = start(
        &env,
        json!({ "name": "Two gateways", "dataset_id": set, "candidates": [{ "model": "gpt-4o" }], "concurrency": 2 }),
    )
    .await;
    let id = created["id"].as_str().unwrap();
    step(&env.app).await;
    gate.wait_for(2).await;

    let asked = Instant::now();
    assert_eq!(cancel(&other, &env, id).await["state"], "cancelled");
    let took = abandoned(&env, 2, asked).await;
    assert!(took < STOPS_WITHIN, "the calls stopped after {took:?}");

    gate.open();
    step(&env.app).await;
    step(&other).await;
    assert_eq!(gate.arrived(), 2, "no further call went out");
    let ended = get(&env, id).await;
    assert_eq!(ended["candidates"][0]["skipped"], 3, "{ended}");
}

#[tokio::test]
async fn a_gateway_that_shuts_down_mid_run_hands_its_calls_to_another_at_once() {
    let env = env().await;
    let other = env.second_gateway().await;
    let mut gate = env.mock.gate();
    let set = dataset(
        &env,
        &[held(&gate, "One"), held(&gate, "Two"), held(&gate, "Three")],
    )
    .await;
    let created = start(
        &env,
        json!({ "name": "Restarted", "dataset_id": set, "candidates": [{ "model": "gpt-4o" }], "concurrency": 2 }),
    )
    .await;
    let id = created["id"].as_str().unwrap();
    step(&env.app).await;
    gate.wait_for(2).await;

    // As at the end of a shutdown's grace: the gateway cuts what still runs and waits for it.
    assert_eq!(
        env.app.state.in_flight.end(Duration::from_secs(10)).await,
        0,
        "the gateway's eval calls ended with it"
    );
    let handed = get(&env, id).await;
    assert_eq!(
        (
            &handed["candidates"][0]["running"],
            &handed["candidates"][0]["open"]
        ),
        (&json!(0), &json!(3)),
        "{handed}"
    );

    step(&other).await;
    gate.wait_for(4).await;
    gate.open();
    let done = run_on(&other, &env, id).await;
    assert_eq!(done["state"], "completed", "{done}");
    assert_eq!(done["candidates"][0]["done"], 3);
    let attempts: i32 =
        sqlx::query_scalar("SELECT max(attempts) FROM eval_results WHERE run_id = $1")
            .bind(common::uuid(id))
            .fetch_one(&env.app.state.pg)
            .await
            .unwrap();
    assert_eq!(
        attempts, 1,
        "a call the shutdown cut doesn't count as a try"
    );
}

#[tokio::test]
async fn calls_whose_gateway_stopped_renewing_their_lease_go_to_another_within_a_minute() {
    let env = env().await;
    let other = env.second_gateway().await;
    let mut gate = env.mock.gate();
    let set = dataset(&env, &[held(&gate, "One"), held(&gate, "Two")]).await;
    let created = start(
        &env,
        json!({ "name": "Lost gateway", "dataset_id": set, "candidates": [{ "model": "gpt-4o" }], "concurrency": 2 }),
    )
    .await;
    let id = created["id"].as_str().unwrap();
    step(&env.app).await;
    gate.wait_for(2).await;
    step(&other).await;
    assert_eq!(gate.arrived(), 2, "a lease that holds keeps its result");

    env.app.clock.advance(time::Duration::seconds(61));
    step(&other).await;
    gate.wait_for(4).await;
    gate.open();
    let done = run_on(&other, &env, id).await;
    assert_eq!(done["state"], "completed", "{done}");
    assert_eq!(done["candidates"][0]["done"], 2);
}

#[tokio::test]
async fn a_project_runs_two_evals_at_once_and_the_next_waits() {
    let env = env().await;
    let set = dataset(&env, &[item("One", None)]).await;
    let mut ids = Vec::new();
    for n in 0..3 {
        let created = start(
            &env,
            json!({ "name": format!("Run {n}"), "dataset_id": set, "candidates": [{ "model": "gpt-4o" }] }),
        )
        .await;
        ids.push(created["id"].as_str().unwrap().to_owned());
    }
    step(&env.app).await;
    assert_eq!(get(&env, &ids[2]).await["state"], "queued");
    for id in &ids[..2] {
        assert_eq!(run(&env, id).await["state"], "completed");
    }
    assert_eq!(run(&env, &ids[2]).await["state"], "completed");
}

#[tokio::test]
async fn an_eval_whose_schema_scorer_chains_a_thousand_references_starts() {
    let env = env().await;
    let set = dataset(&env, &[item("One", None)]).await;
    let mut defs = serde_json::Map::new();
    for i in 0..1000 {
        defs.insert(
            format!("d{i}"),
            json!({ "$ref": format!("#/$defs/d{}", i + 1) }),
        );
    }
    defs.insert("d1000".into(), json!({ "type": "object" }));
    let created = start(
        &env,
        json!({
            "name": "Deep schema",
            "dataset_id": set,
            "candidates": [{ "model": "gpt-4o" }],
            "scorers": [{ "type": "json_schema", "schema": {
                "$defs": defs, "$ref": "#/$defs/d0", "unevaluatedProperties": false
            } }]
        }),
    )
    .await;
    assert_eq!(created["state"], "queued", "{created}");
}

#[tokio::test]
async fn an_eval_that_names_what_the_project_lacks_is_refused_with_its_field() {
    let env = env().await;
    let set = dataset(&env, &[item("One", None)]).await;
    let empty = dataset(&env, &[]).await;
    let try_start = |body: Value| {
        let env = &env;
        async move {
            env.app
                .post(
                    &format!("{}/evals", base(env)),
                    body,
                    Some(&env.owner.cookie),
                )
                .await
        }
    };
    let cases = [
        (
            json!({ "name": "x", "dataset_id": set, "candidates": [] }),
            "candidates",
        ),
        (
            json!({ "name": "x", "dataset_id": set, "candidates": [{ "model": "no-such-model" }] }),
            "candidates[0].model",
        ),
        (
            json!({ "name": "x", "dataset_id": set, "candidates": [{ "model": "gpt-4o", "prompt": "nope" }] }),
            "candidates[0].prompt",
        ),
        (
            json!({ "name": "x", "dataset_id": set, "candidates": [{ "model": "gpt-4o", "prompt_version": 2 }] }),
            "candidates[0].prompt_version",
        ),
        (
            json!({ "name": "x", "dataset_id": set, "candidates": [{ "model": "gpt-4o" }], "scorers": [{ "type": "vibes" }] }),
            "scorers[0]",
        ),
        (
            json!({ "name": "x", "dataset_id": set, "candidates": [{ "model": "gpt-4o" }], "scorers": [{ "type": "regex", "pattern": "(" }] }),
            "scorers[0].pattern",
        ),
        (
            json!({ "name": "x", "dataset_id": set, "candidates": [{ "model": "gpt-4o" }], "scorers": [{ "type": "judge", "model": "no-such-model", "rubric": "r" }] }),
            "scorers[0].model",
        ),
        (
            json!({ "name": "x", "dataset_id": empty, "candidates": [{ "model": "gpt-4o" }] }),
            "dataset_id",
        ),
        (
            json!({ "name": "x", "dataset_id": "dset_01m7h88803ep3sk3rt84ynzy2c", "candidates": [{ "model": "gpt-4o" }] }),
            "dataset_id",
        ),
        (
            json!({ "name": "x", "dataset_id": set, "candidates": [{ "model": "gpt-4o" }], "concurrency": 17 }),
            "concurrency",
        ),
        (
            json!({ "name": "", "dataset_id": set, "candidates": [{ "model": "gpt-4o" }] }),
            "name",
        ),
    ];
    for (body, param) in cases {
        let r = try_start(body.clone()).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{param}: {:?}", r.body);
        assert_eq!(r.body["error"]["param"], param, "{:?}", r.body);
    }
    let nine: Vec<Value> = (0..9).map(|_| json!({ "model": "gpt-4o" })).collect();
    let r = try_start(json!({ "name": "x", "dataset_id": set, "candidates": nine })).await;
    assert_eq!(r.body["error"]["param"], "candidates");
    env.app
        .call(
            Method::DELETE,
            &format!("{}/datasets/{set}", base(&env)),
            None,
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    let r =
        try_start(json!({ "name": "x", "dataset_id": set, "candidates": [{ "model": "gpt-4o" }] }))
            .await;
    assert_eq!(
        r.body["error"]["message"],
        "The dataset is archived; evals run on active datasets."
    );
    let r = env
        .app
        .get(
            &format!("{}/evals/eval_01m7h88803ep3sk3rt84ynzy2c", base(&env)),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn evals_hold_replies_so_viewers_dont_see_them() {
    let env = env().await;
    let (viewer, _) = common::join_first_project(
        &env.app,
        &env.owner,
        json!({ "email": "viewer@example.com", "role": "member" }),
        "Viewer",
    )
    .await;
    let r = env.app.get(&format!("{}/evals", base(&env)), &viewer).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let (developer, _) = common::join_first_project(
        &env.app,
        &env.owner,
        json!({ "email": "dev@example.com", "role": "developer" }),
        "Dev",
    )
    .await;
    env.app
        .get(&format!("{}/evals", base(&env)), &developer)
        .await
        .expect_status(StatusCode::OK);
}

// A provider can answer 429 for good, such as a model whose quota ran out without saying so;
// the run must still end.
#[tokio::test]
async fn an_eval_against_a_model_that_always_answers_429_fails_that_result_and_ends() {
    let env = env().await;
    let set = dataset(
        &env,
        &[item("One [mock:fail=gpt-4o rate-limit-tokens-429]", None)],
    )
    .await;
    let created = start(
        &env,
        json!({ "name": "Rate limited", "dataset_id": set, "candidates": [{ "model": "gpt-4o" }], "concurrency": 1 }),
    )
    .await;
    let id = created["id"].as_str().unwrap();
    let mut v = get(&env, id).await;
    for _ in 0..60 {
        kaeso_server::services::evals::step(&env.app.state)
            .await
            .unwrap();
        settle(&env).await;
        v = get(&env, id).await;
        if !matches!(v["state"].as_str(), Some("queued" | "running")) {
            break;
        }
        env.app.clock.advance(time::Duration::minutes(5));
    }
    assert_eq!(
        v["state"], "completed",
        "still open after five hours of 429s: {v}"
    );
    assert_eq!(
        (&v["candidates"][0]["done"], &v["candidates"][0]["failed"]),
        (&json!(0), &json!(1)),
        "{v}"
    );
    let sent = env
        .mock
        .received()
        .iter()
        .filter(|r| r.method == "POST" && r.path == "/v1/responses")
        .count();
    assert_eq!(sent, 20, "tried a bounded number of times");
}

#[tokio::test]
async fn a_key_starts_evals_only_with_its_own_inference_and_model_access() {
    let env = env().await;
    let set = dataset(&env, &[item("Hi", None)]).await;
    let eval = json!({
        "name": "via key",
        "dataset_id": set,
        "candidates": [{ "model": "claude-haiku-4-5" }],
        "scorers": [{ "type": "valid_json" }]
    });

    let platform = env
        .app
        .post(
            &format!("{}/keys", base(&env)),
            json!({ "name": "ci", "access": "platform" }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let r = env
        .app
        .with_key(
            Method::POST,
            &format!("{}/evals", base(&env)),
            Some(eval.clone()),
            platform.body["secret"].as_str().unwrap(),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    assert_eq!(
        r.body["error"]["message"],
        "This key can't call models; use one that can to run evals."
    );

    let models = env
        .app
        .get(&format!("{}/models", base(&env)), &env.owner.cookie)
        .await;
    let gpt = models.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["model_id"] == "gpt-4o")
        .unwrap()["id"]
        .clone();
    let gpt_only = env
        .app
        .post(
            &format!("{}/keys", base(&env)),
            json!({ "name": "gpt only", "access": "both", "models": [gpt] }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let created = env
        .app
        .with_key(
            Method::POST,
            &format!("{}/evals", base(&env)),
            Some(eval),
            gpt_only.body["secret"].as_str().unwrap(),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let done = run(&env, created.body["id"].as_str().unwrap()).await;
    assert_eq!(
        (
            &done["candidates"][0]["done"],
            &done["candidates"][0]["failed"]
        ),
        (&json!(0), &json!(1)),
        "the key's model list holds for its eval's calls: {done:?}"
    );
}

#[tokio::test]
async fn an_eval_started_with_a_key_stops_at_the_keys_hard_budget() {
    let env = env().await;
    let set = dataset(&env, &[item("Hi", None), item("Hello", None)]).await;
    let key = env
        .app
        .post(
            &format!("{}/keys", base(&env)),
            json!({
                "name": "budgeted",
                "access": "both",
                "limits": [{ "kind": "token_budget", "period": "day", "amount": 1 }]
            }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let secret = key.body["secret"].as_str().unwrap().to_owned();
    let first = common::v1::call(
        &env,
        "/v1/chat/completions",
        Some(&secret),
        false,
        Some(common::v1::chat("claude-haiku-4-5", "Hi")),
    )
    .await;
    eprintln!("first call on /v1 -> {}", first.status);
    env.app.state.in_flight.settled().await;
    kaeso_server::services::usage::flush(&env.app.state)
        .await
        .unwrap();
    let second = common::v1::call(
        &env,
        "/v1/chat/completions",
        Some(&secret),
        false,
        Some(common::v1::chat("claude-haiku-4-5", "Hi")),
    )
    .await;
    eprintln!("second call on /v1 -> {}", second.status);
    assert_eq!(
        second.status,
        StatusCode::TOO_MANY_REQUESTS,
        "the budget is used up"
    );

    let sent = env.mock.received().len();
    let created = env
        .app
        .with_key(
            Method::POST,
            &format!("{}/evals", base(&env)),
            Some(json!({
                "name": "past the budget",
                "dataset_id": set,
                "candidates": [{ "model": "claude-haiku-4-5" }],
                "scorers": [{ "type": "valid_json" }]
            })),
            &secret,
        )
        .await
        .expect_status(StatusCode::CREATED);
    let id = created.body["id"].as_str().unwrap();
    let ended = run(&env, id).await;
    let c = &ended["candidates"][0];
    eprintln!(
        "eval state {} done {} failed {} provider calls {}",
        ended["state"],
        c["done"],
        c["failed"],
        env.mock.received().len() - sent
    );
    assert_eq!(
        env.mock.received().len(),
        sent,
        "the key's budget is used up: no call goes out"
    );
    assert_eq!(c["done"], 0, "{ended:?}");
}

#[tokio::test]
async fn an_eval_started_with_a_key_ends_once_the_key_is_disabled() {
    let env = env().await;
    let set = dataset(&env, &[item("Hi", None), item("Hello", None)]).await;
    let key = env
        .app
        .post(
            &format!("{}/keys", base(&env)),
            json!({ "name": "ci", "access": "both" }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let created = env
        .app
        .with_key(
            Method::POST,
            &format!("{}/evals", base(&env)),
            Some(json!({
                "name": "via key",
                "dataset_id": set,
                "candidates": [{ "model": "claude-haiku-4-5" }],
                "scorers": [{ "type": "valid_json" }]
            })),
            key.body["secret"].as_str().unwrap(),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let disabled = env
        .app
        .post(
            &format!(
                "{}/keys/{}/disable",
                base(&env),
                key.body["id"].as_str().unwrap()
            ),
            json!({}),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(disabled.body["state"], "disabled", "{:?}", disabled.body);

    let sent = env.mock.received().len();
    let ended = run(&env, created.body["id"].as_str().unwrap()).await;
    assert_eq!(
        (&ended["state"], &ended["state_reason"]),
        (
            &json!("failed"),
            &json!("The key this eval was started with can no longer call models.")
        ),
        "{ended:?}"
    );
    assert_eq!(env.mock.received().len(), sent, "no call goes out");
}
