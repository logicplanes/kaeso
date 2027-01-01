#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use crate::common;

use std::sync::Arc;
use std::time::Duration;

use axum::http::{Method, StatusCode};
use common::v1::{Answer, Env, call, call_app, chat, messages};
use futures::stream::FuturesUnordered;
use futures::{FutureExt, StreamExt};
use kaeso_core::id::RequestId;
use kaeso_store::valkey::Invalidation;
use kaeso_testkit::mock_provider::Gate;
use secrecy::ExposeSecret;
use serde_json::{Value, json};

pub(crate) const TOKENS: i64 = 28;
pub(crate) const MOCK_OUTPUT_TOKENS: u64 = 18;

pub(crate) fn base(env: &Env) -> String {
    format!("/orgs/{}/projects/{}", env.owner.org_id, env.project)
}

pub(crate) async fn limit(env: &Env, body: Value) -> Value {
    let r = env
        .app
        .post(
            &format!("{}/limits", base(env)),
            body,
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    r.body
}

async fn ask(env: &Env, key: &str) -> Answer {
    ask_capped(env, key, MOCK_OUTPUT_TOKENS).await
}

async fn ask_capped(env: &Env, key: &str, max_tokens: u64) -> Answer {
    call(
        env,
        "/v1/messages",
        Some(key),
        true,
        Some(capped("Hi", max_tokens)),
    )
    .await
}

pub(crate) async fn used(env: &Env, id: &str, expect: &str) {
    used_in(env, &base(env), id, expect).await;
}

async fn used_in(env: &Env, base: &str, id: &str, expect: &str) {
    for _ in 0..200 {
        let r = env
            .app
            .get(&format!("{base}/limits/{id}"), &env.owner.cookie)
            .await;
        if r.body["used"] == expect {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let r = env
        .app
        .get(&format!("{base}/limits/{id}"), &env.owner.cookie)
        .await;
    panic!("limit {id} never reached {expect}: {:?}", r.body);
}

pub(crate) async fn key_of(env: &Env, name: &str, extra: Value) -> (String, String) {
    let mut body = json!({ "name": name });
    if let (Some(b), Some(e)) = (body.as_object_mut(), extra.as_object()) {
        b.extend(e.clone());
    }
    let r = env
        .app
        .post(
            &format!("{}/keys", base(env)),
            body,
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    (
        r.body["secret"].as_str().unwrap().to_owned(),
        r.body["id"].as_str().unwrap().to_owned(),
    )
}

#[tokio::test]
async fn request_rates_slide_over_sixty_seconds() {
    let env = common::v1::env(None, None).await;
    let (secret, id) = key_of(&env, "rated", json!({})).await;
    limit(&env, json!({ "level": "key", "key": id, "kind": "request_rate", "period": "minute", "amount": 3 })).await;
    for _ in 0..3 {
        assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
    }
    let r = ask(&env, &secret).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert_eq!(r.json()["error"]["type"], "rate_limit_error");
    assert!(
        r.json()["error"]["message"]
            .as_str()
            .unwrap()
            .contains("this key's request rate of 3 requests per minute"),
        "{}",
        r.text()
    );
    let retry: u64 = r.header("retry-after").unwrap().parse().unwrap();
    assert!((1..=60).contains(&retry), "{retry}");
    assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
    env.app.clock.advance(time::Duration::seconds(61));
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
}

#[tokio::test]
async fn budgets_refuse_a_request_that_could_cross_them_and_reset_at_utc_midnight() {
    let env = common::v1::env(None, None).await;
    let (secret, id) = key_of(&env, "budgeted", json!({})).await;
    use kaeso_core::clock::Clock;
    let now = env.app.clock.now();
    let tomorrow = now.date().next_day().unwrap().midnight().assume_utc();
    env.app
        .clock
        .advance(tomorrow - now - time::Duration::minutes(1));
    let lim = limit(
        &env,
        json!({ "level": "key", "key": id, "kind": "token_budget", "period": "day", "amount": 50 }),
    )
    .await;
    let lim_id = lim["id"].as_str().unwrap();
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
    used(&env, lim_id, "28").await;
    let r = ask(&env, &secret).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "This request could exceed this key's daily token budget of 50 tokens; ask for fewer output tokens."
    );
    assert!(r.header("retry-after").is_none());
    assert_eq!(r.header("x-should-retry"), Some("false"));
    used(&env, lim_id, "28").await;
    env.app.clock.advance(time::Duration::minutes(2));
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
}

#[tokio::test]
async fn counts_go_far_beyond_price_ranges() {
    let env = common::v1::env(None, None).await;
    let budget = limit(
        &env,
        json!({ "level": "project", "kind": "token_budget", "period": "month", "amount": 20_000_000 }),
    )
    .await;
    assert_eq!(budget["amount"], "20000000");
    let rate = limit(
        &env,
        json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": "5000000" }),
    )
    .await;
    assert_eq!(rate["amount"], "5000000");
    let path = format!("{}/limits/{}", base(&env), budget["id"].as_str().unwrap());
    let changed = env
        .app
        .call(
            Method::PATCH,
            &path,
            Some(json!({ "amount": "1000000000000" })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(changed.status, StatusCode::OK, "{:?}", changed.body);
    assert_eq!(changed.body["amount"], "1000000000000");
    let beyond = env
        .app
        .call(
            Method::PATCH,
            &path,
            Some(json!({ "amount": "1000000000001" })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(beyond.status, StatusCode::BAD_REQUEST, "{:?}", beyond.body);
    assert_eq!(beyond.body["error"]["param"], "amount");
}

#[tokio::test]
async fn amounts_outside_the_documented_form_are_refused_naming_the_field() {
    let env = common::v1::env(None, None).await;
    let created = limit(
        &env,
        json!({ "level": "project", "kind": "spend_budget", "period": "month", "amount": ".5e1" }),
    )
    .await;
    assert_eq!(created["amount"], "5");
    let path = format!("{}/limits/{}", base(&env), created["id"].as_str().unwrap());
    for refused in ["+5", "5.", "1_000", " 5", "5 ", "-5", "", "five"] {
        let post = env
            .app
            .post(
                &format!("{}/limits", base(&env)),
                json!({ "level": "project", "kind": "spend_budget", "period": "day", "amount": refused }),
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(post.status, StatusCode::BAD_REQUEST, "{refused:?}");
        assert_eq!(post.body["error"]["param"], "amount", "{refused:?}");
        assert_eq!(
            post.body["error"]["message"], "`amount` has a value of the wrong type or form.",
            "{refused:?}"
        );
        let patch = env
            .app
            .call(
                Method::PATCH,
                &path,
                Some(json!({ "amount": refused })),
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(patch.status, StatusCode::BAD_REQUEST, "{refused:?}");
        assert_eq!(patch.body["error"]["param"], "amount", "{refused:?}");
    }
    let fraction = env
        .app
        .post(
            &format!("{}/limits", base(&env)),
            json!({ "level": "project", "kind": "spend_budget", "period": "day", "amount": 0.5 }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(fraction.status, StatusCode::BAD_REQUEST);
    assert_eq!(fraction.body["error"]["param"], "amount");
    let kept = env.app.get(&path, &env.owner.cookie).await;
    assert_eq!(kept.body["amount"], "5");
}

#[tokio::test]
async fn spend_budgets_stop_at_a_billion_dollars() {
    let env = common::v1::env(None, None).await;
    let budget = limit(
        &env,
        json!({ "level": "project", "kind": "spend_budget", "period": "month", "amount": "1000000000" }),
    )
    .await;
    assert_eq!(budget["amount"], "1000000000");
    let id = budget["id"].as_str().unwrap();
    assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
    assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
    used(&env, id, "0.0002").await;
    let beyond = env
        .app
        .post(
            &format!("{}/limits", base(&env)),
            json!({ "level": "project", "kind": "spend_budget", "period": "day", "amount": "1000000000.000000001" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(beyond.status, StatusCode::BAD_REQUEST, "{:?}", beyond.body);
    assert_eq!(beyond.body["error"]["param"], "amount");
    assert_eq!(
        beyond.body["error"]["message"],
        "The amount must be positive and worth at most 1,000,000,000 USD."
    );
    let path = format!("{}/limits/{id}", base(&env));
    let raised = env
        .app
        .call(
            Method::PATCH,
            &path,
            Some(json!({ "amount": "1000000001" })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(raised.status, StatusCode::BAD_REQUEST, "{:?}", raised.body);
    assert_eq!(raised.body["error"]["param"], "amount");
    let kept = env.app.get(&path, &env.owner.cookie).await;
    assert_eq!(kept.body["amount"], "1000000000");
}

#[tokio::test]
async fn three_levels_and_model_scopes() {
    let env = common::v1::env(None, None).await;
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
    limit(&env, json!({ "level": "project", "kind": "request_rate", "model": gpt, "period": "minute", "amount": 1 })).await;
    let gpt_call = || {
        call(
            &env,
            "/v1/messages",
            Some(&env.key),
            true,
            Some(messages("gpt-4o", "Hi")),
        )
    };
    assert_eq!(gpt_call().await.status, StatusCode::OK);
    let r = gpt_call().await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(
        r.text().contains("the project's request rate") && r.text().contains("for this model"),
        "{}",
        r.text()
    );
    let other = ask(&env, &env.key).await;
    assert_eq!(
        other.status,
        StatusCode::OK,
        "other models pass: {}",
        other.text()
    );
}

#[tokio::test]
async fn member_budgets_cover_all_their_keys() {
    let env = common::v1::env(None, None).await;
    let lim = limit(&env, json!({ "level": "member", "user": env.owner.user_id, "kind": "spend_budget", "period": "month", "amount": "0.0003" })).await;
    let (second, _) = key_of(&env, "second", json!({})).await;
    assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
    assert_eq!(ask(&env, &second).await.status, StatusCode::OK);
    used(&env, lim["id"].as_str().unwrap(), "0.0002").await;
    let r = ask(&env, &env.key).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert!(
        r.text()
            .contains("the member's monthly spend budget of 0.0003 USD"),
        "{}",
        r.text()
    );
}

struct Place {
    base: String,
    key: String,
}

impl Place {
    async fn limit(&self, env: &Env, body: Value) -> String {
        let r = env
            .app
            .post(
                &format!("{}/limits", self.base),
                body,
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
        r.body["id"].as_str().unwrap().to_owned()
    }

    async fn member_limit(&self, env: &Env, body: Value) -> String {
        let mut body = body;
        body["level"] = json!("member");
        body["user"] = json!(env.owner.user_id);
        self.limit(env, body).await
    }

    async fn ask(&self, env: &Env) -> Answer {
        ask(env, &self.key).await
    }

    async fn used(&self, env: &Env, id: &str, expect: &str) {
        used_in(env, &self.base, id, expect).await;
    }
}

async fn place(env: &Env, org: &str, name: &str) -> Place {
    let project = common::create_project(&env.app, org, &env.owner.cookie, name).await;
    let base = format!("/orgs/{org}/projects/{project}");
    let r = env
        .app
        .post(
            &format!("{base}/models"),
            json!({ "provider": "anthropic", "model_id": "claude-haiku-4-5" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let r = env
        .app
        .post(
            &format!("{base}/keys"),
            json!({ "name": "app" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    Place {
        base,
        key: r.body["secret"].as_str().unwrap().to_owned(),
    }
}

async fn three_places(env: &Env) -> [Place; 3] {
    let first = Place {
        base: base(env),
        key: env.key.clone(),
    };
    let second = place(env, &env.owner.org_id, "Second").await;
    let r = env
        .app
        .post(
            "/me/orgs",
            json!({ "name": "Elsewhere" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let org = r.body["id"].as_str().unwrap().to_owned();
    let r = env
        .app
        .post(
            &format!("/orgs/{org}/credentials"),
            json!({ "provider": "anthropic", "name": "anthropic", "secret": common::v1::ANTHROPIC_SECRET }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let elsewhere = place(env, &org, "Elsewhere").await;
    [first, second, elsewhere]
}

fn refused_by(r: &Answer, what: &str) {
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert!(r.text().contains(what), "{}", r.text());
}

#[tokio::test]
async fn a_members_rates_count_in_each_project_and_org_on_their_own() {
    let env = common::v1::env(None, None).await;
    let places = three_places(&env).await;
    let mut rates = Vec::new();
    for p in &places {
        rates.push(
            p.member_limit(
                &env,
                json!({ "kind": "request_rate", "period": "minute", "amount": 2 }),
            )
            .await,
        );
    }
    for p in &places {
        assert_eq!(p.ask(&env).await.status, StatusCode::OK);
        assert_eq!(p.ask(&env).await.status, StatusCode::OK);
        refused_by(
            &p.ask(&env).await,
            "the member's request rate of 2 requests per minute",
        );
    }

    env.app.clock.advance(time::Duration::seconds(61));
    for (p, id) in places.iter().zip(&rates) {
        let r = env
            .app
            .call(
                Method::PATCH,
                &format!("{}/limits/{id}", p.base),
                Some(json!({ "amount": 100 })),
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        p.member_limit(
            &env,
            json!({ "kind": "token_rate", "period": "minute", "amount": 80 }),
        )
        .await;
    }
    let [first, second, elsewhere] = &places;
    assert_eq!(first.ask(&env).await.status, StatusCode::OK);
    assert_eq!(first.ask(&env).await.status, StatusCode::OK);
    refused_by(
        &first.ask(&env).await,
        "the member's token rate of 80 tokens per minute",
    );
    for p in [second, elsewhere] {
        assert_eq!(p.ask(&env).await.status, StatusCode::OK);
        assert_eq!(p.ask(&env).await.status, StatusCode::OK);
        refused_by(&p.ask(&env).await, "the member's token rate");
    }
}

#[tokio::test]
async fn a_members_budgets_count_in_each_project_and_org_on_their_own() {
    let env = common::v1::env(None, None).await;
    let places = three_places(&env).await;
    let mut tokens = Vec::new();
    let mut spend = Vec::new();
    for p in &places {
        tokens.push(
            p.member_limit(
                &env,
                json!({ "kind": "token_budget", "period": "day", "amount": 80 }),
            )
            .await,
        );
        spend.push(
            p.member_limit(
                &env,
                json!({ "kind": "spend_budget", "period": "month", "amount": "0.001" }),
            )
            .await,
        );
    }
    let [first, second, elsewhere] = &places;
    assert_eq!(first.ask(&env).await.status, StatusCode::OK);
    assert_eq!(first.ask(&env).await.status, StatusCode::OK);
    first.used(&env, &tokens[0], "56").await;
    first.used(&env, &spend[0], "0.0002").await;
    refused_by(
        &first.ask(&env).await,
        "the member's daily token budget of 80 tokens",
    );
    for (i, p) in [(1, second), (2, elsewhere)] {
        p.used(&env, &tokens[i], "0").await;
        p.used(&env, &spend[i], "0").await;
    }
    assert_eq!(second.ask(&env).await.status, StatusCode::OK);
    second.used(&env, &tokens[1], "28").await;
    second.used(&env, &spend[1], "0.0001").await;
    first.used(&env, &tokens[0], "56").await;
    elsewhere.used(&env, &tokens[2], "0").await;

    env.app.state.in_flight.settled().await;

    kaeso_server::services::usage::flush(&env.app.state)
        .await
        .unwrap();
    lose_valkey(&env).await;
    refused_by(&first.ask(&env).await, "the member's daily token budget");
    let r = second.ask(&env).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    second.used(&env, &tokens[1], "56").await;
    refused_by(&second.ask(&env).await, "the member's daily token budget");
    assert_eq!(elsewhere.ask(&env).await.status, StatusCode::OK);
    elsewhere.used(&env, &tokens[2], "28").await;
    elsewhere.used(&env, &spend[2], "0.0001").await;
    first.used(&env, &spend[0], "0.0002").await;
}

#[tokio::test]
async fn service_account_and_key_limits_count_only_their_own_requests() {
    let env = common::v1::env(None, None).await;
    let here = Place {
        base: base(&env),
        key: env.key.clone(),
    };
    let (other, other_id) = key_of(&env, "other", json!({})).await;
    let svc = env
        .app
        .post(
            &format!("{}/service-accounts", here.base),
            json!({ "name": "worker", "preset": "developer" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(svc.status, StatusCode::CREATED, "{:?}", svc.body);
    let svc_id = svc.body["id"].as_str().unwrap().to_owned();
    let r = env
        .app
        .post(
            &format!("{}/service-accounts/{svc_id}/keys", here.base),
            json!({ "name": "worker" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let svc_key = r.body["secret"].as_str().unwrap().to_owned();
    let member = here
        .member_limit(
            &env,
            json!({ "kind": "token_budget", "period": "day", "amount": 100 }),
        )
        .await;
    let key_budget = here.limit(&env, json!({ "level": "key", "key": other_id, "kind": "token_budget", "period": "day", "amount": 80 })).await;
    let svc_budget = here.limit(&env, json!({ "level": "member", "service_account": svc_id, "kind": "token_budget", "period": "day", "amount": 80 })).await;
    let svc_rate = here.limit(&env, json!({ "level": "member", "service_account": svc_id, "kind": "request_rate", "period": "minute", "amount": 3 })).await;

    assert_eq!(ask(&env, &other).await.status, StatusCode::OK);
    assert_eq!(ask(&env, &other).await.status, StatusCode::OK);
    refused_by(
        &ask(&env, &other).await,
        "this key's daily token budget of 80 tokens",
    );
    here.used(&env, &key_budget, "56").await;
    here.used(&env, &member, "56").await;
    here.used(&env, &svc_budget, "0").await;
    here.used(&env, &svc_rate, "0").await;
    assert_eq!(ask(&env, &svc_key).await.status, StatusCode::OK);
    assert_eq!(ask(&env, &svc_key).await.status, StatusCode::OK);
    refused_by(
        &ask(&env, &svc_key).await,
        "the member's daily token budget of 80 tokens",
    );
    here.used(&env, &svc_rate, "2").await;
    here.used(&env, &svc_budget, "56").await;
    here.used(&env, &member, "56").await;
    here.used(&env, &key_budget, "56").await;
    assert_eq!(here.ask(&env).await.status, StatusCode::OK);
    here.used(&env, &member, "84").await;
    here.used(&env, &key_budget, "56").await;
    refused_by(
        &here.ask(&env).await,
        "the member's daily token budget of 100 tokens",
    );
    here.used(&env, &svc_budget, "56").await;
    here.used(&env, &svc_rate, "2").await;
}

#[tokio::test]
async fn children_never_exceed_parents() {
    let env = common::v1::env(None, None).await;
    let (_, id) = key_of(&env, "k", json!({})).await;
    let project = limit(
        &env,
        json!({ "level": "project", "kind": "spend_budget", "period": "month", "amount": 50 }),
    )
    .await;
    let over = env.app.post(&format!("{}/limits", base(&env)), json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "month", "amount": 60 }), Some(&env.owner.cookie)).await;
    assert_eq!(over.status, StatusCode::BAD_REQUEST, "{:?}", over.body);
    assert!(
        over.body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("monthly spend budget of 50 USD")
    );
    limit(&env, json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "month", "amount": 40 })).await;
    limit(
        &env,
        json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "day", "amount": 60 }),
    )
    .await;
    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("{}/limits/{}", base(&env), project["id"].as_str().unwrap()),
            Some(json!({ "amount": 30 })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    assert!(r.body["error"]["message"].as_str().unwrap().contains(&id));
    let bad = env.app.post(&format!("{}/keys", base(&env)), json!({ "name": "x", "limits": [{ "kind": "spend_budget", "period": "month", "amount": 70 }] }), Some(&env.owner.cookie)).await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST, "{:?}", bad.body);
    let (_, ok) = key_of(
        &env,
        "tight",
        json!({ "limits": [{ "kind": "request_rate", "period": "minute", "amount": 5 }] }),
    )
    .await;
    let list = env
        .app
        .get(
            &format!("{}/limits?key={ok}", base(&env)),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(list.body["data"].as_array().unwrap().len(), 1);
    let dup = env
        .app
        .post(
            &format!("{}/limits", base(&env)),
            json!({ "level": "project", "kind": "spend_budget", "period": "month", "amount": 10 }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(dup.status, StatusCode::CONFLICT);
    let bad = env
        .app
        .post(
            &format!("{}/limits", base(&env)),
            json!({ "level": "project", "kind": "request_rate", "period": "day", "amount": 10 }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(bad.body["error"]["param"], "period");
}

#[tokio::test]
async fn soft_budgets_alert_once_per_threshold() {
    let env = common::v1::env(None, None).await;
    let lim = limit(&env, json!({ "level": "project", "kind": "token_budget", "period": "month", "amount": 50, "hard": false, "alert_thresholds": [50, 100] })).await;
    let id = lim["id"].as_str().unwrap();
    assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
    used(&env, id, "28").await;
    env.app.wait_for_mail("owner@example.com", 1).await;
    assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
    used(&env, id, "56").await;
    env.app.wait_for_mail("owner@example.com", 2).await;
    assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
    used(&env, id, "84").await;
    assert_eq!(
        env.app.state.in_flight.end(Duration::from_secs(10)).await,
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
    assert!(alerts[0].subject.contains("50%") && alerts[1].subject.contains("100%"));
    let link = format!(
        "{}/orgs/{}/projects/{}/limits",
        common::ORIGIN,
        env.owner.org_id,
        env.project
    );
    assert!(alerts[0].text.contains(&link), "{}", alerts[0].text);
    let audit = env
        .app
        .get(
            &format!(
                "/orgs/{}/audit-log?action=limit.threshold_reached",
                env.owner.org_id
            ),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(audit.body["data"].as_array().unwrap().len(), 2);
    let r = env
        .app
        .call(
            Method::PUT,
            "/me/notifications",
            Some(json!({ "kinds": { "budget_alerts": "off" } })),
            Some(&env.owner.cookie),
        )
        .await;
    assert!(r.status.is_success(), "{:?}", r.body);
}

#[tokio::test]
async fn a_total_budget_alerts_once_per_threshold_too() {
    let env = common::v1::env(None, None).await;
    let lim = limit(&env, json!({ "level": "project", "kind": "token_budget", "period": "total", "amount": 50, "hard": false, "alert_thresholds": [50, 100] })).await;
    let id = lim["id"].as_str().unwrap();
    assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
    used(&env, id, "28").await;
    env.app.wait_for_mail("owner@example.com", 1).await;
    assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
    used(&env, id, "56").await;
    env.app.wait_for_mail("owner@example.com", 2).await;
    assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
    used(&env, id, "84").await;
    assert_eq!(
        env.app.state.in_flight.end(Duration::from_secs(10)).await,
        0
    );
    env.app.state.mailer.flush().await;
    let alerts: Vec<_> = env
        .app
        .mail
        .to("owner@example.com")
        .into_iter()
        .filter(|m| m.subject.contains("total token budget"))
        .collect();
    assert_eq!(alerts.len(), 2, "{alerts:?}");
    assert!(alerts[0].subject.contains("50%") && alerts[1].subject.contains("100%"));
    let audit = env
        .app
        .get(
            &format!(
                "/orgs/{}/audit-log?action=limit.threshold_reached",
                env.owner.org_id
            ),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(audit.body["data"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn a_budget_alert_says_when_the_day_ends_by_the_clocks_of_the_budgets_zone() {
    let env = common::v1::env(None, None).await;
    let now = time::macros::datetime!(2026-07-14 9:00 UTC);
    env.app.clock.set(now);
    sqlx::query("UPDATE instance_settings SET timezone = 'Europe/Berlin'")
        .execute(&env.app.state.pg)
        .await
        .unwrap();
    let lim = limit(&env, json!({ "level": "project", "kind": "token_budget", "period": "day", "amount": 50, "hard": false, "alert_thresholds": [50] })).await;
    assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
    used(&env, lim["id"].as_str().unwrap(), "28").await;
    env.app.wait_for_mail("owner@example.com", 1).await;
    let mails = env.app.mail.to("owner@example.com");
    let alert = mails
        .iter()
        .find(|m| m.subject.contains("daily token budget"))
        .unwrap();
    // Ten in the evening in UTC.
    let resets = "Resets: 15 Jul 2026, 00:00 Europe/Berlin\n";
    assert!(alert.text.contains(resets), "{}", alert.text);
}

#[tokio::test]
async fn counters_are_rebuilt_from_postgres_after_valkey_loses_them() {
    let env = common::v1::env(None, None).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, json!({ "level": "key", "key": id, "kind": "token_budget", "period": "total", "amount": 100 })).await;
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
    used(&env, lim["id"].as_str().unwrap(), "56").await;
    env.app.state.in_flight.settled().await;
    kaeso_server::services::usage::flush(&env.app.state)
        .await
        .unwrap();
    let mut conn = env.services.valkey.conn();
    let keys: Vec<String> = redis::cmd("KEYS")
        .arg(format!("{}*", env.services.valkey_prefix))
        .query_async(&mut conn)
        .await
        .unwrap();
    for k in keys {
        let _: () = redis::cmd("DEL")
            .arg(k)
            .query_async(&mut conn)
            .await
            .unwrap();
    }
    let r = ask(&env, &secret).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    used(&env, lim["id"].as_str().unwrap(), "84").await;
    let id: kaeso_core::id::LimitId = lim["id"].as_str().unwrap().parse().unwrap();
    let ttl: i64 = redis::cmd("TTL")
        .arg(
            env.app
                .state
                .valkey
                .key(&format!("lim:{}:total", id.uuid())),
        )
        .query_async(&mut conn)
        .await
        .unwrap();
    assert!(ttl > 30 * 86_400, "{ttl}");
    assert_eq!(
        ask(&env, &secret).await.status,
        StatusCode::TOO_MANY_REQUESTS
    );
}

#[tokio::test]
async fn a_rebuild_waits_for_a_request_between_its_batch_and_its_charge() {
    let env = common::v1::env(None, None).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    limit(&env, json!({ "level": "key", "key": id, "kind": "token_budget", "period": "total", "amount": 100 })).await;
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
    env.app.state.in_flight.settled().await;
    let mut conn = env.services.valkey.conn();
    let keys: Vec<String> = redis::cmd("KEYS")
        .arg(format!("{}*", env.services.valkey_prefix))
        .query_async(&mut conn)
        .await
        .unwrap();
    for k in keys {
        let _: () = redis::cmd("DEL")
            .arg(k)
            .query_async(&mut conn)
            .await
            .unwrap();
    }
    // As a request that has added its usage to the batch but not charged the counter yet.
    let finishing = env.app.state.charging.finishing().await;
    let next = ask(&env, &secret);
    tokio::pin!(next);
    assert!(
        tokio::time::timeout(Duration::from_millis(300), &mut next)
            .await
            .is_err(),
        "the missing counter isn't rebuilt halfway through a finishing request"
    );
    drop(finishing);
    assert_eq!(next.await.status, StatusCode::OK);
}

#[tokio::test]
async fn parallel_requests_never_overrun_a_budget() {
    let env = common::v1::env(None, Some(&[common::RACING])).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    limit(&env, json!({ "level": "key", "key": id, "kind": "request_rate", "period": "minute", "amount": 1000 })).await;
    let lim = limit(&env, json!({ "level": "key", "key": id, "kind": "token_budget", "period": "day", "amount": 200 })).await;
    let mut passed = 0i64;
    let mut exhausted = false;
    let mut most = 0;
    for _ in 0..20 {
        let answers;
        (answers, most) = wave_of(&env, &secret, 20, MOCK_OUTPUT_TOKENS).await;
        passed += answers
            .iter()
            .filter(|a| a.status == StatusCode::OK)
            .count() as i64;
        used(
            &env,
            lim["id"].as_str().unwrap(),
            &(passed * TOKENS).to_string(),
        )
        .await;
        exhausted = answers.iter().any(|a| {
            a.status == StatusCode::TOO_MANY_REQUESTS && a.header("retry-after").is_none()
        });
        if exhausted {
            break;
        }
    }
    assert!(
        exhausted,
        "20 waves of 20 requests never exhausted a budget of 200 tokens: {passed} passed"
    );
    let used_tokens = passed * TOKENS;
    assert!(
        (200 - most..=200).contains(&used_tokens),
        "{passed} requests passed: {used_tokens} tokens"
    );
    used(&env, lim["id"].as_str().unwrap(), &used_tokens.to_string()).await;

    let (secret, id) = key_of(&env, "rate", json!({})).await;
    limit(&env, json!({ "level": "key", "key": id, "kind": "request_rate", "period": "minute", "amount": 5 })).await;
    let wave: Vec<_> = (0..20).map(|_| ask(&env, &secret)).collect();
    let ok = futures::future::join_all(wave)
        .await
        .iter()
        .filter(|a| a.status == StatusCode::OK)
        .count();
    assert_eq!(ok, 5);
}

// 16 kHz, mono, 16-bit PCM: 32,000 bytes a second. The gate's marker sits in a `LIST` chunk
// before the audio, so the mock holds the upload without changing how long it lasts.
fn held_wav(gate: &Gate, ms: u32) -> Vec<u8> {
    let data = ms * 32;
    let mut marker = gate.marker().into_bytes();
    if marker.len() % 2 == 1 {
        marker.push(b' ');
    }
    let list = u32::try_from(marker.len()).unwrap();
    let mut b = b"RIFF".to_vec();
    b.extend_from_slice(&(44 + list + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    b.extend_from_slice(&16_000u32.to_le_bytes());
    b.extend_from_slice(&32_000u32.to_le_bytes());
    b.extend_from_slice(b"\x02\0\x10\0LIST");
    b.extend_from_slice(&list.to_le_bytes());
    b.extend_from_slice(&marker);
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    b.resize(b.len() + data as usize, 0);
    b
}

pub(crate) async fn upload(
    env: &Env,
    key: &str,
    path: &str,
    fields: &[(&str, &str)],
    (field, bytes): (&str, &[u8]),
) -> Answer {
    let mut body = Vec::new();
    for (name, value) in fields {
        body.extend_from_slice(
            format!("--kb\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n")
                .as_bytes(),
        );
    }
    body.extend_from_slice(
        format!("--kb\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"a.wav\"\r\nContent-Type: audio/wav\r\n\r\n").as_bytes(),
    );
    body.extend_from_slice(bytes);
    body.extend_from_slice(b"\r\n--kb--\r\n");
    let req = axum::http::Request::builder()
        .uri(path)
        .method("POST")
        .header("authorization", format!("Bearer {key}"))
        .header("xi-api-key", key)
        .header("content-type", "multipart/form-data; boundary=kb")
        .body(axum::body::Body::from(body))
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

pub(crate) async fn add_model(env: &Env, provider: &str, model: &str) {
    let r = env
        .app
        .post(
            &format!("{}/models", base(env)),
            json!({ "provider": provider, "model_id": model }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{model}: {:?}", r.body);
}

#[tokio::test]
async fn parallel_transcriptions_never_overrun_a_spend_budget() {
    let env = common::v1::env(None, Some(&[common::RACING])).await;
    add_model(&env, "openai", "whisper-1").await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "day", "amount": "0.01" })).await;
    let mut gate = env.mock.gate();
    let minute = held_wav(&gate, 60_000);
    let transcribe = |path: &'static str, clip: &[u8]| {
        let clip = clip.to_vec();
        let secret = secret.clone();
        let env = &env;
        async move {
            upload(
                env,
                &secret,
                path,
                &[("model", "whisper-1"), ("response_format", "text")],
                ("file", &clip),
            )
            .await
        }
    };
    let calls = (0..10)
        .map(|i| {
            let path = if i % 2 == 0 {
                "/v1/audio/transcriptions"
            } else {
                "/v1/audio/translations"
            };
            transcribe(path, &minute)
        })
        .collect();
    let answers = held(&mut gate, calls).await;
    assert_eq!(
        passed(&answers),
        1,
        "a minute of audio at $0.006 a minute holds $0.006 of a $0.01 budget: {:?}",
        answers.iter().map(|a| a.status).collect::<Vec<_>>()
    );
    for a in answers.iter().filter(|a| a.status != StatusCode::OK) {
        assert_eq!(a.status, StatusCode::TOO_MANY_REQUESTS, "{}", a.text());
        assert_eq!(a.header("retry-after"), Some("1"), "{}", a.text());
    }
    let lim = lim["id"].as_str().unwrap();
    used(&env, lim, "0.006").await;

    let r = transcribe("/v1/audio/transcriptions", &held_wav(&gate, 60_000)).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "This request could exceed this key's daily spend budget of 0.01 USD; send shorter audio."
    );
    let r = transcribe("/v1/audio/transcriptions", &held_wav(&gate, 30_000)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    used(&env, lim, "0.009").await;
}

#[tokio::test]
async fn a_token_rate_takes_a_grok_5_request_by_its_own_output_limit() {
    let env = common::v1::env(None, None).await;
    let r = env
        .app
        .post(
            &format!("/orgs/{}/credentials", env.owner.org_id),
            json!({ "provider": "xai", "name": "SpaceX", "secret": "xai-test-output-limit-00000000000000" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    add_model(&env, "xai", "grok-4.7").await;
    let r = env
        .app
        .post(
            &format!("{}/models", base(&env)),
            json!({
                "provider": "xai", "model_id": "grok-5-beta", "custom": true,
                "overrides": {
                    "input_modalities": ["text"], "output_modalities": ["text"],
                    "context_limit": 576000, "output_limit": 128000, "reasoning": true,
                    "input_price": "1", "output_price": "3", "egress_dialect": "openai_responses"
                }
            }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let (secret, id) = key_of(&env, "k", json!({})).await;
    limit(&env, json!({ "level": "key", "key": id, "kind": "token_rate", "period": "minute", "amount": 10000 })).await;
    let ask = |model: &'static str, max: Option<u64>| {
        let mut body = json!({ "model": model, "input": "Hi" });
        if let Some(max) = max {
            body["max_output_tokens"] = json!(max);
        }
        call(&env, "/v1/responses", Some(&secret), false, Some(body))
    };
    let r = ask("grok-5-beta", Some(1000)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    for (model, max) in [("grok-5-beta", None), ("grok-4.7", Some(1000))] {
        let r = ask(model, max).await;
        assert_eq!(
            r.status,
            StatusCode::TOO_MANY_REQUESTS,
            "{model}: {}",
            r.text()
        );
        assert_eq!(
            r.json()["error"]["message"],
            "This request could exceed this key's token rate of 10000 tokens per minute; ask for fewer output tokens.",
            "{model}"
        );
    }
}

// QwenCloud bills its ASR models by the second of audio at chat completions too.
#[tokio::test]
async fn parallel_chat_requests_billed_by_their_audio_never_overrun_a_spend_budget() {
    use super::provider_alibaba::{data_url_part, heard, wav_part};
    let env = common::v1::env(None, Some(&[common::RACING])).await;
    let r = env
        .app
        .post(
            &format!("/orgs/{}/credentials", env.owner.org_id),
            json!({ "provider": "alibaba", "name": "QwenCloud", "secret": "sk-test-qwencloud-budget-0000000000000" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    add_model(&env, "alibaba", "qwen3-asr-flash").await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "day", "amount": "0.003" })).await;
    let ask = |audio: Value, also: String| {
        let secret = secret.clone();
        let env = &env;
        async move {
            call(
                env,
                "/v1/chat/completions",
                Some(&secret),
                false,
                Some(heard("qwen3-asr-flash", audio, &also)),
            )
            .await
        }
    };
    let mut gate = env.mock.gate();
    let calls = (0..6)
        .map(|_| ask(wav_part(60_000), gate.marker()))
        .collect();
    let answers = held(&mut gate, calls).await;
    assert_eq!(
        passed(&answers),
        1,
        "a minute at $0.000035 a second holds $0.0021 of a $0.003 budget: {:?}",
        answers.iter().map(|a| a.status).collect::<Vec<_>>()
    );
    for a in answers.iter().filter(|a| a.status != StatusCode::OK) {
        assert_eq!(a.status, StatusCode::TOO_MANY_REQUESTS, "{}", a.text());
    }
    let lim = lim["id"].as_str().unwrap();
    used(&env, lim, "0.0021").await;

    let r = ask(wav_part(20_000), String::new()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    used(&env, lim, "0.0028").await;

    for audio in [wav_part(60_000), data_url_part(60_000)] {
        let r = ask(audio, String::new()).await;
        assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
        assert_eq!(
            r.json()["error"]["message"],
            "This request could exceed this key's daily spend budget of 0.003 USD; send shorter audio."
        );
    }

    // Audio Kaeso can't read has no bound: it runs when nothing else does, at an unknown cost.
    let r = ask(
        json!({ "data": "https://example.com/memo.wav" }),
        String::new(),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-cost"), Some("unknown"));
    used(&env, lim, "0.0028").await;

    // Such audio leaves spend unbounded, not tokens: qwen3-asr-flash may answer 4,096 tokens.
    let (capped, id) = key_of(&env, "capped", json!({})).await;
    limit(&env, json!({ "level": "key", "key": id, "kind": "token_rate", "period": "minute", "amount": 50 })).await;
    let before = env.mock.received().len();
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&capped),
        false,
        Some(heard(
            "qwen3-asr-flash",
            json!({ "data": "https://example.com/memo.wav" }),
            "",
        )),
    )
    .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert_eq!(env.mock.received().len(), before, "nothing was sent");

    // A model without an output limit or an output price bounds spend by its audio alone.
    add_model(&env, "alibaba", "qwen-audio-3.0-asr-flash").await;
    let (small, id) = key_of(&env, "small", json!({})).await;
    limit(&env, json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "day", "amount": "0.001" })).await;
    let ask_small = |ms: u32, also: String| {
        let small = small.clone();
        let env = &env;
        async move {
            call(
                env,
                "/v1/chat/completions",
                Some(&small),
                false,
                Some(heard("qwen-audio-3.0-asr-flash", wav_part(ms), &also)),
            )
            .await
        }
    };
    let r = ask_small(60_000, String::new()).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "This request could exceed this key's daily spend budget of 0.001 USD; send shorter audio."
    );
    assert_eq!(env.mock.received().len(), before, "nothing was sent");
    let mut gate = env.mock.gate();
    let calls = (0..4).map(|_| ask_small(20_000, gate.marker())).collect();
    let answers = held(&mut gate, calls).await;
    assert_eq!(
        passed(&answers),
        1,
        "20 s at $0.000035 a second holds $0.0007 of a $0.001 budget: {:?}",
        answers.iter().map(|a| a.status).collect::<Vec<_>>()
    );
    for a in answers.iter().filter(|a| a.status != StatusCode::OK) {
        assert_eq!(a.status, StatusCode::TOO_MANY_REQUESTS, "{}", a.text());
        assert_eq!(a.header("retry-after"), Some("1"), "{}", a.text());
    }
}

#[tokio::test]
async fn parallel_voice_changes_never_overrun_a_spend_budget() {
    let env = common::v1::env(None, Some(&[common::RACING])).await;
    let r = env
        .app
        .post(
            &format!("/orgs/{}/credentials", env.owner.org_id),
            json!({ "provider": "elevenlabs", "name": "elevenlabs", "secret": "sk_test-elevenlabs-limits-00000000000000000" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    add_model(&env, "elevenlabs", "eleven_multilingual_sts_v2").await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "day", "amount": "0.1" })).await;
    let mut gate = env.mock.gate();
    let clip = held_wav(&gate, 30_000);
    let calls = (0..5)
        .map(|_| {
            upload(
                &env,
                &secret,
                "/v1/voice-changer/hpp4J3VqNfWAUOO0d1Us",
                &[("model_id", "eleven_multilingual_sts_v2")],
                ("audio", &clip),
            )
        })
        .collect();
    let answers = held(&mut gate, calls).await;
    assert_eq!(
        passed(&answers),
        1,
        "half a minute of audio at $0.12 a minute holds $0.06 of a $0.1 budget: {:?}",
        answers.iter().map(|a| a.status).collect::<Vec<_>>()
    );
    used(&env, lim["id"].as_str().unwrap(), "0.06").await;
}

// An M4A file whose movie header states `stated_ms`, followed by `media` bytes of audio.
pub(crate) fn m4a(stated_ms: u32, media: usize) -> Vec<u8> {
    let boxed = |kind: &[u8; 4], body: &[u8]| {
        let mut b = u32::try_from(body.len() + 8)
            .unwrap()
            .to_be_bytes()
            .to_vec();
        b.extend_from_slice(kind);
        b.extend_from_slice(body);
        b
    };
    let mut mvhd = vec![0u8; 12];
    mvhd.extend_from_slice(&1000u32.to_be_bytes());
    mvhd.extend_from_slice(&stated_ms.to_be_bytes());
    let mut file = boxed(b"ftyp", b"M4A \0\0\0\0");
    file.extend(boxed(b"moov", &boxed(b"mvhd", &mvhd)));
    file.extend(boxed(b"mdat", &vec![0u8; media]));
    file
}

#[tokio::test]
async fn voice_changes_of_audio_whose_length_is_unknown_count_against_a_spend_budget() {
    let env = common::v1::env(None, None).await;
    let r = env
        .app
        .post(
            &format!("/orgs/{}/credentials", env.owner.org_id),
            json!({ "provider": "elevenlabs", "name": "elevenlabs", "secret": "sk_test-elevenlabs-limits-00000000000000000" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    add_model(&env, "elevenlabs", "eleven_multilingual_sts_v2").await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "day", "amount": "0.1" })).await;
    // 12,060 bytes stating a tenth of a second: too short to believe, and at most 24.12 seconds.
    let clip = m4a(100, 12_000);
    let send = || {
        upload(
            &env,
            &secret,
            "/v1/voice-changer/hpp4J3VqNfWAUOO0d1Us",
            &[("model_id", "eleven_multilingual_sts_v2")],
            ("audio", &clip),
        )
    };
    assert_eq!(send().await.status, StatusCode::OK);
    used(&env, lim["id"].as_str().unwrap(), "0.04824").await;
    assert_eq!(send().await.status, StatusCode::OK);
    used(&env, lim["id"].as_str().unwrap(), "0.09648").await;
    let third = send().await;
    assert_eq!(
        third.status,
        StatusCode::TOO_MANY_REQUESTS,
        "24.12 seconds at $0.12 a minute no longer fit: {}",
        third.text()
    );
}

#[tokio::test]
async fn parallel_transcriptions_of_links_run_alone_under_a_spend_budget_without_history() {
    let env = common::v1::env(None, Some(&[common::RACING])).await;
    let r = env
        .app
        .post(
            &format!("/orgs/{}/credentials", env.owner.org_id),
            json!({ "provider": "elevenlabs", "name": "elevenlabs", "secret": "sk_test-elevenlabs-limits-00000000000000000" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    add_model(&env, "elevenlabs", "scribe_v2").await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    limit(&env, json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "day", "amount": "10" })).await;
    let mut gate = env.mock.gate();
    let link = format!("https://example.com/memo.wav?note={}", gate.marker());
    let fields = [
        ("model_id", "scribe_v2"),
        ("cloud_storage_url", link.as_str()),
    ];
    let calls = (0..5).map(|_| linked(&env, &secret, &fields)).collect();
    let answers = held(&mut gate, calls).await;
    assert_eq!(
        passed(&answers),
        1,
        "audio of unknown length can't be bounded: {:?}",
        answers.iter().map(Answer::text).collect::<Vec<_>>()
    );
    for a in answers.iter().filter(|a| a.status != StatusCode::OK) {
        assert_eq!(a.status, StatusCode::TOO_MANY_REQUESTS, "{}", a.text());
        assert_eq!(a.header("retry-after"), Some("1"), "{}", a.text());
    }
}

async fn linked(env: &Env, key: &str, fields: &[(&str, &str)]) -> Answer {
    let mut body = Vec::new();
    for (name, value) in fields {
        body.extend_from_slice(
            format!("--kb\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n")
                .as_bytes(),
        );
    }
    body.extend_from_slice(b"--kb--\r\n");
    let req = axum::http::Request::builder()
        .uri("/v1/speech-to-text")
        .method("POST")
        .header("xi-api-key", key)
        .header("content-type", "multipart/form-data; boundary=kb")
        .body(axum::body::Body::from(body))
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

fn held_at(gate: &Gate, text: &str) -> Value {
    capped(&format!("{text} {}", gate.marker()), MOCK_OUTPUT_TOKENS)
}

async fn wave(env: &Env, key: &str, n: usize) -> Vec<Answer> {
    wave_of(env, key, n, 256).await.0
}

async fn wave_of(env: &Env, key: &str, n: usize, max_tokens: u64) -> (Vec<Answer>, i64) {
    let mut gate = env.mock.gate();
    let body = capped(&format!("Hi {}", gate.marker()), max_tokens);
    let most = worst(&body);
    let calls = (0..n)
        .map(|_| call(env, "/v1/messages", Some(key), true, Some(body.clone())))
        .collect();
    (held(&mut gate, calls).await, most)
}

// Holds every call that reaches the provider until each call has either arrived there or been
// answered, so all of them are in flight at once.
async fn held<F: std::future::Future<Output = Answer>>(
    gate: &mut Gate,
    calls: Vec<F>,
) -> Vec<Answer> {
    let n = calls.len();
    let mut calls: FuturesUnordered<_> = calls.into_iter().collect();
    let mut answers = Vec::with_capacity(n);
    let mut opened = false;
    while answers.len() < n {
        if !opened && gate.arrived() + answers.len() == n {
            gate.open();
            opened = true;
        }
        tokio::select! {
            Some(answer) = calls.next() => answers.push(answer),
            () = gate.next_arrival(), if !opened => {}
        }
    }
    answers
}

fn passed(answers: &[Answer]) -> usize {
    answers
        .iter()
        .filter(|a| a.status == StatusCode::OK)
        .count()
}

pub(crate) async fn lose_valkey(env: &Env) {
    let mut conn = env.services.valkey.conn();
    let keys: Vec<String> = redis::cmd("KEYS")
        .arg(format!("{}*", env.services.valkey_prefix))
        .query_async(&mut conn)
        .await
        .unwrap();
    for k in keys {
        let _: () = redis::cmd("DEL")
            .arg(k)
            .query_async(&mut conn)
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn a_rebuilt_budget_reserves_at_least_the_period_average() {
    use kaeso_core::clock::Clock;
    let env = common::v1::env(None, None).await;
    let id = common::uuid;
    let (secret, key) = key_of(&env, "k", json!({})).await;
    kaeso_store::pg::limits::add_usage(
        &env.app.state.pg,
        &[kaeso_store::pg::limits::UsageRow {
            day: env.app.clock.now().date(),
            quarter: None,
            org_id: id(&env.owner.org_id),
            project_id: id(&env.project),
            user_id: Some(id(&env.owner.user_id)),
            service_account_id: None,
            api_key_id: Some(id(&key)),
            catalogue_model_id: None,
            model_id: "claude-haiku-4-5".into(),
            provider: "anthropic".into(),
            ingress_dialect: String::new(),
            egress_dialect: String::new(),
            credential_id: None,
            source_id: None,
            requests: 5,
            errors: 0,
            input_tokens: 200,
            output_tokens: 300,
            cache_read_tokens: 0,
            cache_write_tokens: 0,
            reasoning_tokens: 0,
            cost: rust_decimal::Decimal::ZERO,
            media: Default::default(),
        }],
    )
    .await
    .unwrap();
    limit(&env, json!({ "level": "key", "key": key, "kind": "token_budget", "period": "day", "amount": 500 + 3 * 100 + 99 })).await;
    let (answers, most) = wave_of(&env, &secret, 4, 1).await;
    assert!(most < 100, "{most}");
    assert_eq!(
        passed(&answers),
        3,
        "{:?}",
        answers.iter().map(Answer::text).collect::<Vec<_>>()
    );
}

#[tokio::test]
async fn a_new_period_reserves_at_least_the_recent_average() {
    use kaeso_core::clock::Clock;
    let env = common::v1::env(None, None).await;
    let id = common::uuid;
    let (secret, key) = key_of(&env, "k", json!({})).await;
    let yesterday = env.app.clock.now().date() - time::Duration::days(1);
    kaeso_store::pg::limits::add_usage(
        &env.app.state.pg,
        &[kaeso_store::pg::limits::UsageRow {
            day: yesterday,
            quarter: None,
            org_id: id(&env.owner.org_id),
            project_id: id(&env.project),
            user_id: Some(id(&env.owner.user_id)),
            service_account_id: None,
            api_key_id: Some(id(&key)),
            catalogue_model_id: None,
            model_id: "claude-haiku-4-5".into(),
            provider: "anthropic".into(),
            ingress_dialect: String::new(),
            egress_dialect: String::new(),
            credential_id: None,
            source_id: None,
            requests: 40,
            errors: 30,
            input_tokens: 200,
            output_tokens: 300,
            cache_read_tokens: 0,
            cache_write_tokens: 0,
            reasoning_tokens: 0,
            cost: rust_decimal::Decimal::ZERO,
            media: Default::default(),
        }],
    )
    .await
    .unwrap();
    limit(&env, json!({ "level": "key", "key": key, "kind": "token_budget", "period": "day", "amount": 200 })).await;
    let (answers, most) = wave_of(&env, &secret, 9, 1).await;
    assert!(most < 50, "{most}");
    assert_eq!(
        passed(&answers),
        4,
        "{:?}",
        answers.iter().map(Answer::text).collect::<Vec<_>>()
    );
    let (fresh, fresh_id) = key_of(&env, "fresh", json!({})).await;
    limit(&env, json!({ "level": "key", "key": fresh_id, "kind": "token_budget", "period": "day", "amount": 200 })).await;
    let (answers, most) = wave_of(&env, &fresh, 9, 1).await;
    assert_eq!(
        passed(&answers),
        usize::try_from(200 / most).unwrap().min(9),
        "{:?}",
        answers.iter().map(Answer::text).collect::<Vec<_>>()
    );
    assert!(
        answers
            .iter()
            .filter(|a| a.status == StatusCode::TOO_MANY_REQUESTS)
            .all(|a| a.header("retry-after") == Some("1"))
    );
}

#[tokio::test]
async fn token_rates_count_a_request_when_it_ends() {
    let env = common::v1::env(None, None).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    limit(&env, json!({ "level": "key", "key": id, "kind": "token_rate", "period": "minute", "amount": 80 })).await;
    let mut gate = env.mock.gate();
    let long = call(
        &env,
        "/v1/messages",
        Some(&secret),
        true,
        Some(held_at(&gate, "Long")),
    );
    let advance = async {
        gate.wait_for(1).await;
        env.app.clock.advance(time::Duration::seconds(61));
        gate.open();
    };
    let (answer, ()) = tokio::join!(long, advance);
    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
    assert_eq!(
        ask(&env, &secret).await.status,
        StatusCode::TOO_MANY_REQUESTS
    );
}

#[tokio::test]
async fn without_valkey_hard_budgets_fail_closed_and_the_rest_open() {
    let env = common::v1::env(None, None).await;
    let (rated, rated_id) = key_of(&env, "rated", json!({})).await;
    let (budgeted, budgeted_id) = key_of(&env, "budgeted", json!({})).await;
    limit(&env, json!({ "level": "key", "key": rated_id, "kind": "request_rate", "period": "minute", "amount": 100 })).await;
    limit(&env, json!({ "level": "key", "key": budgeted_id, "kind": "spend_budget", "period": "month", "amount": 10 })).await;
    let soft = key_of(&env, "soft", json!({})).await;
    limit(&env, json!({ "level": "key", "key": soft.1, "kind": "token_budget", "period": "month", "amount": 1000, "hard": false })).await;
    let down = common::App::start_with(
        &env.services,
        &[
            ("KAESO_VALKEY_URL", "redis://127.0.0.1:1"),
            (
                "KAESO_PROVIDERS_OPENAI_BASE_URL",
                env.mock.base_url.as_str(),
            ),
            (
                "KAESO_PROVIDERS_ANTHROPIC_BASE_URL",
                env.mock.base_url.as_str(),
            ),
        ],
    )
    .await;
    let ask_down = |key: String| {
        let down = &down;
        async move {
            call_app(
                down,
                "/v1/messages",
                Some(&key),
                true,
                Some(messages("claude-haiku-4-5", "Hi")),
            )
            .await
        }
    };
    assert_eq!(
        ask_down(rated).await.status,
        StatusCode::OK,
        "rates fail open"
    );
    assert_eq!(
        ask_down(soft.0).await.status,
        StatusCode::OK,
        "soft budgets fail open"
    );
    let r = ask_down(budgeted.clone()).await;
    assert_eq!(r.status.as_u16(), 529, "{}", r.text());
    assert_eq!(r.json()["error"]["type"], "overloaded_error");
    assert!(r.text().contains("hard budget"));
    assert_eq!(r.header("retry-after"), Some("5"));
    let r = call_app(
        &down,
        "/v1/chat/completions",
        Some(&budgeted),
        false,
        Some(chat("claude-haiku-4-5", "Hi")),
    )
    .await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE, "{}", r.text());
    assert_eq!(r.json()["error"]["type"], "service_unavailable_error");
    assert_eq!(r.header("retry-after"), Some("5"));
}

async fn make_free(env: &Env, model: &str) {
    let models = env
        .app
        .get(&format!("{}/models", base(env)), &env.owner.cookie)
        .await;
    let id = models.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["model_id"] == model)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let zero = json!({ "overrides": { "input_price": "0", "output_price": "0", "cache_read_price": "0", "cache_write_price": "0" } });
    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("{}/models/{id}", base(env)),
            Some(zero),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
}

#[tokio::test]
async fn a_spend_budget_refuses_a_model_without_a_price_and_takes_kpmrs_free_one() {
    let mut feed = common::kpmr::built_in();
    common::kpmr::model(&mut feed, "openai", "gpt-4o-mini")["pricing"] =
        json!({ "unit": "usd_per_million_tokens", "input": null, "output": null });
    common::kpmr::model(&mut feed, "openai", "gpt-4o")["pricing"] =
        json!({ "unit": "usd_per_million_tokens", "input": "0", "output": "0" });
    let url = common::kpmr::serve(common::kpmr::Served::new(feed.to_string())).await;
    let env = common::v1::env(None, Some(&[("KAESO_KPMR_URL", url.as_str())])).await;
    kaeso_server::services::kpmr::sync(&env.app.state)
        .await
        .unwrap();
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let chat = |model: &'static str| {
        let (env, secret) = (&env, &secret);
        async move {
            call(
                env,
                "/v1/chat/completions",
                Some(secret),
                false,
                Some(common::v1::chat(model, "Hi")),
            )
            .await
        }
    };
    assert_eq!(
        chat("gpt-4o-mini").await.status,
        StatusCode::OK,
        "no budget, no check"
    );
    limit(&env, json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "month", "amount": 1 })).await;
    env.mock.clear();
    let r = chat("gpt-4o-mini").await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.text());
    assert_eq!(r.json()["error"]["param"], "model");
    assert_eq!(
        r.json()["error"]["message"],
        "This key has a spend budget that can't price `gpt-4o-mini`; ask an admin."
    );
    assert!(env.mock.received().is_empty());
    assert_eq!(
        chat("gpt-4o").await.status,
        StatusCode::OK,
        "KPMR's price of zero is a free model"
    );
    make_free(&env, "gpt-4o-mini").await;
    assert_eq!(
        chat("gpt-4o-mini").await.status,
        StatusCode::OK,
        "a price of zero set by hand is a free model"
    );
}

#[tokio::test]
async fn a_free_model_runs_requests_side_by_side_under_a_hard_spend_budget() {
    let env = common::v1::env(None, Some(&[common::RACING])).await;
    make_free(&env, "claude-haiku-4-5").await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "month", "amount": 1 })).await;
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
    let answers = wave(&env, &secret, 2).await;
    assert_eq!(
        passed(&answers),
        2,
        "{:?}",
        answers.iter().map(Answer::text).collect::<Vec<_>>()
    );
    used(&env, lim["id"].as_str().unwrap(), "0").await;
    env.app.state.in_flight.settled().await;
    kaeso_server::services::usage::flush(&env.app.state)
        .await
        .unwrap();
    lose_valkey(&env).await;
    let answers = wave(&env, &secret, 2).await;
    assert_eq!(
        passed(&answers),
        2,
        "{:?}",
        answers.iter().map(Answer::text).collect::<Vec<_>>()
    );
}

#[tokio::test]
async fn a_request_without_an_output_bound_runs_alone_under_a_fresh_budget() {
    use kaeso_core::clock::Clock;
    use kaeso_server::model_api::hooks::{Admission, Caller, Limits};
    let env = common::v1::env(None, None).await;
    let state = &env.app.state;
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    let org: kaeso_core::id::OrgId = env.owner.org_id.parse().unwrap();
    let admit = |key: uuid::Uuid, bounded: bool| {
        let admission = Admission {
            request_id: kaeso_core::id::RequestId::new(),
            caller: Caller {
                org_id: org.uuid(),
                project_id: project.uuid(),
                key_id: Some(key),
                user_id: None,
                service_account_id: None,
            },
            catalogue_model_id: uuid::Uuid::nil(),
            model_id: String::new(),
            further: Vec::new(),
            provider: Default::default(),
            kind: kaeso_kpp::RequestKind::Generate,
            at: env.app.clock.now(),
            timeout: Duration::from_secs(600),
            worst: kaeso_core::limits::WorstCase {
                output: 0,
                tokens: 10,
                nano_usd: 1_000,
                bounded,
                requests: 1,
            },
            spend_bounded: bounded,
            unpriced: None,
            sends_audio: false,
            runs_searches: false,
            session: None,
        };
        async move {
            let limits = kaeso_server::services::limits::ValkeyLimits;
            limits.admit(state, &admission).await.map(|_| ())
        }
    };
    for (name, bounded) in [("unbounded", false), ("bounded", true)] {
        let (_, id) = key_of(&env, name, json!({})).await;
        limit(&env, json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "month", "amount": 1 })).await;
        let key: kaeso_core::id::ApiKeyId = id.parse().unwrap();
        assert_eq!(admit(key.uuid(), bounded).await, Ok(()), "{name}");
        let second = admit(key.uuid(), bounded).await;
        if bounded {
            assert_eq!(second, Ok(()));
        } else {
            let r = second.unwrap_err();
            assert_eq!(
                (r.status, r.retry_after),
                (429, Some(Duration::from_secs(1)))
            );
            assert!(
                r.message.contains("nearly used up by requests in progress"),
                "{}",
                r.message
            );
        }
    }
}

pub(crate) async fn admit_alone(
    env: &Env,
    key: &str,
    at: time::OffsetDateTime,
    worst: kaeso_core::limits::WorstCase,
    request_id: RequestId,
) -> Result<(), kaeso_server::model_api::hooks::Refusal> {
    use kaeso_server::model_api::hooks::{Admission, Limits};
    let key: kaeso_core::id::ApiKeyId = key.parse().unwrap();
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    let org: kaeso_core::id::OrgId = env.owner.org_id.parse().unwrap();
    let admission = Admission {
        request_id,
        caller: caller(org.uuid(), project.uuid(), key.uuid()),
        catalogue_model_id: uuid::Uuid::nil(),
        model_id: String::new(),
        further: Vec::new(),
        provider: Default::default(),
        kind: kaeso_kpp::RequestKind::Generate,
        at,
        timeout: Duration::from_secs(600),
        spend_bounded: worst.bounded,
        worst,
        unpriced: None,
        sends_audio: false,
        runs_searches: false,
        session: None,
    };
    kaeso_server::services::limits::ValkeyLimits
        .admit(&env.app.state, &admission)
        .await
        .map(|_| ())
}

pub(crate) fn caller(
    org: uuid::Uuid,
    project: uuid::Uuid,
    key: uuid::Uuid,
) -> kaeso_server::model_api::hooks::Caller {
    kaeso_server::model_api::hooks::Caller {
        org_id: org,
        project_id: project,
        key_id: Some(key),
        user_id: None,
        service_account_id: None,
    }
}

#[tokio::test]
async fn a_bounded_request_that_could_cross_a_hard_limit_is_refused_even_alone() {
    use kaeso_core::clock::Clock;
    use kaeso_core::limits::WorstCase;
    let env = common::v1::env(None, None).await;
    let at = env.app.clock.now();
    let over = WorstCase {
        output: 0,
        tokens: 150,
        nano_usd: 2_000_000_000,
        bounded: true,
        requests: 1,
    };
    for (name, kind, period, amount, message) in [
        (
            "spend",
            "spend_budget",
            "month",
            1,
            "This request could exceed this key's monthly spend budget of 1 USD; ask for fewer output tokens.",
        ),
        (
            "tokens",
            "token_rate",
            "minute",
            100,
            "This request could exceed this key's token rate of 100 tokens per minute; ask for fewer output tokens.",
        ),
    ] {
        let (_, id) = key_of(&env, name, json!({})).await;
        limit(
            &env,
            json!({ "level": "key", "key": id, "kind": kind, "period": period, "amount": amount }),
        )
        .await;
        let r = admit_alone(&env, &id, at, over, RequestId::new())
            .await
            .unwrap_err();
        assert_eq!((r.status, r.retry_after), (429, None), "{name}");
        assert_eq!(r.message, message);
        assert_eq!(
            admit_alone(
                &env,
                &id,
                at,
                WorstCase {
                    output: 0,
                    bounded: false,
                    ..over
                },
                RequestId::new(),
            )
            .await,
            Ok(()),
            "{name}: without an output bound a request alone still runs"
        );
    }
}

#[tokio::test]
async fn a_bounded_request_waits_until_the_token_rate_has_room_for_it() {
    use kaeso_core::clock::Clock;
    use kaeso_core::limits::WorstCase;
    let env = common::v1::env(None, None).await;
    let (_, id) = key_of(&env, "rated", json!({})).await;
    limit(&env, json!({ "level": "key", "key": id, "kind": "token_rate", "period": "minute", "amount": 100 })).await;
    let worst = WorstCase {
        output: 0,
        tokens: 60,
        nano_usd: 0,
        bounded: true,
        requests: 1,
    };
    let at = env.app.clock.now();
    let first = RequestId::new();
    assert_eq!(admit_alone(&env, &id, at, worst, first).await, Ok(()));
    let key: kaeso_core::id::ApiKeyId = id.parse().unwrap();
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    let org: kaeso_core::id::OrgId = env.owner.org_id.parse().unwrap();
    kaeso_server::services::limits::charge(
        &env.app.state,
        &caller(org.uuid(), project.uuid(), key.uuid()),
        kaeso_core::limits::Target::new(uuid::Uuid::nil(), "", ""),
        None,
        (&first.to_string(), at),
        kaeso_server::services::limits::Charge {
            tokens: 60,
            input: 20,
            output: 40,
            cache_read: 0,
            cache_write: 0,
            nano_usd: 0,
            succeeded: true,
            requests: 1,
            tool_calls: 0,
            write: uuid::Uuid::nil(),
        },
    )
    .await
    .unwrap();
    let r = admit_alone(&env, &id, at, worst, RequestId::new())
        .await
        .unwrap_err();
    assert_eq!(
        (r.status, r.retry_after),
        (429, Some(Duration::from_secs(60)))
    );
    assert_eq!(
        r.message,
        "Rate limit reached: this key's token rate of 100 tokens per minute; retry in 1 minute."
    );
    env.app.clock.advance(time::Duration::seconds(61));
    assert_eq!(
        admit_alone(&env, &id, env.app.clock.now(), worst, RequestId::new()).await,
        Ok(())
    );
}

#[tokio::test]
async fn requests_count_as_in_flight_for_as_long_as_their_model_may_take() {
    use kaeso_server::model_api::hooks::{Admission, Caller, Limits};
    let env = common::v1::env(None, None).await;
    let state = &env.app.state;
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    let org: kaeso_core::id::OrgId = env.owner.org_id.parse().unwrap();
    let admit = |key: uuid::Uuid, at: time::OffsetDateTime, timeout: u64| {
        let admission = Admission {
            request_id: kaeso_core::id::RequestId::new(),
            caller: Caller {
                org_id: org.uuid(),
                project_id: project.uuid(),
                key_id: Some(key),
                user_id: None,
                service_account_id: None,
            },
            catalogue_model_id: uuid::Uuid::nil(),
            model_id: String::new(),
            further: Vec::new(),
            provider: Default::default(),
            kind: kaeso_kpp::RequestKind::Generate,
            at,
            timeout: Duration::from_secs(timeout),
            worst: kaeso_core::limits::WorstCase {
                output: 0,
                tokens: 0,
                nano_usd: 600_000_000,
                bounded: true,
                requests: 1,
            },
            spend_bounded: true,
            unpriced: None,
            sends_audio: false,
            runs_searches: false,
            session: None,
        };
        async move {
            let limits = kaeso_server::services::limits::ValkeyLimits;
            limits.admit(state, &admission).await.map(|_| ())
        }
    };
    use kaeso_core::clock::Clock;
    let at = env.app.clock.now();
    for (name, timeout, later, refused) in [("long", 3600, 1200, true), ("short", 600, 901, false)]
    {
        let (_, id) = key_of(&env, name, json!({})).await;
        limit(&env, json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "total", "amount": 1 })).await;
        let key: kaeso_core::id::ApiKeyId = id.parse().unwrap();
        assert_eq!(admit(key.uuid(), at, timeout).await, Ok(()));
        let next = admit(key.uuid(), at + time::Duration::seconds(later), 600).await;
        if refused {
            let r = next.unwrap_err();
            assert_eq!(
                (r.status, r.retry_after),
                (429, Some(Duration::from_secs(1))),
                "{r:?}"
            );
        } else {
            assert_eq!(next, Ok(()), "{name}");
        }
    }
}

#[tokio::test]
async fn open_reservations_are_totalled_as_they_come_go_and_expire() {
    use kaeso_server::model_api::hooks::{Admission, Caller, Limits};
    let env = common::v1::env(None, None).await;
    let state = &env.app.state;
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    let org: kaeso_core::id::OrgId = env.owner.org_id.parse().unwrap();
    let (_, id) = key_of(&env, "totalled", json!({})).await;
    let key: kaeso_core::id::ApiKeyId = id.parse().unwrap();
    let budget = limit(&env, json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "total", "amount": 1 })).await;
    let limit_id: kaeso_core::id::LimitId = budget["id"].as_str().unwrap().parse().unwrap();
    let counter = state.valkey.key(&format!("lim:{}:total", limit_id.uuid()));
    let admit = |at: time::OffsetDateTime| {
        let admission = Admission {
            request_id: kaeso_core::id::RequestId::new(),
            caller: Caller {
                org_id: org.uuid(),
                project_id: project.uuid(),
                key_id: Some(key.uuid()),
                user_id: None,
                service_account_id: None,
            },
            catalogue_model_id: uuid::Uuid::nil(),
            model_id: String::new(),
            further: Vec::new(),
            provider: Default::default(),
            kind: kaeso_kpp::RequestKind::Generate,
            at,
            timeout: Duration::from_secs(600),
            worst: kaeso_core::limits::WorstCase {
                output: 0,
                tokens: 0,
                nano_usd: 100_000_000,
                bounded: true,
                requests: 1,
            },
            spend_bounded: true,
            unpriced: None,
            sends_audio: false,
            runs_searches: false,
            session: None,
        };
        async move {
            let limits = kaeso_server::services::limits::ValkeyLimits;
            limits.admit(state, &admission).await.map(|_| ())
        }
    };
    let valkey = &env.services.valkey;
    let totals = || {
        let reservations = format!("{counter}:r");
        async move {
            let mut conn = valkey.conn();
            let fields: std::collections::HashMap<String, i64> = redis::cmd("HGETALL")
                .arg(&reservations)
                .query_async(&mut conn)
                .await
                .unwrap();
            let summed: i64 = fields
                .iter()
                .filter(|(f, _)| !f.starts_with('#'))
                .map(|(_, v)| v)
                .sum();
            (
                fields.get("#held").copied(),
                fields.get("#n").copied(),
                summed,
            )
        }
    };
    use kaeso_core::clock::Clock;
    let at = env.app.clock.now();

    for _ in 0..10 {
        assert_eq!(admit(at).await, Ok(()));
    }
    assert!(
        admit(at).await.is_err(),
        "ten reservations of $0.10 fill $1"
    );
    assert_eq!(
        totals().await,
        (Some(1_000_000_000), Some(10), 1_000_000_000)
    );

    let later = at + time::Duration::seconds(901);
    assert_eq!(admit(later).await, Ok(()), "the first ten expired");
    assert_eq!(totals().await, (Some(100_000_000), Some(1), 100_000_000));

    let mut conn = env.services.valkey.conn();
    let older = "written-by-an-older-release";
    let _: () = redis::cmd("ZADD")
        .arg(format!("{counter}:f"))
        .arg(later.unix_timestamp() + 900)
        .arg(older)
        .query_async(&mut conn)
        .await
        .unwrap();
    let _: () = redis::cmd("HSET")
        .arg(format!("{counter}:r"))
        .arg(older)
        .arg(800_000_000)
        .query_async(&mut conn)
        .await
        .unwrap();
    assert_eq!(admit(later).await, Ok(()), "$0.90 of $1 held");
    assert!(
        admit(later).await.is_err(),
        "the reservation the total missed still counts"
    );
    assert_eq!(
        totals().await,
        (Some(1_000_000_000), Some(3), 1_000_000_000)
    );
}

#[tokio::test]
async fn requests_are_refused_while_the_limits_cannot_be_loaded() {
    let env = common::v1::env(None, None).await;
    let ask = || {
        call(
            &env,
            "/v1/messages",
            Some(&env.key),
            true,
            Some(messages("claude-haiku-4-5", "Hi")),
        )
    };
    assert_eq!(ask().await.status, StatusCode::OK);
    env.app.state.in_flight.settled().await;
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    kaeso_server::services::limits::forget(&env.app.state, project.uuid()).await;
    env.app.state.pg.close().await;
    let refused = ask().await;
    assert_eq!(refused.status.as_u16(), 529, "{}", refused.text());
    assert_eq!(refused.json()["error"]["type"], "overloaded_error");
    assert_eq!(refused.header("retry-after"), Some("5"));
    assert!(
        refused.json()["error"]["message"]
            .as_str()
            .unwrap()
            .contains("cannot check this project's limits"),
        "{:?}",
        refused.json()
    );
}

fn total_counter(env: &Env, limit: &Value) -> String {
    let id: kaeso_core::id::LimitId = limit["id"].as_str().unwrap().parse().unwrap();
    env.app
        .state
        .valkey
        .key(&format!("lim:{}:total", id.uuid()))
}

async fn counted(env: &Env, counter: &str) -> Option<i64> {
    let mut conn = env.services.valkey.conn();
    redis::cmd("HGET")
        .arg(counter)
        .arg("v")
        .query_async(&mut conn)
        .await
        .unwrap()
}

async fn answer_with_outage_in_flight(env: &Env, secret: &str, outage: impl FnOnce()) -> Answer {
    let mut gate = env.mock.gate();
    let held = call(
        env,
        "/v1/messages",
        Some(secret),
        true,
        Some(held_at(&gate, "Hi")),
    );
    let disturb = async {
        gate.wait_for(1).await;
        outage();
        gate.open();
    };
    tokio::join!(held, disturb).0
}

#[tokio::test]
async fn a_budget_charge_lost_to_a_valkey_outage_is_counted_before_the_next_request() {
    let valkey = common::flaky_valkey::FlakyValkey::start().await;
    let env = common::v1::env(None, Some(&[("KAESO_VALKEY_URL", valkey.url.as_str())])).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, json!({ "level": "key", "key": id, "kind": "token_budget", "period": "total", "amount": 80 })).await;
    let lim_id = lim["id"].as_str().unwrap();
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
    used(&env, lim_id, "28").await;
    let second = answer_with_outage_in_flight(&env, &secret, || valkey.cut()).await;
    assert_eq!(second.status, StatusCode::OK, "{}", second.text());
    common::eventually("the failed charge being remembered", || async {
        env.app.state.distrusted.len() == 1
    })
    .await;
    env.app.state.in_flight.settled().await;
    kaeso_server::services::usage::flush(&env.app.state)
        .await
        .unwrap();
    valkey.restore();
    common::eventually("the gateway reaching Valkey again", || async {
        env.app.state.valkey.ping().await.is_ok()
    })
    .await;
    let refused = ask(&env, &secret).await;
    assert_eq!(
        refused.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{}",
        refused.text()
    );
    assert!(env.app.state.distrusted.is_empty());
    used(&env, lim_id, "56").await;
}

#[tokio::test]
async fn a_budget_charge_without_an_answer_is_dropped_at_once_and_rebuilt() {
    let valkey = common::flaky_valkey::FlakyValkey::start().await;
    let env = common::v1::env(None, Some(&[("KAESO_VALKEY_URL", valkey.url.as_str())])).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, json!({ "level": "key", "key": id, "kind": "token_budget", "period": "total", "amount": 80 })).await;
    let lim_id = lim["id"].as_str().unwrap();
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
    used(&env, lim_id, "28").await;
    let counter = total_counter(&env, &lim);
    assert_eq!(counted(&env, &counter).await, Some(28));
    let second =
        answer_with_outage_in_flight(&env, &secret, || valkey.drop_reply_to(&counter)).await;
    assert_eq!(second.status, StatusCode::OK, "{}", second.text());
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(10);
    while let Some(counted) = counted(&env, &counter).await {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the counter was not dropped: it holds {counted}, {} remembered",
            env.app.state.distrusted.len()
        );
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert!(env.app.state.distrusted.is_empty());
    env.app.state.in_flight.settled().await;
    kaeso_server::services::usage::flush(&env.app.state)
        .await
        .unwrap();
    assert_eq!(
        ask(&env, &secret).await.status,
        StatusCode::TOO_MANY_REQUESTS
    );
    used(&env, lim_id, "56").await;
}

async fn on_flaky_postgres() -> (common::flaky_postgres::FlakyPostgres, Env) {
    let services = kaeso_testkit::services::TestServices::start().await;
    let pg = common::flaky_postgres::FlakyPostgres::start(services.pg_url.expose_secret()).await;
    let extra = [("KAESO_POSTGRES_URL", pg.url.as_str()), common::RACING];
    let env = common::v1::env_on(services, None, None, None, Some(&extra), false).await;
    (pg, env)
}

// As once the limits a gateway keeps in memory have run out: the next to ask reads PostgreSQL.
async fn forget_limits(env: &Env) {
    let state = &env.app.state;
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    let org: kaeso_core::id::OrgId = env.owner.org_id.parse().unwrap();
    kaeso_server::services::limits::forget(state, project.uuid()).await;
    kaeso_server::services::limits::forget_org(state, org.uuid()).await;
}

pub(crate) async fn lose_counters(env: &Env) {
    let mut conn = env.services.valkey.conn();
    let keys: Vec<String> = redis::cmd("KEYS")
        .arg(format!("{}lim:*", env.services.valkey_prefix))
        .query_async(&mut conn)
        .await
        .unwrap();
    assert!(!keys.is_empty());
    let _: () = redis::cmd("DEL")
        .arg(keys)
        .query_async(&mut conn)
        .await
        .unwrap();
}

async fn written(env: &Env) {
    env.app.state.in_flight.settled().await;
    kaeso_server::services::usage::flush(&env.app.state)
        .await
        .unwrap();
}

fn total_of(id: &str, amount: i64) -> Value {
    json!({ "level": "key", "key": id, "kind": "token_budget", "period": "total", "amount": amount })
}

#[tokio::test]
async fn a_request_that_ends_while_postgres_is_away_counts_in_its_budget() {
    let (pg, env) = on_flaky_postgres().await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, total_of(&id, 80)).await;
    let counter = total_counter(&env, &lim);
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
    env.app.state.in_flight.settled().await;
    assert_eq!(counted(&env, &counter).await, Some(28));

    let mut gate = env.mock.gate();
    let body = held_at(&gate, "Hi");
    let held = call(&env, "/v1/messages", Some(&secret), true, Some(body));
    let away = async {
        gate.wait_for(1).await;
        forget_limits(&env).await;
        pg.cut();
        gate.open();
    };
    let (second, ()) = tokio::join!(held, away);
    assert_eq!(second.status, StatusCode::OK, "{}", second.text());
    env.app.state.in_flight.settled().await;
    assert_eq!(counted(&env, &counter).await, Some(56));

    pg.restore();
    written(&env).await;
    assert_eq!(
        ask(&env, &secret).await.status,
        StatusCode::TOO_MANY_REQUESTS
    );
    used(&env, lim["id"].as_str().unwrap(), "56").await;
}

#[tokio::test]
async fn a_budget_set_while_a_request_ran_counts_it_though_postgres_was_away_at_its_end() {
    let (pg, env) = on_flaky_postgres().await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let mut gate = env.mock.gate();
    let body = held_at(&gate, "Hi");
    let held = call(&env, "/v1/messages", Some(&secret), true, Some(body));
    let away = async {
        gate.wait_for(1).await;
        let lim = limit(&env, total_of(&id, 80)).await;
        assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
        forget_limits(&env).await;
        pg.cut();
        gate.open();
        lim
    };
    let (first, lim) = tokio::join!(held, away);
    assert_eq!(first.status, StatusCode::OK, "{}", first.text());
    env.app.state.in_flight.settled().await;
    pg.restore();
    written(&env).await;
    assert_eq!(
        ask(&env, &secret).await.status,
        StatusCode::TOO_MANY_REQUESTS
    );
    used(&env, lim["id"].as_str().unwrap(), "56").await;
}

#[tokio::test]
async fn a_charge_whose_limits_nobody_knows_is_counted_once_postgres_is_back() {
    use kaeso_core::limits::Target;
    use kaeso_server::services::limits;
    let (pg, env) = on_flaky_postgres().await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, total_of(&id, 80)).await;
    let counter = total_counter(&env, &lim);
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
    written(&env).await;
    let state = &env.app.state;
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    let org: kaeso_core::id::OrgId = env.owner.org_id.parse().unwrap();
    let key: kaeso_core::id::ApiKeyId = id.parse().unwrap();
    let caller = kaeso_server::model_api::hooks::Caller {
        org_id: org.uuid(),
        project_id: project.uuid(),
        key_id: Some(key.uuid()),
        user_id: None,
        service_account_id: None,
    };
    let target = Target::new(uuid::Uuid::nil(), "claude-haiku-4-5", "anthropic");
    let at = kaeso_core::clock::Clock::now(&env.app.clock);
    forget_limits(&env).await;
    pg.cut();
    let charge = limits::Charge {
        tokens: 28,
        ..limits::Charge::default()
    };
    // As a job that ended, whose request is long gone.
    let owed = limits::charge(state, &caller, target, None, ("req_1", at), charge).await;
    assert!(owed.is_err());
    assert_eq!(state.distrusted.owed(), 1);
    limits::settle_owed(state).await;
    assert_eq!(state.distrusted.owed(), 1, "PostgreSQL is still away");
    assert_eq!(counted(&env, &counter).await, Some(28));

    pg.restore();
    limits::settle_owed(state).await;
    assert_eq!(state.distrusted.owed(), 0);
    assert_eq!(
        counted(&env, &counter).await,
        None,
        "dropped, so the next to read it builds it from the usage"
    );
}

#[tokio::test]
async fn a_counter_built_while_usage_is_written_counts_it_once() {
    for window in [
        json!({ "period": "total" }),
        json!({ "period": "hour", "rolling": 5 }),
    ] {
        let env = common::v1::env(None, None).await;
        let (secret, id) = key_of(&env, "k", json!({})).await;
        let mut body = total_of(&id, 1000);
        body.as_object_mut()
            .unwrap()
            .extend(window.as_object().unwrap().clone());
        let lim = limit(&env, body).await;
        assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
        env.app.state.in_flight.settled().await;
        lose_counters(&env).await;

        // The rebuild has read PostgreSQL once it waits for this request to finish; then the
        // usage it didn't find there is written.
        let finishing = env.app.state.charging.finishing().await;
        let next = ask(&env, &secret);
        tokio::pin!(next);
        while env.app.state.charging.finishing().now_or_never().is_some() {
            tokio::select! {
                r = &mut next => panic!("answered before its counter was built: {}", r.text()),
                () = tokio::time::sleep(Duration::from_millis(1)) => {}
            }
        }
        kaeso_server::services::usage::flush(&env.app.state)
            .await
            .unwrap();
        drop(finishing);
        assert_eq!(next.await.status, StatusCode::OK);
        used(&env, lim["id"].as_str().unwrap(), "56").await;
    }
}

// Two gateways of one install that listen to each other, as `serve` starts them.
async fn beside(env: &Env, own: &[(&str, &str)]) -> common::App {
    use kaeso_server::services::limits::others;
    let second = env.second_gateway_with(own).await;
    for state in [&env.app.state, &second.state] {
        others::listen(state);
        common::eventually("the gateway listening", || async {
            state.others.is_listening()
        })
        .await;
    }
    second
}

async fn ask_at(app: &common::App, key: &str) -> StatusCode {
    let body = capped("Hi", MOCK_OUTPUT_TOKENS);
    call_app(app, "/v1/messages", Some(key), true, Some(body))
        .await
        .status
}

#[tokio::test]
async fn a_rebuilt_counter_holds_what_another_gateway_has_not_written_yet() {
    for window in [
        json!({ "period": "total" }),
        json!({ "period": "hour", "rolling": 5 }),
    ] {
        let env = common::v1::env(None, None).await;
        let second = beside(&env, &[]).await;
        let (secret, id) = key_of(&env, "k", json!({})).await;
        let mut body = total_of(&id, 1000);
        body.as_object_mut()
            .unwrap()
            .extend(window.as_object().unwrap().clone());
        let lim = limit(&env, body).await;
        for _ in 0..3 {
            assert_eq!(ask_at(&second, &secret).await, StatusCode::OK);
        }
        second.state.in_flight.settled().await;
        lose_counters(&env).await;
        assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
        used(&env, lim["id"].as_str().unwrap(), "112").await;
        // Its usage went out once: nothing is left to write, and nothing was written twice.
        assert!(second.state.usage.is_empty());
        written(&env).await;
        lose_counters(&env).await;
        used(&env, lim["id"].as_str().unwrap(), "112").await;
    }
}

// A gateway that has answered may write again before the asker reads, for a third one's question.
#[tokio::test]
async fn a_charge_kept_with_a_write_the_answer_did_not_name_counts_once() {
    for (window, slot) in [
        (json!({ "period": "total" }), None),
        (json!({ "period": "hour", "rolling": 5 }), Some("r5")),
    ] {
        let env = common::v1::env(None, None).await;
        let second = env.second_gateway().await;
        let (secret, id) = key_of(&env, "k", json!({})).await;
        let mut body = total_of(&id, 1000);
        body.as_object_mut()
            .unwrap()
            .extend(window.as_object().unwrap().clone());
        let lim = limit(&env, body).await;
        assert_eq!(ask_at(&second, &secret).await, StatusCode::OK);
        second.state.in_flight.settled().await;
        kaeso_server::services::usage::flush(&second.state)
            .await
            .unwrap();
        lose_counters(&env).await;
        // PostgreSQL has the write; its charge was kept while a counter was built.
        let write = *second.state.usage.latest_writes().last().unwrap();
        let now = kaeso_core::clock::Clock::now(&env.app.clock).unix_timestamp();
        let raw: kaeso_core::id::LimitId = lim["id"].as_str().unwrap().parse().unwrap();
        let window = slot.unwrap_or("total");
        let key = env
            .app
            .state
            .valkey
            .key(&format!("lim:{}:{window}", raw.uuid()));
        let field = match slot {
            Some(_) => format!("{}:{write}", now / 3600 * 3600),
            None => write.to_string(),
        };
        let mut conn = env.services.valkey.conn();
        let _: () = redis::cmd("HSET")
            .arg(key)
            .arg("w")
            .arg("another gateway")
            .arg(format!("w:{field}"))
            .arg(28)
            .arg(format!("wn:{field}"))
            .arg(1)
            .query_async(&mut conn)
            .await
            .unwrap();
        assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
        used(&env, lim["id"].as_str().unwrap(), "56").await;
    }
}

// Every request of a wave finds the counter missing; what the other gateway used since the last
// loss must be in it, whichever request's question it is built from.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_wave_after_each_loss_builds_a_counter_with_what_the_other_gateway_used_since() {
    let env = common::v1::env(None, Some(&[common::RACING])).await;
    let second = beside(&env, &[]).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, total_of(&id, 1_000_000)).await;
    let mut asked = 0;
    for _ in 0..5 {
        assert_eq!(ask_at(&second, &secret).await, StatusCode::OK);
        second.state.in_flight.settled().await;
        lose_counters(&env).await;
        let wave = (0..20)
            .map(|_| ask(&env, &secret))
            .collect::<FuturesUnordered<_>>();
        let answers: Vec<Answer> = wave.collect().await;
        assert!(answers.iter().all(|a| a.status == StatusCode::OK));
        env.app.state.in_flight.settled().await;
        asked += 21;
        let counted = (asked * TOKENS).to_string();
        used(&env, lim["id"].as_str().unwrap(), &counted).await;
    }
}

#[tokio::test]
async fn a_question_that_cannot_be_put_is_made_good_by_a_later_raise() {
    let valkey = common::flaky_valkey::FlakyValkey::start().await;
    let env = common::v1::env(None, Some(&[("KAESO_VALKEY_URL", valkey.url.as_str())])).await;
    let direct = kaeso_testkit::services::valkey_url();
    let second = beside(&env, &[("KAESO_VALKEY_URL", direct.as_str())]).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, total_of(&id, 1000)).await;
    assert_eq!(ask_at(&second, &secret).await, StatusCode::OK);
    second.state.in_flight.settled().await;
    lose_counters(&env).await;
    valkey.refuse("usage-asks");
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
    used(&env, lim["id"].as_str().unwrap(), "28").await;

    kaeso_server::services::usage::flush(&second.state)
        .await
        .unwrap();
    tokio::time::sleep(kaeso_server::services::limits::RAISED_AFTER).await;
    used(&env, lim["id"].as_str().unwrap(), "56").await;
}

// PostgreSQL is away when the counter is to be compared once more.
#[tokio::test]
async fn a_raise_that_fails_is_made_again() {
    let (pg, env) = on_flaky_postgres().await;
    let direct = env.services.pg_url.expose_secret().to_owned();
    // It doesn't know the question, as releases before this one.
    let older = env
        .second_gateway_with(&[("KAESO_POSTGRES_URL", direct.as_str())])
        .await;
    common::eventually("the older gateway listening", || async {
        older.state.caches.is_subscribed()
    })
    .await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, total_of(&id, 1000)).await;
    assert_eq!(ask_at(&older, &secret).await, StatusCode::OK);
    older.state.in_flight.settled().await;
    lose_counters(&env).await;
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
    used(&env, lim["id"].as_str().unwrap(), "28").await;
    kaeso_server::services::usage::flush(&older.state)
        .await
        .unwrap();

    let later = kaeso_server::services::limits::RAISED_AFTER + Duration::from_secs(7);
    pg.cut();
    tokio::time::sleep(later).await;
    pg.restore();
    common::eventually("PostgreSQL being there again", || async {
        env.app.state.pg.acquire().await.is_ok()
    })
    .await;
    used(&env, lim["id"].as_str().unwrap(), "28").await;
    tokio::time::sleep(later).await;
    used(&env, lim["id"].as_str().unwrap(), "56").await;
}

// The console reads a rolling budget's whole counter, also while it is built, and after a gateway of
// an older release built it, which leaves the mark in it.
#[tokio::test]
async fn a_marked_counter_still_says_what_its_budget_has_used() {
    let env = common::v1::env(None, None).await;
    let state = &env.app.state;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let window = json!({ "level": "key", "key": id, "kind": "token_budget", "period": "hour", "rolling": 5, "amount": 1000 });
    let ids = [
        limit(&env, window).await["id"].clone(),
        limit(&env, total_of(&id, 1000)).await["id"].clone(),
    ];
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
    state.in_flight.settled().await;
    lose_counters(&env).await;
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    let limits = kaeso_server::services::limits::project_limits(state, project.uuid())
        .await
        .unwrap();
    let at = kaeso_core::clock::Clock::now(&env.app.clock);
    kaeso_server::services::limits::hear_others(state, limits.iter(), at).await;
    for id in &ids {
        used(&env, id.as_str().unwrap(), "28").await;
    }

    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
    let mut conn = env.services.valkey.conn();
    for l in limits.iter() {
        let left: i64 = redis::cmd("HSETNX")
            .arg(state.valkey.key(&l.counter(at)))
            .arg("w")
            .arg(1)
            .query_async(&mut conn)
            .await
            .unwrap();
        assert_eq!(left, 1, "the build took the mark away");
    }
    for id in &ids {
        used(&env, id.as_str().unwrap(), "56").await;
    }
}

async fn budgets_of_many_keys(env: &Env, n: usize) -> Arc<Vec<kaeso_core::limits::Limit>> {
    for i in 0..n {
        let (_, id) = key_of(env, &format!("k{i}"), json!({})).await;
        limit(env, total_of(&id, 1_000_000)).await;
    }
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    let limits = kaeso_server::services::limits::project_limits(&env.app.state, project.uuid())
        .await
        .unwrap();
    assert_eq!(limits.len(), n);
    limits
}

// Valkey stops answering once the first of many budgets is marked. Each request waits for its own
// answer, not for those of the requests before it.
#[tokio::test]
async fn budgets_marked_while_valkey_hangs_wait_no_longer_than_one_of_them() {
    let valkey =
        kaeso_testkit::faults::FaultProxy::start(&kaeso_testkit::services::valkey_url()).await;
    let url = valkey.url(&kaeso_testkit::services::valkey_url());
    let env = common::v1::env(
        None,
        Some(&[("KAESO_VALKEY_URL", url.as_str()), common::RACING]),
    )
    .await;
    let limits = budgets_of_many_keys(&env, 12).await;
    let state = &env.app.state;
    let at = kaeso_core::clock::Clock::now(&env.app.clock);
    // Nothing but the marks names a counter here.
    valkey.freeze_answers_to("lim:", 1);
    let began = tokio::time::Instant::now();
    let heard = futures::future::join_all(
        limits
            .iter()
            .map(|l| kaeso_server::services::limits::hear_others(state, [l], at)),
    )
    .await;
    assert!(
        began.elapsed() < Duration::from_secs(4),
        "{:?}",
        began.elapsed()
    );
    assert!(heard.iter().all(|h| h.missing > 0), "{heard:?}");
}

#[tokio::test]
async fn budgets_missing_at_the_same_moment_share_their_questions() {
    use kaeso_server::services::limits::{hear_others, others};
    let env = common::v1::env(None, Some(&[common::RACING])).await;
    let second = beside(&env, &[]).await;
    let limits = budgets_of_many_keys(&env, 12).await;
    let state = &env.app.state;
    let mut channel = second.state.valkey.subscribe(others::CHANNEL);
    assert_eq!(channel.recv().await, Some(Invalidation::Connected));
    let at = kaeso_core::clock::Clock::now(&env.app.clock);
    let heard = futures::future::join_all(limits.iter().map(|l| hear_others(state, [l], at))).await;
    // This test listens in and never answers, so it passes for one gateway that is silent.
    assert!(heard.iter().all(|h| h.missing == 1), "{heard:?}");
    // Everything sent before this has arrived when this has.
    state.valkey.ask(others::CHANNEL, "end").await.unwrap();
    let mut asked = 0;
    loop {
        match channel.recv().await {
            Some(Invalidation::Message(m)) if m == "end" => break,
            Some(Invalidation::Message(m)) => asked += usize::from(m.starts_with("ask:")),
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(asked, 1, "the twelve shared one");
    // Their marks are in place, so charges are kept until the counters are built.
    let mut conn = env.services.valkey.conn();
    for l in limits.iter() {
        let key = state.valkey.key(&l.counter(at));
        let marked: bool = redis::cmd("HEXISTS")
            .arg(key)
            .arg("w")
            .query_async(&mut conn)
            .await
            .unwrap();
        assert!(marked);
    }
}

#[tokio::test]
async fn a_gateway_answers_every_question_that_came_before_a_write_with_that_one() {
    use kaeso_server::services::limits::others;
    let env = common::v1::env(None, None).await;
    let second = beside(&env, &[]).await;
    let mut channel = second.state.valkey.subscribe(others::CHANNEL);
    assert_eq!(channel.recv().await, Some(Invalidation::Connected));
    let nonces: Vec<String> = (0..5).map(|_| uuid::Uuid::now_v7().to_string()).collect();
    let asker = uuid::Uuid::now_v7();
    let mut asks = redis::pipe();
    for n in &nonces {
        asks.cmd("PUBLISH")
            .arg(second.state.valkey.key(others::CHANNEL))
            .arg(format!("ask:{asker}:{n}"));
    }
    let mut conn = env.services.valkey.conn();
    let _: () = asks.query_async(&mut conn).await.unwrap();
    // Both gateways answer each question once.
    let mut answers = 0;
    let mut told: Vec<String> = Vec::new();
    while told.len() < 2 * nonces.len() {
        let Some(Invalidation::Message(m)) = channel.recv().await else {
            panic!("the channel ended");
        };
        if let Some(rest) = m.strip_prefix("wrote:") {
            answers += 1;
            let (asked, _) = rest.split_once(':').unwrap();
            told.extend(asked.split(',').map(str::to_owned));
        }
    }
    assert!(answers <= 4, "{answers} answers to five questions");
    let mut expected = [nonces.clone(), nonces].concat();
    expected.sort();
    told.sort();
    assert_eq!(told, expected);
}

#[tokio::test]
async fn a_gateway_of_an_older_release_is_not_waited_for_and_its_usage_raised_later() {
    use kaeso_server::services::limits::{self, others};
    let env = common::v1::env(None, None).await;
    // It listens to invalidations alone, as releases before this one do.
    let older = env.second_gateway().await;
    let state = &env.app.state;
    others::listen(state);
    common::eventually("both gateways listening", || async {
        state.others.is_listening() && older.state.caches.is_subscribed()
    })
    .await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, total_of(&id, 1000)).await;
    assert_eq!(ask_at(&older, &secret).await, StatusCode::OK);
    older.state.in_flight.settled().await;
    lose_counters(&env).await;
    let began = tokio::time::Instant::now();
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
    assert!(began.elapsed() < Duration::from_millis(900));
    used(&env, lim["id"].as_str().unwrap(), "28").await;

    kaeso_server::services::usage::flush(&older.state)
        .await
        .unwrap();
    tokio::time::sleep(limits::RAISED_AFTER).await;
    used(&env, lim["id"].as_str().unwrap(), "56").await;
}

#[tokio::test]
async fn a_request_that_ends_elsewhere_while_a_counter_is_built_counts_in_it() {
    let env = common::v1::env(None, Some(&[common::RACING])).await;
    let second = beside(&env, &[]).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, total_of(&id, 1000)).await;
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);

    let mut gate = env.mock.gate();
    let body = held_at(&gate, "Hi");
    let elsewhere = call_app(&second, "/v1/messages", Some(&secret), true, Some(body));
    let build = async {
        gate.wait_for(1).await;
        env.app.state.in_flight.settled().await;
        lose_counters(&env).await;
        // The build has read PostgreSQL and waits for a request of its own gateway.
        let finishing = env.app.state.charging.finishing().await;
        let next = ask(&env, &secret);
        tokio::pin!(next);
        let waits = || env.app.state.charging.finishing().now_or_never().is_none();
        while !waits() {
            tokio::select! {
                r = &mut next => panic!("answered before its counter was built: {}", r.text()),
                () = tokio::time::sleep(Duration::from_millis(1)) => {}
            }
        }
        gate.open();
        let kept = async || {
            let mut conn = env.services.valkey.conn();
            let fields: Vec<String> = redis::cmd("HKEYS")
                .arg(total_counter(&env, &lim))
                .query_async(&mut conn)
                .await
                .unwrap();
            fields.iter().any(|f| f.starts_with("w:"))
        };
        common::eventually("the other gateway's charge being kept", kept).await;
        drop(finishing);
        assert_eq!(next.await.status, StatusCode::OK);
    };
    let (r, ()) = tokio::join!(elsewhere, build);
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    used(&env, lim["id"].as_str().unwrap(), "84").await;
}

#[tokio::test]
async fn a_gateway_that_does_not_answer_is_waited_for_once_and_its_usage_raised_later() {
    use kaeso_server::services::limits;
    let env = common::v1::env(None, None).await;
    let pg =
        common::flaky_postgres::FlakyPostgres::start(env.services.pg_url.expose_secret()).await;
    let second = beside(
        &env,
        &[("KAESO_POSTGRES_URL", pg.url.as_str()), common::RACING],
    )
    .await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, total_of(&id, 1000)).await;
    assert_eq!(ask_at(&second, &secret).await, StatusCode::OK);
    second.state.in_flight.settled().await;
    // Its PostgreSQL doesn't answer, so neither does it.
    pg.freeze_the_answer_to(b"usage_writes");
    let mut waited = Vec::new();
    for _ in 0..2 {
        lose_counters(&env).await;
        let began = tokio::time::Instant::now();
        assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
        waited.push(began.elapsed());
    }
    assert!(waited[0] >= Duration::from_millis(900), "{waited:?}");
    assert!(waited[1] < Duration::from_millis(900), "{waited:?}");
    used(&env, lim["id"].as_str().unwrap(), "56").await;

    // It writes after all, and the counter is raised to that once.
    kaeso_server::services::usage::flush(&second.state)
        .await
        .unwrap();
    tokio::time::sleep(limits::RAISED_AFTER).await;
    used(&env, lim["id"].as_str().unwrap(), "84").await;
    let state = &env.app.state;
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    let limits = limits::project_limits(state, project.uuid()).await.unwrap();
    let l = limits.first().unwrap();
    let at = kaeso_core::clock::Clock::now(&env.app.clock);
    assert!(!limits::raise(state, project.uuid(), l, at).await.unwrap());
}

#[tokio::test]
async fn a_write_whose_answer_was_lost_counts_once_in_a_counter_built_meanwhile() {
    let (pg, env) = on_flaky_postgres().await;
    let direct = sqlx::PgPool::connect(env.services.pg_url.expose_secret())
        .await
        .unwrap();
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, total_of(&id, 1000)).await;
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
    env.app.state.in_flight.settled().await;

    // PostgreSQL has the write; the gateway never hears so and holds it on.
    pg.freeze_the_answer_to(b"COMMIT");
    {
        let flush = kaeso_server::services::usage::flush(&env.app.state);
        let arrived = common::eventually("the write arriving", || async {
            let writes = sqlx::query_scalar::<_, i64>("SELECT count(*) FROM usage_writes");
            writes.fetch_one(&direct).await.unwrap() == 1
        });
        tokio::select! {
            done = flush => panic!("the write was answered: {done:?}"),
            () = arrived => {}
        }
    }
    assert_eq!(pg.frozen(), 1);
    lose_counters(&env).await;
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
    used(&env, lim["id"].as_str().unwrap(), "56").await;

    // Sent again, it adds nothing.
    written(&env).await;
    lose_counters(&env).await;
    used(&env, lim["id"].as_str().unwrap(), "56").await;
}

#[tokio::test]
async fn a_counter_is_built_with_one_statement() {
    use tracing_subscriber::layer::SubscriberExt;
    let env = common::v1::env(None, None).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    limit(&env, total_of(&id, 1000)).await;
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
    env.app.state.in_flight.settled().await;
    let statements = common::statements::Statements::about(&["usage_"]);
    // A second subscriber keeps sqlx's events on whatever another test's thread does.
    let _second = tracing::Dispatch::new(tracing_subscriber::registry());
    let _counted =
        tracing::subscriber::set_default(tracing_subscriber::registry().with(statements.clone()));
    lose_counters(&env).await;
    let state = env.app.state.clone();
    let lims = kaeso_server::services::limits::project_limits(
        &state,
        env.project
            .parse::<kaeso_core::id::ProjectId>()
            .unwrap()
            .uuid(),
    )
    .await
    .unwrap();
    statements.taken(&state.pg).await;
    let at = kaeso_core::clock::Clock::now(&env.app.clock);
    let l = lims.first().unwrap();
    let used = kaeso_server::services::limits::used_by(&state, uuid::Uuid::nil(), l, l.past(at));
    used.await.unwrap();
    assert_eq!(statements.taken(&state.pg).await.len(), 1);
}

pub(crate) fn capped(text: &str, max_tokens: u64) -> Value {
    json!({ "model": "claude-haiku-4-5", "max_tokens": max_tokens, "messages": [{ "role": "user", "content": text }] })
}

pub(crate) fn worst(body: &Value) -> i64 {
    let bytes = serde_json::to_vec(body).unwrap().len() as u64;
    let input = kaeso_core::estimate::tokens_of_bytes(bytes);
    i64::try_from(input + body["max_tokens"].as_u64().unwrap()).unwrap()
}

fn busy(r: &Answer, what: &str) {
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert_eq!(r.header("retry-after"), Some("1"));
    let message = r.json()["error"]["message"].as_str().unwrap().to_owned();
    assert_eq!(
        message,
        format!("This key's {what} is nearly used up by requests in progress; retry in a moment.")
    );
}

#[tokio::test]
async fn requests_in_progress_hold_what_they_may_cost_at_most() {
    let env = common::v1::env(None, Some(&[common::RACING])).await;
    for (kind, period, what) in [
        ("token_budget", "day", "daily token budget of"),
        ("token_rate", "minute", "token rate of"),
    ] {
        let (secret, id) = key_of(&env, kind, json!({})).await;
        let mut gate = env.mock.gate();
        let big = capped(&format!("Big {}", gate.marker()), 500);
        let small = capped(&format!("Small {}", gate.marker()), 10);
        let another = capped("Another", 500);
        let amount = worst(&big) + worst(&small) + 2 * TOKENS;
        assert!(worst(&another) > worst(&small));
        limit(
            &env,
            json!({ "level": "key", "key": id, "kind": kind, "period": period, "amount": amount }),
        )
        .await;
        let first = call(&env, "/v1/messages", Some(&secret), true, Some(big));
        let others = async {
            gate.wait_for(1).await;
            let refused = call(
                &env,
                "/v1/messages",
                Some(&secret),
                true,
                Some(another.clone()),
            )
            .await;
            let second = call(&env, "/v1/messages", Some(&secret), true, Some(small));
            let open = async {
                gate.wait_for(2).await;
                gate.open();
            };
            let (second, ()) = tokio::join!(second, open);
            (refused, second)
        };
        let (first, (refused, second)) = tokio::join!(first, others);
        assert_eq!(first.status, StatusCode::OK, "{}", first.text());
        assert_eq!(second.status, StatusCode::OK, "{}", second.text());
        busy(
            &refused,
            &format!(
                "{what} {amount} tokens{}",
                if kind == "token_rate" {
                    " per minute"
                } else {
                    ""
                }
            ),
        );
        let alone = call(&env, "/v1/messages", Some(&secret), true, Some(another)).await;
        assert_eq!(alone.status, StatusCode::OK, "{kind}: {}", alone.text());
    }
}

#[tokio::test]
async fn a_budget_used_up_exactly_refuses_the_next_request() {
    let env = common::v1::env(None, None).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    for _ in 0..2 {
        assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
    }
    env.app.state.in_flight.settled().await;
    kaeso_server::services::usage::flush(&env.app.state)
        .await
        .unwrap();
    let lim = limit(&env, json!({ "level": "key", "key": id, "kind": "token_budget", "period": "day", "amount": 2 * TOKENS })).await;
    used(&env, lim["id"].as_str().unwrap(), &(2 * TOKENS).to_string()).await;
    let r = ask(&env, &secret).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert_eq!(r.header("x-should-retry"), Some("false"));
    assert_eq!(r.json()["error"]["type"], "rate_limit_error");
    let msg = r.json()["error"]["message"].as_str().unwrap().to_owned();
    let resets = msg
        .strip_prefix("Budget used up: this key's daily token budget of 56 tokens; it resets at ")
        .and_then(|t| t.strip_suffix('.'))
        .unwrap_or_else(|| panic!("{msg}"));
    let resets =
        time::OffsetDateTime::parse(resets, &time::format_description::well_known::Rfc3339)
            .unwrap();
    use kaeso_core::clock::Clock;
    let wait = (resets - env.app.clock.now()).whole_seconds();
    assert_eq!(r.header("retry-after"), Some(wait.to_string().as_str()));

    let openai = call(
        &env,
        "/v1/chat/completions",
        Some(&secret),
        false,
        Some(chat("claude-haiku-4-5", "Hi")),
    )
    .await;
    assert_eq!(openai.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(openai.header("x-should-retry"), Some("false"));
    assert_eq!(openai.header("retry-after"), r.header("retry-after"));
    assert_eq!(openai.json()["error"]["type"], "insufficient_quota");
    assert_eq!(openai.json()["error"]["code"], "insufficient_quota");
}

#[tokio::test]
async fn a_used_up_total_budget_says_no_retry_without_a_reset_time() {
    let env = common::v1::env(None, None).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
    env.app.state.in_flight.settled().await;
    kaeso_server::services::usage::flush(&env.app.state)
        .await
        .unwrap();
    let lim = limit(&env, json!({ "level": "key", "key": id, "kind": "token_budget", "period": "total", "amount": TOKENS })).await;
    used(&env, lim["id"].as_str().unwrap(), &TOKENS.to_string()).await;
    let r = ask(&env, &secret).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert!(
        r.json()["error"]["message"]
            .as_str()
            .unwrap()
            .ends_with("it does not reset, so raise the limit to continue."),
        "{}",
        r.text()
    );
    assert_eq!(r.header("x-should-retry"), Some("false"));
    assert_eq!(r.header("retry-after"), None, "no reset to wait for");
    let openai = call(
        &env,
        "/v1/chat/completions",
        Some(&secret),
        false,
        Some(chat("claude-haiku-4-5", "Hi")),
    )
    .await;
    assert_eq!(openai.header("x-should-retry"), Some("false"));
    assert_eq!(openai.header("retry-after"), None, "no reset to wait for");
    assert_eq!(openai.json()["error"]["code"], "insufficient_quota");
}

#[tokio::test]
async fn a_request_rate_limit_lets_clients_retry_after_its_window() {
    let env = common::v1::env(None, None).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    limit(&env, json!({ "level": "key", "key": id, "kind": "request_rate", "period": "minute", "amount": 1 })).await;
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
    let r = ask(&env, &secret).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    let wait: u64 = r.header("retry-after").unwrap().parse().unwrap();
    assert!((1..=60).contains(&wait), "{wait}");
    assert_eq!(r.header("x-should-retry"), None);
    let openai = call(
        &env,
        "/v1/chat/completions",
        Some(&secret),
        false,
        Some(chat("claude-haiku-4-5", "Hi")),
    )
    .await;
    assert_eq!(openai.json()["error"]["code"], "rate_limit_exceeded");
}

#[tokio::test]
async fn a_long_stream_keeps_its_reservation_past_the_request_timeout() {
    use axum::body::Body;
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let env = common::v1::env(None, Some(&[("KAESO_STREAMS_KEEPALIVE_INTERVAL", "0")])).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let gate = env.mock.gate();
    let mut long = capped(&format!("Long {}", gate.steps_marker()), 500);
    long["stream"] = json!(true);
    let budget = limit(&env, json!({ "level": "key", "key": id, "kind": "token_budget", "period": "total", "amount": worst(&long) + 100 })).await;
    let budget: kaeso_core::id::LimitId = budget["id"].as_str().unwrap().parse().unwrap();
    let reservations = env
        .app
        .state
        .valkey
        .key(&format!("lim:{}:total:f", budget.uuid()));
    use kaeso_core::clock::Clock;
    let started = env.app.clock.now().unix_timestamp();
    let req = axum::http::Request::builder()
        .uri("/v1/messages")
        .method("POST")
        .header("x-api-key", &secret)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&long).unwrap()))
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let mut body = resp.into_body();
    assert!(body.frame().await.unwrap().unwrap().is_data());
    let ttl = i64::try_from(env.app.state.config.upstream.request_timeout.as_secs()).unwrap() + 300;
    env.app.clock.advance(time::Duration::seconds(ttl - 30));
    gate.step();
    assert!(body.frame().await.unwrap().unwrap().is_data());
    let extended = started + 2 * ttl - 30;
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        let mut conn = env.services.valkey.conn();
        let scores: Vec<(String, i64)> = redis::cmd("ZRANGE")
            .arg(&reservations)
            .arg(0)
            .arg(-1)
            .arg("WITHSCORES")
            .query_async(&mut conn)
            .await
            .unwrap();
        if scores.iter().any(|(_, at)| *at >= extended) {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the reservation was never extended: {scores:?}"
        );
        tokio::task::yield_now().await;
    }
    env.app.clock.advance(time::Duration::seconds(60));
    let refused = ask_capped(&env, &secret, 256).await;
    assert_eq!(
        refused.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{}",
        refused.text()
    );
    assert_eq!(refused.header("retry-after"), Some("1"));
    gate.finish();
    let mut text = Vec::new();
    while let Some(frame) = body.frame().await {
        if let Ok(data) = frame.unwrap().into_data() {
            text.extend_from_slice(&data);
        }
    }
    assert!(String::from_utf8(text).unwrap().contains("message_stop"));
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
}

#[derive(Debug, Default)]
struct ChargesButNeverLogs;

impl kaeso_server::model_api::hooks::Sink for ChargesButNeverLogs {
    fn finish<'a>(
        &'a self,
        _state: &'a kaeso_server::state::AppState,
        _outcome: kaeso_server::model_api::hooks::Outcome,
    ) -> futures::future::BoxFuture<'a, ()> {
        Box::pin(std::future::pending())
    }

    fn finish_charged<'a>(
        &'a self,
        state: &'a kaeso_server::state::AppState,
        outcome: kaeso_server::model_api::hooks::Outcome,
        charged: tokio::sync::oneshot::Sender<()>,
    ) -> futures::future::BoxFuture<'a, ()> {
        Box::pin(async move {
            kaeso_server::services::usage::account(state, &outcome).await;
            let _ = charged.send(());
            std::future::pending::<()>().await;
        })
    }
}

#[tokio::test]
async fn a_reply_under_a_limit_ends_once_charged_without_waiting_for_its_log() {
    let env = common::v1::env_sunk(std::sync::Arc::new(ChargesButNeverLogs), None).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    limit(&env, json!({ "level": "key", "key": id, "kind": "token_budget", "period": "total", "amount": 100_000 })).await;
    for stream in [false, true] {
        let mut body = capped("Hi", 64);
        body["stream"] = json!(stream);
        let answered = tokio::time::timeout(
            Duration::from_secs(10),
            call(&env, "/v1/messages", Some(&secret), true, Some(body)),
        )
        .await
        .expect("the reply ends once it is charged");
        assert_eq!(answered.status, StatusCode::OK, "stream: {stream}");
    }
}

#[tokio::test]
async fn a_cancelled_request_is_charged_its_input_and_frees_its_reservation() {
    let env = common::v1::env(None, None).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let mut gate = env.mock.gate();
    let text = format!("Held {}", gate.marker());
    let held = capped(&text, 500);
    let lim = limit(&env, json!({ "level": "key", "key": id, "kind": "token_budget", "period": "day", "amount": worst(&held) + 100 })).await;
    let mut sent = Box::pin(call(&env, "/v1/messages", Some(&secret), true, Some(held)));
    tokio::select! {
        r = &mut sent => panic!("the held request answered: {}", r.text()),
        () = gate.wait_for(1) => {}
    }
    let refused = ask_capped(&env, &secret, 256).await;
    assert_eq!(
        refused.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{}",
        refused.text()
    );
    drop(sent);
    common::eventually("the provider request is cancelled", || async {
        env.mock.abandoned() == 1
    })
    .await;
    env.app.state.in_flight.settled().await;
    let asked = kaeso_kpp::GenerateRequest::new("claude-haiku-4-5")
        .with_message(kaeso_kpp::Message::user(text.as_str()));
    let input = kaeso_core::estimate::input_tokens(&asked).unwrap();
    used(&env, lim["id"].as_str().unwrap(), &input.to_string()).await;
    gate.open();
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
}

#[tokio::test]
async fn a_wave_after_valkey_loses_a_counter_rebuilds_it_and_counts_every_request() {
    let env = common::v1::env(None, None).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, json!({ "level": "key", "key": id, "kind": "token_budget", "period": "total", "amount": 100000 })).await;
    let lim = lim["id"].as_str().unwrap();
    assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
    used(&env, lim, &TOKENS.to_string()).await;
    kaeso_server::services::usage::flush(&env.app.state)
        .await
        .unwrap();
    lose_valkey(&env).await;
    let answers = wave(&env, &secret, 20).await;
    assert_eq!(passed(&answers), 20);
    used(&env, lim, &(21 * TOKENS).to_string()).await;
    assert_eq!(env.app.state.rebuilds.len(), 0);
}

struct Billed {
    path: &'static str,
    anthropic: bool,
    body: Value,
    headers: &'static [(&'static str, &'static str)],
    param: &'static str,
    feature: &'static str,
    error_type: &'static str,
}

fn billed_requests() -> Vec<Billed> {
    let text = "Hi";
    let mut code_execution = messages("claude-haiku-4-5", text);
    code_execution["tools"] =
        json!([{ "type": "code_execution_20250825", "name": "code_execution" }]);
    let mut mcp = messages("claude-haiku-4-5", text);
    mcp["mcp_servers"] =
        json!([{ "type": "url", "url": "https://mcp.example.com/sse", "name": "example" }]);
    vec![
        Billed {
            path: "/v1/messages",
            anthropic: true,
            body: code_execution,
            headers: &[],
            param: "tools",
            feature: "code_execution_20250825",
            error_type: "permission_error",
        },
        Billed {
            path: "/v1/messages",
            anthropic: true,
            body: mcp,
            headers: &[("anthropic-beta", "mcp-client-2025-04-04")],
            param: "mcp_servers",
            feature: "mcp_servers",
            error_type: "permission_error",
        },
        Billed {
            path: "/v1/messages",
            anthropic: true,
            body: messages("claude-haiku-4-5", text),
            headers: &[(
                "anthropic-beta",
                "claude-code-20250219,context-1m-2025-08-07",
            )],
            param: "anthropic-beta",
            feature: "anthropic-beta: context-1m-2025-08-07",
            error_type: "permission_error",
        },
        Billed {
            path: "/v1/responses",
            anthropic: false,
            body: json!({ "model": "gpt-4o", "input": text, "tools": [{ "type": "image_generation" }] }),
            headers: &[],
            param: "tools",
            feature: "image_generation",
            error_type: "request_forbidden",
        },
        Billed {
            path: "/v1/responses",
            anthropic: false,
            body: json!({ "model": "gpt-4o", "input": text, "service_tier": "priority" }),
            headers: &[],
            param: "service_tier",
            feature: "service_tier: priority",
            error_type: "request_forbidden",
        },
    ]
}

async fn send_billed(env: &Env, key: &str, b: &Billed) -> Answer {
    let mut req = axum::http::Request::builder()
        .uri(b.path)
        .method("POST")
        .header("content-type", "application/json");
    req = if b.anthropic {
        req.header("x-api-key", key)
            .header("anthropic-version", "2023-06-01")
    } else {
        req.header("authorization", format!("Bearer {key}"))
    };
    for (name, value) in b.headers {
        req = req.header(*name, *value);
    }
    let req = req
        .body(axum::body::Body::from(serde_json::to_vec(&b.body).unwrap()))
        .unwrap();
    let (status, headers, body) = env.app.raw_bytes(req).await;
    Answer {
        status,
        headers,
        body,
    }
}

#[tokio::test]
async fn spend_budgets_refuse_what_the_provider_bills_beyond_tokens_before_anything_is_sent() {
    let env = common::v1::env(None, None).await;
    let (free, _) = key_of(&env, "unbudgeted", json!({})).await;
    let (spend, spend_id) = key_of(&env, "spend", json!({})).await;
    let (tokens, tokens_id) = key_of(&env, "tokens", json!({})).await;
    limit(&env, json!({ "level": "key", "key": spend_id, "kind": "spend_budget", "period": "month", "amount": 100, "hard": false })).await;
    limit(&env, json!({ "level": "key", "key": tokens_id, "kind": "token_budget", "period": "month", "amount": 1000000 })).await;
    for b in billed_requests() {
        let what = format!("{} {}", b.path, b.feature);
        env.mock.clear();
        let r = send_billed(&env, &spend, &b).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{what}: {}", r.text());
        let error = &r.json()["error"];
        assert_eq!(error["type"], b.error_type, "{what}");
        assert_eq!(
            error["message"],
            format!(
                "This key has a spend budget that can't price `{}`; ask an admin.",
                b.feature
            ),
            "{what}"
        );
        if !b.anthropic {
            assert_eq!(error["param"], b.param, "{what}");
        }
        assert!(
            env.mock.received().is_empty(),
            "{what}: the provider was called"
        );

        for passes in [&free, &tokens] {
            let r = send_billed(&env, passes, &b).await;
            assert_ne!(r.status, StatusCode::FORBIDDEN, "{what}: {}", r.text());
        }
        assert_eq!(env.mock.received().len(), 2, "{what}");
    }

    let flex = json!({ "model": "gpt-4o", "input": "Hi", "service_tier": "flex" });
    let r = call(&env, "/v1/responses", Some(&spend), false, Some(flex)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
}

fn claude_search(model: &str, max_uses: Option<u64>) -> Billed {
    let mut body = messages(model, "Hi [mock:fixture=web-search-server-tool]");
    let mut tool = json!({ "type": "web_search_20250305", "name": "web_search" });
    if let Some(n) = max_uses {
        tool["max_uses"] = json!(n);
    }
    body["tools"] = json!([tool]);
    Billed {
        path: "/v1/messages",
        anthropic: true,
        body,
        headers: &[],
        param: "tools",
        feature: "web_search_20250305",
        error_type: "permission_error",
    }
}

pub(crate) async fn override_prices(env: &Env, model: &str, overrides: Value) {
    let models = env
        .app
        .get(&format!("{}/models", base(env)), &env.owner.cookie)
        .await;
    let model = models.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["model_id"] == model)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("{}/models/{model}", base(env)),
            Some(json!({ "overrides": overrides })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
}

#[tokio::test]
async fn a_spend_budget_lets_a_capped_web_search_through_and_counts_its_searches() {
    let env = common::v1::env(None, None).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "month", "amount": 100 })).await;
    let r = send_billed(&env, &secret, &claude_search("claude-haiku-4-5", Some(5))).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        r.json()["usage"]["server_tool_use"]["web_search_requests"],
        1
    );
    assert_eq!(env.mock.received().len(), 1);
    // 6,039 input tokens at $1 and 931 output tokens at $5 a million, and one search at $0.01.
    used(&env, lim["id"].as_str().unwrap(), "0.020694").await;
}

async fn search_cap(env: &Env, searches: u64) {
    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("{}/search-cap", base(env)),
            Some(json!({ "searches": searches })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
}

#[tokio::test]
async fn a_spend_budget_caps_claudes_uncapped_web_search_at_the_projects_setting() {
    let env = common::v1::env(
        Some(std::sync::Arc::new(common::v1::Capture::default())),
        None,
    )
    .await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let uncapped = claude_search("claude-haiku-4-5", None);
    let r = send_billed(&env, &secret, &uncapped).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(
        env.mock.received()[0].json()["tools"][0]
            .get("max_uses")
            .is_none(),
        "without a spend budget the request goes as the app sent it"
    );
    assert_eq!(r.header("kaeso-adapted"), None);

    limit(&env, json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "month", "amount": 100 })).await;
    env.mock.clear();
    let r = send_billed(&env, &secret, &uncapped).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(env.mock.received()[0].json()["tools"][0]["max_uses"], 5);
    assert_eq!(r.header("kaeso-adapted"), Some("max_uses"));
    let o = env.outcomes().await.pop().unwrap();
    assert_eq!((o.search_cap, o.searches_held), (5, 5));

    search_cap(&env, 2).await;
    env.mock.clear();
    let r = send_billed(&env, &secret, &uncapped).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(env.mock.received()[0].json()["tools"][0]["max_uses"], 2);
    env.mock.clear();
    let r = send_billed(&env, &secret, &claude_search("claude-haiku-4-5", Some(7))).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        env.mock.received()[0].json()["tools"][0]["max_uses"],
        7,
        "the app's own cap stays"
    );
    assert_eq!(env.outcomes().await.pop().unwrap().search_cap, 0);

    search_cap(&env, 0).await;
    env.mock.clear();
    let r = send_billed(&env, &secret, &uncapped).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "This key has a spend budget, so a web search needs `max_uses`."
    );
    assert!(env.mock.received().is_empty());
}

#[tokio::test]
async fn a_spend_budget_caps_an_uncapped_responses_web_search_and_chat_completions_still_refuses() {
    let env = common::v1::env(
        Some(std::sync::Arc::new(common::v1::Capture::default())),
        None,
    )
    .await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    limit(&env, json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "month", "amount": 100 })).await;
    // Codex sends its web search without `max_tool_calls`.
    let body = json!({
        "model": "gpt-4o",
        "input": "Hi [mock:fixture=web-search]",
        "tools": [{ "type": "web_search", "external_web_access": true }],
    });
    let r = call(&env, "/v1/responses", Some(&secret), false, Some(body)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(env.mock.received()[0].json()["max_tool_calls"], 5);
    assert_eq!(r.header("kaeso-adapted"), Some("max_tool_calls"));
    let o = env.outcomes().await.pop().unwrap();
    assert_eq!((o.search_cap, o.searches_held), (5, 5));

    env.mock.clear();
    let chat = json!({
        "model": "gpt-4o",
        "messages": [{ "role": "user", "content": "Hi" }],
        "web_search_options": { "search_context_size": "low" },
    });
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&secret),
        false,
        Some(chat),
    )
    .await;
    // gpt-4o goes as OpenAI Responses, which has no `web_search_options`: refused as a field it
    // can't carry, before the budget is asked. Kaeso sets no cap and calls no one; the core tests
    // cover the budget's refusal of Chat Completions to Chat Completions.
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert!(env.mock.received().is_empty());
    assert_eq!(r.header("kaeso-adapted"), None);
}

#[tokio::test]
async fn a_projects_soft_budget_caps_the_search_too_and_another_unpriced_tool_still_refuses() {
    let env = common::v1::env(
        Some(std::sync::Arc::new(common::v1::Capture::default())),
        None,
    )
    .await;
    let (secret, _) = key_of(&env, "k", json!({})).await;
    limit(&env, json!({ "level": "project", "kind": "spend_budget", "period": "month", "amount": 100, "hard": false })).await;
    let search = json!({
        "model": "gpt-4o",
        "input": "Hi [mock:fixture=web-search]",
        "tools": [{ "type": "web_search" }],
    });
    let r = call(
        &env,
        "/v1/responses",
        Some(&secret),
        false,
        Some(search.clone()),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(env.mock.received()[0].json()["max_tool_calls"], 5);

    env.mock.clear();
    let mut with_image = search;
    with_image["tools"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "type": "image_generation" }));
    let r = call(
        &env,
        "/v1/responses",
        Some(&secret),
        false,
        Some(with_image),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.text());
    assert!(env.mock.received().is_empty());
    assert_eq!(
        env.outcomes().await.pop().unwrap().search_cap,
        0,
        "no cap on a refused request"
    );
}

#[tokio::test]
async fn the_search_cap_is_a_project_setting_for_who_manages_limits() {
    let env = common::v1::env(None, None).await;
    let path = format!("{}/search-cap", base(&env));
    let r = env.app.get(&path, &env.owner.cookie).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body, json!({ "searches": 5 }));
    let r = env
        .app
        .call(
            Method::PATCH,
            &path,
            Some(json!({ "searches": 51 })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    search_cap(&env, 3).await;
    let r = env.app.get(&path, &env.owner.cookie).await;
    assert_eq!(r.body, json!({ "searches": 3 }));
    let audit = env
        .app
        .get(
            &format!(
                "/orgs/{}/audit-log?action=search_cap.project_update",
                env.owner.org_id
            ),
            &env.owner.cookie,
        )
        .await;
    let entry = &audit.body["data"][0];
    assert_eq!(entry["before"], json!({ "searches": 5 }));
    assert_eq!(entry["after"], json!({ "searches": 3 }));
}

#[tokio::test]
async fn a_spend_budget_counts_the_searches_openai_responses_ran() {
    let env = common::v1::env(None, None).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "month", "amount": 100 })).await;
    search_cap(&env, 0).await;
    let mut body = json!({
        "model": "gpt-4o",
        "input": "Hi [mock:fixture=web-search]",
        "tools": [{ "type": "web_search" }],
    });
    let uncapped = call(
        &env,
        "/v1/responses",
        Some(&secret),
        false,
        Some(body.clone()),
    )
    .await;
    assert_eq!(
        uncapped.status,
        StatusCode::FORBIDDEN,
        "{}",
        uncapped.text()
    );
    assert_eq!(uncapped.json()["error"]["param"], "max_tool_calls");
    assert_eq!(
        uncapped.json()["error"]["message"],
        "This key has a spend budget, so a web search needs `max_tool_calls`."
    );
    assert!(env.mock.received().is_empty());
    body["max_tool_calls"] = json!(2);
    let r = call(&env, "/v1/responses", Some(&secret), false, Some(body)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    // 3,261 input tokens at $2.50, 4,864 cached at $1.25 and 412 output tokens at $10 a
    // million, and one search at $0.01.
    used(&env, lim["id"].as_str().unwrap(), "0.0283525").await;
}

// What a search to Claude Haiku 4.5 holds: a window of 200,000 tokens for each of the ten calls
// of Claude's loop at the cache write price of $1.25 a million, its output limit at $5 a
// million and $0.01 a search.
fn search_hold(b: &Billed) -> rust_decimal::Decimal {
    let input: u64 = 10 * 200_000;
    let output = b.body["max_tokens"].as_u64().unwrap();
    let searches = b.body["tools"][0]["max_uses"].as_u64().unwrap();
    (rust_decimal::Decimal::from(input) * rust_decimal::Decimal::new(125, 2)
        + rust_decimal::Decimal::from(output * 5))
        / rust_decimal::Decimal::from(1_000_000)
        + rust_decimal::Decimal::new(i64::try_from(searches).unwrap(), 2)
}

#[tokio::test]
async fn a_web_search_to_claude_holds_ten_model_calls_and_every_search_its_cap_allows() {
    let env = common::v1::env(None, None).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let (five, one) = (
        claude_search("claude-haiku-4-5", Some(5)),
        claude_search("claude-haiku-4-5", Some(1)),
    );
    let amount = (search_hold(&five) + search_hold(&one)) / rust_decimal::Decimal::TWO;
    assert!(search_hold(&one) < amount && amount < search_hold(&five));
    let amount = amount.round_dp(4).normalize();
    limit(&env, json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "month", "amount": amount.to_string() })).await;
    let r = send_billed(&env, &secret, &five).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        format!(
            "This request could exceed this key's monthly spend budget of {amount} USD; send it \
             without a web search."
        )
    );
    assert!(env.mock.received().is_empty());
    let r = send_billed(&env, &secret, &one).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
}

