//! What a newer release stored and this one doesn't know: after going back to it, and while both
//! run in a rolling update. A project goes on working, and an update keeps what it doesn't know.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use common::v1::{Answer, Capture, Env, call, chat};
use serde_json::{Value, json};

async fn env() -> Env {
    common::v1::env(Some(Arc::new(Capture::default())), None).await
}

fn base(env: &Env) -> String {
    format!("/orgs/{}/projects/{}", env.owner.org_id, env.project)
}

async fn sql(env: &Env, statement: &'static str) {
    let r = sqlx::query(statement)
        .execute(&env.app.state.pg)
        .await
        .unwrap();
    assert!(r.rows_affected() > 0, "{statement}");
    kaeso_server::services::catalogue::forget(&env.app.state, project(env)).await;
}

fn project(env: &Env) -> uuid::Uuid {
    env.project
        .parse::<kaeso_core::id::ProjectId>()
        .unwrap()
        .uuid()
}

async fn stored(env: &Env, query: &'static str) -> Value {
    sqlx::query_scalar(query)
        .fetch_one(&env.app.state.pg)
        .await
        .unwrap()
}

async fn ask(env: &Env, model: &str) -> Answer {
    call(
        env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat(model, "Hello")),
    )
    .await
}

async fn send(env: &Env, method: Method, path: &str, body: Value) -> common::Resp {
    env.app
        .call(method, path, Some(body), Some(&env.owner.cookie))
        .await
}

async fn model_id(env: &Env, model: &str) -> String {
    let list = env
        .app
        .get(&format!("{}/models", base(env)), &env.owner.cookie)
        .await;
    list.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["model_id"] == model)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[tokio::test]
