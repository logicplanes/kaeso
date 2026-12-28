#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::sync::Arc;

use axum::http::StatusCode;
use common::v1::{Answer, Capture, Env, call, chat, messages};
use rust_decimal::Decimal;
use serde_json::{Value, json};

const SECRET: &str = "sk-orca-test-orcarouter-credential-0001";
const CLAUDE: &str = "anthropic/claude-sonnet-5.6";
const FREE: &str = "deepseek/deepseek-v4.1-flash-1214-free";
const ROUTER: &str = "orcarouter/auto";
// The cost in the fixtures from OrcaRouter's documentation, for 1,100 prompt and 420 completion
// tokens.
const CHARGED: &str = "0.00846";
const LOOPBACK: (&str, &str) = (
    "KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS",
    "127.0.0.0/8,::1/128",
);

async fn post(env: &Env, path: &str, body: Value) -> Value {
    let r = env
        .app
        .post(
            &format!("/orgs/{}/{path}", env.owner.org_id),
            body,
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{path}: {:?}", r.body);
    r.body
}

async fn env() -> Env {
    let env = common::v1::env(Some(Arc::new(Capture::default())), Some(&[LOOPBACK])).await;
    post(
        &env,
        "credentials",
        json!({ "provider": "orcarouter", "name": "orcarouter", "secret": SECRET }),
    )
    .await;
    for model in [CLAUDE, FREE, ROUTER] {
        post(
            &env,
            &format!("projects/{}/models", env.project),
            json!({ "provider": "orcarouter", "model_id": model }),
        )
        .await;
    }
    env
}

fn named(model: &str) -> String {
    format!("orcarouter/{model}")
}

fn asking(fixture: &str) -> String {
    format!("What is the capital of France? [mock:fixture=providers/orcarouter/{fixture}]")
}

async fn ask(env: &Env, path: &str, body: Value) -> Answer {
    call(
        env,
        path,
        Some(&env.key),
        path == "/v1/messages",
        Some(body),
    )
    .await
}

async fn answered(env: &Env, path: &str, body: Value) -> Answer {
    let r = ask(env, path, body).await;
    assert_eq!(r.status, StatusCode::OK, "{path}: {}", r.text());
    assert_eq!(r.header("kaeso-provider"), Some("orcarouter"));
    r
}

fn usd(s: &str) -> Decimal {
    s.parse().unwrap()
}

// What the request log, budgets and usage totals record for the last request.
async fn recorded(env: &Env) -> (Decimal, bool) {
    let o = env.outcomes().await.pop().unwrap();
    (
        kaeso_server::services::usage::costed(&o).1.normalize(),
        kaeso_server::services::usage::cost_known(&o),
    )
}

fn price(env: &Env, model: &str, tokens: (u32, u32)) -> Decimal {
    let loaded = env.app.state.kpmr.current();
    let listed = loaded.snapshot.model("orcarouter", model).unwrap();
    let pricing = listed.pricing.as_ref().unwrap();
    let per_million = Decimal::from(1_000_000);
    let part = |n: u32, p: Option<Decimal>| Decimal::from(n) * p.unwrap() / per_million;
    (part(tokens.0, pricing.input) + part(tokens.1, pricing.output)).normalize()
}

fn streamed(mut body: Value) -> Value {
    body["stream"] = json!(true);
    body
}

#[tokio::test]
async fn each_model_is_called_in_its_own_format_with_the_bearer_key_and_asked_for_its_cost() {
    let env = env().await;
    let hi = "Hi";
    for (path, body, reached) in [
        (
            "/v1/chat/completions",
            chat(&named(FREE), hi),
            "/v1/chat/completions",
        ),
        (
            "/v1/messages",
            messages(&named(FREE), hi),
            "/v1/chat/completions",
        ),
        (
            "/v1/responses",
            json!({ "model": named(FREE), "input": hi }),
            "/v1/chat/completions",
        ),
        ("/v1/messages", messages(&named(CLAUDE), hi), "/v1/messages"),
        (
            "/v1/chat/completions",
            chat(&named(CLAUDE), hi),
            "/v1/messages",
        ),
        ("/v1/messages", messages(&named(ROUTER), hi), "/v1/messages"),
        (
            "/v1/chat/completions",
            chat(&named(ROUTER), hi),
            "/v1/chat/completions",
        ),
    ] {
        let what = format!("{} at {path}", body["model"]);
        answered(&env, path, body).await;
        let sent = env.mock.last().unwrap();
        assert_eq!(sent.path, reached, "{what}");
        assert_eq!(
            sent.header("authorization"),
            Some(format!("Bearer {SECRET}").as_str()),
            "{what}"
        );
        assert_eq!(sent.header("x-api-key"), None, "{what}");
        assert_eq!(
            sent.header("x-orcarouter-include-cost"),
            Some("true"),
            "{what}"
        );
    }
}

#[tokio::test]
async fn a_request_costs_what_orcarouter_says_it_charged_and_only_kaesos_cost_reaches_the_app() {
    let env = env().await;
    let claude = named(CLAUDE);
    let free = named(FREE);
    let mut chat_stream = streamed(chat(&free, &asking("doc-cost-usd-stream")));
    chat_stream["stream_options"] = json!({ "include_usage": true });
    for (path, body) in [
        ("/v1/chat/completions", chat(&free, &asking("doc-cost-usd"))),
        ("/v1/chat/completions", chat_stream),
        ("/v1/messages", messages(&claude, &asking("doc-cost-usd"))),
        (
            "/v1/messages",
            streamed(messages(&claude, &asking("doc-cost-usd-stream"))),
        ),
    ] {
        let r = answered(&env, path, body).await;
        assert_eq!(recorded(&env).await, (usd(CHARGED), true), "{path}");
        assert!(
            r.text().contains("\"cost\":0.00846"),
            "{path}: {}",
            r.text()
        );
        assert!(!r.text().contains("cost_usd"), "{path}: {}", r.text());
    }

    answered(
        &env,
        "/v1/chat/completions",
        chat(&free, &asking("recorded-free-basic")),
    )
    .await;
    assert_eq!(
        recorded(&env).await,
        (Decimal::ZERO, true),
        "a free model costs a known $0"
    );
}

#[tokio::test]
async fn a_key_that_may_not_see_costs_doesnt_get_orcarouters_either() {
    let env = env().await;
    let base = format!("projects/{}/service-accounts", env.project);
    let account = post(
        &env,
        &base,
        json!({ "name": "no-costs", "role": "developer", "rights_removed": ["costs.view"] }),
    )
    .await;
    let key = post(
        &env,
        &format!("{base}/{}/keys", account["id"].as_str().unwrap()),
        json!({ "name": "no-costs" }),
    )
    .await;
    let key = key["secret"].as_str().unwrap();
    for (path, body) in [
        (
            "/v1/chat/completions",
            chat(&named(FREE), &asking("doc-cost-usd")),
        ),
        (
            "/v1/messages",
            streamed(messages(&named(CLAUDE), &asking("doc-cost-usd-stream"))),
        ),
    ] {
        let r = call(&env, path, Some(key), path == "/v1/messages", Some(body)).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        assert!(!r.text().contains("0.00846"), "{path}: {}", r.text());
        assert_eq!(r.header("kaeso-cost"), None, "{path}");
    }
}

#[tokio::test]
async fn the_log_keeps_the_router_that_was_asked_beside_the_model_it_chose() {
    let env = env().await;
    let priced = "openai/gpt-6-luna";
    let ask = |chosen: &str| {
        chat(
            &named(ROUTER),
            &format!(
                "Hi [mock:chosen={chosen}] [mock:fixture=providers/orcarouter/recorded-free-basic]"
            ),
        )
    };
    answered(&env, "/v1/chat/completions", ask(priced)).await;
    let o = env.outcomes().await.pop().unwrap();
    assert_eq!(o.model_id.as_deref(), Some(ROUTER));
    assert_eq!(o.chosen_model.as_deref(), Some(priced));
    assert_eq!(
        recorded(&env).await,
        (price(&env, priced, (19, 28)), true),
        "without a stated cost, the chosen model's price"
    );

    answered(&env, "/v1/chat/completions", ask("somebody/unlisted-model")).await;
    let o = env.outcomes().await.pop().unwrap();
    assert_eq!(o.chosen_model.as_deref(), Some("somebody/unlisted-model"));
    assert!(
        !recorded(&env).await.1,
        "a model without a known price leaves the cost unknown, not $0"
    );

    answered(
        &env,
        "/v1/chat/completions",
        chat(
            &named(ROUTER),
            &format!("{} [mock:chosen={priced}]", asking("doc-cost-usd")),
        ),
    )
    .await;
    assert_eq!(
        recorded(&env).await,
        (usd(CHARGED), true),
        "a stated cost comes before the chosen model's price"
    );
}

#[tokio::test]
async fn with_the_accounts_own_provider_key_the_fee_isnt_taken_for_the_cost() {
    let env = env().await;
    let text = format!("{} [mock:own-key]", asking("doc-cost-usd"));
    let r = answered(&env, "/v1/messages", messages(&named(CLAUDE), &text)).await;
    let listed = price(&env, CLAUDE, (1100, 420));
    assert_ne!(listed, usd(CHARGED));
    assert_eq!(recorded(&env).await, (listed, true));
    assert_eq!(
        r.json()["usage"]["cost"].to_string(),
        listed.to_string(),
        "{}",
        r.text()
    );
}

async fn alias(env: &Env, name: &str, models: [&str; 2]) {
    let path = format!(
        "/orgs/{}/projects/{}/models?limit=100",
        env.owner.org_id, env.project
    );
    let listed = env.app.get(&path, &env.owner.cookie).await;
    let [first, second] = models.map(|model| {
        listed.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["provider"] == "orcarouter" && m["model_id"] == model)
            .unwrap()["id"]
            .clone()
    });
    post(
        env,
        &format!("projects/{}/aliases", env.project),
        json!({ "name": name, "route": {
            "type": "model", "model": first, "fallback": { "type": "model", "model": second },
        } }),
    )
    .await;
}

