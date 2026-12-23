#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use crate::common;

use std::sync::Arc;

use axum::http::StatusCode;
use common::v1::{Answer, Capture, Env, call, chat};
use kaeso_core::id::RequestId;
use kaeso_server::model_api::hooks::{Outcome, Source};
use serde_json::{Value, json};

const DECIDER: &str = "gpt-6-luna";

async fn env() -> Env {
    with_decider(common::v1::env(Some(Arc::new(Capture::default())), None).await).await
}

async fn logged_env() -> Env {
    let env = common::v1::env(None, None).await;
    env.app
        .state
        .clickhouse
        .as_ref()
        .unwrap()
        .migrate(&env.app.state.pg)
        .await
        .unwrap();
    with_decider(env).await
}

async fn with_decider(env: Env) -> Env {
    let r = env
        .app
        .post(
            &format!("{}/models", base(&env)),
            json!({ "provider": "openai", "model_id": DECIDER }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    env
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

fn model_step(model: &str) -> Value {
    json!({ "type": "model", "model": model })
}

async fn by_difficulty(env: &Env) -> Value {
    json!({
        "type": "classify",
        "model": model_id(env, DECIDER).await,
        "question": "How hard is the request?",
        "branches": [
            { "label": "simple", "description": "Greetings and short factual questions.",
              "step": model_step(&model_id(env, "gpt-4o-mini").await) },
            { "label": "complex", "description": "Code, proofs and plans of several steps.",
              "step": model_step(&model_id(env, "gpt-4o").await) }
        ],
        "else": model_step(&model_id(env, "claude-haiku-4-5").await)
    })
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
    call(
        env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat(model, text)),
    )
    .await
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

fn decisions_sent(env: &Env) -> Vec<Value> {
    env.mock
        .received()
        .iter()
        .filter(|r| r.path == "/v1/decisions")
        .map(|r| r.json())
        .collect()
}

async fn outcome(env: &Env, r: &Answer) -> Outcome {
    env.capture
        .recorded(r.header("kaeso-request-id").unwrap())
        .await
}

#[tokio::test]
async fn a_classify_step_sends_each_request_to_the_branch_of_its_label() {
    let env = env().await;
    alias(&env, "smart", by_difficulty(&env).await).await;

    let simple = ask(&env, "smart", "What is the capital of France?").await;
    assert_eq!(simple.status, StatusCode::OK, "{}", simple.text());
    assert_eq!(simple.header("kaeso-model"), Some("gpt-4o-mini"));
    assert_eq!(
        walked(&simple),
        [
            "\"route\";classify;model=\"openai/gpt-6-luna\";label=\"simple\";p=70",
            "\"route.branches.0.step\";model=\"openai/gpt-4o-mini\";status=200"
        ]
    );

    let complex = ask(
        &env,
        "smart",
        "Prove that there are infinitely many primes. [mock:choose=1]",
    )
    .await;
    assert_eq!(complex.status, StatusCode::OK, "{}", complex.text());
    assert_eq!(complex.header("kaeso-model"), Some("gpt-4o"));
    assert_eq!(
        walked(&complex)[0],
        "\"route\";classify;model=\"openai/gpt-6-luna\";label=\"complex\";p=70"
    );

    let o = outcome(&env, &complex).await;
    assert_eq!(o.classified.len(), 1);
    let c = &o.classified[0];
    assert_eq!(c.path, "route");
    assert_eq!(c.label, "complex");
    assert_eq!(c.basis_points, Some(7_000));
    assert!(!c.cached);
    assert_eq!(c.unclassified, None);
}

#[tokio::test]
async fn the_decision_model_is_asked_one_choice_about_what_the_user_wrote() {
    let env = env().await;
    alias(&env, "smart", by_difficulty(&env).await).await;
    let body = json!({
        "model": "smart",
        "messages": [
            { "role": "system", "content": "You are a careful tutor." },
            { "role": "user", "content": "Hello there." },
            { "role": "assistant", "content": "Hi! What shall we work on?" },
            { "role": "user", "content": "Explain how a B-tree splits a full node." }
        ]
    });
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(body),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let sent = decisions_sent(&env);
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0],
        json!({
            "model": "gpt-6-luna",
            "input": "Explain how a B-tree splits a full node.",
            "questions": [{
                "type": "choice",
                "name": "label",
                "instructions": "How hard is the request?",
                "choices": [
                    { "value": "simple", "description": "Greetings and short factual questions." },
                    { "value": "complex", "description": "Code, proofs and plans of several steps." }
                ]
            }]
        })
    );
}

#[tokio::test]
async fn the_decision_request_is_logged_for_the_request_it_labelled() {
    let env = env().await;
    alias(&env, "smart", by_difficulty(&env).await).await;
    let r = ask(&env, "smart", "Write a haiku about routers.").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let parent = outcome(&env, &r).await;
    let id = RequestId::from_uuid(parent.classified[0].request_id.unwrap());
    let asked = env.capture.recorded(&id.to_string()).await;
    assert_eq!(asked.source, Source::Route);
    assert_eq!(asked.routed_for, Some(parent.request_id));
    assert_eq!(asked.status, 200);
    assert_eq!(asked.model_id.as_deref(), Some(DECIDER));
    assert_eq!(asked.alias, None);
    assert!(
        asked.usage.is_some(),
        "the decision is billed as a request of its own"
    );
    assert!(asked.classified.is_empty());
    assert_eq!(parent.routed_for, None);
}

#[tokio::test]
async fn a_label_an_earlier_request_was_given_is_used_again() {
    let env = env().await;
    alias(&env, "smart", by_difficulty(&env).await).await;
    let first = ask(&env, "smart", "Summarize this paragraph. [mock:choose=1]").await;
    let again = ask(&env, "smart", "Summarize this paragraph. [mock:choose=1]").await;
    assert_eq!(again.status, StatusCode::OK, "{}", again.text());
    assert_eq!(
        decisions_sent(&env).len(),
        1,
        "the second request asks no one"
    );
    assert_eq!(first.header("kaeso-model"), Some("gpt-4o"));
    assert_eq!(again.header("kaeso-model"), Some("gpt-4o"));
    assert_eq!(
        walked(&again)[0],
        "\"route\";classify;model=\"openai/gpt-6-luna\";label=\"complex\";p=70;cached"
    );
    let o = outcome(&env, &again).await;
    assert!(o.classified[0].cached);
    assert_eq!(o.classified[0].request_id, None);
}

#[tokio::test]
async fn a_request_takes_else_when_the_decision_model_gives_no_sure_label() {
    let env = env().await;
    let mut route = by_difficulty(&env).await;
    route["branches"][1]["min_probability"] = json!(80);
    route["timeout_ms"] = json!(300);
    alias(&env, "smart", route).await;
    for (text, why) in [
        ("Is this hard? [mock:choose=1]", "unsure"),
        ("Tell me. [mock:refuse]", "refused"),
        ("Never mind. [mock:fail=gpt-6-luna stall]", "timeout"),
        ("Slow down. [mock:fail=gpt-6-luna slow-down-429]", "limited"),
    ] {
        let r = ask(&env, "smart", text).await;
        assert_eq!(r.status, StatusCode::OK, "{why}: {}", r.text());
        assert_eq!(r.header("kaeso-model"), Some("claude-haiku-4-5"), "{why}");
        let first = &walked(&r)[0];
        assert!(
            first.starts_with("\"route\";classify;model=\"openai/gpt-6-luna\";label=\"else\";")
                && first.ends_with(&format!(";else=\"{why}\"")),
            "{first}"
        );
        assert_eq!(
            walked(&r)[1],
            "\"route.else\";model=\"anthropic/claude-haiku-4-5\";status=200"
        );
        let o = outcome(&env, &r).await;
        assert_eq!(o.classified[0].label, "else");
        assert_eq!(o.classified[0].unclassified.unwrap().as_str(), why);
    }
    let unsure = &env.outcomes().await;
    let timed_out = unsure
        .iter()
        .find(|o| o.source == Source::Route && o.status == 499)
        .expect("the decision request the route stopped waiting for is logged");
    assert_eq!(
        timed_out.error_message.as_deref(),
        Some("The route stopped waiting for the label after its step's timeout.")
    );
}

#[tokio::test]
async fn a_key_that_may_not_use_the_decision_model_takes_else_without_asking() {
    let env = env().await;
    alias(&env, "smart", by_difficulty(&env).await).await;
    let mut models = Vec::new();
    for m in ["gpt-4o-mini", "gpt-4o", "claude-haiku-4-5"] {
        models.push(model_id(&env, m).await);
    }
    let created = env
        .app
        .post(
            &format!("{}/keys", base(&env)),
            json!({ "name": "no decisions", "models": models }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{:?}", created.body);
    let secret = created.body["secret"].as_str().unwrap().to_owned();
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&secret),
        false,
        Some(chat("smart", "Prove it in three steps. [mock:choose=1]")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-model"), Some("claude-haiku-4-5"));
    assert_eq!(
        walked(&r),
        [
            "\"route\";classify;model=\"openai/gpt-6-luna\";label=\"else\";else=\"skipped\"",
            "\"route.else\";model=\"anthropic/claude-haiku-4-5\";status=200"
        ]
    );
    assert!(decisions_sent(&env).is_empty());
}

#[tokio::test]
async fn a_decision_model_that_just_failed_is_held_until_it_recovers() {
    let env = env().await;
    alias(&env, "smart", by_difficulty(&env).await).await;
    let failed = ask(&env, "smart", "Busy? [mock:fail=gpt-6-luna overloaded-503]").await;
    assert_eq!(failed.status, StatusCode::OK, "{}", failed.text());
    assert!(
        walked(&failed)[0].ends_with(";else=\"failed\""),
        "{:?}",
        walked(&failed)
    );
    let held = ask(&env, "smart", "And now?").await;
    assert!(
        walked(&held)[0].ends_with(";else=\"held\""),
        "{:?}",
        walked(&held)
    );
    assert_eq!(decisions_sent(&env).len(), 1);
    env.app.clock.advance(time::Duration::minutes(5));
    let back = ask(&env, "smart", "And now, later?").await;
    assert!(
        walked(&back)[0].contains(";label=\"simple\""),
        "{:?}",
        walked(&back)
    );
}

#[tokio::test]
async fn a_request_without_text_of_the_users_takes_else_without_asking() {
    let env = env().await;
    alias(&env, "smart", by_difficulty(&env).await).await;
    let body = json!({
        "model": "smart",
        "messages": [{ "role": "user", "content": "<system-reminder>Today is Monday.</system-reminder>" }]
    });
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(body),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(
        walked(&r)[0].ends_with(";else=\"no_text\""),
        "{:?}",
        walked(&r)
    );
    assert!(decisions_sent(&env).is_empty());
}

#[tokio::test]
async fn classify_steps_nest_and_follow_conditions() {
    let env = env().await;
    let inner = json!({
        "type": "classify",
        "model": model_id(&env, DECIDER).await,
        "branches": [
            { "label": "short", "description": "A reply of a sentence.",
              "step": model_step(&model_id(&env, "gpt-4o-mini").await) },
            { "label": "long", "description": "A reply of several paragraphs.",
              "step": model_step(&model_id(&env, "gpt-4o").await) }
        ],
        "else": model_step(&model_id(&env, "gpt-4o").await)
    });
    let mut outer = by_difficulty(&env).await;
    outer["branches"][0]["step"] = inner;
    let route = json!({
        "type": "condition", "match": "all",
        "rules": [{ "field": "header", "name": "x-data", "op": "equals", "value": "regulated" }],
        "then": model_step(&model_id(&env, "claude-haiku-4-5").await),
        "else": outer
    });
    alias(&env, "nested", route).await;
    let r = ask(&env, "nested", "What time is it in Tokyo? [mock:choose=0]").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        walked(&r),
        [
            "\"route.else\";classify;model=\"openai/gpt-6-luna\";label=\"simple\";p=70",
            "\"route.else.branches.0.step\";classify;model=\"openai/gpt-6-luna\";label=\"short\";p=70",
            "\"route.else.branches.0.step.branches.0.step\";model=\"openai/gpt-4o-mini\";status=200"
        ]
    );
    assert_eq!(decisions_sent(&env).len(), 2);
    let regulated = call_with(&env, "nested", &[("x-data", "regulated")]).await;
    assert_eq!(regulated.header("kaeso-model"), Some("claude-haiku-4-5"));
    assert_eq!(
        decisions_sent(&env).len(),
        2,
        "a request asks only the steps on its way"
    );
}

async fn call_with(env: &Env, model: &str, headers: &[(&str, &str)]) -> Answer {
    let mut req = axum::http::Request::builder()
        .uri("/v1/chat/completions")
        .method("POST")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {}", env.key));
    for (n, v) in headers {
        req = req.header(*n, *v);
    }
    let req = req
        .body(axum::body::Body::from(
            serde_json::to_vec(&chat(model, "Keep this inside.")).unwrap(),
        ))
        .unwrap();
    let resp = tower::ServiceExt::oneshot(env.app.router.clone(), req)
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

#[tokio::test]
async fn a_token_count_uses_a_label_but_never_asks_for_one() {
    let env = env().await;
    alias(&env, "smart", by_difficulty(&env).await).await;
    let count =
        |text: &str| json!({ "model": "smart", "messages": [{ "role": "user", "content": text }] });
    let text = "Count me. [mock:choose=1]";
    let r = call(
        &env,
        "/v1/messages/count_tokens",
        Some(&env.key),
        true,
        Some(count(text)),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(
        walked(&r)[0].ends_with(";else=\"token_count\""),
        "{:?}",
        walked(&r)
    );
    assert!(decisions_sent(&env).is_empty());
    let asked = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(json!({ "model": "smart", "max_tokens": 64, "messages": [{ "role": "user", "content": text }] })),
    )
    .await;
    assert_eq!(asked.status, StatusCode::OK, "{}", asked.text());
    let again = call(
        &env,
        "/v1/messages/count_tokens",
        Some(&env.key),
        true,
        Some(count(text)),
    )
    .await;
    assert!(
        walked(&again)[0].contains(";label=\"complex\";p=70;cached"),
        "{:?}",
        walked(&again)
    );
}

#[tokio::test]
async fn saving_a_route_checks_its_classify_steps() {
    let env = env().await;
    let save = |route: Value| {
        let env = &env;
        async move {
            env.app
                .post(
                    &format!("{}/aliases", base(env)),
                    json!({ "name": "check", "route": route }),
                    Some(&env.owner.cookie),
                )
                .await
        }
    };
    let mut chat_model = by_difficulty(&env).await;
    chat_model["model"] = json!(model_id(&env, "gpt-4o").await);
    let r = save(chat_model).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.body["error"]["param"], "route.model");
    assert_eq!(
        r.body["error"]["message"],
        "This model answers no decision questions; choose a decision model."
    );
    let after = json!({
        "type": "model",
        "model": model_id(&env, "gpt-4o").await,
        "fallback": by_difficulty(&env).await
    });
    let r = save(after).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.body["error"]["param"], "route.fallback");
    let r = save(by_difficulty(&env).await).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let saved = &r.body["route"];
    assert_eq!(saved["reads"], "last_message");
    assert_eq!(saved["timeout_ms"], 1500);
    assert_eq!(saved["max_input_tokens"], 2000);
    assert_eq!(saved["system"], false);
}

#[tokio::test]
async fn a_trace_takes_the_branch_of_the_label_it_names() {
    let env = env().await;
    let route = by_difficulty(&env).await;
    let trace = |labels: Value| {
        let env = &env;
        let route = route.clone();
        async move {
            env.app
                .post(
                    &format!("{}/aliases/trace", base(env)),
                    json!({ "route": route, "request": { "labels": labels } }),
                    Some(&env.owner.cookie),
                )
                .await
        }
    };
    let r = trace(json!({ "route": "complex" })).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let steps = r.body["steps"].as_array().unwrap();
    assert_eq!(steps[0]["type"], "classify");
    assert_eq!(steps[0]["label"], "complex");
    assert_eq!(steps[0]["catalogue_model_id"], route["model"]);
    assert_eq!(steps[1]["path"], "route.branches.1.step");
    let r = trace(json!({})).await;
    assert_eq!(r.body["steps"][0]["label"], "else");
    assert_eq!(r.body["steps"][1]["path"], "route.else");
    assert_eq!(
        env.mock.received().len(),
        0,
        "a trace asks no decision model"
    );
    let r = trace(json!({ "route": "medium" })).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.body["error"]["param"], "request.labels");
    let r = trace(json!({ "route.else": "simple" })).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.body["error"]["param"], "request.labels");
}

