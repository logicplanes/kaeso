#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use crate::common;

use std::sync::Arc;
use std::time::Duration;

use axum::http::StatusCode;
use common::v1::{Answer, Capture, Env, call, call_app, chat};
use kaeso_core::catalogue::route::MIN_SAMPLES;
use kaeso_server::services::measurements::{self, Measuring, Sample};
use serde_json::{Value, json};
use uuid::Uuid;

const CHAT: &str = "/v1/chat/completions";

async fn env() -> Env {
    common::v1::env(Some(Arc::new(Capture::default())), None).await
}

fn base(env: &Env) -> String {
    format!("/orgs/{}/projects/{}", env.owner.org_id, env.project)
}

fn org(env: &Env) -> Uuid {
    env.owner
        .org_id
        .parse::<kaeso_core::id::OrgId>()
        .unwrap()
        .uuid()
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

// What the gateway's writer would do within half a second: share the samples its requests took.
async fn written(app: &common::App) {
    app.state.in_flight.settled().await;
    app.state
        .measurements
        .write(&app.state.valkey, app.state.clock.now())
        .await;
}

async fn ask_as(env: &Env, key: &str, model: &str, text: &str) -> Answer {
    let r = call(env, CHAT, Some(key), false, Some(chat(model, text))).await;
    written(&env.app).await;
    r
}

async fn ask(env: &Env, model: &str, text: &str) -> Answer {
    ask_as(env, &env.key, model, text).await
}

async fn stream(env: &Env, model: &str, text: &str) -> Answer {
    let mut body = chat(model, text);
    body["stream"] = json!(true);
    let r = call(env, CHAT, Some(&env.key), false, Some(body)).await;
    written(&env.app).await;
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

fn asked_models(env: &Env) -> Vec<String> {
    env.mock
        .received()
        .iter()
        .filter_map(|r| r.json()["model"].as_str().map(str::to_owned))
        .collect()
}

// What `requests` answered requests of a model add to its measurements at the gateway's
// clock, streamed and not.
async fn measured(
    env: &Env,
    provider: &str,
    model: &str,
    requests: u32,
    first_token_ms: u64,
    tokens_per_second: f64,
) {
    let at = Measuring {
        org: org(env),
        provider: provider.to_owned(),
        model: model.to_owned(),
    };
    let sample = Sample {
        first_token: Some(Duration::from_millis(first_token_ms)),
        reply: Some(Duration::from_millis(first_token_ms)),
        stream_rate: Some(tokens_per_second),
        reply_rate: Some(tokens_per_second),
        output: Some(100),
    };
    for _ in 0..requests {
        env.app.state.measurements.add(
            at.key(&env.app.state.valkey),
            sample,
            env.app.state.clock.now(),
        );
    }
    written(&env.app).await;
}

async fn key_for(env: &Env, models: &[&str]) -> String {
    let r = env
        .app
        .post(
            &format!("{}/keys", base(env)),
            json!({ "name": "some models", "models": models }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    r.body["secret"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn by_cost_the_cheapest_model_for_the_request_goes_first() {
    let env = env().await;
    let gpt = model_id(&env, "gpt-4o").await;
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let mini = model_id(&env, "gpt-4o-mini").await;
    let route = best("cost", &[&gpt, &claude, &mini]);
    let before = trace(&env, &env.app, &route, json!({ "input_tokens": 1000 })).await;
    let value = |t: &Value, b: usize| t["steps"][0]["branches"][b]["value"].as_u64().unwrap();
    assert_eq!(before["steps"][0]["order"], json!([2, 1, 0]));
    assert_eq!(
        value(&before, 0),
        2_500_000,
        "1000 tokens at $2.50 a million, and no output before any model answered"
    );
    let capped = trace(
        &env,
        &env.app,
        &route,
        json!({ "input_tokens": 1000, "max_output_tokens": 4000 }),
    )
    .await;
    assert_eq!(
        value(&capped, 0),
        2_500_000,
        "an output limit caps the output, it doesn't stand for it"
    );

    alias(&env, "cheap", route.clone()).await;
    let r = ask(&env, "cheap", "Hi").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-model"), Some("gpt-4o-mini"));
    let steps = walked(&r);
    assert_eq!(steps.len(), 2, "{steps:?}");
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
    let wrote = outcomes[0].usage.as_ref().unwrap().output_tokens;
    assert!(wrote > 0);

    let after = trace(&env, &env.app, &route, json!({ "input_tokens": 1000 })).await;
    assert_eq!(
        value(&after, 0),
        2_500_000 + wrote * 10_000,
        "and the output the route's models wrote lately, at $10 a million"
    );
    let capped = trace(
        &env,
        &env.app,
        &route,
        json!({ "input_tokens": 1000, "max_output_tokens": 1 }),
    )
    .await;
    assert_eq!(value(&capped, 0), 2_510_000, "but no more than the limit");
    assert_eq!(env.mock.received().len(), 1, "a trace calls no model");
}

#[tokio::test]
async fn by_latency_the_model_that_answers_soonest_goes_first_until_its_samples_fade() {
    let env = env().await;
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let gpt = model_id(&env, "gpt-4o").await;
    alias(&env, "fast", best("latency", &[&claude, &gpt])).await;
    measured(&env, "anthropic", "claude-haiku-4-5", 25, 800, 50.0).await;
    measured(&env, "openai", "gpt-4o", 25, 300, 20.0).await;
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

    env.app.clock.advance(time::Duration::minutes(30));
    let route = best("latency", &[&claude, &gpt]);
    let faded = trace(&env, &env.app, &route, json!({ "seed": 1 })).await;
    let step = &faded["steps"][0];
    assert_eq!(step["measured"], true);
    assert!(
        step["branches"][0]["samples"].as_u64().unwrap() < u64::from(MIN_SAMPLES),
        "{step}"
    );
    assert_eq!(
        step["order"],
        json!([0, 1]),
        "too few recent samples: the route's order"
    );
}

#[tokio::test]
async fn latency_counts_to_the_first_output_of_a_stream_and_to_the_whole_reply_of_others() {
    let env = env().await;
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let gpt = model_id(&env, "gpt-4o").await;
    let route = best("latency", &[&claude, &gpt]);
    alias(&env, "fast", route.clone()).await;
    for _ in 0..MIN_SAMPLES {
        let r = stream(&env, "claude-haiku-4-5", "Hi [mock:silence=300]").await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        let r = stream(&env, "gpt-4o", "Hi").await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    }
    let streamed = trace(&env, &env.app, &route, json!({ "features": ["streaming"] })).await;
    let step = &streamed["steps"][0];
    let latency = |b: usize| step["branches"][b]["value"].as_u64().unwrap();
    assert!(
        latency(0) >= 300,
        "Claude's headers came at once, its first token after 300 ms: {step}"
    );
    assert!(latency(1) < 300, "{step}");
    assert_eq!(
        step["branches"][0]["samples"], MIN_SAMPLES,
        "requests that name the model count too"
    );
    assert_eq!(step["order"], json!([1, 0]));
    let whole = trace(&env, &env.app, &route, json!({})).await;
    assert_eq!(
        whole["steps"][0]["branches"][0]["value"],
        Value::Null,
        "streams say nothing about whole replies: {whole}"
    );
    assert_eq!(whole["steps"][0]["order"], json!([0, 1]));
}

#[tokio::test]
async fn a_model_that_answers_after_another_failed_is_timed_by_its_own_attempt() {
    let env = env().await;
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let gpt = model_id(&env, "gpt-4o").await;
    let route = best("latency", &[&claude, &gpt]);
    alias(&env, "fast", route.clone()).await;
    alias(
        &env,
        "chain",
        json!({
            "type": "model", "model": claude, "fall_back_on": ["rejected"],
            "fallback": { "type": "model", "model": gpt },
        }),
    )
    .await;
    for _ in 0..MIN_SAMPLES {
        let r = ask(
            &env,
            "chain",
            "Hi [mock:fail=claude-haiku-4-5 invalid-request-prefill 400]",
        )
        .await;
        assert_eq!(r.header("kaeso-model"), Some("gpt-4o"), "{}", r.text());
    }
    let t = trace(&env, &env.app, &route, json!({})).await;
    let gpt_branch = &t["steps"][0]["branches"][1];
    assert_eq!(gpt_branch["samples"], MIN_SAMPLES, "{t}");
    assert!(
        gpt_branch["value"].as_u64().unwrap() < 400,
        "the wait for Claude's failure isn't GPT-4o's: {t}"
    );
    assert_eq!(
        t["steps"][0]["branches"][0]["value"],
        Value::Null,
        "a failed attempt adds nothing"
    );
}

#[tokio::test]
async fn by_throughput_the_model_that_writes_fastest_goes_first() {
    let env = env().await;
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let gpt = model_id(&env, "gpt-4o").await;
    alias(&env, "quick", best("throughput", &[&gpt, &claude])).await;
    measured(&env, "anthropic", "claude-haiku-4-5", 25, 800, 80.5).await;
    measured(&env, "openai", "gpt-4o", 25, 300, 40.0).await;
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
            call(
                &env,
                CHAT,
                Some(&env.key),
                false,
                Some(chat("claude-haiku-4-5", text)),
            )
            .await
        })
    };
    let busy = |model: &str, provider: &str| {
        env.app
            .state
            .in_flight
            .busy(measurements::busy_key(org(&env), provider, model))
    };
    common::eventually("a request that names Claude reaching it", || async {
        busy("claude-haiku-4-5", "anthropic") == 1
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
        busy("claude-haiku-4-5", "anthropic") == 0
    })
    .await;
    let r = ask(&env, "idle", "Hi").await;
    assert_eq!(
        r.header("kaeso-model"),
        Some("claude-haiku-4-5"),
        "equally busy: the route's order"
    );
    assert_eq!(busy("gpt-4o", "openai"), 0);
}

#[tokio::test]
async fn a_branch_with_too_few_samples_gets_a_small_share_of_requests() {
    let env = env().await;
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let gpt = model_id(&env, "gpt-4o").await;
    let mini = model_id(&env, "gpt-4o-mini").await;
    measured(&env, "openai", "gpt-4o", 25, 300, 20.0).await;
    measured(
        &env,
        "anthropic",
        "claude-haiku-4-5",
        MIN_SAMPLES - 1,
        100,
        90.0,
    )
    .await;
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

    measured(&env, "anthropic", "claude-haiku-4-5", 1, 100, 90.0).await;
    measured(&env, "openai", "gpt-4o-mini", MIN_SAMPLES, 500, 90.0).await;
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
    let numbers = || async {
        measured(&env, "anthropic", "claude-haiku-4-5", 25, 300, 50.0).await;
        measured(&env, "openai", "gpt-4o", 25, 800, 20.0).await;
    };
    numbers().await;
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
    numbers().await;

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
    numbers().await;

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
}

#[tokio::test]
async fn a_failure_the_models_own_fallback_does_not_take_moves_to_the_next_branch() {
    let env = env().await;
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let gpt = model_id(&env, "gpt-4o").await;
    let mini = model_id(&env, "gpt-4o-mini").await;
    alias(
        &env,
        "cheap",
        json!({
            "type": "best", "by": "cost", "fall_back_on": ["unavailable", "rejected"],
            "branches": [
                { "step": {
                    "type": "model", "model": claude, "fall_back_on": ["unavailable"],
                    "fallback": { "type": "model", "model": mini },
                } },
                { "step": { "type": "model", "model": gpt } },
            ],
        }),
    )
    .await;
    let r = ask(
        &env,
        "cheap",
        "Hi [mock:fail=claude-haiku-4-5 invalid-request-prefill]",
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-model"), Some("gpt-4o"));
    assert_eq!(
        walked(&r)[1..],
        [
            "\"route.branches.0.step\";model=\"anthropic/claude-haiku-4-5\";status=400",
            "\"route.branches.1.step\";model=\"openai/gpt-4o\";status=200"
        ],
        "Claude's own fallback doesn't take a rejection; the best step does"
    );
    assert_eq!(asked_models(&env), ["claude-haiku-4-5", "gpt-4o"]);

    let r = ask(&env, "cheap", "Hi [mock:fail=claude-haiku-4-5 overloaded]").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        r.header("kaeso-model"),
        Some("gpt-4o-mini"),
        "its own fallback takes what it lists"
    );
}

#[tokio::test]
async fn a_held_model_is_skipped_only_when_the_request_can_reach_a_ready_one() {
    let env = env().await;
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let gpt = model_id(&env, "gpt-4o").await;
    let mini = model_id(&env, "gpt-4o-mini").await;
    alias(
        &env,
        "cheap",
        json!({
            "type": "best", "by": "cost", "fall_back_on": ["unavailable"],
            "branches": [
                { "step": {
                    "type": "model", "model": mini, "fall_back_on": ["rejected"],
                    "fallback": { "type": "model", "model": gpt },
                } },
                { "step": { "type": "model", "model": claude } },
                { "step": { "type": "model", "model": gpt } },
            ],
        }),
    )
    .await;
    let r = ask(
        &env,
        "cheap",
        "Hi [mock:fail=gpt-4o-mini overloaded-503] [mock:fail=claude-haiku-4-5 rate-limit]",
    )
    .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    let r = ask(&env, "cheap", "Hi [mock:fail=claude-haiku-4-5 rate-limit]").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        walked(&r)[1..],
        ["\"route.branches.0.step\";model=\"openai/gpt-4o-mini\";status=200"],
        "GPT-4o mini is held, but skipping it would only reach Claude, which is held for a \
         limit the step doesn't move on for: GPT-4o after it is out of reach"
    );
}

#[tokio::test]
async fn a_provider_over_its_limit_is_skipped_for_the_next_best_branch() {
    let env = env().await;
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let gpt = model_id(&env, "gpt-4o").await;
    alias(&env, "cheap", best("cost", &[&gpt, &claude])).await;
    let limit = env
        .app
        .post(
            &format!("{}/limits", base(&env)),
            json!({ "level": "project", "kind": "request_rate", "providers": ["anthropic"], "period": "minute", "amount": 1 }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(limit.status, StatusCode::CREATED, "{:?}", limit.body);
    let r = ask(&env, "cheap", "Hi").await;
    assert_eq!(r.header("kaeso-model"), Some("claude-haiku-4-5"));
    let r = ask(&env, "cheap", "Hi").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-model"), Some("gpt-4o"));
    assert_eq!(
        walked(&r)[1..],
        [
            "\"route.branches.1.step\";model=\"anthropic/claude-haiku-4-5\";status=429",
            "\"route.branches.0.step\";model=\"openai/gpt-4o\";status=200"
        ],
        "Anthropic is over its limit"
    );
    assert_eq!(
        asked_models(&env),
        ["claude-haiku-4-5", "gpt-4o"],
        "and isn't asked"
    );
}

#[tokio::test]
async fn a_key_sees_no_number_of_a_branch_it_may_not_use_and_takes_the_next() {
    let env = env().await;
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let gpt = model_id(&env, "gpt-4o").await;
    alias(&env, "fast", best("latency", &[&claude, &gpt])).await;
    measured(&env, "anthropic", "claude-haiku-4-5", 25, 100, 50.0).await;
    measured(&env, "openai", "gpt-4o", 25, 300, 20.0).await;
    let only_gpt = key_for(&env, &[&gpt]).await;
    let r = ask_as(&env, &only_gpt, "fast", "Hi").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        walked(&r),
        [
            "\"route\";by=latency;branch=1;b1=300",
            "\"route.branches.1.step\";model=\"openai/gpt-4o\";status=200"
        ]
    );
    let chose = &env.outcomes().await[0].chose[0];
    assert_eq!(
        (chose.branches[0].model.as_deref(), chose.branches[0].value),
        (None, None)
    );
    assert_eq!(asked_models(&env), ["gpt-4o"]);
}

#[tokio::test]
async fn a_caller_who_may_not_see_costs_gets_no_prices_in_the_route_header() {
    let env = env().await;
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let gpt = model_id(&env, "gpt-4o").await;
    alias(&env, "cheap", best("cost", &[&gpt, &claude])).await;
    let account = env
        .app
        .post(
            &format!("{}/service-accounts", base(&env)),
            json!({ "name": "no-costs", "role": "developer", "rights_removed": ["costs.view"] }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(account.status, StatusCode::CREATED, "{:?}", account.body);
    let key = env
        .app
        .post(
            &format!(
                "{}/service-accounts/{}/keys",
                base(&env),
                account.body["id"].as_str().unwrap()
            ),
            json!({ "name": "no-costs" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(key.status, StatusCode::CREATED, "{:?}", key.body);
    let r = ask_as(&env, key.body["secret"].as_str().unwrap(), "cheap", "Hi").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(walked(&r)[0], "\"route\";by=cost;branch=1");
    let chose = &env.outcomes().await[0].chose[0];
    assert!(
        chose.branches.iter().all(|b| b.value.is_some()),
        "the request log keeps them for those who read it: {chose:?}"
    );
    let r = ask(&env, "cheap", "Hi").await;
    assert!(walked(&r)[0].contains(";b0="), "{:?}", walked(&r));
}

#[tokio::test]
async fn without_valkey_the_branches_go_in_the_routes_order() {
    let valkey = common::flaky_valkey::FlakyValkey::start().await;
    let env = common::v1::env(None, Some(&[("KAESO_VALKEY_URL", valkey.url.as_str())])).await;
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let gpt = model_id(&env, "gpt-4o").await;
    alias(&env, "fast", best("latency", &[&claude, &gpt])).await;
    alias(&env, "cheap", best("cost", &[&gpt, &claude])).await;
    measured(&env, "anthropic", "claude-haiku-4-5", 25, 800, 50.0).await;
    measured(&env, "openai", "gpt-4o", 25, 300, 20.0).await;
    assert_eq!(
        ask(&env, "fast", "Hi").await.header("kaeso-model"),
        Some("gpt-4o")
    );

    valkey.cut();
    env.app.clock.advance(measurements::REFRESH);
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
        "input prices need no Valkey: {}",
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

    // The mock answers both within a few milliseconds, and a slow first connection can make
    // either one look slower; written numbers decide which goes first.
    measured(&env, "anthropic", "claude-haiku-4-5", 100, 1000, 20.0).await;
    measured(&env, "openai", "gpt-4o", 25, 0, 20.0).await;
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
async fn a_gateway_shares_what_it_read_for_half_a_second_then_reads_another_gateways_numbers() {
    let env = env().await;
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let gpt = model_id(&env, "gpt-4o").await;
    alias(&env, "fast", best("latency", &[&claude, &gpt])).await;
    let other = env.second_gateway().await;
    let ask_other = || async {
        let r = call_app(
            &other,
            CHAT,
            Some(&env.key),
            false,
            Some(chat("fast", "Hi")),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        other.state.in_flight.settled().await;
        r.header("kaeso-model").map(str::to_owned)
    };
    measured(&env, "anthropic", "claude-haiku-4-5", 25, 300, 50.0).await;
    measured(&env, "openai", "gpt-4o", 25, 800, 20.0).await;
    assert_eq!(ask_other().await.as_deref(), Some("claude-haiku-4-5"));

    measured(&env, "anthropic", "claude-haiku-4-5", 200, 2000, 50.0).await;
    for _ in 0..3 {
        assert_eq!(
            ask_other().await.as_deref(),
            Some("claude-haiku-4-5"),
            "within the refresh the other gateway's requests share what it read"
        );
    }
    env.app.clock.advance(measurements::REFRESH);
    assert_eq!(
        ask_other().await.as_deref(),
        Some("gpt-4o"),
        "after it, they read the first gateway's numbers"
    );
}

#[tokio::test]
async fn a_gateway_writes_its_requests_samples_together() {
    let env = env().await;
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let gpt = model_id(&env, "gpt-4o").await;
    let route = best("latency", &[&claude, &gpt]);
    alias(&env, "fast", route.clone()).await;
    for _ in 0..6 {
        let r = call(
            &env,
            CHAT,
            Some(&env.key),
            false,
            Some(chat("claude-haiku-4-5", "Hi")),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    }
    env.app.state.in_flight.settled().await;
    let samples = |t: &Value| t["steps"][0]["branches"][0]["samples"].as_u64();
    let unwritten = trace(&env, &env.app, &route, json!({})).await;
    assert_eq!(samples(&unwritten), None, "{unwritten}");

    written(&env.app).await;
    let shared = trace(&env, &env.app, &route, json!({})).await;
    assert_eq!(samples(&shared), Some(6), "{shared}");
    written(&env.app).await;
    let again = trace(&env, &env.app, &route, json!({})).await;
    assert_eq!(samples(&again), Some(6), "a write sends each sample once");
}

#[tokio::test]
async fn a_trace_ranks_every_best_step_also_those_the_request_does_not_reach() {
    let env = env().await;
    let claude = model_id(&env, "claude-haiku-4-5").await;
    let gpt = model_id(&env, "gpt-4o").await;
    let route = json!({
        "type": "condition", "match": "all",
        "rules": [{ "field": "header", "name": "x-plan", "op": "equals", "value": "paid" }],
        "then": best("cost", &[&gpt, &claude]),
        "else": { "type": "model", "model": gpt },
    });
    let t = trace(&env, &env.app, &route, json!({ "input_tokens": 100 })).await;
    assert!(
        t["steps"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["type"] != "best"),
        "{t}"
    );
    let rankings = t["rankings"].as_array().unwrap();
    assert_eq!(rankings.len(), 1, "{t}");
    assert_eq!(rankings[0]["path"], "route.then");
    assert_eq!(rankings[0]["order"], json!([1, 0]));
    assert!(rankings[0]["branches"][1]["value"].is_u64());

    let keys = env
        .app
        .post(
            &format!("{}/keys", base(&env)),
            json!({ "name": "gpt only", "models": [gpt] }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(keys.status, StatusCode::CREATED, "{:?}", keys.body);
    let as_key = trace(
        &env,
        &env.app,
        &route,
        json!({ "input_tokens": 100, "key": keys.body["id"] }),
    )
    .await;
    let ranked = &as_key["rankings"][0];
    assert_eq!(
        ranked["order"],
        json!([0, 1]),
        "the key may not use Claude: as its requests do, Claude goes last: {as_key}"
    );
    assert_eq!(ranked["branches"][1]["value"], Value::Null);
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
        .map(|_| json!({ "step": best("cost", &[claude.as_str(); 8]) }))
        .collect();
    let r = save(json!({ "type": "best", "by": "cost", "branches": wide })).await;
    assert_eq!(
        r.status,
        StatusCode::BAD_REQUEST,
        "more than 32 steps: {:?}",
        r.body
    );

    let r = save(best("least_busy", &[claude.as_str(); 8])).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert_eq!(r.body["route"]["type"], "best");
    assert_eq!(
        r.body["route"]["fall_back_on"],
        json!(["unavailable", "limited", "unsupported"])
    );
}
