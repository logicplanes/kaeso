#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use axum::http::{Method, StatusCode};
use common::v1::{Env, OPENAI_SECRET, call, chat};
use serde_json::{Value, json};

const FIRST: &str = "sk-test-pool-first-key-00001111";
const SECOND: &str = "sk-test-pool-second-key-0002222";

async fn add_key(env: &Env, name: &str, secret: &str) -> String {
    let r = env
        .app
        .post(
            &format!("/orgs/{}/credentials", env.owner.org_id),
            json!({ "provider": "openai", "name": name, "secret": secret }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    r.body["id"].as_str().unwrap().to_owned()
}

async fn assign(env: &Env, key: &str, body: Value) -> common::Resp {
    env.app
        .call(
            Method::PUT,
            &format!("/orgs/{}/credentials/{key}/projects", env.owner.org_id),
            Some(body),
            Some(&env.owner.cookie),
        )
        .await
}

// Two keys of OpenAI in the project's pool, besides the org's default, which the project no longer
// uses once keys are assigned to it.
async fn pool() -> (Env, String, String) {
    let env = common::v1::env(None, None).await;
    let first = add_key(&env, "First", FIRST).await;
    let second = add_key(&env, "Second", SECOND).await;
    for key in [&first, &second] {
        let r = assign(&env, key, json!({ "projects": [env.project] })).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    }
    (env, first, second)
}

fn used(env: &Env) -> String {
    let auth = env.mock.last().unwrap();
    let auth = auth.header("authorization").unwrap();
    auth.trim_start_matches("Bearer ").to_owned()
}

async fn ask(env: &Env, text: &str) -> common::v1::Answer {
    call(
        env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat("gpt-4o", text)),
    )
    .await
}

#[tokio::test]
async fn a_caller_stays_on_its_key_and_a_rate_limited_key_gives_way_to_the_next_then_waits() {
    let (env, _, _) = pool().await;
    let mut drawn = Vec::new();
    for _ in 0..4 {
        let r = ask(&env, "Hi").await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        drawn.push(used(&env));
    }
    let mine = drawn[0].clone();
    assert!(
        drawn.iter().all(|k| *k == mine),
        "one caller, one key: {drawn:?}"
    );
    assert!(
        [FIRST, SECOND].contains(&mine.as_str()),
        "the default is out of the pool"
    );
    let other = if mine == FIRST { SECOND } else { FIRST };

    let before = env.mock.received().len();
    let r = ask(
        &env,
        &format!("Hi [mock:key-fail={mine} rate-limit-tokens-429]"),
    )
    .await;
    assert_eq!(
        r.status,
        StatusCode::OK,
        "the pool's other key answers: {}",
        r.text()
    );
    assert_eq!(used(&env), other);
    assert_eq!(
        env.mock.received().len(),
        before + 2,
        "both keys were asked"
    );

    let before = env.mock.received().len();
    let r = ask(
        &env,
        &format!("Hi [mock:key-fail={mine} rate-limit-tokens-429]"),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        env.mock.received().len(),
        before + 1,
        "the held key is skipped"
    );
    assert_eq!(used(&env), other);

    env.app.clock.advance(time::Duration::seconds(3));
    let r = ask(&env, "Hi").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        used(&env),
        mine,
        "after its retry-after the caller's key is back"
    );
}

