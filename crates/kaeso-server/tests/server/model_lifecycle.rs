#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

// Model retirement: KPMR's dates reach replies as headers, a retired model fails clearly or is
// answered by its replacement, a project sees who still calls it, moves to the replacement,
// and hears about it ahead of time.

use crate::common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use axum::http::{Method, StatusCode};
use common::v1::{Answer, Capture, Env, call, chat};
use kaeso_core::clock::Clock;
use kaeso_core::kpmr;
use kaeso_server::jobs::Ran;
use kaeso_store::clickhouse::logs::{LogRow, insert_logs};
use kaeso_store::pg::limits::{UsageRow, add_usage};
use serde_json::{Value, json};
use time::{Date, Duration};
use uuid::Uuid;

const LOOPBACK: (&str, &str) = ("KAESO_WEBHOOKS_ALLOWED_NETWORKS", "127.0.0.0/8");

async fn env() -> Env {
    common::v1::env(Some(Arc::new(Capture::default())), Some(&[LOOPBACK])).await
}

fn base(env: &Env) -> String {
    format!("/orgs/{}/projects/{}", env.owner.org_id, env.project)
}

fn today(env: &Env) -> Date {
    env.app.clock.now().date()
}

fn day(d: Date) -> String {
    kpmr::day::format(d)
}

// Publishes the built-in catalogue with `gpt-4o` retiring on `shutdown` in favour of a current
// `replacement`, as a KPMR sync would.
async fn retire(env: &Env, model: &str, deprecated: Date, shutdown: Date, replacement: &str) {
    let mut doc = common::kpmr::built_in();
    let current = common::kpmr::model(&mut doc, "openai", replacement);
    current["status"] = json!("active");
    current["lifecycle"] = Value::Null;
    let m = common::kpmr::model(&mut doc, "openai", model);
    m["status"] = json!(if shutdown <= today(env) {
        "retired"
    } else {
        "deprecated"
    });
    m["lifecycle"] = json!({
        "announced_on": day(deprecated),
        "deprecated_on": day(deprecated),
        "shutdown_on": day(shutdown),
        "replacement": replacement,
        "source": "https://example.com/deprecations",
    });
    let bytes = doc.to_string();
    let parsed = kpmr::parse(bytes.as_bytes(), &kaeso_core::provider::known_ids())
        .unwrap()
        .catalogue;
    kaeso_server::services::kpmr::apply(
        &env.app.state,
        parsed,
        env.app.clock.now(),
        "https://kpmr.example.com/v1/catalogue",
        b"lifecycle",
        None,
    )
    .await
    .unwrap();
}

// Publishes the built-in catalogue with each `(model, shutdown, replacement)` of OpenAI's
// retired or retiring on `shutdown`, the rest of the chain's models current, as a KPMR sync would.
async fn publish(env: &Env, chain: &[(&str, Date, Option<&str>)]) {
    let mut doc = common::kpmr::built_in();
    for (model, shutdown, replacement) in chain {
        let m = common::kpmr::model(&mut doc, "openai", model);
        m["status"] = json!(if *shutdown <= today(env) {
            "retired"
        } else {
            "deprecated"
        });
        m["lifecycle"] = json!({
            "deprecated_on": day(*shutdown - Duration::days(90)),
            "shutdown_on": day(*shutdown),
            "replacement": replacement,
        });
    }
    let parsed = kpmr::parse(
        doc.to_string().as_bytes(),
        &kaeso_core::provider::known_ids(),
    )
    .unwrap()
    .catalogue;
    kaeso_server::services::kpmr::apply(
        &env.app.state,
        parsed,
        env.app.clock.now(),
        "https://kpmr.example.com/v1/catalogue",
        b"chain",
        None,
    )
    .await
    .unwrap();
}

async fn add_model(env: &Env, model: &str) {
    let r = env
        .app
        .post(
            &format!("{}/models", base(env)),
            json!({ "provider": "openai", "model_id": model }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
}

async fn serve_replacement(env: &Env, on: bool) {
    let s = settings(
        env,
        json!({ "move_on_shutdown": false, "serve_replacement": on }),
    )
    .await;
    assert_eq!(s.status, StatusCode::OK, "{:?}", s.body);
}

async fn deprecation_of(env: &Env, model: &str) -> Value {
    let r = env
        .app
        .get(&format!("{}/deprecations", base(env)), &env.owner.cookie)
        .await;
    r.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["model_id"] == model)
        .unwrap_or_else(|| panic!("{model} is listed: {:?}", r.body))
        .clone()
}

async fn ask(env: &Env, model: &str) -> Answer {
    call(
        env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat(model, "Hi")),
    )
    .await
}

async fn model_id(env: &Env, model: &str) -> String {
    let r = env
        .app
        .get(&format!("{}/models", base(env)), &env.owner.cookie)
        .await;
    r.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["model_id"] == model)
        .unwrap_or_else(|| panic!("{model} is in the catalogue"))["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn settings(env: &Env, body: Value) -> common::Resp {
    env.app
        .call(
            Method::PUT,
            &format!("{}/model-lifecycle", base(env)),
            Some(body),
            Some(&env.owner.cookie),
        )
        .await
}

fn usage(env: &Env, model: &str, on: Date, requests: i64) -> UsageRow {
    UsageRow {
        day: on,
        quarter: None,
        org_id: common::uuid(&env.owner.org_id),
        project_id: common::uuid(&env.project),
        user_id: Some(common::uuid(&env.owner.user_id)),
        service_account_id: None,
        api_key_id: None,
        catalogue_model_id: None,
        model_id: model.into(),
        provider: "openai".into(),
        ingress_dialect: "openai_chat".into(),
        egress_dialect: "openai_chat".into(),
        credential_id: None,
        source_id: None,
        requests,
        errors: 0,
        input_tokens: 10,
        output_tokens: 10,
        cache_read_tokens: 0,
        cache_write_tokens: 0,
        reasoning_tokens: 0,
        cost: rust_decimal::Decimal::ZERO,
        media: Default::default(),
    }
}

async fn used(env: &Env, model: &str, on: Date, requests: i64) {
    add_usage(&env.app.state.pg, &[usage(env, model, on, requests)])
        .await
        .unwrap();
}

async fn run_job(env: &Env) -> Ran {
    let job = kaeso_server::jobs::all()
        .into_iter()
        .find(|j| j.name == "model_lifecycle")
        .unwrap();
    kaeso_server::jobs::run_once(&env.app.state, job)
        .await
        .unwrap()
        .unwrap()
}