#[tokio::test]
async fn parallel_web_searches_never_take_a_hard_budget_past_its_amount() {
    let env = common::v1::env(None, Some(&[common::RACING])).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let mut gate = env.mock.gate();
    let mut held = claude_search("claude-haiku-4-5", Some(5));
    held.body["messages"][0]["content"] = json!(format!(
        "Hi [mock:fixture=web-search-server-tool] {}",
        gate.marker()
    ));
    let next = claude_search("claude-haiku-4-5", Some(5));
    let hold = search_hold(&held).max(search_hold(&next));
    let amount = (hold * rust_decimal::Decimal::new(15, 1))
        .round_dp(2)
        .normalize();
    let lim = limit(&env, json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "month", "amount": amount.to_string() })).await;
    let first = send_billed(&env, &secret, &held);
    let second = async {
        gate.wait_for(1).await;
        let refused = send_billed(&env, &secret, &next).await;
        gate.open();
        refused
    };
    let (first, refused) = tokio::join!(first, second);
    assert_eq!(first.status, StatusCode::OK, "{}", first.text());
    busy(&refused, &format!("monthly spend budget of {amount} USD"));
    assert_eq!(
        env.mock.received().len(),
        1,
        "the second never reached Claude"
    );
    env.app.state.in_flight.settled().await;
    let r = send_billed(&env, &secret, &next).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    used(&env, lim["id"].as_str().unwrap(), "0.041388").await;
}