#[tokio::test]
async fn a_route_goes_on_when_orcarouter_withholds_a_model_it_lists() {
    for fixture in ["doc-no-channel-in-region", "recorded-unknown-model"] {
        let env = env().await;
        alias(&env, "sturdy", [FREE, CLAUDE]).await;
        let failing = format!("Hi [mock:fail={FREE} providers/orcarouter/{fixture}]");
        for (text, tried) in [(failing.as_str(), 2), ("Hi again", 1)] {
            let before = env.mock.received().len();
            let r = answered(&env, "/v1/chat/completions", chat("sturdy", text)).await;
            assert_eq!(r.header("kaeso-model"), Some(CLAUDE), "{fixture}: {text}");
            let sent = env.mock.received()[before..]
                .iter()
                .filter(|s| s.method == "POST")
                .count();
            assert_eq!(sent, tried, "{fixture}: the model waits after its refusal");
        }
    }
}

#[tokio::test]
async fn something_missing_that_the_request_names_refuses_it_and_holds_no_model() {
    let env = env().await;
    alias(&env, "sturdy", [CLAUDE, FREE]).await;
    let text = format!("Hi [mock:fail={CLAUDE} not-found-file]");
    let r = ask(&env, "/v1/messages", messages("sturdy", &text)).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.text());
    let r = answered(&env, "/v1/messages", messages("sturdy", "Hi again")).await;
    assert_eq!(
        r.header("kaeso-model"),
        Some(CLAUDE),
        "the next request still reaches the model"
    );
}