#[tokio::test]
async fn a_refused_key_gives_way_but_a_failure_of_the_request_does_not() {
    let (env, _, _) = pool().await;
    ask(&env, "Hi").await;
    let mine = used(&env);
    let r = ask(
        &env,
        &format!("Hi [mock:key-fail={mine} invalid-api-key-401]"),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_ne!(used(&env), mine);

    let before = env.mock.received().len();
    let r = ask(&env, "Hi [mock:fail=gpt-4o context-length-exceeded-400]").await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(
        env.mock.received().len(),
        before + 1,
        "no other key is tried"
    );

    let before = env.mock.received().len();
    let r = ask(
        &env,
        &format!("Hi [mock:key-fail={FIRST} rate-limit-tokens-429] [mock:key-fail={SECOND} rate-limit-tokens-429]"),
    )
    .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert!(env.mock.received().len() <= before + 2);
}

#[tokio::test]
async fn a_key_that_lacks_a_right_gives_way_to_one_that_has_it_and_waits_like_a_refused_one() {
    let (env, _, _) = pool().await;
    ask(&env, "Hi").await;
    let mine = used(&env);
    for (failure, asked) in [
        ("missing-scope-401", 2),
        ("missing-scope-without-code-401", 1),
    ] {
        let before = env.mock.received().len();
        let r = ask(&env, &format!("Hi [mock:key-fail={mine} {failure}]")).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        assert_ne!(used(&env), mine);
        assert_eq!(
            env.mock.received().len(),
            before + asked,
            "the other key answers, and the first one is held after its refusal"
        );
    }
    env.app.clock.advance(time::Duration::minutes(5));
    let r = ask(&env, "Hi").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(used(&env), mine);
}

#[tokio::test]
async fn an_alias_step_says_how_many_keys_it_tried_and_falls_back_only_when_all_are_limited() {
    let (env, _, _) = pool().await;
    let base = format!("/orgs/{}/projects/{}", env.owner.org_id, env.project);
    let models = env
        .app
        .get(&format!("{base}/models"), &env.owner.cookie)
        .await;
    let id = |name: &str| {
        models.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["model_id"] == name)
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let r = env
        .app
        .post(
            &format!("{base}/aliases"),
            json!({ "name": "sturdy", "route": { "type": "model", "model": id("gpt-4o"), "fallback": { "type": "model", "model": id("claude-haiku-4-5") } } }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let alias = |text: &str| {
        call(
            &env,
            "/v1/chat/completions",
            Some(&env.key),
            false,
            Some(chat("sturdy", text)),
        )
    };
    alias("Hi").await;
    let mine = used(&env);
    let r = alias(&format!("Hi [mock:key-fail={mine} rate-limit-tokens-429]")).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-model"), Some("gpt-4o"), "no fallback");
    let route = r.header("kaeso-route").unwrap().to_owned();
    assert!(
        route.contains(";status=200") && route.contains(";tries=2"),
        "{route}"
    );

    let r = alias(&format!(
        "Hi [mock:key-fail={FIRST} rate-limit-tokens-429] [mock:key-fail={SECOND} rate-limit-tokens-429]"
    ))
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        r.header("kaeso-model"),
        Some("claude-haiku-4-5"),
        "every key was limited"
    );
}

#[tokio::test]
async fn weights_are_listed_checked_and_kept_per_project() {
    let (env, first, _) = pool().await;
    let r = assign(
        &env,
        &first,
        json!({ "projects": [env.project], "weights": { env.project.clone(): 30 } }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["projects"][0]["weight"], 30);
    for (weights, message) in [
        (json!({ env.project.clone(): 0 }), "A weight is 1 to 100."),
        (json!({ env.project.clone(): 101 }), "A weight is 1 to 100."),
        (
            json!({ "proj_00000000000000000000000000": 2 }),
            "`proj_00000000000000000000000000` is not one of the key's `projects`.",
        ),
    ] {
        let r = assign(
            &env,
            &first,
            json!({ "projects": [env.project], "weights": weights }),
        )
        .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{message}: {:?}", r.body);
        assert_eq!(r.body["error"]["message"], message);
        assert_eq!(r.body["error"]["param"], "weights");
    }
    let listed = env
        .app
        .get(
            &format!("/orgs/{}/credentials", env.owner.org_id),
            &env.owner.cookie,
        )
        .await;
    let mut weights: Vec<(String, Value)> = listed.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|k| !k["projects"].as_array().unwrap().is_empty())
        .map(|k| {
            (
                k["name"].as_str().unwrap().to_owned(),
                k["projects"][0]["weight"].clone(),
            )
        })
        .collect();
    weights.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        weights,
        [
            ("First".to_owned(), json!(30)),
            ("Second".to_owned(), json!(1))
        ]
    );

    let r = assign(&env, &first, json!({ "projects": [] })).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    for _ in 0..3 {
        ask(&env, "Hi").await;
        assert_eq!(used(&env), SECOND, "a pool of one");
    }
    let second = listed.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["name"] == "Second")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assign(&env, &second, json!({ "projects": [] })).await;
    ask(&env, "Hi").await;
    assert_eq!(used(&env), OPENAI_SECRET, "no key assigned: the default");
}

