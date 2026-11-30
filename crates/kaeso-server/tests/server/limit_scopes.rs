#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use crate::common;
use crate::limits::{
    MOCK_OUTPUT_TOKENS, TOKENS, add_model, base, capped, key_of, limit, limits_of, upload, used,
};

use axum::http::{Method, StatusCode};
use common::v1::{Answer, Env, call, messages};
use futures::StreamExt;
use futures::stream::FuturesUnordered;
use serde_json::{Value, json};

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

async fn claude(env: &Env, key: &str) -> Answer {
    call(
        env,
        "/v1/messages",
        Some(key),
        true,
        Some(capped("Hi", MOCK_OUTPUT_TOKENS)),
    )
    .await
}

async fn gpt(env: &Env, key: &str, model: &str) -> Answer {
    call(
        env,
        "/v1/messages",
        Some(key),
        true,
        Some(messages(model, "Hi")),
    )
    .await
}

async fn settle(env: &Env) {
    env.app.state.in_flight.settled().await;
    kaeso_server::services::usage::flush(&env.app.state)
        .await
        .unwrap();
}

fn message(r: &Answer) -> String {
    r.json()["error"]["message"].as_str().unwrap().to_owned()
}

async fn view(env: &Env, id: &str) -> Value {
    env.app
        .get(&format!("{}/limits/{id}", base(env)), &env.owner.cookie)
        .await
        .body
}

#[tokio::test]
async fn a_provider_budget_counts_and_refuses_only_the_requests_that_provider_serves() {
    let env = common::v1::env(None, None).await;
    for _ in 0..2 {
        assert_eq!(claude(&env, &env.key).await.status, StatusCode::OK);
    }
    assert_eq!(gpt(&env, &env.key, "gpt-4o").await.status, StatusCode::OK);
    settle(&env).await;
    let lim = limit(&env, json!({ "level": "project", "kind": "token_budget", "period": "day", "amount": 2 * TOKENS, "providers": ["anthropic"] })).await;
    assert_eq!(lim["providers"], json!(["anthropic"]));
    assert_eq!(lim["models"], json!([]));
    assert_eq!(lim["model"], Value::Null);
    let id = lim["id"].as_str().unwrap();
    used(&env, id, &(2 * TOKENS).to_string()).await;

    let r = claude(&env, &env.key).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    let said = message(&r);
    assert!(
        said.starts_with(
            "Budget used up: the project's daily token budget of 56 tokens for Anthropic; it resets at "
        ),
        "{said}"
    );
    assert_eq!(r.header("x-should-retry"), Some("false"));
    assert!(r.header("retry-after").is_some());
    let told = limits_of(&r);
    assert!(
        told.len() == 1
            && told[0].starts_with("\"project.tokens.day\";provider;limit=56;remaining=0;reset="),
        "{told:?}"
    );

    let other = gpt(&env, &env.key, "gpt-4o").await;
    assert_eq!(other.status, StatusCode::OK, "{}", other.text());
    assert!(
        limits_of(&other).is_empty(),
        "OpenAI's request is not under the Anthropic budget"
    );
    settle(&env).await;
    used(&env, id, &(2 * TOKENS).to_string()).await;
}