#[tokio::test]
async fn a_stopped_web_search_stream_counts_every_search_its_cap_allowed() {
    use axum::body::Body;
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let env = common::v1::env(None, None).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "month", "amount": 100 })).await;
    let events = std::fs::read_to_string(
        kaeso_testkit::mock_provider::kpp_fixtures()
            .join("anthropic_messages/streams/web-search-server-tool.sse"),
    )
    .unwrap()
    .replace("\r\n", "\n")
    .split_inclusive("\n\n")
    .count();
    // The mock sends the first event at once and one more for each step: hold back the
    // provider's final usage (`message_delta`) and `message_stop`.
    let gate = env.mock.gate();
    for _ in 3..events {
        gate.step();
    }
    let mut search = claude_search("claude-haiku-4-5", Some(3));
    search.body["stream"] = json!(true);
    search.body["messages"][0]["content"] = json!(format!(
        "Hi [mock:fixture=web-search-server-tool] {}",
        gate.steps_marker()
    ));
    let req = axum::http::Request::builder()
        .uri("/v1/messages")
        .method("POST")
        .header("x-api-key", &secret)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&search.body).unwrap()))
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let mut body = resp.into_body();
    let mut seen = String::new();
    while !seen.contains("web_search_tool_result") {
        let frame = body.frame().await.unwrap().unwrap();
        if let Ok(data) = frame.into_data() {
            seen.push_str(&String::from_utf8_lossy(&data));
        }
    }
    drop(body);
    env.app.state.in_flight.settled().await;
    gate.finish();
    let lim_id = lim["id"].as_str().unwrap();
    let mut spent = rust_decimal::Decimal::ZERO;
    for _ in 0..200 {
        let r = env
            .app
            .get(
                &format!("{}/limits/{lim_id}", base(&env)),
                &env.owner.cookie,
            )
            .await;
        spent = r.body["used"].as_str().unwrap().parse().unwrap();
        if !spent.is_zero() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    // Three searches at $0.01 and at most 6,039 input tokens at $1 and 256 output tokens at $5
    // a million; the provider's own count, one search, never came.
    assert!(
        rust_decimal::Decimal::new(3, 2) < spent && spent < rust_decimal::Decimal::new(3739, 5),
        "{spent}"
    );
}