async fn queued(env: &Env) -> Vec<(String, Value)> {
    env.app.state.in_flight.settled().await;
    sqlx::query_as::<_, (String, Value)>(
        "SELECT event_type, body::jsonb FROM webhook_deliveries ORDER BY created_at",
    )
    .fetch_all(&env.app.state.pg)
    .await
    .unwrap()
}

#[tokio::test]
async fn a_deprecated_model_answers_with_deprecation_sunset_and_a_link_to_its_replacement() {
    let env = env().await;
    let shutdown = today(&env) + Duration::days(60);
    let deprecated = today(&env) - Duration::days(10);
    retire(&env, "gpt-4o", deprecated, shutdown, "gpt-4o-mini").await;
    let r = ask(&env, "gpt-4o").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let at = deprecated.midnight().assume_utc().unix_timestamp();
    assert_eq!(r.header("deprecation"), Some(format!("@{at}").as_str()));
    let sunset = r.header("sunset").unwrap();
    assert!(sunset.ends_with(" 00:00:00 GMT"), "{sunset}");
    assert!(
        sunset.contains(&format!("{:02} ", shutdown.day()))
            && sunset.contains(&shutdown.year().to_string()),
        "{sunset}"
    );
    let link = r.header("link").unwrap();
    assert!(
        link.contains(
            "<https://kpmr.kaeso.app/models/openai/gpt-4o-mini>; rel=\"successor-version\""
        ),
        "{link}"
    );
    assert!(
        link.contains("<https://example.com/deprecations>; rel=\"deprecation\""),
        "{link}"
    );
    let other = ask(&env, "gpt-4o-mini").await;
    assert_eq!(other.status, StatusCode::OK);
    assert!(other.header("deprecation").is_none() && other.header("sunset").is_none());
}

