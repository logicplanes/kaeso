//! A request may name models beside its own `model`: fallbacks, or the model of a tool the
//! provider runs. Each is held to the key's, member's and project's model access as `model` is.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::sync::Arc;

use crate::common;

use axum::http::StatusCode;
use common::v1::{Answer, Capture, Env, call, chat, messages};
use rust_decimal::Decimal;
use serde_json::{Value, json};

const OPENROUTER: &str = "openai/gpt-4o-mini";
const FREE: &str = "nvidia/nemotron-3.5-lightning:free";

fn base(env: &Env) -> String {
    format!("/orgs/{}/projects/{}", env.owner.org_id, env.project)
}

async fn post(env: &Env, path: &str, body: Value) -> Value {
    let r = env.app.post(path, body, Some(&env.owner.cookie)).await;
    assert_eq!(r.status, StatusCode::CREATED, "{path}: {:?}", r.body);
    r.body
}

async fn add(env: &Env, provider: &str, model: &str) -> String {
    add_with(env, provider, model, json!({})).await
}

async fn add_with(env: &Env, provider: &str, model: &str, overrides: Value) -> String {
    let added = post(
        env,
        &format!("{}/models", base(env)),
        json!({ "provider": provider, "model_id": model, "overrides": overrides }),
    )
    .await;
    added["id"].as_str().unwrap().to_owned()
}

async fn id_of(env: &Env, model: &str) -> String {
    let r = env
        .app
        .get(&format!("{}/models", base(env)), &env.owner.cookie)
        .await;
    r.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["model_id"] == model)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn key_for(env: &Env, models: &[&str]) -> String {
    let key = post(
        env,
        &format!("{}/keys", base(env)),
        json!({ "name": "narrow", "models": models }),
    )
    .await;
    key["secret"].as_str().unwrap().to_owned()
}

async fn env() -> Env {
    common::v1::env(Some(Arc::new(Capture::default())), None).await
}

// The project also has `provider`, with the models `own` and `other`; the key may call `own` only.
async fn env_with(provider: &str, own: &str, other: &str) -> (Env, String) {
    env_sending(provider, own, other, json!({})).await
}

async fn env_sending(provider: &str, own: &str, other: &str, overrides: Value) -> (Env, String) {
    let env = env().await;
    post(
        &env,
        &format!("/orgs/{}/credentials", env.owner.org_id),
        json!({ "provider": provider, "name": provider, "secret": "sk-test-further-models-0001" }),
    )
    .await;
    let own = add_with(&env, provider, own, overrides).await;
    add(&env, provider, other).await;
    let narrow = key_for(&env, &[&own]).await;
    (env, narrow)
}

fn with(mut body: Value, more: &Value) -> Value {
    body.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    body
}

fn responses(model: &str) -> Value {
    json!({ "model": model, "input": "Hi" })
}

fn refusal(model: &str, field: &str) -> String {
    format!(
        "You can't use `{model}` in `{field}`; an admin can add it to the project or your models."
    )
}

// Anthropic's errors have no `param`, so the message names the field.
fn refused(r: &Answer, anthropic: bool, model: &str, field: &str) {
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{field}: {}", r.text());
    let error = &r.json()["error"];
    assert_eq!(error["message"], refusal(model, field));
    if !anthropic {
        assert_eq!(error["param"], field);
    }
}

// Each of `named` is refused to the narrow key before anything is sent, and goes out as it came
// for a key that may use both models.
async fn held_to_the_key(
    (env, narrow): &(Env, String),
    (path, anthropic): (&str, bool),
    body: &Value,
    other: &str,
    named: &[(Value, &str)],
) {
    for (more, field) in named {
        env.mock.clear();
        let sent = with(body.clone(), more);
        let r = call(env, path, Some(narrow), anthropic, Some(sent.clone())).await;
        refused(&r, anthropic, other, field);
        assert!(env.mock.received().is_empty(), "{field}: it went out");

        let r = call(env, path, Some(&env.key), anthropic, Some(sent)).await;
        assert_eq!(r.status, StatusCode::OK, "{field}: {}", r.text());
        let out = env.mock.last().unwrap().json();
        for (name, value) in more.as_object().unwrap() {
            assert_eq!(&out[name], value, "{field} goes out as it came");
        }
    }
}