#[tokio::test]
async fn a_model_without_a_price_per_search_is_refused_until_an_admin_sets_one() {
    // KPMR prices searches for every current Claude model, so this feed leaves one out.
    let mut feed = common::kpmr::built_in();
    let image = json!({ "per": "image", "of": "output", "usd": "0.04" });
    common::kpmr::model(&mut feed, "anthropic", "claude-sonnet-4-6")["pricing"]["per_unit"] =
        json!([image]);
    let url = common::kpmr::serve(common::kpmr::Served::new(feed.to_string())).await;
    let env = common::v1::env(None, Some(&[("KAESO_KPMR_URL", url.as_str())])).await;
    kaeso_server::services::kpmr::sync(&env.app.state)
        .await
        .unwrap();
    add_model(&env, "anthropic", "claude-sonnet-4-6").await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "month", "amount": 100 })).await;
    let search = claude_search("claude-sonnet-4-6", Some(2));
    let r = send_billed(&env, &secret, &search).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "This key has a spend budget, so a web search needs a price in Models › Prices."
    );
    assert!(env.mock.received().is_empty());
    override_prices(
        &env,
        "claude-sonnet-4-6",
        json!({ "unit_prices": [{ "per": "search", "of": "input", "usd": "0.02" }] }),
    )
    .await;
    let r = send_billed(&env, &secret, &search).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    // 6,039 input tokens at $3 and 931 output tokens at $15 a million, and one search at $0.02.
    used(&env, lim["id"].as_str().unwrap(), "0.052082").await;
    let prices = env
        .app
        .get(&format!("{}/prices", base(&env)), &env.owner.cookie)
        .await;
    let effective = &prices.body["data"][0]["effective"];
    assert_eq!(effective["input_price"], "3", "KPMR's");
    assert_eq!(
        effective["unit_prices"],
        json!([{ "per": "search", "of": "input", "usd": "0.02" }, image]),
        "KPMR's price per image stays beside it"
    );
}