#[tokio::test]
async fn a_retired_model_fails_with_410_unless_the_project_answers_with_its_replacement() {
    let env = env().await;
    let shutdown = today(&env) - Duration::days(1);
    retire(
        &env,
        "gpt-4o",
        shutdown - Duration::days(90),
        shutdown,
        "gpt-4o-mini",
    )
    .await;
    let r = ask(&env, "gpt-4o").await;
    assert_eq!(r.status, StatusCode::GONE, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        format!(
            "The model `openai/gpt-4o` was retired on {}; its provider recommends `gpt-4o-mini`.",
            day(shutdown)
        )
    );
    assert!(r.header("sunset").is_some());

    let s = settings(
        &env,
        json!({ "move_on_shutdown": false, "serve_replacement": true }),
    )
    .await;
    assert_eq!(s.status, StatusCode::OK, "{:?}", s.body);
    let r = ask(&env, "gpt-4o").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-model"), Some("gpt-4o-mini"));
    env.app.state.in_flight.settled().await;
    let logged = env.capture.all();
    let last = logged.last().unwrap();
    assert_eq!(last.model_id.as_deref(), Some("gpt-4o-mini"));
    let skipped = &last.fallbacks[0];
    assert!(skipped.skipped && skipped.status == 410, "{skipped:?}");
    assert_eq!(skipped.model, "openai/gpt-4o");

    let r = env
        .app
        .call(
            Method::GET,
            &format!("{}/model-lifecycle", base(&env)),
            None,
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(
        r.body,
        json!({ "move_on_shutdown": false, "serve_replacement": true })
    );
}

async fn listed(env: &Env, key: &str) -> [Vec<String>; 3] {
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let ids = |v: &Value, list: &str, field: &str| -> Vec<String> {
        // Gemini's format leaves out an empty list, as Google's API answers `{}`.
        let empty = Vec::new();
        let items = match v.get(list) {
            None if *v == serde_json::json!({}) => &empty,
            _ => v[list].as_array().unwrap_or_else(|| panic!("a list: {v}")),
        };
        items
            .iter()
            .map(|m| {
                m[field]
                    .as_str()
                    .unwrap()
                    .trim_start_matches("models/")
                    .to_owned()
            })
            .collect()
    };
    let openai = call(env, "/v1/models", Some(key), false, None).await;
    let anthropic = call(env, "/v1/models?limit=1000", Some(key), true, None).await;
    let req = axum::http::Request::builder()
        .uri("/v1beta/models")
        .header("x-goog-api-key", key)
        .body(axum::body::Body::empty())
        .unwrap();
    let gemini = env.app.router.clone().oneshot(req).await.unwrap();
    let gemini: Value =
        serde_json::from_slice(&gemini.into_body().collect().await.unwrap().to_bytes()).unwrap();
    [
        ids(&openai.json(), "data", "id"),
        ids(&anthropic.json(), "data", "id"),
        ids(&gemini, "models", "name"),
    ]
}

#[tokio::test]
async fn model_lists_leave_out_a_retired_model_unless_its_replacement_answers_for_it() {
    let env = env().await;
    for list in listed(&env, &env.key).await {
        assert!(list.contains(&"gpt-4o".to_owned()), "{list:?}");
    }
    let only_retired = env
        .app
        .post(
            &format!("{}/keys", base(&env)),
            json!({ "name": "only-gpt-4o", "models": [model_id(&env, "gpt-4o").await] }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(
        only_retired.status,
        StatusCode::CREATED,
        "{:?}",
        only_retired.body
    );
    let only_retired = only_retired.body["secret"].as_str().unwrap().to_owned();
    let shutdown = today(&env) - Duration::days(1);
    retire(
        &env,
        "gpt-4o",
        shutdown - Duration::days(90),
        shutdown,
        "gpt-4o-mini",
    )
    .await;
    for list in listed(&env, &env.key).await {
        assert!(
            !list.contains(&"gpt-4o".to_owned()),
            "a call would be refused: {list:?}"
        );
        assert!(list.contains(&"gpt-4o-mini".to_owned()), "{list:?}");
    }
    serve_replacement(&env, true).await;
    for list in listed(&env, &env.key).await {
        assert!(
            list.contains(&"gpt-4o".to_owned()),
            "its replacement answers: {list:?}"
        );
    }
    for list in listed(&env, &only_retired).await {
        assert!(
            list.is_empty(),
            "the key may not call the replacement: {list:?}"
        );
    }
    let one = call(&env, "/v1/models/gpt-4o", Some(&env.key), false, None).await;
    assert_eq!(one.status, StatusCode::OK, "{}", one.text());
    let refused = call(&env, "/v1/models/gpt-4o", Some(&only_retired), false, None).await;
    assert_eq!(
        refused.status.as_u16(),
        410,
        "as a request would be: {}",
        refused.text()
    );

    // The provider dropped the retired model; its replacement still answers for it.
    mark(&env, "gpt-4o", "unavailable").await;
    for list in listed(&env, &env.key).await {
        assert!(
            list.contains(&"gpt-4o".to_owned()),
            "its replacement answers: {list:?}"
        );
    }
    mark(&env, "gpt-4o-mini", "unavailable").await;
    for list in listed(&env, &env.key).await {
        assert!(
            !list.contains(&"gpt-4o".to_owned()),
            "nothing answers it: {list:?}"
        );
    }
}

async fn mark(env: &Env, model: &str, availability: &str) {
    sqlx::query(
        "UPDATE catalogue_models SET availability = $1, availability_checked_at = $2 WHERE model_id = $3",
    )
    .bind(availability)
    .bind(env.app.state.clock.now())
    .bind(model)
    .execute(&env.app.state.pg)
    .await
    .unwrap();
    kaeso_server::services::catalogue::forget(&env.app.state, common::uuid(env.project.as_str()))
        .await;
}

#[tokio::test]
async fn the_deprecations_view_names_aliases_route_steps_and_callers_and_a_move_rewrites_them() {
    let env = env().await;
    let gpt = model_id(&env, "gpt-4o").await;
    let haiku = model_id(&env, "claude-haiku-4-5").await;
    let alias = env
        .app
        .post(
            &format!("{}/aliases", base(&env)),
            json!({ "name": "chat", "route": { "type": "model", "model": haiku, "fallback": { "type": "model", "model": gpt } } }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(alias.status, StatusCode::CREATED, "{:?}", alias.body);
    let shutdown = today(&env) + Duration::days(20);
    retire(
        &env,
        "gpt-4o",
        today(&env) - Duration::days(3),
        shutdown,
        "gpt-4o-mini",
    )
    .await;
    used(&env, "gpt-4o", today(&env) - Duration::days(2), 4).await;
    used(&env, "gpt-4o", today(&env), 3).await;

    let r = env
        .app
        .get(&format!("{}/deprecations", base(&env)), &env.owner.cookie)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["soon"], 1);
    let m = &r.body["data"][0];
    assert_eq!(m["model_id"], "gpt-4o");
    assert_eq!(m["state"], "deprecated");
    assert_eq!(m["days_left"], 20);
    assert_eq!(m["lifecycle"]["shutdown_on"], day(shutdown));
    assert_eq!(m["replacement"]["model_id"], "gpt-4o-mini");
    assert_eq!(m["replacement"]["listed"], true);
    assert_eq!(
        m["replacement"]["catalogue_model_id"],
        model_id(&env, "gpt-4o-mini").await
    );
    assert_eq!(
        m["aliases"],
        json!([{ "alias_id": alias.body["id"], "name": "chat", "steps": ["route.fallback"] }])
    );
    assert_eq!(m["usage"]["requests"], 7);
    assert_eq!(m["usage"]["members"][0]["requests"], 7);
    assert_eq!(m["usage"]["daily"].as_array().unwrap().len(), 2);

    let org = env
        .app
        .get(
            &format!("/orgs/{}/deprecations", env.owner.org_id),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(org.body["data"][0]["models"], 1, "{:?}", org.body);
    assert_eq!(org.body["data"][0]["next_shutdown_on"], day(shutdown));

    let move_path = format!("{}/deprecations/{gpt}/move", base(&env));
    let preview = env.app.get(&move_path, &env.owner.cookie).await;
    assert_eq!(preview.status, StatusCode::OK, "{:?}", preview.body);
    assert_eq!(
        (
            preview.body["steps"].as_u64(),
            preview.body["adds_replacement"].as_bool()
        ),
        (Some(1), Some(false))
    );
    let moved = env
        .app
        .post(&move_path, json!({}), Some(&env.owner.cookie))
        .await;
    assert_eq!(moved.status, StatusCode::OK, "{:?}", moved.body);
    assert_eq!(moved.body["model"]["aliases"], json!([]));
    let a = env
        .app
        .get(
            &format!(
                "{}/aliases/{}",
                base(&env),
                alias.body["id"].as_str().unwrap()
            ),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(
        a.body["route"]["fallback"]["model"],
        model_id(&env, "gpt-4o-mini").await
    );
    let audit = env
        .app
        .get(
            &format!("{}/audit-log?action=catalogue_model.move", base(&env)),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(
        audit.body["data"][0]["action"], "catalogue_model.move",
        "{:?}",
        audit.body
    );
}

async fn retiring(env: &Env) -> Value {
    let path = format!("{}/deprecations", base(env));
    let r = env.app.get(&path, &env.owner.cookie).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body
}

// Models are counted together, so what one's callers sent must not reach another's.
#[tokio::test]
async fn each_retiring_model_has_its_own_callers_days_and_clients() {
    let env = env().await;
    let clickhouse = env.app.state.clickhouse.as_ref().unwrap();
    clickhouse.migrate(&env.app.state.pg).await.unwrap();
    let now = today(&env);
    let ago = |days| now - Duration::days(days);
    let (old, new) = ("gpt-4o", "gpt-4o-mini");
    publish(
        &env,
        &[
            // Announced 80 days ago, and 5 days ago.
            (old, now + Duration::days(10), None),
            (new, now + Duration::days(85), None),
        ],
    )
    .await;
    let me = common::uuid(&env.owner.user_id);
    let [key, other_key, account] = [(); 3].map(|()| Uuid::now_v7());
    let by_key = |key: Uuid, row: UsageRow| UsageRow {
        api_key_id: Some(key),
        ..row
    };
    let by_account = |row: UsageRow| UsageRow {
        user_id: None,
        service_account_id: Some(account),
        ..row
    };
    let rows = [
        by_key(key, usage(&env, old, now, 3)),
        by_key(key, by_account(usage(&env, old, ago(29), 4))),
        by_key(other_key, usage(&env, old, ago(1), 9)),
        // In the chart, and too long ago for the callers.
        by_key(other_key, by_account(usage(&env, old, ago(30), 100))),
        // Before the announcement.
        usage(&env, old, ago(81), 1000),
        // The Playground has no key, and a source is no key.
        usage(&env, old, ago(2), 5),
        UsageRow {
            source_id: Some(Uuid::now_v7()),
            ..usage(&env, old, ago(2), 6)
        },
        by_key(key, usage(&env, new, now, 20)),
        // Announced less than 30 days ago, a model's chart still shows 30.
        by_key(key, usage(&env, new, ago(29), 1)),
        by_key(key, usage(&env, new, ago(30), 50)),
        // The same model of another provider, and another model.
        UsageRow {
            provider: "openrouter".into(),
            ..usage(&env, old, now, 7000)
        },
        usage(&env, "gpt-4.1", now, 7000),
    ];
    add_usage(&env.app.state.pg, &rows).await.unwrap();

    let at = env.app.clock.now() - Duration::days(1);
    let called = |provider: &str, model: &str, agent: &str| LogRow {
        provider: provider.into(),
        resolved_model: model.into(),
        user_agent: agent.into(),
        ..crate::logs::row(
            common::uuid(&env.owner.org_id),
            common::uuid(&env.project),
            at,
            1,
        )
        .0
    };
    let mut calls = vec![
        called("openai", old, "claude-cli/2.1.31 (external, cli)"),
        called("openai", old, "claude-cli/2.0.0 (external, cli)"),
        called("openai", old, "curl/8.7.1"),
        called("openai", old, ""),
        called("openai", new, "curl/8.7.1"),
        called("openrouter", old, "codex_exec/0.179.0"),
        called("openai", "gpt-4.1", "codex_exec/0.179.0"),
    ];
    calls.push(LogRow {
        started_at: at - Duration::days(30),
        ..called("openai", old, "codex_exec/0.179.0")
    });
    insert_logs(clickhouse, &calls).await.unwrap();

    let body = retiring(&env).await;
    let models: Vec<&str> = body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["model_id"].as_str().unwrap())
        .collect();
    assert_eq!(models, [old, new], "soonest shutdown first");
    let count = |id: String, requests: i64| json!({ "id": id, "requests": requests });
    let on = |days: i64, requests: i64| json!({ "day": day(ago(days)), "requests": requests });
    let key_id = |id| kaeso_core::id::ApiKeyId::from_uuid(id).to_string();
    let user = kaeso_core::id::UserId::from_uuid(me).to_string();
    let account = kaeso_core::id::ServiceAccountId::from_uuid(account).to_string();
    assert_eq!(
        body["data"][0]["usage"],
        json!({
            "requests": 27,
            "keys": [count(key_id(other_key), 9), count(key_id(key), 7)],
            "members": [count(user.clone(), 23)],
            "service_accounts": [count(account, 4)],
            "clients": [count("claude-code".into(), 2), count("curl".into(), 1)],
            "daily": [on(30, 100), on(29, 4), on(2, 11), on(1, 9), on(0, 3)],
        })
    );
    assert_eq!(
        body["data"][1]["usage"],
        json!({
            "requests": 21,
            "keys": [count(key_id(key), 21)],
            "members": [count(user, 21)],
            "service_accounts": [],
            "clients": [count("curl".into(), 1)],
            "daily": [on(29, 1), on(0, 20)],
        })
    );
}

#[tokio::test]
async fn who_may_not_see_usage_gets_the_retiring_models_without_it() {
    let env = env().await;
    let soon = today(&env) + Duration::days(20);
    publish(&env, &[("gpt-4o", soon, None), ("gpt-4o-mini", soon, None)]).await;
    used(&env, "gpt-4o", today(&env), 3).await;
    let role = env
        .app
        .post(
            &format!("/orgs/{}/roles", env.owner.org_id),
            json!({ "scope": "project", "name": "Model reader", "rights": ["project.view", "models.view"] }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(role.status, StatusCode::CREATED, "{:?}", role.body);
    let (reader, _) = common::join_first_project(
        &env.app,
        &env.owner,
        json!({
            "email": "reader@example.com",
            "role": "member",
            "project_roles": [{ "project_id": env.project, "role": role.body["id"] }],
        }),
        "reader",
    )
    .await;
    let path = format!("{}/deprecations", base(&env));
    let r = env.app.get(&path, &reader).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let shown = r.body["data"].as_array().unwrap();
    assert!(shown.len() >= 2, "{shown:?}");
    assert!(shown.iter().all(|m| m["usage"].is_null()), "{shown:?}");
    let all = retiring(&env).await;
    let ids = |models: &Value| -> Vec<Value> {
        let models = models["data"].as_array().unwrap().iter();
        models.map(|m| m["id"].clone()).collect()
    };
    assert_eq!(ids(&r.body), ids(&all));
    let counted = all["data"].as_array().unwrap().iter();
    let mut counted = counted.filter(|m| m["usage"]["requests"] == 3);
    assert_eq!(counted.next().unwrap()["model_id"], "gpt-4o");
}

// What the view counts for a model, asked for that model alone: by key, by member and by day
// from PostgreSQL, and by client from ClickHouse.
async fn counted_alone(env: &Env, model: &str, announced: Date) -> Value {
    use kaeso_core::id::{ApiKeyId, ServiceAccountId, UserId};
    use kaeso_store::clickhouse::logs::{Timeline, TimelineGroup, timeline};
    use kaeso_store::pg::usage::{Filter, GroupBy, Model, UsageGroup, usage};

    let (org, project) = (common::uuid(&env.owner.org_id), common::uuid(&env.project));
    let filter = Filter {
        model: Some(Model {
            provider: Some("openai".into()),
            id: model.into(),
        }),
        ..Filter::default()
    };
    let to = today(env);
    let from = to - Duration::days(29);
    let by = async |from: Date, group: GroupBy| {
        usage(
            &env.app.state.pg,
            org,
            Some(project),
            from,
            to,
            group,
            &filter,
        )
        .await
        .unwrap()
    };
    let callers = |mut found: Vec<(String, i64)>| {
        found.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let callers = found.into_iter();
        Value::from_iter(callers.map(|(id, requests)| json!({ "id": id, "requests": requests })))
    };
    let id = |text: &str| Uuid::parse_str(text).ok().filter(|id| !id.is_nil());
    let called = |groups: Vec<UsageGroup>| -> Vec<UsageGroup> {
        groups.into_iter().filter(|g| g.requests > 0).collect()
    };
    let keys = called(by(from, GroupBy::Key).await);
    let keys = keys
        .iter()
        .filter_map(|g| Some((ApiKeyId::from_uuid(id(&g.key)?).to_string(), g.requests)));
    let members = called(by(from, GroupBy::Member).await);
    let users = members.iter().filter_map(|g| {
        let user = id(g.key.strip_prefix("user:")?)?;
        Some((UserId::from_uuid(user).to_string(), g.requests))
    });
    let accounts = members.iter().filter_map(|g| {
        let account = id(g.key.strip_prefix("service_account:")?)?;
        let account = ServiceAccountId::from_uuid(account).to_string();
        Some((account, g.requests))
    });
    let days = by(
        announced.clamp(to - Duration::days(364), from),
        GroupBy::Day,
    )
    .await;
    let now = env.app.clock.now();
    let mut clients = std::collections::BTreeMap::<String, i64>::new();
    for row in timeline(
        env.app.state.clickhouse.as_ref().unwrap(),
        org,
        now - Duration::days(30),
        now,
        30 * 86_400,
        &Timeline {
            project: Some(project),
            filter: filter.clone(),
            group: Some(TimelineGroup::Client),
            ..Timeline::default()
        },
    )
    .await
    .unwrap()
    {
        if !row.key.is_empty() {
            *clients.entry(row.key).or_default() += i64::try_from(row.requests).unwrap();
        }
    }
    json!({
        "requests": by(from, GroupBy::Provider).await.iter().map(|g| g.requests).sum::<i64>(),
        "keys": callers(keys.collect()),
        "members": callers(users.collect()),
        "service_accounts": callers(accounts.collect()),
        "clients": callers(clients.into_iter().collect()),
        "daily": Value::from_iter(
            days.iter().map(|g| json!({ "day": g.key, "requests": g.requests })),
        ),
    })
}

#[tokio::test]
async fn retiring_models_counted_together_are_counted_as_each_alone() {
    let env = env().await;
    let clickhouse = env.app.state.clickhouse.as_ref().unwrap();
    clickhouse.migrate(&env.app.state.pg).await.unwrap();
    let now = today(&env);
    // Announced 390, 60, 29, 10 and 0 days ago. A chart goes back a year at most.
    let models = [
        ("gpt-4o", -300),
        ("gpt-4o-mini", 30),
        ("gpt-4.1", 61),
        ("gpt-4.1-mini", 80),
        ("gpt-4.1-nano", 90),
    ];
    let chain = models.map(|(model, days)| (model, now + Duration::days(days), None));
    publish(&env, &chain).await;
    let listed = env
        .app
        .get(&format!("{}/models", base(&env)), &env.owner.cookie)
        .await;
    for (model, _) in models {
        let listed = listed.body["data"].as_array().unwrap();
        if !listed.iter().any(|m| m["model_id"] == model) {
            add_model(&env, model).await;
        }
    }

    // The same rows every time, spread by a fixed sequence.
    let mut state = 7_u64;
    let mut pick = |of: usize| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(state >> 33).unwrap() % of
    };
    let some = |n: usize| -> Vec<Uuid> { (0..n).map(|_| Uuid::now_v7()).collect() };
    let (keys, users, accounts, source) = (some(6), some(4), some(3), Uuid::now_v7());
    let agents = [
        "",
        "curl/8.7.1",
        "claude-cli/2.1.31 (external, cli)",
        "claude-cli/2.0.0 (external, cli)",
        "codex_exec/0.179.0 (Debian 13.0.0; x86_64)",
        "my-app/1.0",
    ];
    let (mut rows, mut calls) = (Vec::new(), Vec::new());
    for _ in 0..600 {
        let model = models[pick(models.len())].0;
        let by_user = pick(3) > 0;
        let observed = pick(8) == 0;
        rows.push(UsageRow {
            user_id: by_user.then(|| users[pick(users.len())]),
            service_account_id: (!by_user).then(|| accounts[pick(accounts.len())]),
            api_key_id: (!observed && pick(6) > 0).then(|| keys[pick(keys.len())]),
            source_id: observed.then_some(source),
            egress_dialect: ["openai_chat", "openai_responses"][pick(2)].into(),
            provider: ["openai", "openai", "openai", "openrouter"][pick(4)].into(),
            // Rows without a request carry the cost of a job that started before.
            ..usage(
                &env,
                model,
                now - Duration::days(
                    i64::try_from([pick(100), 340 + pick(60)][pick(6) / 5]).unwrap(),
                ),
                i64::try_from(pick(20)).unwrap(),
            )
        });
        let at = env.app.clock.now() - Duration::hours(i64::try_from(1 + pick(40 * 24)).unwrap());
        calls.push(LogRow {
            provider: ["openai", "openai", "openrouter"][pick(3)].into(),
            resolved_model: model.into(),
            user_agent: agents[pick(agents.len())].into(),
            endpoint: ["chat/completions", "chat/completions", "videos/completed"][pick(3)].into(),
            ..crate::logs::row(
                common::uuid(&env.owner.org_id),
                common::uuid(&env.project),
                at,
                1,
            )
            .0
        });
    }
    add_usage(&env.app.state.pg, &rows).await.unwrap();
    insert_logs(clickhouse, &calls).await.unwrap();

    let body = retiring(&env).await;
    for (model, days) in models {
        let found = body["data"].as_array().unwrap().iter();
        let together = found.clone().find(|m| m["model_id"] == model).unwrap();
        let announced = now + Duration::days(days - 90);
        let alone = counted_alone(&env, model, announced).await;
        assert_eq!(together["usage"], alone, "{model}");
        for list in ["keys", "members", "service_accounts", "clients", "daily"] {
            assert!(
                alone[list].as_array().unwrap().len() > 1,
                "{model} has {list} to compare"
            );
        }
    }
}

// The statements about models and their usage that sqlx sends from this thread, which is where a
// test's requests run. Whatever else it sends, such as a session's look-up or a cache's refresh in
// the background, comes and goes between two requests that ask the same.
#[derive(Clone, Default)]
struct Statements(Arc<Mutex<Vec<String>>>);

impl Statements {
    fn taken(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}

impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Statements {
    fn on_event(&self, event: &tracing::Event<'_>, _: tracing_subscriber::layer::Context<'_, S>) {
        // sqlx puts a statement's first words in one field and, when there is more, all of it in
        // another.
        #[derive(Default)]
        struct Text(String);
        impl tracing::field::Visit for Text {
            fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
                if matches!(field.name(), "summary" | "db.statement") && value.len() > self.0.len()
                {
                    self.0 = value.trim().to_owned();
                }
            }
            fn record_debug(&mut self, _: &tracing::field::Field, _: &dyn std::fmt::Debug) {}
        }
        if event.metadata().target() != "sqlx::query" {
            return;
        }
        let mut text = Text::default();
        event.record(&mut text);
        let about = ["usage_daily", "catalogue_models"];
        if about.iter().any(|table| text.0.contains(table)) {
            self.0.lock().unwrap().push(text.0);
        }
    }
}

// Passes everything through to ClickHouse and counts the reads of the request log.
async fn count_log_reads(
    listener: tokio::net::TcpListener,
    upstream: String,
    reads: Arc<AtomicUsize>,
) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    while let Ok((client, _)) = listener.accept().await {
        let (upstream, reads) = (upstream.clone(), reads.clone());
        tokio::spawn(async move {
            let server = tokio::net::TcpStream::connect(&upstream).await.unwrap();
            let (mut from_client, mut to_client) = client.into_split();
            let (mut from_server, mut to_server) = server.into_split();
            let back =
                tokio::spawn(
                    async move { tokio::io::copy(&mut from_server, &mut to_client).await },
                );
            let mut buf = vec![0u8; 256 * 1024];
            while let Ok(n @ 1..) = from_client.read(&mut buf).await {
                let read = b"FROM request_log WHERE";
                let found = buf[..n].windows(read.len()).filter(|w| w == read).count();
                reads.fetch_add(found, Ordering::SeqCst);
                if to_server.write_all(&buf[..n]).await.is_err() {
                    break;
                }
            }
            back.abort();
        });
    }
}

#[tokio::test]
async fn more_retiring_models_or_projects_take_no_more_queries() {
    use tracing_subscriber::layer::SubscriberExt;

    let proxy = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut url = url::Url::parse(&kaeso_testkit::services::clickhouse_url()).unwrap();
    let upstream = format!(
        "{}:{}",
        url.host_str().unwrap(),
        url.port_or_known_default().unwrap()
    );
    url.set_host(Some("127.0.0.1")).unwrap();
    url.set_port(Some(proxy.local_addr().unwrap().port()))
        .unwrap();
    let reads = Arc::new(AtomicUsize::new(0));
    let counting = tokio::spawn(count_log_reads(proxy, upstream, reads.clone()));
    let extra = [LOOPBACK, ("KAESO_CLICKHOUSE_URL", url.as_str())];
    let env = common::v1::env(Some(Arc::new(Capture::default())), Some(&extra)).await;
    let clickhouse = env.app.state.clickhouse.as_ref().unwrap();
    clickhouse.migrate(&env.app.state.pg).await.unwrap();
    let statements = Statements::default();
    // With a single subscriber, a test on another thread could switch sqlx's events off for
    // every thread; a second one keeps them on.
    let _second = tracing::Dispatch::new(tracing_subscriber::registry());
    let _counted =
        tracing::subscriber::set_default(tracing_subscriber::registry().with(statements.clone()));
    let of_org = format!("/orgs/{}/deprecations", env.owner.org_id);
    let of_project = format!("{}/deprecations", base(&env));
    // The rows, the statements to PostgreSQL and the reads of the request log, once what the
    // first request looked up is remembered and nothing works on in the background.
    let asked = async |path: &str| {
        env.app.get(path, &env.owner.cookie).await;
        env.app.state.in_flight.settled().await;
        statements.taken();
        reads.store(0, Ordering::SeqCst);
        let r = env.app.get(path, &env.owner.cookie).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        (
            r.body["data"].as_array().unwrap().len(),
            statements.taken(),
            reads.load(Ordering::SeqCst),
        )
    };

    let soon = today(&env) + Duration::days(20);
    let more = [
        "gpt-4o",
        "gpt-4o-mini",
        "gpt-4.1",
        "gpt-4.1-mini",
        "gpt-4.1-nano",
    ];
    publish(&env, &[("gpt-4o", soon, None)]).await;
    // The built-in catalogue may retire another of the project's models.
    let (few, for_few, reads_for_few) = asked(&of_project).await;
    assert_eq!(reads_for_few, 1);
    assert_eq!(for_few.len(), 2, "the models and their usage: {for_few:#?}");
    let (projects, for_one, _) = asked(&of_org).await;
    assert_eq!(projects, 1);
    assert_eq!(for_one.len(), 1, "the models: {for_one:#?}");

    let retiring: Vec<_> = more.iter().map(|m| (*m, soon, None)).collect();
    publish(&env, &retiring).await;
    let had = env
        .app
        .get(&format!("{}/models", base(&env)), &env.owner.cookie)
        .await;
    for model in more {
        let listed = had.body["data"].as_array().unwrap();
        if !listed.iter().any(|m| m["model_id"] == model) {
            add_model(&env, model).await;
        }
    }
    let (many, for_many, reads_for_many) = asked(&of_project).await;
    assert!(many >= few + 3, "{few} became {many}");
    assert_eq!((for_many, reads_for_many), (for_few, 1));

    for name in ["Search", "Support", "Billing"] {
        let created = env
            .app
            .post(
                &format!("/orgs/{}/projects", env.owner.org_id),
                json!({ "name": name }),
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{:?}", created.body);
        let project = created.body["id"].as_str().unwrap();
        let added = env
            .app
            .post(
                &format!("/orgs/{}/projects/{project}/models", env.owner.org_id),
                json!({ "provider": "openai", "model_id": "gpt-4o" }),
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(added.status, StatusCode::CREATED, "{:?}", added.body);
    }
    assert_eq!(asked(&of_org).await, (4, for_one, 0));
    let summary = env.app.get(&of_org, &env.owner.cookie).await;
    for project in summary.body["data"].as_array().unwrap() {
        if project["project_id"] == env.project.as_str() {
            assert_eq!(project["models"], many, "{project}");
            continue;
        }
        assert_eq!(project["models"], 1, "{project}");
        assert_eq!(project["retired"], 0, "{project}");
        assert_eq!(project["next_shutdown_on"], day(soon), "{project}");
    }
    counting.abort();
}

#[tokio::test]
async fn a_move_adds_a_missing_replacement_and_refuses_a_model_without_one() {
    let env = env().await;
    let gpt = model_id(&env, "gpt-4o").await;
    retire(
        &env,
        "gpt-4o",
        today(&env),
        today(&env) + Duration::days(40),
        "gpt-4.1",
    )
    .await;
    let path = format!("{}/deprecations/{gpt}/move", base(&env));
    let preview = env.app.get(&path, &env.owner.cookie).await;
    assert_eq!(preview.body["adds_replacement"], true, "{:?}", preview.body);
    let moved = env
        .app
        .post(&path, json!({}), Some(&env.owner.cookie))
        .await;
    assert_eq!(moved.status, StatusCode::OK, "{:?}", moved.body);
    assert!(model_id(&env, "gpt-4.1").await.starts_with("model_"));

    let haiku = model_id(&env, "claude-haiku-4-5").await;
    let r = env
        .app
        .get(
            &format!("{}/deprecations/{haiku}/move", base(&env)),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{:?}", r.body);
    assert_eq!(
        r.body["error"]["message"],
        "No model of this project is retired or has a shutdown date with that id."
    );
}

#[tokio::test]
async fn the_lifecycle_job_announces_warns_while_the_model_is_called_and_moves_on_shutdown() {
    let env = env().await;
    let hook = env
        .app
        .post(
            &format!("/orgs/{}/webhooks", env.owner.org_id),
            json!({ "name": "ops", "url": "http://127.0.0.1:9/hook", "kinds": ["model_deprecated", "model_shutdown_soon"] }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(hook.status, StatusCode::CREATED, "{:?}", hook.body);
    let gpt = model_id(&env, "gpt-4o").await;
    let alias = env
        .app
        .post(
            &format!("{}/aliases", base(&env)),
            json!({ "name": "main", "route": { "type": "model", "model": gpt } }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(alias.status, StatusCode::CREATED);
    // The admin's session ends after a week without use, so the settings are set first.
    let s = settings(
        &env,
        json!({ "move_on_shutdown": true, "serve_replacement": false }),
    )
    .await;
    assert_eq!(s.status, StatusCode::OK);
    let start = today(&env);
    let shutdown = start + Duration::days(40);
    retire(&env, "gpt-4o", start, shutdown, "gpt-4o-mini").await;
    assert_eq!(
        run_job(&env).await,
        Ran::worked("1 announced, 0 warned, 0 moved, 0 replacements added")
    );
    assert_eq!(
        run_job(&env).await,
        Ran::idle("0 announced, 0 warned, 0 moved, 0 replacements added")
    );

    // 30 days before: only a project that still calls the model hears about it.
    env.app.clock.advance(Duration::days(10));
    assert_eq!(
        run_job(&env).await,
        Ran::idle("0 announced, 0 warned, 0 moved, 0 replacements added")
    );
    used(&env, "gpt-4o", today(&env), 2).await;
    assert_eq!(
        run_job(&env).await,
        Ran::worked("0 announced, 1 warned, 0 moved, 0 replacements added")
    );
    assert_eq!(
        run_job(&env).await,
        Ran::idle("0 announced, 0 warned, 0 moved, 0 replacements added")
    );

    // A week before, and again the day before: one warning each, none for the steps skipped.
    env.app.clock.advance(Duration::days(24));
    used(&env, "gpt-4o", today(&env), 1).await;
    assert_eq!(
        run_job(&env).await,
        Ran::worked("0 announced, 1 warned, 0 moved, 0 replacements added")
    );
    env.app.clock.advance(Duration::days(5));
    used(&env, "gpt-4o", today(&env), 1).await;
    assert_eq!(
        run_job(&env).await,
        Ran::worked("0 announced, 1 warned, 0 moved, 0 replacements added")
    );

    env.app.clock.advance(Duration::days(1));
    retire(&env, "gpt-4o", start, shutdown, "gpt-4o-mini").await;
    assert_eq!(
        run_job(&env).await,
        Ran::worked("0 announced, 0 warned, 1 moved, 0 replacements added")
    );
    let route: Value = sqlx::query_scalar("SELECT route FROM aliases WHERE name = 'main'")
        .fetch_one(&env.app.state.pg)
        .await
        .unwrap();
    let mini: String =
        sqlx::query_scalar("SELECT id::text FROM catalogue_models WHERE model_id = 'gpt-4o-mini'")
            .fetch_one(&env.app.state.pg)
            .await
            .unwrap();
    assert_eq!(
        common::uuid(route["model"].as_str().unwrap()).to_string(),
        mini
    );
    let audited: Vec<(String, Option<uuid::Uuid>)> = sqlx::query_as(
        "SELECT actor_kind, project_id FROM audit_events WHERE action = 'catalogue_model.move'",
    )
    .fetch_all(&env.app.state.pg)
    .await
    .unwrap();
    assert_eq!(
        audited,
        [("system".to_owned(), Some(common::uuid(&env.project)))]
    );

    let events: Vec<String> = queued(&env).await.into_iter().map(|(t, _)| t).collect();
    assert_eq!(
        events,
        [
            "model.deprecated",
            "model.shutdown_soon",
            "model.shutdown_soon",
            "model.shutdown_soon",
            "model.moved"
        ]
    );
    let (_, body) = &queued(&env).await[1];
    let data = &body["data"];
    assert_eq!(data["model"], "gpt-4o");
    assert_eq!(data["replacement"], "gpt-4o-mini");
    assert_eq!(data["shutdown_on"], day(shutdown));
    assert_eq!(data["requests_7d"], 2);
    assert_eq!(data["catalogue_model_id"], gpt);
    assert_eq!(data["provider_id"], "openai");
}

#[tokio::test]
async fn the_settings_are_off_by_default_audited_and_need_the_right_to_manage_models() {
    let env = env().await;
    let r = env
        .app
        .get(
            &format!("{}/model-lifecycle", base(&env)),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(
        r.body,
        json!({ "move_on_shutdown": false, "serve_replacement": false })
    );
    let r = settings(
        &env,
        json!({ "move_on_shutdown": true, "serve_replacement": false }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let audit = env
        .app
        .get(
            &format!("{}/audit-log?action=project.model_lifecycle", base(&env)),
            &env.owner.cookie,
        )
        .await;
    let entry = &audit.body["data"][0];
    assert_eq!(
        entry["before"]["move_on_shutdown"], false,
        "{:?}",
        audit.body
    );
    assert_eq!(entry["after"]["move_on_shutdown"], true);
    let r = settings(&env, json!({ "move_on_shutdown": true, "later": true })).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}

async fn alias_to(env: &Env, name: &str, model: &str) {
    let id = model_id(env, model).await;
    let r = env
        .app
        .post(
            &format!("{}/aliases", base(env)),
            json!({ "name": name, "route": { "type": "model", "model": id } }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
}

async fn set_route(env: &Env, statement: &'static str) {
    sqlx::query(statement)
        .execute(&env.app.state.pg)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_route_only_a_newer_release_can_read_is_not_moved_until_that_release_does() {
    let env = env().await;
    alias_to(&env, "plain", "gpt-4o").await;
    alias_to(&env, "newer", "gpt-4o").await;
    set_route(
        &env,
        r#"UPDATE aliases SET route = jsonb_build_object('type', 'tomorrow', 'step', route) WHERE name = 'newer'"#,
    )
    .await;
    let s = settings(
        &env,
        json!({ "move_on_shutdown": true, "serve_replacement": false }),
    )
    .await;
    assert_eq!(s.status, StatusCode::OK);
    let start = today(&env);
    retire(&env, "gpt-4o", start, start, "gpt-4o-mini").await;

    let used = deprecation_of(&env, "gpt-4o").await;
    assert_eq!(used["aliases"].as_array().unwrap().len(), 2, "{used}");
    let gpt = model_id(&env, "gpt-4o").await;
    let path = format!("{}/deprecations/{gpt}/move", base(&env));
    for method in [Method::GET, Method::POST] {
        let r = env
            .app
            .call(method, &path, None, Some(&env.owner.cookie))
            .await;
        assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
        assert_eq!(
            r.body["error"]["message"],
            "The alias `newer` uses this model, but this version of Kaeso can't read its route; update Kaeso first."
        );
    }
    let idle = Ran::idle("0 announced, 0 warned, 0 moved, 0 replacements added");
    assert_eq!(run_job(&env).await, idle);

    // As the newer release reads it.
    set_route(
        &env,
        "UPDATE aliases SET route = route->'step' WHERE name = 'newer'",
    )
    .await;
    assert_eq!(
        run_job(&env).await,
        Ran::worked("0 announced, 0 warned, 1 moved, 0 replacements added")
    );
    assert_eq!(run_job(&env).await, idle);
}

#[tokio::test]
async fn answering_with_the_replacement_adds_it_and_leaves_the_aliases_as_they_are() {
    let env = env().await;
    alias_to(&env, "main", "gpt-4o").await;
    serve_replacement(&env, true).await;
    let start = today(&env);
    retire(&env, "gpt-4o", start, start, "gpt-4.1").await;
    let ran = run_job(&env).await;
    assert!(
        ran.summary.ends_with("0 moved, 1 replacements added"),
        "{ran:?}"
    );
    let route: Value = sqlx::query_scalar("SELECT route FROM aliases WHERE name = 'main'")
        .fetch_one(&env.app.state.pg)
        .await
        .unwrap();
    assert_eq!(route["model"], model_id(&env, "gpt-4o").await);
    let r = ask(&env, "main").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-model"), Some("gpt-4.1"));
}

#[tokio::test]
async fn a_retired_models_replacement_that_is_retired_too_leads_on_to_its_own() {
    // As Azure's deepseek-v3 -> deepseek-v3-0324 (retired) -> deepseek-v4-flash.
    let env = env().await;
    let gone = today(&env) - Duration::days(1);
    publish(
        &env,
        &[
            ("gpt-4o", gone, Some("gpt-4.1")),
            ("gpt-4.1", gone, Some("gpt-4o-mini")),
        ],
    )
    .await;
    let r = ask(&env, "gpt-4o").await;
    assert_eq!(r.status, StatusCode::GONE, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        format!(
            "The model `openai/gpt-4o` was retired on {}; its provider recommends `gpt-4o-mini`.",
            day(gone)
        ),
        "the model the chain ends at, not the retired one it names first"
    );
    serve_replacement(&env, true).await;
    let r = ask(&env, "gpt-4o").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-model"), Some("gpt-4o-mini"));

    let m = deprecation_of(&env, "gpt-4o").await;
    assert_eq!(m["lifecycle"]["replacement"], "gpt-4o-mini");
    assert_eq!(m["replacement"]["model_id"], "gpt-4o-mini");
    assert_eq!(
        m["replacement"]["catalogue_model_id"],
        model_id(&env, "gpt-4o-mini").await
    );
}

#[tokio::test]
async fn a_deprecated_replacement_serves_until_it_retires_and_then_its_own_does() {
    // As Google's gemini-3.1-flash-lite-preview -> gemini-3.1-flash-lite (deprecated) ->
    // gemini-3.5-flash-lite, and Mistral's devstral and medium models -> mistral-medium-3-5.
    let env = env().await;
    add_model(&env, "gpt-4.1").await;
    serve_replacement(&env, true).await;
    let gone = today(&env) - Duration::days(1);
    let soon = today(&env) + Duration::days(30);
    publish(
        &env,
        &[
            ("gpt-4o", gone, Some("gpt-4.1")),
            ("gpt-4.1", soon, Some("gpt-4o-mini")),
        ],
    )
    .await;
    let r = ask(&env, "gpt-4o").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-model"), Some("gpt-4.1"));
    let link = ask(&env, "gpt-4.1")
        .await
        .header("link")
        .unwrap()
        .to_owned();
    assert!(
        link.contains(
            "<https://kpmr.kaeso.app/models/openai/gpt-4o-mini>; rel=\"successor-version\""
        ),
        "{link}"
    );

    publish(
        &env,
        &[
            ("gpt-4o", gone, Some("gpt-4.1")),
            ("gpt-4.1", gone, Some("gpt-4o-mini")),
        ],
    )
    .await;
    let r = ask(&env, "gpt-4o").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        r.header("kaeso-model"),
        Some("gpt-4o-mini"),
        "the day the middle model retires, the chain goes on to its replacement"
    );
}

#[tokio::test]
async fn a_chain_that_ends_at_a_retired_model_is_refused_and_names_no_replacement() {
    // As Azure's mai-image-2 -> mai-image-2.5 and mai-image-2e -> mai-image-2.5-flash, both
    // retired without a replacement.
    let env = env().await;
    add_model(&env, "gpt-4.1").await;
    serve_replacement(&env, true).await;
    let gone = today(&env) - Duration::days(1);
    publish(
        &env,
        &[("gpt-4o", gone, Some("gpt-4.1")), ("gpt-4.1", gone, None)],
    )
    .await;
    let r = ask(&env, "gpt-4o").await;
    assert_eq!(r.status, StatusCode::GONE, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        format!(
            "The model `openai/gpt-4o` was retired on {}; its provider names no replacement still served.",
            day(gone)
        )
    );
    let m = deprecation_of(&env, "gpt-4o").await;
    assert_eq!(m["lifecycle"]["replacement"], Value::Null, "{m}");
    assert_eq!(m["replacement"], Value::Null, "{m}");
    let gpt = model_id(&env, "gpt-4o").await;
    let moved = env
        .app
        .get(
            &format!("{}/deprecations/{gpt}/move", base(&env)),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(moved.status, StatusCode::CONFLICT, "{:?}", moved.body);
    assert_eq!(
        moved.body["error"]["message"],
        "KPMR names no served replacement for `openai/gpt-4o`, so it can't be moved."
    );
}
