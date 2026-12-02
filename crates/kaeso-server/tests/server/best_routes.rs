#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use crate::common;

use std::sync::Arc;
use std::time::Duration;

use axum::http::StatusCode;
use common::v1::{Answer, Capture, Env, call, call_app, chat};
use kaeso_server::services::measurements::{self, Sample};
use serde_json::{Value, json};
use uuid::Uuid;

const CHAT: &str = "/v1/chat/completions";

async fn env() -> Env {
    common::v1::env(Some(Arc::new(Capture::default())), None).await
}

fn base(env: &Env) -> String {
    format!("/orgs/{}/projects/{}", env.owner.org_id, env.project)
}

async fn model_id(env: &Env, model: &str) -> String {
    let models = env
        .app
        .get(&format!("{}/models", base(env)), &env.owner.cookie)
        .await;
    models.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["model_id"] == model)
        .unwrap_or_else(|| panic!("{model} is in the catalogue"))["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn best(by: &str, models: &[&str]) -> Value {
    let branches: Vec<Value> = models
        .iter()
        .map(|m| json!({ "step": { "type": "model", "model": m } }))
        .collect();
    json!({ "type": "best", "by": by, "branches": branches })
}

async fn alias(env: &Env, name: &str, route: Value) {
    let r = env
        .app
        .post(
            &format!("{}/aliases", base(env)),
            json!({ "name": name, "route": route }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
}

async fn ask(env: &Env, model: &str, text: &str) -> Answer {
    let r = call(env, CHAT, Some(&env.key), false, Some(chat(model, text))).await;
    env.app.state.in_flight.settled().await;
    r
}

async fn trace(env: &Env, app: &common::App, route: &Value, request: Value) -> Value {
    let r = app
        .post(
            &format!("{}/aliases/trace", base(env)),
            json!({ "route": route, "request": request }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body
}

fn model_uuid(id: &str) -> Uuid {
    id.parse::<kaeso_core::id::CatalogueModelId>()
        .unwrap()
        .uuid()
}

fn walked(r: &Answer) -> Vec<String> {
    r.header("kaeso-route")
        .map(|h| {
            h.split(", ")
                .map(|step| {
                    step.split(';')
                        .filter(|p| !p.starts_with("dur="))
                        .collect::<Vec<_>>()
                        .join(";")
                })
                .collect()
        })
        .unwrap_or_default()
}

// What `requests` answered requests of a model add to its measurements, at the gateway's clock.
async fn measured(
    env: &Env,
    provider: &str,
    model: &str,
    requests: u32,
    first_token_ms: u64,
    tokens_per_second: f64,
) {
    for _ in 0..requests {
        measurements::record(
            &env.app.state.valkey,
            provider,
            Sample {
                org: env
                    .owner
                    .org_id
                    .parse::<kaeso_core::id::OrgId>()
                    .unwrap()
                    .uuid(),
                model: model_uuid(model),
                latency: Some(Duration::from_millis(first_token_ms)),
                throughput: Some(tokens_per_second),
            },
            env.app.state.clock.now(),
        )
        .await;
    }
}

#[tokio::test]
async fn by_cost_the_cheapest_model_for_the_request_goes_first() {
    let env = env().await;
    let gpt = model_id(&env, "gpt-4o").await;
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let mini = model_id(&env, "gpt-4o-mini").await;
    alias(&env, "cheap", best("cost", &[&gpt, &claude, &mini])).await;
    let r = ask(&env, "cheap", "Hi").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-model"), Some("gpt-4o-mini"));
    let steps = walked(&r);
    assert_eq!(steps.len(), 2, "{steps:?}");
    assert!(
        steps[0].starts_with("\"route\";by=cost;branch=2;b0="),
        "{steps:?}"
    );
    assert_eq!(
        steps[1],
        "\"route.branches.2.step\";model=\"openai/gpt-4o-mini\";status=200"
    );
    let outcomes = env.outcomes().await;
    let chose = &outcomes[0].chose;
    assert_eq!(chose.len(), 1);
    assert_eq!((chose[0].path.as_str(), chose[0].branch), ("route", 2));
    let costs: Vec<u64> = chose[0].branches.iter().map(|b| b.value.unwrap()).collect();
    assert!(costs[2] < costs[1] && costs[1] < costs[0], "{costs:?}");
    assert_eq!(
        chose[0].branches[1].model.as_deref(),
        Some("anthropic/claude-haiku-4-5")
    );
    assert_eq!(
        steps[0],
        format!(
            "\"route\";by=cost;branch=2;b0={};b1={};b2={}",
            costs[0], costs[1], costs[2]
        )
    );

    let route = best("cost", &[&gpt, &claude, &mini]);
    let small = trace(&env, &env.app, &route, json!({ "input_tokens": 1000 })).await;
    let large = trace(
        &env,
        &env.app,
        &route,
        json!({ "input_tokens": 1000, "max_output_tokens": 4000 }),
    )
    .await;
    let value = |t: &Value, b: usize| t["steps"][0]["branches"][b]["value"].as_u64().unwrap();
    assert_eq!(small["steps"][0]["order"], json!([2, 1, 0]));
    assert_eq!(
        value(&small, 0),
        2_500_000,
        "1000 tokens at $2.50 a million"
    );
    assert_eq!(value(&large, 0), 42_500_000, "and 4000 at $10 a million");
    assert!(env.mock.received().len() == 1, "a trace calls no model");
}

#[tokio::test]
async fn by_latency_the_model_that_answers_soonest_goes_first_until_its_samples_fade() {
    let env = env().await;
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let gpt = model_id(&env, "gpt-4o").await;
    alias(&env, "fast", best("latency", &[&claude, &gpt])).await;
    measured(&env, "anthropic", &claude, 25, 800, 50.0).await;
    measured(&env, "openai", &gpt, 25, 300, 20.0).await;
    let r = ask(&env, "fast", "Hi").await;
    assert_eq!(r.header("kaeso-model"), Some("gpt-4o"));
    assert_eq!(
        walked(&r),
        [
            "\"route\";by=latency;branch=1;b0=800;b1=300",
            "\"route.branches.1.step\";model=\"openai/gpt-4o\";status=200"
        ]
    );
    let chose = &env.outcomes().await[0].chose[0];
    assert_eq!(chose.branches[1].samples, Some(25));
    assert!(!chose.explored);

    env.app.clock.advance(time::Duration::minutes(20));
    let route = best("latency", &[&claude, &gpt]);
    let faded = trace(&env, &env.app, &route, json!({ "seed": 1 })).await;
    let step = &faded["steps"][0];
    assert_eq!(step["measured"], true);
    assert_eq!(step["branches"][0]["samples"], 0);
    assert_eq!(
        step["order"],
        json!([0, 1]),
        "too few recent samples: the route's order"
    );
}

#[tokio::test]
async fn by_throughput_the_model_that_writes_fastest_goes_first() {
    let env = env().await;
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let gpt = model_id(&env, "gpt-4o").await;
    alias(&env, "quick", best("throughput", &[&gpt, &claude])).await;
    measured(&env, "anthropic", &claude, 25, 800, 80.5).await;
    measured(&env, "openai", &gpt, 25, 300, 40.0).await;
    let r = ask(&env, "quick", "Hi").await;
    assert_eq!(r.header("kaeso-model"), Some("claude-haiku-4-5"));
    assert_eq!(
        walked(&r),
        [
            "\"route\";by=throughput;branch=1;b0=40.000;b1=80.500",
            "\"route.branches.1.step\";model=\"anthropic/claude-haiku-4-5\";status=200"
        ]
    );
}

#[tokio::test]
async fn by_least_busy_the_model_with_fewer_requests_in_flight_goes_first() {
    let env = Arc::new(env().await);
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let gpt = model_id(&env, "gpt-4o").await;
    alias(&env, "idle", best("least_busy", &[&claude, &gpt])).await;
    let waiting = {
        let env = env.clone();
        tokio::spawn(async move {
            let text = "Hi [mock:fail=claude-haiku-4-5 stall]";
            call(&env, CHAT, Some(&env.key), false, Some(chat("idle", text))).await
        })
    };
    let claude_id = model_uuid(&claude);
    common::eventually("the first request reaching its model", || async {
        env.app.state.in_flight.busy(claude_id) == 1
    })
    .await;
    let r = call(&env, CHAT, Some(&env.key), false, Some(chat("idle", "Hi"))).await;
    assert_eq!(r.header("kaeso-model"), Some("gpt-4o"));
    assert_eq!(
        walked(&r),
        [
            "\"route\";by=least_busy;branch=1;b0=1;b1=0",
            "\"route.branches.1.step\";model=\"openai/gpt-4o\";status=200"
        ]
    );
    waiting.abort();
    common::eventually("the request that was cut ending", || async {
        env.app.state.in_flight.busy(claude_id) == 0
    })
    .await;
    let r = ask(&env, "idle", "Hi").await;
    assert_eq!(
        r.header("kaeso-model"),
        Some("claude-haiku-4-5"),
        "equally busy: the route's order"
    );
    assert_eq!(env.app.state.in_flight.busy(model_uuid(&gpt)), 0);
}

#[tokio::test]
async fn a_branch_with_too_few_samples_gets_a_small_share_of_requests() {
    let env = env().await;
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let gpt = model_id(&env, "gpt-4o").await;
    let mini = model_id(&env, "gpt-4o-mini").await;
    measured(&env, "openai", &gpt, 25, 300, 20.0).await;
    measured(&env, "anthropic", &claude, 19, 100, 90.0).await;
    let route = best("latency", &[&claude, &gpt, &mini]);
    let (mut explored, mut first) = (0u32, [0u32; 3]);
    for seed in 0..400u64 {
        let t = trace(&env, &env.app, &route, json!({ "seed": seed })).await;
        let step = &t["steps"][0];
        let branch = usize::try_from(step["branch"].as_u64().unwrap()).unwrap();
        first[branch] += 1;
        if step["explored"] == true {
            explored += 1;
            assert_ne!(branch, 1, "the measured branch is never the one explored");
        } else {
            assert_eq!(step["order"], json!([1, 0, 2]), "seed {seed}");
        }
    }
    assert_eq!(explored, first[0] + first[2]);
    assert!((8..=36).contains(&explored), "about 5% of 400: {explored}");
    assert!(
        first[0] > 0 && first[2] > 0,
        "each one gets its turn: {first:?}"
    );

    measured(&env, "anthropic", &claude, 1, 100, 90.0).await;
    measured(&env, "openai", &mini, 20, 500, 90.0).await;
    for seed in 0..50u64 {
        let t = trace(&env, &env.app, &route, json!({ "seed": seed })).await;
        assert_eq!(t["steps"][0]["explored"], false);
        assert_eq!(t["steps"][0]["order"], json!([0, 1, 2]));
    }
}

#[tokio::test]
async fn branches_that_cannot_serve_are_skipped_and_failures_move_to_the_next_best() {
    let env = env().await;
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let gpt = model_id(&env, "gpt-4o").await;
    let mini = model_id(&env, "gpt-4o-mini").await;
    let mut route = best("latency", &[&gpt, &claude]);
    route["fallback"] = json!({ "type": "model", "model": mini });
    alias(&env, "fast", route).await;
    measured(&env, "anthropic", &claude, 25, 300, 50.0).await;
    measured(&env, "openai", &gpt, 25, 800, 20.0).await;
    let chosen = "\"route\";by=latency;branch=1;b0=800;b1=300";

    let r = ask(&env, "fast", "Hi [mock:fail=claude-haiku-4-5 overloaded]").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        walked(&r),
        [
            chosen,
            "\"route.branches.1.step\";model=\"anthropic/claude-haiku-4-5\";status=529",
            "\"route.branches.0.step\";model=\"openai/gpt-4o\";status=200"
        ]
    );
    let r = ask(&env, "fast", "Hi").await;
    assert_eq!(
        walked(&r)[1..],
        [
            "\"route.branches.1.step\";model=\"anthropic/claude-haiku-4-5\";skipped",
            "\"route.branches.0.step\";model=\"openai/gpt-4o\";status=200"
        ],
        "the best branch is in cooldown"
    );
    env.app.clock.advance(time::Duration::minutes(5));
    measured(&env, "anthropic", &claude, 25, 300, 50.0).await;
    measured(&env, "openai", &gpt, 25, 800, 20.0).await;

    let r = ask(
        &env,
        "fast",
        "Hi [mock:fail=claude-haiku-4-5 overloaded] [mock:fail=gpt-4o rate-limit-tokens-429]",
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-model"), Some("gpt-4o-mini"));
    let steps = walked(&r);
    assert_eq!(
        steps.len(),
        4,
        "each branch once, then the fallback: {steps:?}"
    );
    assert_eq!(
        steps[3],
        "\"route.fallback\";model=\"openai/gpt-4o-mini\";status=200"
    );
    env.app.clock.advance(time::Duration::minutes(5));
    measured(&env, "anthropic", &claude, 25, 300, 50.0).await;
    measured(&env, "openai", &gpt, 25, 800, 20.0).await;

    let r = ask(
        &env,
        "fast",
        "Hi [mock:fail=claude-haiku-4-5 invalid-request-prefill]",
    )
    .await;
    assert_eq!(
        r.status,
        StatusCode::BAD_REQUEST,
        "a failure the step doesn't fall back on goes to the app: {}",
        r.text()
    );
    assert_eq!(walked(&r).len(), 2);

    let limit = env
        .app
        .post(
            &format!("{}/limits", base(&env)),
            json!({ "level": "project", "kind": "request_rate", "model": claude, "period": "minute", "amount": 1 }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(limit.status, StatusCode::CREATED, "{:?}", limit.body);
    measured(&env, "anthropic", &claude, 25, 300, 50.0).await;
    measured(&env, "openai", &gpt, 25, 800, 20.0).await;
    assert_eq!(
        ask(&env, "fast", "Hi").await.header("kaeso-model"),
        Some("claude-haiku-4-5")
    );
    let r = ask(&env, "fast", "Hi").await;
    assert_eq!(
        walked(&r)[1..],
        [
            "\"route.branches.1.step\";model=\"anthropic/claude-haiku-4-5\";status=429",
            "\"route.branches.0.step\";model=\"openai/gpt-4o\";status=200"
        ],
        "the best branch is over its limit"
    );
}

#[tokio::test]
async fn without_valkey_the_branches_go_in_the_routes_order() {
    let valkey = common::flaky_valkey::FlakyValkey::start().await;
    let env = common::v1::env(None, Some(&[("KAESO_VALKEY_URL", valkey.url.as_str())])).await;
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let gpt = model_id(&env, "gpt-4o").await;
    alias(&env, "fast", best("latency", &[&claude, &gpt])).await;
    alias(&env, "cheap", best("cost", &[&gpt, &claude])).await;
    measured(&env, "anthropic", &claude, 25, 800, 50.0).await;
    measured(&env, "openai", &gpt, 25, 300, 20.0).await;
    assert_eq!(
        ask(&env, "fast", "Hi").await.header("kaeso-model"),
        Some("gpt-4o")
    );

    valkey.cut();
    for _ in 0..3 {
        let r = ask(&env, "fast", "Hi").await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        assert_eq!(
            walked(&r),
            [
                "\"route\";by=latency;branch=0",
                "\"route.branches.0.step\";model=\"anthropic/claude-haiku-4-5\";status=200"
            ]
        );
    }
    let r = ask(&env, "cheap", "Hi").await;
    assert_eq!(
        r.header("kaeso-model"),
        Some("claude-haiku-4-5"),
        "prices need no Valkey: {}",
        r.text()
    );
    let route = best("latency", &[&claude, &gpt]);
    let t = trace(&env, &env.app, &route, json!({})).await;
    assert_eq!(t["steps"][0]["measured"], false);
    assert_eq!(t["steps"][0]["order"], json!([0, 1]));

    valkey.restore();
    common::eventually("the gateway reaching Valkey again", || async {
        env.app.state.valkey.ping().await.is_ok()
    })
    .await;
    assert_eq!(
        ask(&env, "fast", "Hi").await.header("kaeso-model"),
        Some("gpt-4o")
    );
}

#[tokio::test]
async fn every_gateway_sees_the_requests_another_one_answered() {
    let env = env().await;
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let gpt = model_id(&env, "gpt-4o").await;
    let route = best("latency", &[&claude, &gpt]);
    alias(&env, "fast", route.clone()).await;
    let other = env.second_gateway().await;
    let before = trace(&env, &other, &route, json!({})).await;
    assert_eq!(before["steps"][0]["branches"][0]["value"], Value::Null);

    for _ in 0..40 {
        let r = ask(&env, "fast", "Hi").await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    }
    let seen = trace(&env, &other, &route, json!({})).await;
    let branches = &seen["steps"][0]["branches"];
    let samples = |b: usize| branches[b]["samples"].as_u64().unwrap_or(0);
    assert_eq!(samples(0) + samples(1), 40, "{branches}");
    assert!(samples(0) >= 20, "{branches}");
    assert!(branches[0]["value"].is_u64());

    measured(&env, "openai", &gpt, 25, 0, 20.0).await;
    let r = call_app(
        &other,
        CHAT,
        Some(&env.key),
        false,
        Some(chat("fast", "Hi")),
    )
    .await;
    assert_eq!(
        r.header("kaeso-model"),
        Some("gpt-4o"),
        "the other gateway routes by the first one's numbers"
    );
    other.state.in_flight.settled().await;
    env.app.clock.advance(time::Duration::minutes(4));
    let later = trace(&env, &env.app, &route, json!({})).await;
    assert!(
        later["steps"][0]["branches"][1]["samples"]
            .as_u64()
            .unwrap()
            < 26,
        "samples count less as they age"
    );
}

#[tokio::test]
async fn a_best_step_takes_two_to_eight_branches_within_the_routes_limits() {
    let env = env().await;
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let aliases = format!("{}/aliases", base(&env));
    let save = |route: Value| {
        env.app.post(
            &aliases,
            json!({ "name": "limits", "route": route }),
            Some(&env.owner.cookie),
        )
    };
    for (count, param) in [(1, "route.branches"), (9, "route.branches")] {
        let r = save(best("cost", &vec![claude.as_str(); count])).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{count}: {:?}", r.body);
        assert_eq!(r.body["error"]["param"], param, "{:?}", r.body);
    }
    let r = save(best("fastest", &[&claude, &claude])).await;
    assert!(r.status.is_client_error(), "{:?}", r.body);
    let mut empty = best("cost", &[&claude, &claude]);
    empty["fall_back_on"] = json!([]);
    let r = save(empty).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "route.fall_back_on");

    let mut deep = json!({ "type": "model", "model": claude });
    for _ in 0..12 {
        deep = json!({ "type": "best", "by": "cost", "branches": [{ "step": deep }, { "step": { "type": "model", "model": claude } }] });
    }
    let r = save(deep).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);

    let wide: Vec<Value> = (0..5)
        .map(|_| json!({ "step": best("cost", &vec![claude.as_str(); 8]) }))
        .collect();
    let r = save(json!({ "type": "best", "by": "cost", "branches": wide })).await;
    assert_eq!(
        r.status,
        StatusCode::BAD_REQUEST,
        "more than 32 steps: {:?}",
        r.body
    );

    let r = save(best("least_busy", &vec![claude.as_str(); 8])).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert_eq!(r.body["route"]["type"], "best");
    assert_eq!(
        r.body["route"]["fall_back_on"],
        json!(["unavailable", "limited", "unsupported"])
    );
}