#[tokio::test]
async fn the_long_context_beta_passes_once_the_model_has_long_context_prices() {
    let env = common::v1::env(None, None).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "month", "amount": 100 })).await;
    let long = Billed {
        path: "/v1/messages",
        anthropic: true,
        body: messages("claude-haiku-4-5", "Hi"),
        headers: &[("anthropic-beta", "context-1m-2025-08-07")],
        param: "anthropic-beta",
        feature: "anthropic-beta: context-1m-2025-08-07",
        error_type: "permission_error",
    };
    let r = send_billed(&env, &secret, &long).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "This key has a spend budget that can't price `anthropic-beta: context-1m-2025-08-07`; ask an admin."
    );
    override_prices(
        &env,
        "claude-haiku-4-5",
        json!({ "price_tiers": [{ "context_above": 200000, "input_price": "2", "output_price": "7.5" }] }),
    )
    .await;
    let r = send_billed(&env, &secret, &long).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(env.mock.received().len(), 1);
    let usage = &r.json()["usage"];
    let (input, output) = (
        usage["input_tokens"].as_u64().unwrap(),
        usage["output_tokens"].as_u64().unwrap(),
    );
    let cost = (rust_decimal::Decimal::from(input + output * 5)
        / rust_decimal::Decimal::from(1_000_000))
    .normalize();
    used(&env, lim["id"].as_str().unwrap(), &cost.to_string()).await;
}