#[tokio::test]
async fn a_fallback_to_another_provider_passes_a_used_up_provider_budget_and_counts_against_its_own()
 {
    let env = common::v1::env(None, None).await;
    for _ in 0..2 {
        assert_eq!(claude(&env, &env.key).await.status, StatusCode::OK);
    }
    settle(&env).await;
    let anthropic = limit(&env, json!({ "level": "project", "kind": "token_budget", "period": "day", "amount": 2 * TOKENS, "providers": ["anthropic"] })).await;
    let openai = limit(&env, json!({ "level": "project", "kind": "token_budget", "period": "day", "amount": 100_000, "providers": ["openai"] })).await;
    let haiku = model_id(&env, "claude-haiku-4-5").await;
    let gpt4o = model_id(&env, "gpt-4o").await;
    for (name, fall_back_on) in [
        ("sturdy", json!(["unavailable", "limited", "unsupported"])),
        ("strict", json!(["unavailable"])),
    ] {
        let r = env
            .app
            .post(
                &format!("{}/aliases", base(&env)),
                json!({ "name": name, "route": { "type": "model", "model": haiku, "fall_back_on": fall_back_on, "fallback": { "type": "model", "model": gpt4o } } }),
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    }

    let r = gpt(&env, &env.key, "sturdy").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let route = r.header("kaeso-route").unwrap();
    assert!(
        route.contains("status=429") && route.contains("model=\"openai/gpt-4o\""),
        "the Anthropic step was refused, then OpenAI answered: {route}"
    );
    settle(&env).await;
    used(&env, anthropic["id"].as_str().unwrap(), "56").await;
    let spent = view(&env, openai["id"].as_str().unwrap()).await["used"]
        .as_str()
        .unwrap()
        .parse::<i64>()
        .unwrap();
    assert!(
        spent > 0,
        "the fallback counts against OpenAI's budget: {spent}"
    );

    let r = gpt(&env, &env.key, "strict").await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert!(message(&r).contains("for Anthropic"), "{}", message(&r));
}

#[tokio::test]
async fn a_limit_on_several_models_counts_them_together_and_no_other_model() {
    let env = common::v1::env(None, None).await;
    let haiku = model_id(&env, "claude-haiku-4-5").await;
    let gpt4o = model_id(&env, "gpt-4o").await;
    let lim = limit(&env, json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": 2, "models": [gpt4o, haiku] })).await;
    let mut both = vec![haiku.clone(), gpt4o.clone()];
    both.sort();
    assert_eq!(lim["models"], json!(both));
    assert_eq!(lim["model"], Value::Null, "two models have no single model");
    assert_eq!(claude(&env, &env.key).await.status, StatusCode::OK);
    assert_eq!(gpt(&env, &env.key, "gpt-4o").await.status, StatusCode::OK);
    let r = claude(&env, &env.key).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert!(
        message(&r).starts_with(
            "Rate limit reached: the project's request rate of 2 requests per minute for this model; retry in "
        ),
        "{}",
        message(&r)
    );
    assert_eq!(
        gpt(&env, &env.key, "gpt-4o").await.status,
        StatusCode::TOO_MANY_REQUESTS
    );
    let mini = gpt(&env, &env.key, "gpt-4o-mini").await;
    assert_eq!(
        mini.status,
        StatusCode::OK,
        "a model outside the scope: {}",
        mini.text()
    );
}

#[tokio::test]
async fn a_scope_of_a_provider_and_another_providers_model_names_what_refused() {
    let env = common::v1::env(None, None).await;
    let gpt4o = model_id(&env, "gpt-4o").await;
    limit(&env, json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": 2, "providers": ["anthropic"], "models": [gpt4o] })).await;
    assert_eq!(claude(&env, &env.key).await.status, StatusCode::OK);
    assert_eq!(gpt(&env, &env.key, "gpt-4o").await.status, StatusCode::OK);
    assert_eq!(
        gpt(&env, &env.key, "gpt-4o-mini").await.status,
        StatusCode::OK
    );
    let r = claude(&env, &env.key).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(message(&r).contains("for Anthropic;"), "{}", message(&r));
    assert!(
        limits_of(&r)[0].starts_with("\"project.requests.minute\";model;provider;"),
        "{:?}",
        limits_of(&r)
    );
    let r = gpt(&env, &env.key, "gpt-4o").await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(message(&r).contains("for this model;"), "{}", message(&r));
}

#[tokio::test]
async fn parallel_requests_never_overrun_a_provider_budget_and_other_providers_keep_going() {
    let env = common::v1::env(None, None).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, json!({ "level": "key", "key": id, "kind": "token_budget", "period": "day", "amount": 200, "providers": ["anthropic"] })).await;
    let mut passed = 0i64;
    let mut refused = 0;
    for _ in 0..20 {
        let mut wave = FuturesUnordered::new();
        for i in 0..20 {
            let secret = secret.clone();
            let env = &env;
            wave.push(async move {
                if i % 4 == 0 {
                    (false, gpt(env, &secret, "gpt-4o").await)
                } else {
                    (true, claude(env, &secret).await)
                }
            });
        }
        while let Some((anthropic, r)) = wave.next().await {
            match (anthropic, r.status) {
                (true, StatusCode::OK) => passed += 1,
                (true, StatusCode::TOO_MANY_REQUESTS) => refused += 1,
                (false, status) => assert_eq!(status, StatusCode::OK, "{}", r.text()),
                (true, status) => panic!("{status}: {}", r.text()),
            }
        }
        settle(&env).await;
        used(
            &env,
            lim["id"].as_str().unwrap(),
            &(passed * TOKENS).to_string(),
        )
        .await;
        if passed * TOKENS + TOKENS > 200 && refused > 0 {
            break;
        }
    }
    assert!(refused > 0, "never refused: {passed} passed");
    assert!(passed * TOKENS <= 200, "{passed} requests passed");
}

#[tokio::test]
async fn a_soft_provider_budget_alerts_on_its_own_providers_use_and_never_refuses() {
    let env = common::v1::env(None, None).await;
    let lim = limit(&env, json!({ "level": "project", "kind": "token_budget", "period": "month", "amount": 50, "hard": false, "alert_thresholds": [50, 100], "providers": ["anthropic"] })).await;
    let id = lim["id"].as_str().unwrap();
    for _ in 0..3 {
        assert_eq!(gpt(&env, &env.key, "gpt-4o").await.status, StatusCode::OK);
    }
    settle(&env).await;
    used(&env, id, "0").await;
    for n in 1..=3 {
        assert_eq!(claude(&env, &env.key).await.status, StatusCode::OK);
        used(&env, id, &(n * TOKENS).to_string()).await;
    }
    assert_eq!(
        env.app
            .state
            .in_flight
            .end(std::time::Duration::from_secs(10))
            .await,
        0
    );
    env.app.state.mailer.flush().await;
    let alerts: Vec<_> = env
        .app
        .mail
        .to("owner@example.com")
        .into_iter()
        .filter(|m| m.subject.contains("monthly token budget"))
        .collect();
    assert_eq!(alerts.len(), 2, "{alerts:?}");
}

#[tokio::test]
async fn embeddings_and_transcriptions_count_against_their_providers_limits() {
    let env = common::v1::env(None, None).await;
    add_model(&env, "openai", "whisper-1").await;
    limit(&env, json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": 2, "providers": ["openai"] })).await;
    let embed = call(
        &env,
        "/v1/embeddings",
        Some(&env.key),
        false,
        Some(json!({ "model": "text-embedding-3-small", "input": "Hi" })),
    )
    .await;
    assert_eq!(embed.status, StatusCode::OK, "{}", embed.text());
    let clip = crate::audio::wav(500);
    let transcribe = || {
        upload(
            &env,
            &env.key,
            "/v1/audio/transcriptions",
            &[("model", "whisper-1"), ("response_format", "text")],
            ("file", &clip),
        )
    };
    let heard = transcribe().await;
    assert_eq!(heard.status, StatusCode::OK, "{}", heard.text());
    let refused = transcribe().await;
    assert_eq!(refused.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(refused.text().contains("for OpenAI;"), "{}", refused.text());
    assert_eq!(
        claude(&env, &env.key).await.status,
        StatusCode::OK,
        "Anthropic is outside the scope"
    );
}

#[tokio::test]
async fn the_single_model_field_stays_readable_and_writable_beside_the_scope() {
    let env = common::v1::env(None, None).await;
    let haiku = model_id(&env, "claude-haiku-4-5").await;
    let gpt4o = model_id(&env, "gpt-4o").await;
    let one = limit(&env, json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": 50, "model": haiku })).await;
    assert_eq!(one["model"], json!(haiku));
    assert_eq!(one["models"], json!([haiku]));
    assert_eq!(one["providers"], json!([]));

    let post = |body: Value| {
        let env = &env;
        async move {
            env.app
                .post(
                    &format!("{}/limits", base(env)),
                    body,
                    Some(&env.owner.cookie),
                )
                .await
        }
    };
    let r = post(json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": 5, "model": haiku, "models": [gpt4o] })).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "models");
    assert_eq!(
        r.body["error"]["message"],
        "Send `model` or `models`, not both."
    );
    let r = post(json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": 5, "providers": ["nope"] })).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.body["error"]["param"], "providers");
    assert_eq!(
        r.body["error"]["message"],
        "No provider `nope` in this organization."
    );
    let r = post(json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": 5, "providers": ["Not An Id"] })).await;
    assert_eq!(
        r.body["error"]["message"],
        "No provider `Not An Id` in this organization."
    );
    let r = post(json!({ "level": "project", "kind": "tool_call_rate", "period": "minute", "amount": 5, "providers": ["openai"] })).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        (
            r.body["error"]["param"].as_str(),
            r.body["error"]["message"].as_str()
        ),
        (
            Some("providers"),
            Some("A tool call rate counts every tool; name no models or providers.")
        )
    );

    let pair = limit(&env, json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": 40, "providers": ["openai", "anthropic"] })).await;
    assert_eq!(pair["providers"], json!(["anthropic", "openai"]));
    let r = post(json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": 30, "providers": ["anthropic", "openai", "openai"] })).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    assert_eq!(
        r.body["error"]["message"],
        "This subject already has a limit of this kind, scope and period."
    );
    let mixed = limit(&env, json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": 30, "providers": ["anthropic"], "models": [gpt4o] })).await;

    let listed = |query: String| {
        let env = &env;
        async move {
            let r = env
                .app
                .get(&format!("{}/limits?{query}", base(env)), &env.owner.cookie)
                .await;
            assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
            let mut ids: Vec<String> = r.body["data"]
                .as_array()
                .unwrap()
                .iter()
                .map(|l| l["id"].as_str().unwrap().to_owned())
                .collect();
            ids.sort();
            ids
        }
    };
    let ids = |list: &[&Value]| {
        let mut v: Vec<String> = list
            .iter()
            .map(|l| l["id"].as_str().unwrap().to_owned())
            .collect();
        v.sort();
        v
    };
    assert_eq!(
        listed("provider=anthropic".into()).await,
        ids(&[&one, &pair, &mixed]),
        "a limit on one of Anthropic's models is a limit on Anthropic too"
    );
    assert_eq!(
        listed("provider=openai".into()).await,
        ids(&[&pair, &mixed])
    );
    assert_eq!(listed(format!("model={gpt4o}")).await, ids(&[&mixed]));

    let path = format!("{}/limits/{}", base(&env), one["id"].as_str().unwrap());
    let r = env
        .app
        .call(
            Method::PATCH,
            &path,
            Some(json!({ "providers": ["openai"] })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["models"], json!([haiku]));
    assert_eq!(r.body["providers"], json!(["openai"]));
    assert_eq!(r.body["model"], Value::Null);
    let r = env
        .app
        .call(
            Method::PATCH,
            &path,
            Some(json!({ "models": [], "providers": [] })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        (&r.body["models"], &r.body["providers"]),
        (&json!([]), &json!([])),
        "now every request"
    );
    let audit = env
        .app
        .get(
            &format!("/orgs/{}/audit-log?action=limit.update", env.owner.org_id),
            &env.owner.cookie,
        )
        .await;
    let last = &audit.body["data"][0];
    assert_eq!(
        last["after"]["scope"],
        json!({ "models": [], "providers": [] })
    );
    assert_eq!(last["before"]["scope"]["providers"], json!(["openai"]));
}

#[tokio::test]
async fn a_budget_whose_scope_changes_counts_what_its_new_scope_used() {
    let env = common::v1::env(None, None).await;
    assert_eq!(claude(&env, &env.key).await.status, StatusCode::OK);
    for _ in 0..2 {
        assert_eq!(gpt(&env, &env.key, "gpt-4o").await.status, StatusCode::OK);
    }
    settle(&env).await;
    let lim = limit(&env, json!({ "level": "project", "kind": "token_budget", "period": "month", "amount": 100_000, "providers": ["anthropic"] })).await;
    let id = lim["id"].as_str().unwrap();
    used(&env, id, &TOKENS.to_string()).await;
    let gpt_used = {
        let all = limit(&env, json!({ "level": "project", "kind": "token_budget", "period": "month", "amount": 100_000 })).await;
        let every: i64 = all["used"].as_str().unwrap().parse().unwrap();
        every - TOKENS
    };
    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("{}/limits/{id}", base(&env)),
            Some(json!({ "providers": ["openai"] })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(claude(&env, &env.key).await.status, StatusCode::OK);
    settle(&env).await;
    used(&env, id, &gpt_used.to_string()).await;
}

#[tokio::test]
async fn a_parent_on_a_provider_bounds_a_child_on_its_models_only() {
    let env = common::v1::env(None, None).await;
    let haiku = model_id(&env, "claude-haiku-4-5").await;
    let gpt4o = model_id(&env, "gpt-4o").await;
    let (_, key) = key_of(&env, "k", json!({})).await;
    limit(&env, json!({ "level": "project", "kind": "token_budget", "period": "month", "amount": 1000, "providers": ["anthropic"] })).await;
    let r = env
        .app
        .post(
            &format!("{}/limits", base(&env)),
            json!({ "level": "key", "key": key, "kind": "token_budget", "period": "month", "amount": 2000, "models": [haiku] }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "amount");
    limit(&env, json!({ "level": "key", "key": key, "kind": "token_budget", "period": "month", "amount": 2000, "models": [gpt4o] })).await;
    limit(&env, json!({ "level": "key", "key": key, "kind": "token_budget", "period": "month", "amount": 2000, "models": [haiku, gpt4o] })).await;
}

#[tokio::test]
async fn a_limit_goes_with_the_last_model_or_custom_provider_its_scope_names() {
    let env = common::v1::env(
        None,
        Some(&[(
            "KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS",
            "127.0.0.0/8,::1/128",
        )]),
    )
    .await;
    let org = env.owner.org_id.clone();
    let r = env
        .app
        .post(
            &format!("/orgs/{org}/custom-providers"),
            json!({ "id": "lab", "name": "Lab", "base_url": env.mock.base_url, "auth": "bearer", "generation": "openai_chat" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let r = env
        .app
        .post(
            &format!("/orgs/{org}/credentials"),
            json!({ "provider": "lab", "name": "lab", "secret": "lab-test-key-0000000001" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let r = env
        .app
        .post(
            &format!("{}/models", base(&env)),
            json!({ "provider": "lab", "model_id": "house", "custom": true, "overrides": { "input_modalities": ["text"], "output_modalities": ["text"], "context_limit": 32768, "output_limit": 4096, "input_price": "0.10", "output_price": "0.20", "egress_dialect": "openai_chat" } }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let lab = limit(&env, json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": 1, "providers": ["lab"] })).await;
    let house = || gpt(&env, &env.key, "lab/house");
    assert_eq!(house().await.status, StatusCode::OK);
    let r = house().await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert!(message(&r).contains("for Lab;"), "{}", message(&r));
    assert_eq!(claude(&env, &env.key).await.status, StatusCode::OK);

    let haiku = model_id(&env, "claude-haiku-4-5").await;
    let gpt4o = model_id(&env, "gpt-4o").await;
    let only_haiku = limit(&env, json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": 100, "models": [haiku] })).await;
    let haiku_and_lab = limit(&env, json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": 100, "models": [haiku, gpt4o], "providers": ["lab"] })).await;
    let r = env
        .app
        .call(
            Method::DELETE,
            &format!("{}/models/{haiku}", base(&env)),
            None,
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
    let gone = |l: &Value| {
        let env = &env;
        let id = l["id"].as_str().unwrap().to_owned();
        async move {
            env.app
                .get(&format!("{}/limits/{id}", base(env)), &env.owner.cookie)
                .await
                .status
        }
    };
    assert_eq!(gone(&only_haiku).await, StatusCode::NOT_FOUND);
    let left = view(&env, haiku_and_lab["id"].as_str().unwrap()).await;
    assert_eq!(left["models"], json!([gpt4o]));
    assert_eq!(left["providers"], json!(["lab"]));

    let r = env
        .app
        .call(
            Method::DELETE,
            &format!("/orgs/{org}/custom-providers/lab"),
            None,
            Some(&env.owner.cookie),
        )
        .await;
    assert!(r.status.is_success(), "{:?}", r.body);
    assert_eq!(gone(&lab).await, StatusCode::NOT_FOUND);
    let left = view(&env, haiku_and_lab["id"].as_str().unwrap()).await;
    assert_eq!(
        (&left["models"], &left["providers"]),
        (&json!([gpt4o]), &json!([]))
    );
}

fn catalogue_uuid(id: &str) -> uuid::Uuid {
    id.parse::<kaeso_core::id::CatalogueModelId>()
        .unwrap()
        .uuid()
}

async fn gpt_capped(env: &Env, key: &str) -> Answer {
    call(
        env,
        "/v1/messages",
        Some(key),
        true,
        Some(json!({ "model": "gpt-4o", "max_tokens": MOCK_OUTPUT_TOKENS, "messages": [{ "role": "user", "content": "Hi" }] })),
    )
    .await
}

async fn delete_model(env: &Env, id: &str) {
    let r = env
        .app
        .call(
            Method::DELETE,
            &format!("{}/models/{id}", base(env)),
            None,
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
}

#[tokio::test]
async fn a_budget_that_loses_a_model_stops_counting_what_that_model_used() {
    let env = common::v1::env(None, None).await;
    let haiku = model_id(&env, "claude-haiku-4-5").await;
    let gpt4o = model_id(&env, "gpt-4o").await;
    for _ in 0..2 {
        assert_eq!(claude(&env, &env.key).await.status, StatusCode::OK);
    }
    settle(&env).await;
    let lim = limit(&env, json!({ "level": "project", "kind": "token_budget", "period": "day", "amount": 2 * TOKENS, "models": [haiku, gpt4o] })).await;
    let id = lim["id"].as_str().unwrap();
    used(&env, id, &(2 * TOKENS).to_string()).await;
    let r = gpt_capped(&env, &env.key).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());

    delete_model(&env, &haiku).await;
    assert_eq!(view(&env, id).await["models"], json!([gpt4o]));
    used(&env, id, "0").await;
    let r = gpt_capped(&env, &env.key).await;
    assert_eq!(
        r.status,
        StatusCode::OK,
        "what Claude used left with Claude: {}",
        r.text()
    );
}

#[tokio::test]
async fn a_rate_moved_to_another_provider_starts_a_window_of_its_own() {
    let env = common::v1::env(None, None).await;
    let lim = limit(&env, json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": 1, "providers": ["anthropic"] })).await;
    let id = lim["id"].as_str().unwrap();
    assert_eq!(claude(&env, &env.key).await.status, StatusCode::OK);
    let r = claude(&env, &env.key).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("{}/limits/{id}", base(&env)),
            Some(json!({ "providers": ["openai"] })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let r = gpt(&env, &env.key, "gpt-4o").await;
    assert_eq!(
        r.status,
        StatusCode::OK,
        "Anthropic's request isn't OpenAI's: {}",
        r.text()
    );
    let r = gpt(&env, &env.key, "gpt-4o").await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert!(message(&r).contains("for OpenAI;"), "{}", message(&r));
}

#[tokio::test]
async fn a_rotated_key_keeps_two_limits_whose_scopes_became_the_same() {
    let env = common::v1::env(None, None).await;
    let haiku = model_id(&env, "claude-haiku-4-5").await;
    let gpt4o = model_id(&env, "gpt-4o").await;
    let (_, key) = key_of(&env, "rotating", json!({})).await;
    limit(&env, json!({ "level": "key", "key": key, "kind": "token_budget", "period": "month", "amount": 2000, "models": [haiku, gpt4o] })).await;
    limit(&env, json!({ "level": "key", "key": key, "kind": "token_budget", "period": "month", "amount": 1000, "hard": false, "models": [gpt4o] })).await;
    delete_model(&env, &haiku).await;

    let r = env
        .app
        .post(
            &format!("{}/keys/{key}/rotate", base(&env)),
            json!({ "grace_hours": 1 }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let new = r.body["id"].as_str().unwrap();
    let mut kept: Vec<(String, bool, Value)> = limits_of_key(&env, new)
        .await
        .iter()
        .map(|l| {
            (
                l["amount"].as_str().unwrap().to_owned(),
                l["hard"].as_bool().unwrap(),
                l["models"].clone(),
            )
        })
        .collect();
    kept.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        kept,
        vec![
            ("1000".to_owned(), false, json!([gpt4o])),
            ("2000".to_owned(), true, json!([gpt4o])),
        ]
    );
}

async fn limits_of_key(env: &Env, key: &str) -> Vec<Value> {
    let r = env
        .app
        .get(
            &format!("{}/limits?key={key}", base(env)),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body["data"].as_array().unwrap().clone()
}

async fn remove(
    tx: &mut sqlx::PgConnection,
    model: &str,
) -> Result<sqlx::postgres::PgQueryResult, sqlx::Error> {
    sqlx::query("DELETE FROM catalogue_models WHERE id = $1")
        .bind(catalogue_uuid(model))
        .execute(tx)
        .await
}

#[tokio::test]
async fn two_removals_of_a_limits_last_models_at_once_take_the_limit_with_them() {
    let env = common::v1::env(None, None).await;
    let haiku = model_id(&env, "claude-haiku-4-5").await;
    let gpt4o = model_id(&env, "gpt-4o").await;
    let lim = limit(&env, json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": 100, "models": [haiku, gpt4o] })).await;
    let id = lim["id"].as_str().unwrap();
    let pg = env.app.state.pg.clone();
    let mut first = pg.begin().await.unwrap();
    remove(&mut first, &haiku).await.unwrap();

    let (started, pid) = tokio::sync::oneshot::channel::<i32>();
    let second = {
        let (pg, gpt4o) = (pg.clone(), gpt4o.clone());
        tokio::spawn(async move {
            let mut tx = pg.begin().await.unwrap();
            let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
                .fetch_one(&mut *tx)
                .await
                .unwrap();
            started.send(pid).unwrap();
            remove(&mut tx, &gpt4o).await.unwrap();
            tx.commit().await.unwrap();
        })
    };
    // The second removal must check the scope only after the first commits: it waits for the
    // project's limits lock, and its check then sees the first removal.
    let pid = pid.await.unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let mut waits = false;
    while !waits && !second.is_finished() {
        waits = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM pg_locks WHERE pid = $1 AND locktype = 'advisory' AND NOT granted)",
        )
        .bind(pid)
        .fetch_one(&pg)
        .await
        .unwrap();
        assert!(
            std::time::Instant::now() < deadline,
            "the second removal neither waited for the limits lock nor ended"
        );
        tokio::task::yield_now().await;
    }
    if !waits {
        // Its own failure, if it failed, says more than the missing wait.
        second.await.unwrap();
        panic!("the second removal ended without waiting for the limits lock");
    }
    first.commit().await.unwrap();
    second.await.unwrap();
    let r = env
        .app
        .get(&format!("{}/limits/{id}", base(&env)), &env.owner.cookie)
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{:?}", r.body);
    let left: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM limits WHERE scoped AND NOT EXISTS (SELECT 1 FROM limit_scopes s WHERE s.limit_id = limits.id)",
    )
    .fetch_one(&pg)
    .await
    .unwrap();
    assert_eq!(left, 0, "no limit is left with an emptied scope");
}