async fn a_project_whose_prices_and_overrides_hold_unknown_fields_works_and_an_update_keeps_them() {
    let env = env().await;
    send(
        &env,
        Method::POST,
        &format!("{}/prices", base(&env)),
        json!({ "provider": "openai", "model_id": "gpt-4o", "prices": { "input_price": "2", "output_price": "8" } }),
    )
    .await
    .expect_status(StatusCode::CREATED);
    sql(
        &env,
        r#"UPDATE project_prices SET prices = prices || '{"price_of_tomorrow": "9"}'"#,
    )
    .await;
    sql(&env, r#"UPDATE catalogue_models SET overrides = overrides || '{"tomorrow": {"on": true}}' WHERE model_id = 'gpt-4o'"#).await;

    let r = ask(&env, "gpt-4o").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let o = env.outcomes().await.pop().unwrap();
    assert_eq!(
        o.prices.as_ref().unwrap().input_price,
        "2".parse().ok(),
        "the project's own price"
    );

    let model = format!("{}/models/{}", base(&env), model_id(&env, "gpt-4o").await);
    let refused = send(
        &env,
        Method::PATCH,
        &model,
        json!({ "overrides": { "price_of_tomorrow": "1" } }),
    )
    .await;
    assert_eq!(
        refused.status,
        StatusCode::BAD_REQUEST,
        "{:?}",
        refused.body
    );
    send(
        &env,
        Method::PATCH,
        &model,
        json!({ "overrides": { "input_price": "3", "timeout_seconds": 60 } }),
    )
    .await
    .expect_status(StatusCode::OK);
    let overrides = stored(
        &env,
        "SELECT overrides FROM catalogue_models WHERE model_id = 'gpt-4o'",
    )
    .await;
    assert_eq!(overrides["tomorrow"], json!({ "on": true }), "{overrides}");
    assert_eq!(overrides["timeout_seconds"], 60);
    let prices = stored(
        &env,
        "SELECT prices FROM project_prices ORDER BY created_at DESC, id DESC LIMIT 1",
    )
    .await;
    assert_eq!(
        prices,
        json!({ "input_price": "3", "output_price": "8", "price_of_tomorrow": "9" })
    );
}

#[tokio::test]
async fn an_alias_with_an_unknown_rule_refuses_requests_and_every_other_model_and_alias_works() {
    let env = env().await;
    let gpt = model_id(&env, "gpt-4o").await;
    let step = json!({ "type": "model", "model": gpt });
    let mut ids = Vec::new();
    for (name, route) in [
        ("plain", step.clone()),
        (
            "ruled",
            json!({ "type": "condition", "match": "all", "rules": [{ "field": "input_tokens", "op": "at_least", "value": 1 }], "then": step, "else": step }),
        ),
    ] {
        let r = send(
            &env,
            Method::POST,
            &format!("{}/aliases", base(&env)),
            json!({ "name": name, "route": route }),
        )
        .await
        .expect_status(StatusCode::CREATED);
        ids.push(r.body["id"].as_str().unwrap().to_owned());
    }
    sql(
        &env,
        r#"UPDATE aliases SET route = route || '{"tomorrow": 1}' WHERE name = 'plain'"#,
    )
    .await;
    sql(&env, r#"UPDATE aliases SET route = jsonb_set(route, '{rules,0,tomorrow}', 'true') WHERE name = 'ruled'"#).await;

    for model in ["gpt-4o", "plain"] {
        let r = ask(&env, model).await;
        assert_eq!(r.status, StatusCode::OK, "{model}: {}", r.text());
    }
    let r = ask(&env, "ruled").await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE, "{}", r.text());
    let list = env
        .app
        .get(&format!("{}/aliases", base(&env)), &env.owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(list.body["data"].as_array().unwrap().len(), 1);

    let mut slower = json!({ "type": "model", "model": gpt });
    slower["timeout_seconds"] = json!(60);
    send(
        &env,
        Method::PATCH,
        &format!("{}/aliases/{}", base(&env), ids[0]),
        json!({ "route": slower }),
    )
    .await
    .expect_status(StatusCode::OK);
    let route = stored(&env, "SELECT route FROM aliases WHERE name = 'plain'").await;
    assert_eq!(
        (&route["tomorrow"], &route["timeout_seconds"]),
        (&json!(1), &json!(60)),
        "{route}"
    );
}

const UNREADABLE: &str = "This version of Kaeso can't read the alias `gpt-4o`, which a newer one saved; update Kaeso to use it.";

// An alias with a model's name, whose rule sends some requests to another model. Without the
// alias they would all reach the model it hides.
async fn hiding(env: &Env) -> (String, String) {
    let hidden = model_id(env, "gpt-4o").await;
    let private = model_id(env, "claude-haiku-4-5").await;
    let step = |id: &str| json!({ "type": "model", "model": id });
    let r = send(
        env,
        Method::POST,
        &format!("{}/aliases", base(env)),
        json!({ "name": "gpt-4o", "route": {
            "type": "condition", "match": "all",
            "rules": [{ "field": "input_tokens", "op": "at_least", "value": 1 }],
            "then": step(&private), "else": step(&hidden),
        } }),
    )
    .await
    .expect_status(StatusCode::CREATED);
    sql(
        env,
        r#"UPDATE aliases SET route = jsonb_set(route, '{rules,0}', '{"field": "tomorrow"}')"#,
    )
    .await;
    (r.body["id"].as_str().unwrap().to_owned(), private)
}

fn named(list: &Value) -> Vec<&str> {
    list["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn a_request_never_passes_an_unreadable_alias_to_the_model_whose_name_it_has() {
    let env = env().await;
    hiding(&env).await;
    let sent = env.mock.last().is_some();
    for name in ["gpt-4o", "GPT 4o", "Gpt_4o"] {
        let r = ask(&env, name).await;
        assert_eq!(
            r.status,
            StatusCode::SERVICE_UNAVAILABLE,
            "{name}: {}",
            r.text()
        );
        assert_eq!(r.json()["error"]["message"], UNREADABLE, "{name}");
    }
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(common::v1::messages("gpt-4o", "Hello")),
    )
    .await;
    assert_eq!(r.status.as_u16(), 529, "{}", r.text());
    assert_eq!(r.json()["error"]["message"], UNREADABLE);
    let r = call(&env, "/v1/models/gpt-4o", Some(&env.key), false, None).await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE, "{}", r.text());
    let r = crate::alias_spellings::upload_batch(&env, &env.key, "gpt-4o").await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert!(r.text().contains("can't read the alias"), "{}", r.text());
    let r = crate::alias_spellings::play(&env, "gpt-4o").await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE, "{}", r.text());
    assert!(r.text().contains("can't read the alias"), "{}", r.text());
    let other = crate::alias_spellings::key_for(&env, &model_id(&env, "gpt-4o-mini").await).await;
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&other),
        false,
        Some(chat("gpt-4o", "Hello")),
    )
    .await;
    assert_eq!(
        r.status,
        StatusCode::NOT_FOUND,
        "a key that may use none of its models doesn't learn of the alias: {}",
        r.text()
    );
    assert_eq!(env.mock.last().is_some(), sent, "nothing reached a model");

    let r = ask(&env, "openai/gpt-4o").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let list = call(&env, "/v1/models", Some(&env.key), false, None)
        .await
        .json();
    let names = named(&list);
    assert!(names.contains(&"openai/gpt-4o"), "{names:?}");
    assert!(!names.contains(&"gpt-4o"), "{names:?}");
}