#[tokio::test]
async fn a_model_of_the_apps_own_list_costs_its_price_and_not_the_asked_models() {
    let env = env().await;
    let answering = "openai/gpt-6-luna";
    let text = format!(
        "Hi [mock:instead={answering}] [mock:fixture=providers/orcarouter/recorded-free-basic]"
    );
    let ask = async || {
        answered(&env, "/v1/messages", messages(&named(CLAUDE), &text)).await;
        env.outcomes().await.pop().unwrap()
    };
    let listed = price(&env, answering, (19, 65));
    let prices = format!("projects/{}/prices", env.project);
    let own = json!({ "input_price": "100", "output_price": "100" });
    post(
        &env,
        &prices,
        json!({ "provider": "orcarouter", "model_id": CLAUDE, "prices": own }),
    )
    .await;
    let o = ask().await;
    assert_eq!(o.model_id.as_deref(), Some(CLAUDE));
    assert_eq!(o.chosen_model.as_deref(), Some(answering));
    assert_eq!(recorded(&env).await, (listed, true));

    post(
        &env,
        &prices,
        json!({ "provider": "orcarouter", "model_id": CLAUDE, "percent": 50 }),
    )
    .await;
    ask().await;
    assert_eq!(
        recorded(&env).await,
        ((listed / Decimal::from(2)).normalize(), true),
        "the project's percentage goes along"
    );
}

#[tokio::test]
async fn a_line_that_stands_for_a_router_is_one() {
    let env = env().await;
    post(
        &env,
        &format!("projects/{}/lines", env.project),
        json!({ "provider": "orcarouter", "line": "auto-latest" }),
    )
    .await;
    let priced = "openai/gpt-6-luna";
    let text = format!(
        "Hi [mock:chosen={priced}] [mock:fixture=providers/orcarouter/recorded-free-basic]"
    );
    let body = chat(&named("auto-latest"), &text);
    answered(&env, "/v1/chat/completions", body).await;
    let o = env.outcomes().await.pop().unwrap();
    assert_eq!(o.chosen_model.as_deref(), Some(priced));
    assert_eq!(recorded(&env).await, (price(&env, priced, (19, 28)), true));
}