#[tokio::test]
async fn the_request_log_keeps_each_label_filters_by_it_and_links_the_decision_request() {
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    let env = logged_env().await;
    let mut route = by_difficulty(&env).await;
    route["timeout_ms"] = json!(300);
    alias(&env, "smart", route).await;
    let simple = ask(&env, "smart", "What is the capital of France?").await;
    let complex = ask(&env, "smart", "Prove it in three steps. [mock:choose=1]").await;
    let stalled = ask(&env, "smart", "Never mind. [mock:fail=gpt-6-luna stall]").await;
    for r in [&simple, &complex, &stalled] {
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    }
    env.app.state.in_flight.settled().await;
    kaeso_server::services::logs::flush_all(&env.app.state, std::time::Duration::from_secs(10))
        .await;

    let list = |query: &str| {
        let env = &env;
        let query = query.to_owned();
        async move {
            let r = env
                .app
                .get(&format!("{}/logs?{query}", base(env)), &env.owner.cookie)
                .await;
            assert_eq!(r.status, StatusCode::OK, "{query}: {:?}", r.body);
            r.body["data"].as_array().unwrap().clone()
        }
    };
    let ids = |rows: &[Value]| {
        let mut ids: Vec<String> = rows
            .iter()
            .map(|r| r["id"].as_str().unwrap().to_owned())
            .collect();
        ids.sort();
        ids
    };
    let id = |r: &Answer| r.header("kaeso-request-id").unwrap().to_owned();

    assert_eq!(ids(&list("route_label=complex").await), [id(&complex)]);
    assert_eq!(ids(&list("route_label=else").await), [id(&stalled)]);
    let decisions = list("source=route").await;
    assert_eq!(decisions.len(), 3, "{decisions:?}");
    let parents: Vec<&str> = decisions
        .iter()
        .map(|d| d["routed_for"].as_str().unwrap())
        .collect();
    for r in [&simple, &complex, &stalled] {
        assert!(parents.contains(&id(r).as_str()), "{parents:?}");
    }
    assert!(decisions.iter().all(|d| d["route_labels"] == json!([])));

    let entry = env
        .app
        .get(
            &format!("{}/logs/{}", base(&env), id(&complex)),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(entry.status, StatusCode::OK, "{:?}", entry.body);
    let label = &entry.body["route_labels"][0];
    assert_eq!(label["path"], "route");
    assert_eq!(label["label"], "complex");
    assert_eq!(label["model"], "openai/gpt-6-luna");
    assert_eq!(label["probability"], 70.0);
    assert_eq!(label["cached"], false);
    let asked: Vec<&str> = decisions
        .iter()
        .map(|d| d["id"].as_str().unwrap())
        .collect();
    assert!(
        asked.contains(&label["request_id"].as_str().unwrap()),
        "{asked:?}"
    );
    assert_eq!(entry.body["routed_for"], Value::Null);
    let timed_out = env
        .app
        .get(
            &format!("{}/logs/{}", base(&env), id(&stalled)),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(timed_out.body["route_labels"][0]["label"], "else");
    assert_eq!(timed_out.body["route_labels"][0]["unclassified"], "timeout");

    let refused = env
        .app
        .get(
            &format!("{}/logs?route_label=Not%20a%20label", base(&env)),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(
        refused.status,
        StatusCode::BAD_REQUEST,
        "{:?}",
        refused.body
    );
    assert_eq!(refused.body["error"]["param"], "route_label");

    let req = Request::builder()
        .uri(format!(
            "/platform/v1{}/logs/export?format=csv&route_label=complex",
            base(&env)
        ))
        .header(
            "cookie",
            format!("__Host-kaeso_session={}", env.owner.cookie),
        )
        .body(Body::empty())
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    let text = std::str::from_utf8(&body).unwrap();
    assert_eq!(text.lines().count(), 2, "{text}");
    assert!(text.contains(",\"route=complex\","), "{text}");
}

#[tokio::test]
async fn log_content_off_also_keeps_the_decision_request_out_of_the_log() {
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;
    let env = env().await;
    alias(&env, "smart", by_difficulty(&env).await).await;
    let req = Request::builder()
        .uri("/v1/chat/completions")
        .method("POST")
        .header("authorization", format!("Bearer {}", env.key))
        .header("content-type", "application/json")
        .header("kaeso-log-content", "off")
        .body(Body::from(
            serde_json::to_vec(&chat("smart", "My card is 4111 1111 1111 1111")).unwrap(),
        ))
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let id = resp
        .headers()
        .get("kaeso-request-id")
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let parent = env.capture.recorded(&id).await;
    assert!(parent.request_body.is_none());
    let decision = RequestId::from_uuid(parent.classified[0].request_id.unwrap());
    let asked = env.capture.recorded(&decision.to_string()).await;
    let kept = asked
        .request_body
        .as_ref()
        .map(|b| String::from_utf8_lossy(b).into_owned());
    assert!(
        kept.is_none(),
        "the decision request kept the text the app asked Kaeso not to log: {kept:?}"
    );
}

#[tokio::test]
async fn the_decision_requests_log_entry_masks_what_the_labelled_requests_does() {
    let env = logged_env().await;
    alias(&env, "smart", by_difficulty(&env).await).await;
    crate::masking::rules(
        &env,
        json!({ "detectors": { "email": "flag" }, "mask_log": true }),
    )
    .await;
    let r = ask(&env, "smart", "Write to ada@example.com about routers.").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(
        decisions_sent(&env)[0]
            .to_string()
            .contains("ada@example.com")
    );
    env.app.state.in_flight.settled().await;
    kaeso_server::services::logs::flush_all(&env.app.state, std::time::Duration::from_secs(10))
        .await;
    let list = env
        .app
        .get(
            &format!("{}/logs?source=route", base(&env)),
            &env.owner.cookie,
        )
        .await;
    let id = list.body["data"][0]["id"].as_str().unwrap();
    let decision = env
        .app
        .get(&format!("{}/logs/{id}", base(&env)), &env.owner.cookie)
        .await;
    let logged = decision.body["content"].to_string();
    assert!(logged.contains("Write to [EMAIL_1] about"), "{logged}");
    assert!(!logged.contains("ada@example.com"), "{logged}");
}