#[tokio::test]
async fn an_unreadable_alias_keeps_its_name_and_the_models_it_uses() {
    let env = env().await;
    let (alias, private) = hiding(&env).await;
    let aliases = format!("{}/aliases", base(&env));
    let step = json!({ "type": "model", "model": private });
    let taken = send(
        &env,
        Method::POST,
        &aliases,
        json!({ "name": "GPT_4o", "route": step }),
    )
    .await;
    assert_eq!(taken.status, StatusCode::BAD_REQUEST, "{:?}", taken.body);
    let taken = send(
        &env,
        Method::POST,
        &aliases,
        json!({ "name": "gpt-4o", "route": step }),
    )
    .await;
    assert_eq!(taken.status, StatusCode::CONFLICT, "{:?}", taken.body);
    let one = env
        .app
        .get(&format!("{aliases}/{alias}"), &env.owner.cookie)
        .await;
    assert_eq!(one.status, StatusCode::CONFLICT, "{:?}", one.body);
    assert_eq!(one.body["error"]["message"], UNREADABLE);

    let model = format!("{}/models/{private}", base(&env));
    let shown = env.app.get(&model, &env.owner.cookie).await;
    assert_eq!(shown.body["aliases"], json!(["gpt-4o"]));
    let r = env
        .app
        .call(Method::DELETE, &model, None, Some(&env.owner.cookie))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    assert_eq!(
        r.body["error"]["message"],
        "Kaeso can't read the alias `gpt-4o`, which uses this model; update Kaeso or delete the alias."
    );
    let list = env
        .app
        .get(&aliases, &env.owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(list.body["data"], json!([]));
    let listed = &list.body["unreadable"];
    assert_eq!(listed.as_array().unwrap().len(), 1, "{listed}");
    assert_eq!(
        (&listed[0]["id"], &listed[0]["name"]),
        (&json!(alias), &json!("gpt-4o"))
    );
    let targets: Vec<&Value> = listed[0]["models"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| &m["target"])
        .collect();
    assert!(
        targets.contains(&&json!("anthropic/claude-haiku-4-5")),
        "{targets:?}"
    );
    let unused = model_id(&env, "gpt-4o-mini").await;
    env.app
        .call(
            Method::DELETE,
            &format!("{}/models/{unused}", base(&env)),
            None,
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn an_unreadable_alias_can_be_deleted_and_its_name_and_models_are_free_again() {
    let env = env().await;
    let (alias, private) = hiding(&env).await;
    let kept = stored(&env, "SELECT route FROM aliases").await;
    let path = format!("{}/aliases/{alias}", base(&env));
    let delete = |path: String| {
        env.app
            .call(Method::DELETE, &path, None, Some(&env.owner.cookie))
    };
    delete(path.clone())
        .await
        .expect_status(StatusCode::NO_CONTENT);
    assert_eq!(delete(path).await.status, StatusCode::NOT_FOUND);

    let audit = env
        .app
        .get(
            &format!("{}/audit-log?action=alias.delete", base(&env)),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(
        audit.body["data"][0]["before"],
        json!({ "name": "gpt-4o", "route": kept }),
        "what was deleted, as the newer release stored it"
    );
    let r = ask(&env, "gpt-4o").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    delete(format!("{}/models/{private}", base(&env)))
        .await
        .expect_status(StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn agent_protection_and_guardrail_rules_keep_unknown_settings_through_an_update() {
    let env = env().await;
    let protection = format!("{}/agent-protection", base(&env));
    let patch = |after: u16| json!({ "repeats": { "action": "alert", "after": after } });
    send(&env, Method::PATCH, &protection, patch(5))
        .await
        .expect_status(StatusCode::OK);
    sql(
        &env,
        r#"UPDATE agent_protection SET settings = settings || '{"tomorrow": {"on": true}}'"#,
    )
    .await;
    let r = send(&env, Method::PATCH, &protection, patch(7))
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(r.body["repeats"]["after"], 7);
    let settings = stored(&env, "SELECT settings FROM agent_protection").await;
    assert_eq!(settings["tomorrow"], json!({ "on": true }), "{settings}");
    assert_eq!(settings["repeats"]["after"], 7);

    let id = crate::masking::rules(&env, json!({ "detectors": { "email": "mask" } })).await;
    sql(
        &env,
        r#"UPDATE guardrails SET rules = rules || '{"tomorrow": 1}'"#,
    )
    .await;
    send(
        &env,
        Method::PATCH,
        &format!("/orgs/{}/guardrails/{id}", env.owner.org_id),
        json!({ "rules": { "detectors": { "email": "block" } } }),
    )
    .await
    .expect_status(StatusCode::OK);
    let rules = stored(&env, "SELECT rules FROM guardrails").await;
    assert_eq!(
        (&rules["tomorrow"], &rules["detectors"]["email"]),
        (&json!(1), &json!("block")),
        "{rules}"
    );
}