#[tokio::test]
async fn chat_completions_fallbacks_and_plugins_are_held_to_the_keys_models() {
    let env = env_with("openrouter", OPENROUTER, FREE).await;
    held_to_the_key(
        &env,
        ("/v1/chat/completions", false),
        &chat(&format!("openrouter/{OPENROUTER}"), "Hi"),
        FREE,
        &[
            (json!({ "models": [OPENROUTER, FREE] }), "models"),
            (
                json!({ "plugins": [{ "id": "fusion", "model": FREE }] }),
                "plugins.model",
            ),
            (
                json!({ "plugins": [{ "id": "fusion", "analysis_models": [FREE] }] }),
                "plugins.analysis_models",
            ),
            (
                json!({ "plugins": [{ "id": "auto-router", "allowed_models": [FREE] }] }),
                "plugins.allowed_models",
            ),
            (
                json!({ "extra_body": { "models": [FREE] } }),
                "extra_body.models",
            ),
        ],
    )
    .await;
}

#[tokio::test]
async fn a_gateways_provider_options_are_held_to_the_keys_models_in_every_format() {
    let own = "openai/gpt-4o-mini";
    let other = "nvidia/nemotron-3.5-lightning-free";
    let env = env_with("vercel", own, other).await;
    let named = [(
        json!({ "providerOptions": { "gateway": { "models": [other] } } }),
        "providerOptions.gateway.models",
    )];
    let model = format!("vercel/{own}");
    for (path, anthropic, body) in [
        ("/v1/chat/completions", false, chat(&model, "Hi")),
        ("/v1/messages", true, messages(&model, "Hi")),
    ] {
        held_to_the_key(&env, (path, anthropic), &body, other, &named).await;
    }
    let as_responses = json!({ "egress_dialect": "openai_responses" });
    let env = env_sending("vercel", own, other, as_responses).await;
    held_to_the_key(
        &env,
        ("/v1/responses", false),
        &responses(&model),
        other,
        &named,
    )
    .await;
}

#[tokio::test]
async fn deepinfras_and_groqs_model_lists_are_held_to_the_keys_models() {
    let (own, other) = ("openai/gpt-oss-120b", "openai/gpt-oss-20b");
    let env = env_with("deepinfra", own, other).await;
    held_to_the_key(
        &env,
        ("/v1/chat/completions", false),
        &chat(&format!("deepinfra/{own}"), "Hi"),
        other,
        &[(json!({ "models": [other] }), "models")],
    )
    .await;
    let env = env_with("groq", own, other).await;
    held_to_the_key(
        &env,
        ("/v1/chat/completions", false),
        &chat(&format!("groq/{own}"), "Hi"),
        other,
        &[(
            json!({ "compound_custom": { "models": { "answering_model": other } } }),
            "compound_custom.models.answering_model",
        )],
    )
    .await;
}

#[tokio::test]
async fn claudes_fallbacks_and_advisor_are_held_to_the_keys_models() {
    let env = env().await;
    add(&env, "anthropic", "claude-opus-4-7").await;
    let own = id_of(&env, "claude-haiku-4-5").await;
    let narrow = key_for(&env, &[&own]).await;
    let other = "claude-opus-4-7";
    held_to_the_key(
        &(env, narrow),
        ("/v1/messages", true),
        &messages("claude-haiku-4-5", "Hi"),
        other,
        &[
            (
                json!({ "fallbacks": [{ "model": other }] }),
                "fallbacks.model",
            ),
            (
                json!({ "tools": [{ "type": "advisor_20260301", "name": "advisor", "model": other }] }),
                "tools.0.model",
            ),
        ],
    )
    .await;
}

#[tokio::test]
async fn the_model_of_a_responses_tool_is_held_to_the_keys_models() {
    let env = env().await;
    let other = "gpt-image-1-mini";
    add(&env, "openai", other).await;
    let own = id_of(&env, "gpt-4o").await;
    let narrow = key_for(&env, &[&own]).await;
    let tool = json!({ "type": "image_generation", "model": other });
    held_to_the_key(
        &(env, narrow),
        ("/v1/responses", false),
        &responses("gpt-4o"),
        other,
        &[
            (json!({ "tools": [tool] }), "tools.0.model"),
            (
                json!({ "input": [
                    { "type": "additional_tools", "role": "developer", "tools": [tool] },
                    { "type": "message", "role": "user", "content": "Hi" },
                ] }),
                "input.tools.model",
            ),
        ],
    )
    .await;
}