#[tokio::test]
async fn the_long_context_beta_passes_for_a_model_whose_window_is_already_a_million_tokens() {
    let env = common::v1::env(None, None).await;
    add_model(&env, "anthropic", "claude-sonnet-4-6").await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    let lim = limit(&env, json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "month", "amount": 100 })).await;
    let long = Billed {
        path: "/v1/messages",
        anthropic: true,
        body: messages("claude-sonnet-4-6", "Hi"),
        headers: &[("anthropic-beta", "context-1m-2025-08-07")],
        param: "anthropic-beta",
        feature: "anthropic-beta: context-1m-2025-08-07",
        error_type: "permission_error",
    };
    let r = send_billed(&env, &secret, &long).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let usage = &r.json()["usage"];
    let (input, output) = (
        usage["input_tokens"].as_u64().unwrap(),
        usage["output_tokens"].as_u64().unwrap(),
    );
    let cost = (rust_decimal::Decimal::from(input * 3 + output * 15)
        / rust_decimal::Decimal::from(1_000_000))
    .normalize();
    used(&env, lim["id"].as_str().unwrap(), &cost.to_string()).await;
}

#[tokio::test]
async fn the_most_specific_spend_budget_names_itself_when_it_refuses_a_billed_tool() {
    let env = common::v1::env(None, None).await;
    let (secret, id) = key_of(&env, "k", json!({})).await;
    limit(
        &env,
        json!({ "level": "project", "kind": "spend_budget", "period": "month", "amount": 100 }),
    )
    .await;
    let b = billed_requests().swap_remove(0);
    let r = send_billed(&env, &env.key, &b).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "The project has a spend budget that can't price `code_execution_20250825`; ask an admin."
    );
    limit(&env, json!({ "level": "member", "user": env.owner.user_id, "kind": "spend_budget", "period": "month", "amount": 50 })).await;
    let r = send_billed(&env, &env.key, &b).await;
    assert!(
        r.json()["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("The member has a spend budget"),
        "{}",
        r.text()
    );
    limit(&env, json!({ "level": "key", "key": id, "kind": "spend_budget", "period": "month", "amount": 10 })).await;
    let r = send_billed(&env, &secret, &b).await;
    assert!(
        r.json()["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("This key has a spend budget"),
        "{}",
        r.text()
    );
}

pub(crate) fn limits_of(r: &Answer) -> Vec<String> {
    r.header("kaeso-limits")
        .map(|h| h.split(", ").map(str::to_owned).collect())
        .unwrap_or_default()
}

#[tokio::test]
async fn replies_say_how_much_of_a_rate_is_left_and_when_it_frees_up() {
    let env = common::v1::env(None, None).await;
    let (secret, id) = key_of(&env, "told", json!({})).await;
    limit(&env, json!({ "level": "key", "key": id, "kind": "request_rate", "period": "minute", "amount": 60 })).await;
    let r = ask(&env, &secret).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        limits_of(&r),
        ["\"key.requests.minute\";limit=60;remaining=59;reset=60"],
        "the rate counts this request"
    );
    env.app.clock.advance(time::Duration::seconds(10));
    let r = ask(&env, &secret).await;
    assert_eq!(
        limits_of(&r),
        ["\"key.requests.minute\";limit=60;remaining=58;reset=50"]
    );
    let mut streamed = capped("Hi", MOCK_OUTPUT_TOKENS);
    streamed["stream"] = json!(true);
    let r = call(&env, "/v1/messages", Some(&secret), true, Some(streamed)).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(
        limits_of(&r),
        ["\"key.requests.minute\";limit=60;remaining=57;reset=50"],
        "a stream carries it too"
    );
    assert!(
        limits_of(&ask(&env, &env.key).await).is_empty(),
        "a key without limits"
    );
}