async fn new_caller(env: &Env, name: &str) -> String {
    let r = env
        .app
        .post(
            &format!("/orgs/{}/projects/{}/keys", env.owner.org_id, env.project),
            json!({ "name": name }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    r.body["secret"].as_str().unwrap().to_owned()
}

// The keys in the order the project tries them: `first` at priority 1, `second` at 2.
async fn in_order(env: &Env, first: &str, second: &str) {
    for (key, priority) in [(first, 1), (second, 2)] {
        let r = assign(
            env,
            key,
            json!({ "projects": [env.project], "priorities": { env.project.clone(): priority } }),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        assert_eq!(r.body["projects"][0]["priority"], priority);
    }
}

#[tokio::test]
async fn every_caller_starts_on_the_lowest_priority_and_moves_on_only_while_that_key_waits() {
    let (env, first, second) = pool().await;
    let mut callers = vec![env.key.clone()];
    for i in 0..7 {
        callers.push(new_caller(&env, &format!("Caller {i}")).await);
    }
    for (ahead, behind, leads, follows, failure) in [
        (&first, &second, FIRST, SECOND, "invalid-api-key-401"),
        (&second, &first, SECOND, FIRST, "rate-limit-tokens-429"),
    ] {
        in_order(&env, ahead, behind).await;
        for key in &callers {
            let r = call(
                &env,
                "/v1/chat/completions",
                Some(key),
                false,
                Some(chat("gpt-4o", "Hi")),
            )
            .await;
            assert_eq!(r.status, StatusCode::OK, "{}", r.text());
            assert_eq!(used(&env), leads, "every caller starts on the same key");
        }

        let r = ask(&env, &format!("Hi [mock:key-fail={leads} {failure}]")).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        assert_eq!(used(&env), follows, "the next priority answers");
        for key in &callers {
            call(
                &env,
                "/v1/chat/completions",
                Some(key),
                false,
                Some(chat("gpt-4o", "Hi")),
            )
            .await;
            assert_eq!(used(&env), follows, "the key waits for every caller");
        }
        env.app.clock.advance(time::Duration::minutes(6));
        ask(&env, "Hi").await;
        assert_eq!(used(&env), leads, "after its wait the first key is back");
    }
}

#[tokio::test]
async fn priorities_are_listed_checked_and_kept_until_changed() {
    let (env, first, second) = pool().await;
    let r = assign(
        &env,
        &first,
        json!({ "projects": [env.project], "priorities": { env.project.clone(): 100 } }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["projects"][0]["priority"], 100);
    assert_eq!(r.body["projects"][0]["weight"], 1);
    for (priorities, message) in [
        (json!({ env.project.clone(): 0 }), "A priority is 1 to 100."),
        (
            json!({ env.project.clone(): 101 }),
            "A priority is 1 to 100.",
        ),
        (
            json!({ "proj_00000000000000000000000000": 2 }),
            "`proj_00000000000000000000000000` is not one of the key's `projects`.",
        ),
    ] {
        let r = assign(
            &env,
            &first,
            json!({ "projects": [env.project], "priorities": priorities }),
        )
        .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{message}: {:?}", r.body);
        assert_eq!(r.body["error"]["message"], message);
        assert_eq!(r.body["error"]["param"], "priorities");
    }
    for (key, projects, kept) in [
        (&first, json!([env.project]), json!(100)),
        (&second, json!([env.project]), json!(1)),
        (&first, json!([]), Value::Null),
        (&first, json!([env.project]), json!(1)),
    ] {
        let r = assign(&env, key, json!({ "projects": projects })).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        assert_eq!(r.body["projects"][0]["priority"], kept);
    }
}

// What a realtime session, a batch or a video job uses, which stay on one key.
#[tokio::test]
async fn the_projects_first_key_is_the_lowest_priority_then_the_one_assigned_first() {
    use kaeso_store::pg::credentials::{key_in_use, resolve};
    let (env, first, second) = pool().await;
    let pg = &env.app.state.pg;
    let (org, project) = (common::uuid(&env.owner.org_id), common::uuid(&env.project));
    let picked = async || {
        let key = resolve(pg, org, project, "openai").await.unwrap().unwrap();
        let in_use = key_in_use(pg, org, project, "openai")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(key.id, in_use.id);
        key.id
    };
    assert_eq!(picked().await, common::uuid(&first));
    in_order(&env, &second, &first).await;
    assert_eq!(picked().await, common::uuid(&second));
    in_order(&env, &first, &second).await;
    assert_eq!(picked().await, common::uuid(&first));
}

#[tokio::test]
async fn a_free_models_limit_sets_a_key_aside_for_that_model_and_an_empty_one_still_serves_it() {
    let (env, _, _) = pool().await;
    let zero = json!({ "input_price": "0", "output_price": "0", "cache_read_price": "0" });
    let added = env
        .app
        .post(
            &format!("/orgs/{}/projects/{}/models", env.owner.org_id, env.project),
            json!({ "provider": "openai", "model_id": "gpt-4.1-nano", "overrides": zero }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(added.status, StatusCode::CREATED, "{:?}", added.body);
    let ask = async |model: &str, text: String| {
        let r = call(
            &env,
            "/v1/chat/completions",
            Some(&env.key),
            false,
            Some(chat(model, &text)),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{model} {text}: {}", r.text());
        used(&env)
    };
    let mine = ask("gpt-4o", "Hi".into()).await;
    let other = if mine == FIRST { SECOND } else { FIRST };
    for limit in ["rate-limit-tokens-429", "insufficient-quota-429"] {
        let failing = format!("Hi [mock:key-fail={mine} {limit}]");
        assert_eq!(ask("gpt-4.1-nano", failing).await, other, "{limit}");
        assert_eq!(ask("gpt-4.1-nano", "Hi".into()).await, other, "{limit}");
        assert_eq!(
            ask("gpt-4o", "Hi".into()).await,
            mine,
            "{limit}: the paid model keeps its key"
        );
        env.app.clock.advance(time::Duration::minutes(5));
        assert_eq!(ask("gpt-4.1-nano", "Hi".into()).await, mine, "{limit}");
    }
    let empty = format!("Hi [mock:key-fail={mine} insufficient-quota-429]");
    assert_eq!(ask("gpt-4o", empty).await, other);
    assert_eq!(ask("gpt-4o", "Hi".into()).await, other, "the key is empty");
    assert_eq!(
        ask("gpt-4.1-nano", "Hi".into()).await,
        mine,
        "a free model needs no credit"
    );
    env.app.clock.advance(time::Duration::minutes(5));
    let refused = format!("Hi [mock:key-fail={mine} invalid-api-key-401]");
    assert_eq!(ask("gpt-4.1-nano", refused).await, other);
    assert_eq!(
        ask("gpt-4o", "Hi".into()).await,
        other,
        "a refused key is out for every model"
    );
}

// SpaceX refuses an account without credit with 403 as well as with 402.
#[tokio::test]
async fn a_403_for_an_account_out_of_credit_waits_like_a_402_and_codex_hears_it_once() {
    const EMPTY: &str = "providers/xai/out-of-credits-403";
    let (env, _, _) = pool().await;
    let base = format!("/orgs/{}/projects/{}", env.owner.org_id, env.project);
    let models = env
        .app
        .get(&format!("{base}/models"), &env.owner.cookie)
        .await;
    let id = |name: &str| {
        let models = models.body["data"].as_array().unwrap();
        models.iter().find(|m| m["model_id"] == name).unwrap()["id"].clone()
    };
    env.app
        .post(
            &format!("{base}/aliases"),
            json!({ "name": "sturdy", "route": { "type": "model", "model": id("gpt-4o"), "fallback": { "type": "model", "model": id("claude-haiku-4-5") } } }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    ask(&env, "Hi").await;
    let mine = used(&env);

    let r = ask(&env, &format!("Hi [mock:key-fail={mine} {EMPTY}]")).await;
    assert_eq!(r.status, StatusCode::OK, "the pool's other key answers");
    assert_ne!(used(&env), mine);

    let both = format!("Hi [mock:key-fail={FIRST} {EMPTY}] [mock:key-fail={SECOND} {EMPTY}]");
    env.app.clock.advance(time::Duration::minutes(5));
    for (agent, status, code) in [
        (
            "codex-tui/0.180.0 (Mac OS 27.3.0; arm64)",
            400,
            json!("invalid_prompt"),
        ),
        (
            "Codex Desktop/0.180.0-alpha.5.1 (Mac OS 27.3.0; arm64)",
            400,
            json!("invalid_prompt"),
        ),
        ("my-app/1.0", 502, Value::Null),
    ] {
        let r = crate::limits::call_as(
            &env,
            "/v1/responses",
            &env.key,
            json!({ "model": "gpt-4o", "input": both }),
            &[("user-agent", agent)],
        )
        .await;
        assert_eq!(r.status.as_u16(), status, "{agent}: {}", r.text());
        assert_eq!(r.header("x-should-retry"), Some("false"), "{agent}");
        assert_eq!(
            r.json()["error"]["message"],
            "The provider refused this project's provider key for billing or quota reasons. Ask an organization admin to check it under Providers."
        );
        assert_eq!(r.json()["error"]["code"], code, "{agent}");
    }

    env.app.clock.advance(time::Duration::minutes(5));
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat("sturdy", &both)),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-model"), Some("claude-haiku-4-5"));

    // Nothing lasts: once there is credit again, the same key serves the same model.
    env.app.clock.advance(time::Duration::minutes(5));
    let r = ask(&env, "Hi").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(used(&env), mine);
}