#[tokio::test]
async fn a_stream_and_embeddings_are_held_to_the_keys_models() {
    let (env, narrow) = env_with("openrouter", OPENROUTER, FREE).await;
    env.mock.clear();
    let mut body = chat(&format!("openrouter/{OPENROUTER}"), "Hi");
    body["models"] = json!([FREE]);
    body["stream"] = json!(true);
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&narrow),
        false,
        Some(body),
    )
    .await;
    refused(&r, false, FREE, "models");

    let env = common::v1::env(None, None).await;
    add(&env, "openai", "text-embedding-3-large").await;
    let own = id_of(&env, "text-embedding-3-small").await;
    let narrow = key_for(&env, &[&own]).await;
    let body = json!({
        "model": "text-embedding-3-small",
        "input": "Hi",
        "providerOptions": { "gateway": { "models": ["text-embedding-3-large"] } },
    });
    let r = call(&env, "/v1/embeddings", Some(&narrow), false, Some(body)).await;
    refused(
        &r,
        false,
        "text-embedding-3-large",
        "providerOptions.gateway.models",
    );
    assert!(env.mock.received().is_empty());
}

#[tokio::test]
async fn a_model_outside_the_project_is_refused_to_every_key_and_an_unknown_one_to_a_limited_one() {
    let (env, narrow) = env_with("openrouter", OPENROUTER, FREE).await;
    let ask = |other: &str| {
        let mut body = chat(&format!("openrouter/{OPENROUTER}"), "Hi");
        body["models"] = json!([other]);
        body
    };
    let path = "/v1/chat/completions";
    env.mock.clear();
    let listed = "anthropic/claude-haiku-4.5";
    let r = call(&env, path, Some(&env.key), false, Some(ask(listed))).await;
    refused(&r, false, listed, "models");
    let unknown = "some/model-nobody-lists";
    let r = call(&env, path, Some(&narrow), false, Some(ask(unknown))).await;
    refused(&r, false, unknown, "models");
    assert!(env.mock.received().is_empty());

    let r = call(&env, path, Some(&env.key), false, Some(ask(unknown))).await;
    assert_eq!(r.status, StatusCode::OK, "passes as before: {}", r.text());
    post(
        &env,
        &format!("{}/limits", base(&env)),
        json!({ "level": "project", "kind": "spend_budget", "period": "month", "amount": 100 }),
    )
    .await;
    env.mock.clear();
    let r = call(&env, path, Some(&env.key), false, Some(ask(unknown))).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.text());
    assert_eq!(r.json()["error"]["param"], "models");
    assert!(env.mock.received().is_empty());
}