#[tokio::test]
async fn replies_say_what_is_left_of_hard_budgets_and_a_refusal_says_nothing_is() {
    let env = common::v1::env(None, None).await;
    use kaeso_core::clock::Clock;
    let now = env.app.clock.now();
    let next_month = {
        let d = now.date();
        let (y, m) = match d.month() {
            time::Month::December => (d.year() + 1, time::Month::January),
            m => (d.year(), m.next()),
        };
        time::Date::from_calendar_date(y, m, 1)
            .unwrap()
            .midnight()
            .assume_utc()
    };
    let month = (next_month - now).whole_seconds();
    let tokens = limit(
        &env,
        json!({ "level": "project", "kind": "token_budget", "period": "total", "amount": 1000 }),
    )
    .await;
    limit(
        &env,
        json!({ "level": "project", "kind": "spend_budget", "period": "month", "amount": "500" }),
    )
    .await;
    limit(&env, json!({ "level": "project", "kind": "token_budget", "period": "day", "amount": 5000, "hard": false })).await;
    let r = ask(&env, &env.key).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let mut left = limits_of(&r);
    left.sort();
    assert_eq!(
        left,
        [
            format!("\"project.spend.month\";limit=\"500\";remaining=\"500\";reset={month}"),
            "\"project.tokens.total\";limit=1000;remaining=1000".to_owned(),
        ],
        "before this request; a soft budget isn't enforced, so it isn't told"
    );
    used(&env, tokens["id"].as_str().unwrap(), "28").await;
    let r = ask(&env, &env.key).await;
    let mut left = limits_of(&r);
    left.sort();
    assert_eq!(
        left,
        [
            format!("\"project.spend.month\";limit=\"500\";remaining=\"499.9999\";reset={month}"),
            "\"project.tokens.total\";limit=1000;remaining=972".to_owned(),
        ]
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
    limit(&env, json!({ "level": "project", "kind": "request_rate", "model": gpt, "period": "minute", "amount": 1 })).await;
    let gpt_call = || {
        call(
            &env,
            "/v1/messages",
            Some(&env.key),
            true,
            Some(messages("gpt-4o", "Hi")),
        )
    };
    let r = gpt_call().await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(
        limits_of(&r)
            .contains(&"\"project.requests.minute\";model;limit=1;remaining=0;reset=60".to_owned()),
        "{:?}",
        limits_of(&r)
    );
    let r = gpt_call().await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(
        limits_of(&r),
        ["\"project.requests.minute\";model;limit=1;remaining=0;reset=60"],
        "the limit that refused it"
    );
}

pub(crate) async fn call_as(
    env: &Env,
    path: &str,
    key: &str,
    body: Value,
    headers: &[(&str, &str)],
) -> Answer {
    use axum::body::Body;
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let mut req = axum::http::Request::builder()
        .uri(path)
        .method("POST")
        .header("authorization", format!("Bearer {key}"))
        .header("content-type", "application/json");
    for (name, value) in headers {
        req = req.header(*name, *value);
    }
    let req = req
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let headers = resp.headers().clone();
    let body = resp
        .into_body()
        .collect()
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

fn limit_headers(r: &Answer, prefix: &str) -> Vec<String> {
    let mut found: Vec<String> = r
        .headers
        .iter()
        .filter(|(n, _)| n.as_str().starts_with(prefix))
        .map(|(n, v)| format!("{n}: {}", v.to_str().unwrap()))
        .collect();
    found.sort();
    found
}

#[tokio::test]
async fn each_api_format_hears_the_binding_limits_in_its_own_rate_limit_headers() {
    let env = common::v1::env(None, None).await;
    let (secret, id) = key_of(&env, "formats", json!({})).await;
    use kaeso_core::clock::Clock;
    let now = env.app.clock.now();
    let midnight = now.date().next_day().unwrap().midnight().assume_utc();
    let to_midnight = (midnight - now).whole_seconds();
    limit(&env, json!({ "level": "key", "key": id, "kind": "request_rate", "period": "minute", "amount": 60 })).await;
    limit(
        &env,
        json!({ "level": "project", "kind": "request_budget", "period": "day", "amount": 10 }),
    )
    .await;

    let r = ask(&env, &secret).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let at = midnight
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    assert_eq!(
        limit_headers(&r, "anthropic-ratelimit-"),
        [
            "anthropic-ratelimit-requests-limit: 10".to_owned(),
            "anthropic-ratelimit-requests-remaining: 9".to_owned(),
            format!("anthropic-ratelimit-requests-reset: {at}"),
        ],
        "what is left after this request: the day's budget binds before the minute's rate, which has 59"
    );
    assert!(limit_headers(&r, "x-ratelimit-").is_empty());
    assert!(limit_headers(&r, "x-codex-").is_empty());

    let r = call_as(
        &env,
        "/v1/chat/completions",
        &secret,
        chat("gpt-4o", "Hi"),
        &[],
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let (h, m, s) = (
        to_midnight / 3600,
        to_midnight % 3600 / 60,
        to_midnight % 60,
    );
    let reset = if h > 0 {
        format!("{h}h{m}m{s}s")
    } else if m > 0 {
        format!("{m}m{s}s")
    } else {
        format!("{s}s")
    };
    assert_eq!(
        limit_headers(&r, "x-ratelimit-"),
        [
            "x-ratelimit-limit-requests: 10".to_owned(),
            "x-ratelimit-remaining-requests: 8".to_owned(),
            format!("x-ratelimit-reset-requests: {reset}"),
        ]
    );
    assert!(limit_headers(&r, "anthropic-ratelimit-").is_empty());

    let r = call_as(
        &env,
        "/v1/responses",
        &secret,
        json!({ "model": "gpt-4o", "input": "Hi" }),
        &[],
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        limit_headers(&r, "x-codex-"),
        [
            "x-codex-primary-reset-at: ".to_owned() + &midnight.unix_timestamp().to_string(),
            "x-codex-primary-used-percent: 30".to_owned(),
            "x-codex-primary-window-minutes: 1440".to_owned(),
            "x-codex-secondary-reset-at: ".to_owned() + &(now.unix_timestamp() + 60).to_string(),
            "x-codex-secondary-used-percent: 5".to_owned(),
            "x-codex-secondary-window-minutes: 1".to_owned(),
        ],
        "the most used budget first, then the most used rate"
    );
    assert_eq!(r.header("x-ratelimit-remaining-requests"), Some("7"));
}

#[tokio::test]
async fn codex_hears_a_used_up_budget_as_a_gateway_spend_limit_and_other_apps_as_openai_says_it() {
    let env = common::v1::env(None, None).await;
    limit(
        &env,
        json!({ "level": "project", "kind": "request_budget", "period": "day", "amount": 1 }),
    )
    .await;
    let ask = |headers: &'static [(&'static str, &'static str)]| {
        call_as(
            &env,
            "/v1/responses",
            &env.key,
            json!({ "model": "gpt-4o", "input": "Hi" }),
            headers,
        )
    };
    let codex: &[(&str, &str)] = &[
        ("originator", "codex_exec"),
        ("user-agent", "codex_exec/0.179.0 (Debian 13.0.0; x86_64)"),
    ];
    assert_eq!(ask(codex).await.status, StatusCode::OK);

    let r = ask(codex).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    let error = &r.json()["error"];
    assert_eq!(error["type"], "usage_limit_reached");
    assert_eq!(error["code"], "spend_limit_reached");
    assert!(
        error["message"]
            .as_str()
            .unwrap()
            .starts_with("Budget used up: the project's daily request budget"),
        "{error}"
    );
    assert_eq!(r.header("x-should-retry"), Some("false"));
    assert!(r.header("retry-after").is_some());
    assert_eq!(r.header("x-codex-primary-used-percent"), Some("100"));

    let r = ask(&[("user-agent", "my-app/1.0")]).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(r.json()["error"]["code"], "insufficient_quota");
    let r = ask(&[
        ("originator", "codex_exec"),
        ("user-agent", "codex_exec/0.177.2 (Debian 13.0.0; x86_64)"),
    ])
    .await;
    assert_eq!(
        r.json()["error"]["code"],
        "insufficient_quota",
        "Codex before 0.178 reads the gateway's shape as a ChatGPT plan's"
    );
    assert_eq!(r.header("x-codex-primary-used-percent"), Some("100"));

    let r = call_as(
        &env,
        "/v1/chat/completions",
        &env.key,
        chat("gpt-4o", "Hi"),
        codex,
    )
    .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(
        r.json()["error"]["code"],
        "insufficient_quota",
        "Codex speaks Responses; Chat keeps OpenAI's shape"
    );
}

#[tokio::test]
async fn codex_hears_a_request_that_could_cross_a_budget_as_a_gateway_spend_limit_too() {
    let env = common::v1::env(None, None).await;
    limit(
        &env,
        json!({ "level": "project", "kind": "token_budget", "period": "day", "amount": 50 }),
    )
    .await;
    let r = call_as(
        &env,
        "/v1/responses",
        &env.key,
        json!({ "model": "gpt-4o", "input": "Hi", "max_output_tokens": 1000 }),
        &[
            ("originator", "codex_cli_rs"),
            ("user-agent", "codex_cli_rs/0.179.0 (Mac OS 26.1.0; arm64)"),
        ],
    )
    .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    let error = &r.json()["error"];
    assert_eq!(error["code"], "spend_limit_reached");
    assert_eq!(
        error["message"],
        "This request could exceed the project's daily token budget of 50 tokens; ask for fewer output tokens."
    );
    assert_eq!(r.header("x-should-retry"), Some("false"));
}

#[tokio::test]
async fn only_someone_who_may_see_limits_is_told_and_spend_only_with_costs() {
    let env = common::v1::env(None, None).await;
    limit(
        &env,
        json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": 100 }),
    )
    .await;
    limit(
        &env,
        json!({ "level": "project", "kind": "spend_budget", "period": "total", "amount": "10" }),
    )
    .await;
    let key_without = |removed: &'static str| {
        let env = &env;
        async move {
            let account = env
                .app
                .post(
                    &format!("{}/service-accounts", base(env)),
                    json!({ "name": format!("no-{removed}"), "role": "developer", "rights_removed": [removed] }),
                    Some(&env.owner.cookie),
                )
                .await;
            assert_eq!(account.status, StatusCode::CREATED, "{:?}", account.body);
            let key = env
                .app
                .post(
                    &format!(
                        "{}/service-accounts/{}/keys",
                        base(env),
                        account.body["id"].as_str().unwrap()
                    ),
                    json!({ "name": removed }),
                    Some(&env.owner.cookie),
                )
                .await;
            assert_eq!(key.status, StatusCode::CREATED, "{:?}", key.body);
            key.body["secret"].as_str().unwrap().to_owned()
        }
    };
    let no_costs = key_without("costs.view").await;
    let r = ask(&env, &no_costs).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        limits_of(&r),
        ["\"project.requests.minute\";limit=100;remaining=99;reset=60"]
    );
    let no_limits = key_without("limits.view").await;
    let r = ask(&env, &no_limits).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-limits"), None);
    assert!(limit_headers(&r, "anthropic-ratelimit-").is_empty());
}