#[tokio::test]
async fn a_free_models_refusals_say_what_to_do_and_how_long_to_wait() {
    let env = env().await;
    for (fixture, status, wait, message) in [
        (
            "doc-free-rate-limited",
            StatusCode::TOO_MANY_REQUESTS,
            Some("37"),
            "OrcaRouter's limit for this free model is reached; try again in 37 seconds.",
        ),
        (
            "recorded-free-router-used-up",
            StatusCode::TOO_MANY_REQUESTS,
            None,
            "OrcaRouter's free allowance for this model is used up; try again later or use another model.",
        ),
        (
            "recorded-free-prompt-cap",
            StatusCode::BAD_REQUEST,
            None,
            "The prompt is longer than OrcaRouter allows for this free model; shorten it or use another model.",
        ),
    ] {
        let text = format!("Hi [mock:error=providers/orcarouter/{fixture}]");
        for (path, body) in [
            ("/v1/messages", messages(&named(FREE), &text)),
            (
                "/v1/responses",
                json!({ "model": named(FREE), "input": text }),
            ),
        ] {
            let r = ask(&env, path, body).await;
            assert_eq!(r.status, status, "{fixture} at {path}: {}", r.text());
            assert_eq!(r.header("retry-after"), wait, "{fixture} at {path}");
            let said = r.json()["error"]["message"].as_str().unwrap().to_owned();
            // An Anthropic app compacts the conversation when it reads this beginning.
            let compacts = path == "/v1/messages" && status == StatusCode::BAD_REQUEST;
            let begins = if compacts { "prompt is too long: " } else { "" };
            assert_eq!(said, format!("{begins}{message}"), "{fixture} at {path}");
        }
    }
}

#[tokio::test]
async fn an_account_without_credit_is_a_billing_refusal_in_both_forms() {
    let env = env().await;
    let text = "Hi [mock:error=providers/orcarouter/recorded-out-of-credits]";
    for model in [CLAUDE, FREE] {
        let r = ask(&env, "/v1/messages", messages(&named(model), text)).await;
        assert_eq!(r.status, StatusCode::BAD_GATEWAY, "{model}: {}", r.text());
        assert!(!r.text().contains("orcarouter.ai"), "{model}: {}", r.text());
        let o = env.outcomes().await.pop().unwrap();
        assert_eq!(o.error_kind.as_deref(), Some("billing"), "{model}");
        assert!(
            o.error_message.unwrap().contains("out of credits"),
            "{model}"
        );
    }
}

#[tokio::test]
async fn a_custom_provider_for_orcarouter_goes_on_unchanged_beside_the_built_in_one() {
    let env = env().await;
    post(
        &env,
        "custom-providers",
        json!({ "id": "orca-router", "name": "Our OrcaRouter", "base_url": env.mock.base_url, "auth": "bearer", "generation": "openai_chat" }),
    )
    .await;
    post(
        &env,
        "credentials",
        json!({ "provider": "orca-router", "name": "ours", "secret": "sk-orca-test-custom-0002" }),
    )
    .await;
    let own = post(
        &env,
        &format!("projects/{}/models", env.project),
        json!({
            "provider": "orca-router",
            "model_id": CLAUDE,
            "custom": true,
            "overrides": {
                "input_modalities": ["text"], "output_modalities": ["text"],
                "context_limit": 32768, "output_limit": 4096,
                "input_price": "1", "output_price": "10",
                "egress_dialect": "openai_chat",
            },
        }),
    )
    .await;
    post(
        &env,
        &format!("projects/{}/aliases", env.project),
        json!({ "name": "ours", "route": { "type": "model", "model": own["id"] } }),
    )
    .await;
    for model in ["ours".to_owned(), format!("orca-router/{CLAUDE}")] {
        let r = ask(
            &env,
            "/v1/chat/completions",
            chat(&model, &asking("doc-cost-usd")),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        assert_eq!(r.header("kaeso-provider"), Some("orca-router"));
        let sent = env.mock.last().unwrap();
        assert_eq!(
            sent.header("authorization"),
            Some("Bearer sk-orca-test-custom-0002")
        );
        assert_eq!(sent.header("x-orcarouter-include-cost"), None);
        assert_eq!(
            recorded(&env).await,
            (usd("0.0053"), true),
            "the project's own prices: (1,100 × 1 + 420 × 10) / 1M"
        );
        let o = env.outcomes().await.pop().unwrap();
        assert_eq!(o.chosen_model, None);
    }
    answered(
        &env,
        "/v1/messages",
        messages(&named(CLAUDE), &asking("doc-cost-usd")),
    )
    .await;
    assert_eq!(recorded(&env).await, (usd(CHARGED), true));
}