#[tokio::test]
async fn a_limit_on_a_further_model_counts_the_request() {
    let (env, _) = env_with("openrouter", OPENROUTER, FREE).await;
    let free = id_of(&env, FREE).await;
    post(
        &env,
        &format!("{}/limits", base(&env)),
        json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": 1, "models": [free] }),
    )
    .await;
    let path = "/v1/chat/completions";
    let own = chat(&format!("openrouter/{OPENROUTER}"), "Hi");
    let named = with(own.clone(), &json!({ "models": [FREE] }));
    let r = call(&env, path, Some(&env.key), false, Some(named.clone())).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let r = call(&env, path, Some(&env.key), false, Some(named)).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    let r = call(&env, path, Some(&env.key), false, Some(own)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
}

#[tokio::test]
async fn a_request_holds_the_most_expensive_of_its_models_and_costs_the_one_that_answered() {
    let (env, _) = env_with("openrouter", FREE, "openai/gpt-4o").await;
    let dear = id_of(&env, "openai/gpt-4o").await;
    let path = "/v1/chat/completions";
    let body = |model: &str, other: &str| {
        let mut body = chat(
            &format!("openrouter/{model}"),
            "Is 91 prime? [mock:fixture=providers/openrouter/recorded-free-reasoning]",
        );
        body["models"] = json!([other]);
        body["max_tokens"] = json!(100_000);
        body
    };
    // The reply names the free model, though the request asked for the other one.
    let r = call(
        &env,
        path,
        Some(&env.key),
        false,
        Some(body("openai/gpt-4o", FREE)),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let o = env
        .capture
        .recorded(r.header("kaeso-request-id").unwrap())
        .await;
    assert_eq!(o.model_id.as_deref(), Some(FREE));
    assert_eq!(o.prices.unwrap().output_price, Some(Decimal::ZERO));

    // 100,000 tokens of gpt-4o's output cost a dollar, which the free model's request must fit too.
    post(
        &env,
        &format!("{}/limits", base(&env)),
        json!({ "level": "project", "kind": "spend_budget", "period": "month", "amount": "0.5", "models": [dear] }),
    )
    .await;
    env.mock.clear();
    let r = call(
        &env,
        path,
        Some(&env.key),
        false,
        Some(body(FREE, "openai/gpt-4o")),
    )
    .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert!(env.mock.received().is_empty());
}

#[tokio::test]
async fn the_playground_is_held_to_the_projects_models() {
    let env = common::v1::env(None, None).await;
    let r = env
        .app
        .post(
            &format!("{}/playground/responses", base(&env)),
            json!({
                "model": "gpt-4o",
                "input": "Draw a cat.",
                "stream": true,
                "tools": [{ "type": "image_generation", "model": "gpt-image-1-mini" }],
            }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "tools.0.model");
    assert_eq!(
        r.body["error"]["message"],
        refusal("gpt-image-1-mini", "tools.0.model")
    );
    assert!(env.mock.received().is_empty());
}

#[tokio::test]
async fn a_set_the_provider_chooses_is_refused_to_a_limited_key_and_passes_without_a_list() {
    let (env, _) = env_with("openrouter", OPENROUTER, FREE).await;
    add(&env, "anthropic", "claude-opus-4-8").await;
    let claude = id_of(&env, "claude-haiku-4-5").await;
    let router = id_of(&env, OPENROUTER).await;
    let narrow = key_for(&env, &[&claude, &router]).await;
    for (path, anthropic, body, field) in [
        (
            "/v1/messages",
            true,
            with(
                messages("claude-haiku-4-5", "Hi"),
                &json!({ "fallbacks": "default" }),
            ),
            "fallbacks",
        ),
        (
            "/v1/chat/completions",
            false,
            with(
                chat(&format!("openrouter/{OPENROUTER}"), "Hi"),
                &json!({ "preset": "@preset/mine" }),
            ),
            "preset",
        ),
    ] {
        env.mock.clear();
        let r = call(&env, path, Some(&narrow), anthropic, Some(body.clone())).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{field}: {}", r.text());
        assert_eq!(
            r.json()["error"]["message"],
            format!(
                "Kaeso can't tell which models `{field}` names, and you may use only some; name them one by one."
            )
        );
        assert!(env.mock.received().is_empty(), "{field}: it went out");
        let r = call(&env, path, Some(&env.key), anthropic, Some(body)).await;
        assert_eq!(r.status, StatusCode::OK, "{field}: {}", r.text());
    }
}

#[tokio::test]
async fn a_route_goes_on_to_the_step_whose_provider_has_the_named_model() {
    let (own, other) = ("openai/gpt-oss-120b", "openai/gpt-oss-20b");
    let (env, _) = env_with("deepinfra", own, other).await;
    post(
        &env,
        &format!("/orgs/{}/credentials", env.owner.org_id),
        json!({ "provider": "openrouter", "name": "openrouter", "secret": "sk-test-further-models-0002" }),
    )
    .await;
    let second = id_of(&env, own).await;
    let first = add(&env, "openrouter", OPENROUTER).await;
    post(
        &env,
        &format!("{}/aliases", base(&env)),
        json!({ "name": "either", "route": {
            "type": "model", "model": first, "fallback": { "type": "model", "model": second },
        } }),
    )
    .await;
    env.mock.clear();
    let body = with(chat("either", "Hi"), &json!({ "models": [other] }));
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(body),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-provider"), Some("deepinfra"));
    assert_eq!(env.mock.received().len(), 1, "the first step sent nothing");
}

// Prices are in dollars a million tokens; Anthropic bills the attempt that declined at its own.
#[tokio::test]
async fn a_claude_fallback_counts_as_the_model_that_answered_and_costs_every_attempt() {
    let env = env().await;
    add(&env, "anthropic", "claude-fable-5").await;
    add(&env, "anthropic", "claude-opus-4-8").await;
    let prices = |model: &str| {
        let loaded = env.app.state.kpmr.current();
        let pricing = loaded
            .snapshot
            .model("anthropic", model)
            .and_then(|m| m.pricing.clone())
            .unwrap();
        (pricing.input.unwrap(), pricing.output.unwrap())
    };
    let cost = |(input, output): (Decimal, Decimal), used: (u32, u32)| {
        (input * Decimal::from(used.0) + output * Decimal::from(used.1)) / Decimal::from(1_000_000)
    };
    let answered = cost(prices("claude-opus-4-8"), (412, 264));
    for (stream, fixture, declined) in [
        (false, "server-side-fallback", (535, 0)),
        (true, "server-side-fallback-mid-stream", (535, 3)),
    ] {
        let body = with(
            messages("claude-fable-5", &format!("Hi [mock:fixture={fixture}]")),
            &json!({ "fallbacks": [{ "model": "claude-opus-4-8" }], "stream": stream }),
        );
        let r = call(&env, "/v1/messages", Some(&env.key), true, Some(body)).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        let o = env
            .capture
            .recorded(r.header("kaeso-request-id").unwrap())
            .await;
        assert_eq!(o.model_id.as_deref(), Some("claude-opus-4-8"), "{fixture}");
        assert_eq!(o.chosen_model.as_deref(), Some("claude-opus-4-8"));
        assert_eq!(o.requested_model.as_deref(), Some("claude-fable-5"));
        let (_, billed) = kaeso_server::services::usage::costed(&o);
        assert_eq!(
            billed.normalize(),
            (answered + cost(prices("claude-fable-5"), declined)).normalize(),
            "{fixture}"
        );
    }
}

#[tokio::test]
async fn a_budget_holds_what_each_of_claudes_attempts_may_cost() {
    let env = env().await;
    add(&env, "anthropic", "claude-opus-4-8").await;
    post(
        &env,
        &format!("{}/limits", base(&env)),
        json!({ "level": "project", "kind": "spend_budget", "period": "month", "amount": "0.5" }),
    )
    .await;
    let ask = |entry: Value| {
        let mut body = messages("claude-haiku-4-5", "Hi");
        body["max_tokens"] = json!(1);
        body["fallbacks"] = json!([entry]);
        body
    };
    let small = ask(json!({ "model": "claude-opus-4-8" }));
    let r = call(&env, "/v1/messages", Some(&env.key), true, Some(small)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    env.mock.clear();
    let large = ask(json!({ "model": "claude-opus-4-8", "max_tokens": 64_000 }));
    let r = call(&env, "/v1/messages", Some(&env.key), true, Some(large)).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert!(env.mock.received().is_empty());
}

#[tokio::test]
async fn what_the_other_models_held_is_free_once_the_reply_is_there() {
    let (env, _) = env_with("openrouter", FREE, "openai/gpt-4o").await;
    let dear = id_of(&env, "openai/gpt-4o").await;
    post(
        &env,
        &format!("{}/limits", base(&env)),
        json!({ "level": "project", "kind": "spend_budget", "period": "month", "amount": "1.5", "models": [dear] }),
    )
    .await;
    // Each request holds a dollar of the budget and is answered by the free model.
    let mut body = chat(
        &format!("openrouter/{FREE}"),
        "Hi [mock:fixture=providers/openrouter/recorded-free-reasoning]",
    );
    body["models"] = json!(["openai/gpt-4o"]);
    body["max_tokens"] = json!(100_000);
    for n in 0..4 {
        let r = call(
            &env,
            "/v1/chat/completions",
            Some(&env.key),
            false,
            Some(body.clone()),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "request {n}: {}", r.text());
    }
}

#[tokio::test]
async fn a_gateway_that_names_the_answering_model_in_a_header_says_the_same_as_a_reply() {
    let (own, other) = ("openai/gpt-6-sol", "openai/gpt-6-luna");
    let (env, _) = env_with("orcarouter", own, other).await;
    let body = with(
        chat(
            &format!("orcarouter/{own}"),
            &format!("Hi [mock:instead={other}]"),
        ),
        &json!({ "models": [other] }),
    );
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(body),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let o = env
        .capture
        .recorded(r.header("kaeso-request-id").unwrap())
        .await;
    assert_eq!(o.model_id.as_deref(), Some(other));
    assert_eq!(o.chosen_model.as_deref(), Some(other));
}