// Every place that says when today ends names one instant, whatever the zone does that day.
#[tokio::test]
async fn overview_a_budget_a_key_and_their_messages_end_the_day_at_the_same_hour() {
    use time::macros::datetime;
    for (zone, now, next, ends, words) in [
        (
            "Europe/Berlin",
            datetime!(2026-03-29 9:00 UTC),
            "2026-03-30",
            "2026-03-29T22:00:00Z",
            "30 Mar 2026, 00:00 Europe/Berlin",
        ),
        (
            "Europe/Berlin",
            datetime!(2026-10-25 9:00 UTC),
            "2026-10-26",
            "2026-10-25T23:00:00Z",
            "26 Oct 2026, 00:00 Europe/Berlin",
        ),
        (
            "America/New_York",
            datetime!(2026-11-01 9:00 UTC),
            "2026-11-02",
            "2026-11-02T05:00:00Z",
            "2 Nov 2026, 00:00 America/New_York",
        ),
        (
            "Asia/Kolkata",
            datetime!(2026-07-14 9:00 UTC),
            "2026-07-15",
            "2026-07-14T18:30:00Z",
            "15 Jul 2026, 00:00 Asia/Kolkata",
        ),
        // The clocks go from midnight to 1:00, where the next day begins.
        (
            "America/Santiago",
            datetime!(2026-09-05 15:00 UTC),
            "2026-09-06",
            "2026-09-06T04:00:00Z",
            "6 Sep 2026, 01:00 America/Santiago",
        ),
        (
            "UTC",
            datetime!(2026-10-25 9:00 UTC),
            "2026-10-26",
            "2026-10-26T00:00:00Z",
            "26 Oct 2026, 00:00 UTC",
        ),
    ] {
        let loopback = ("KAESO_WEBHOOKS_ALLOWED_NETWORKS", "127.0.0.0/8");
        let env = common::v1::env(None, Some(&[loopback])).await;
        env.app.clock.set(now);
        sqlx::query("UPDATE instance_settings SET timezone = $1")
            .bind(zone)
            .execute(&env.app.state.pg)
            .await
            .unwrap();
        let receiver = kaeso_testkit::webhooks::MockReceiver::start().await;
        env.app
            .post(
                &format!("/orgs/{}/webhooks", env.owner.org_id),
                json!({ "name": "On-call", "url": receiver.url, "kinds": ["budget_alerts"] }),
                Some(&env.owner.cookie),
            )
            .await
            .expect_status(StatusCode::CREATED);

        let overview = format!("/orgs/{}/overview", env.owner.org_id);
        let page = env.app.get(&overview, &env.owner.cookie).await;
        assert_eq!(page.body["today"]["ends_at"], ends, "{zone}: Overview");
        let ending = json!({ "name": "ends", "expires_on": next, "time_zone": "instance" });
        let key = env
            .app
            .post(
                &format!("{}/keys", base(&env)),
                ending,
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(key.body["expires_at"], ends, "{zone}: a key");
        let lim = limit(&env, json!({ "level": "project", "kind": "token_budget", "period": "day", "amount": 50, "hard": false, "alert_thresholds": [50] })).await;
        assert_eq!(lim["resets_at"], ends, "{zone}: a budget");

        assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
        used(&env, lim["id"].as_str().unwrap(), "28").await;
        env.app.wait_for_mail("owner@example.com", 1).await;
        let mails = env.app.mail.to("owner@example.com");
        let alert = mails
            .iter()
            .find(|m| m.subject.contains("daily token budget"))
            .unwrap();
        let resets = format!("Resets: {words}\n");
        assert!(alert.text.contains(&resets), "{zone}: {}", alert.text);
        crate::webhooks::deliver(&env).await;
        let sent = receiver.got();
        assert_eq!(sent.len(), 1, "{zone}");
        assert_eq!(
            sent[0].json()["data"]["resets_at"],
            ends,
            "{zone}: a webhook"
        );
    }
}
