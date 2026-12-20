#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use common::v1::{Capture, Env, call, chat, messages};
use kaeso_core::catalogue::Fields;
use kaeso_core::catalogue::prices::PriceSource;
use kaeso_server::model_api::hooks::Outcome;
use kaeso_server::services::usage;
use rust_decimal::Decimal;
use serde_json::{Value, json};

async fn env() -> Env {
    common::v1::env(Some(Arc::new(Capture::default())), None).await
}

fn d(s: &str) -> Decimal {
    s.parse().unwrap()
}

fn base(env: &Env) -> String {
    format!("/orgs/{}/projects/{}", env.owner.org_id, env.project)
}

async fn set(env: &Env, body: Value) -> common::Resp {
    env.app
        .post(
            &format!("{}/prices", base(env)),
            body,
            Some(&env.owner.cookie),
        )
        .await
}

async fn priced(env: &Env, body: Value) -> Value {
    let r = set(env, body).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    r.body
}

async fn last(env: &Env) -> Outcome {
    env.outcomes().await.pop().unwrap()
}

async fn ask(env: &Env, model: &str) -> common::v1::Answer {
    let r = call(
        env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat(model, "Hello")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    r
}

fn at(input: Decimal, output: Decimal) -> Fields {
    Fields {
        input_price: Some(input),
        output_price: Some(output),
        ..Fields::default()
    }
}

fn cost_at(o: &Outcome, prices: &Fields) -> Decimal {
    kaeso_core::cost::cost(o.usage.as_ref().unwrap(), prices).normalize()
}

fn charged(o: &Outcome) -> Decimal {
    usage::costed(o).1.normalize()
}

async fn model_entry(env: &Env, model: &str) -> Value {
    let r = env
        .app
        .get(&format!("{}/models", base(env)), &env.owner.cookie)
        .await;
    r.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["model_id"] == model)
        .cloned()
        .unwrap()
}

#[tokio::test]
async fn a_project_price_costs_requests_from_when_it_is_saved_and_earlier_ones_keep_theirs() {
    let env = env().await;
    ask(&env, "gpt-4o").await;
    let before = last(&env).await;
    let listed = charged(&before);
    assert_eq!(
        before.price_origin.as_ref().unwrap().source,
        PriceSource::Kpmr
    );
    assert_eq!(usage::price_source(&before), "kpmr");

    let v = priced(
        &env,
        json!({ "provider": "openai", "model_id": "gpt-4o",
                "prices": { "input_price": "1", "output_price": "2" }, "note": "Contract 2027" }),
    )
    .await;
    assert_eq!(v["note"], "Contract 2027");
    assert_eq!(v["prices"]["input_price"], "1");
    assert_eq!(v["removed"], false);
    assert!(v["catalogue"]["input_price"].is_string(), "{v}");

    let r = ask(&env, "gpt-4o").await;
    let after = last(&env).await;
    let own = cost_at(&after, &at(d("1"), d("2")));
    assert_eq!(charged(&after), own);
    assert_ne!(own, listed);
    assert_eq!(
        r.header("kaeso-cost")
            .unwrap()
            .parse::<Decimal>()
            .unwrap()
            .normalize(),
        own
    );
    let origin = after.price_origin.as_ref().unwrap();
    assert_eq!(origin.source, PriceSource::Project);
    assert_eq!(
        origin
            .version
            .map(|v| kaeso_core::id::ProjectPriceId::from_uuid(v).to_string()),
        v["id"].as_str().map(str::to_owned)
    );
    assert_eq!(usage::price_source(&after), "project");
    let logged: Value = serde_json::from_str(&usage::logged_prices(&after)).unwrap();
    assert_eq!(logged["input_price"], "1");
    assert_eq!(
        charged(&before),
        listed,
        "the earlier request keeps its cost"
    );

    let entry = model_entry(&env, "gpt-4o").await;
    assert_eq!(entry["overrides"]["input_price"], "1");
    assert_eq!(entry["effective"]["output_price"], "2");
    assert_eq!(entry["price_source"], "project");

    let list = env
        .app
        .get(&format!("{}/prices", base(&env)), &env.owner.cookie)
        .await;
    let rows = list.body["data"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{:?}", list.body);
    assert_eq!(rows[0]["current"]["id"], v["id"]);
    assert_eq!(rows[0]["effective"]["input_price"], "1");
    assert_eq!(rows[0]["source"], "project");
    assert_eq!(rows[0]["catalogue_changed"], false);
}

#[tokio::test]
async fn a_percentage_of_a_provider_scales_every_model_without_a_price_of_its_own() {
    let env = env().await;
    ask(&env, "gpt-4o-mini").await;
    let listed = charged(&last(&env).await);
    priced(&env, json!({ "provider": "openai", "percent": "80" })).await;
    priced(
        &env,
        json!({ "provider": "openai", "model_id": "gpt-4o", "prices": { "output_price": "1" } }),
    )
    .await;
    ask(&env, "gpt-4o-mini").await;
    let scaled = last(&env).await;
    assert_eq!(charged(&scaled), (listed * d("0.8")).normalize());
    assert_eq!(scaled.price_origin.as_ref().unwrap().share, Some(d("0.8")));

    ask(&env, "gpt-4o").await;
    let mixed = last(&env).await;
    let kpmr = mixed.prices.clone().unwrap();
    assert_eq!(kpmr.output_price, Some(d("1")), "its own output price");
    assert_eq!(
        kpmr.cache_read_price.map(|p| p.normalize()),
        Fields::from_kpmr(
            kaeso_core::kpmr::embedded()
                .unwrap()
                .model("openai", "gpt-4o")
                .unwrap()
        )
        .cache_read_price
        .map(|p| (p * d("0.8")).normalize()),
        "the rest at the provider's 80 %"
    );

    ask(&env, "claude-haiku-4-5").await;
    assert_eq!(
        last(&env).await.price_origin.unwrap().source,
        PriceSource::Kpmr,
        "another provider's models keep the catalogue's price"
    );
}

#[tokio::test]
async fn a_scheduled_price_starts_at_its_time_and_can_be_cancelled_until_then() {
    let env = env().await;
    let now = {
        use kaeso_core::clock::Clock;
        env.app.clock.now()
    };
    let later = now + time::Duration::hours(1);
    let rfc = |t: time::OffsetDateTime| {
        t.format(&time::format_description::well_known::Rfc3339)
            .unwrap()
    };
    priced(
        &env,
        json!({ "provider": "openai", "model_id": "gpt-4o", "percent": 50, "starts_at": rfc(later) }),
    )
    .await;
    ask(&env, "gpt-4o").await;
    let listed = charged(&last(&env).await);
    assert_eq!(usage::price_source(&last(&env).await), "kpmr", "not yet");

    let doomed = priced(
        &env,
        json!({ "provider": "openai", "model_id": "gpt-4o", "percent": 10,
                "starts_at": rfc(later + time::Duration::hours(1)) }),
    )
    .await;
    let r = env
        .app
        .call(
            Method::DELETE,
            &format!("{}/prices/{}", base(&env), doomed["id"].as_str().unwrap()),
            None,
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);

    env.app.clock.set(later);
    ask(&env, "gpt-4o").await;
    assert_eq!(charged(&last(&env).await), (listed * d("0.5")).normalize());
    env.app.clock.advance(time::Duration::hours(2));
    ask(&env, "gpt-4o").await;
    assert_eq!(
        charged(&last(&env).await),
        (listed * d("0.5")).normalize(),
        "the cancelled version never starts"
    );

    let started = env
        .app
        .get(&format!("{}/prices", base(&env)), &env.owner.cookie)
        .await
        .body["data"][0]["current"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let r = env
        .app
        .call(
            Method::DELETE,
            &format!("{}/prices/{started}", base(&env)),
            None,
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);

    let r = set(
        &env,
        json!({ "provider": "openai", "model_id": "gpt-4o", "percent": 1,
                "starts_at": rfc(now) }),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "starts_at");
}

#[tokio::test]
async fn a_request_keeps_the_price_it_was_admitted_with() {
    let env = env().await;
    let gate = common::v1::hold_back_the_end(&env, "anthropic_messages", "tools-single");
    let mut body = messages("claude-haiku-4-5", "");
    body["stream"] = json!(true);
    body["messages"][0]["content"] = json!(format!(
        "Weather? [mock:fixture=tools-single] {}",
        gate.steps_marker()
    ));
    let (_, mut stream) = common::v1::open_stream(&env, "/v1/messages", true, &body).await;
    priced(
        &env,
        json!({ "provider": "anthropic", "model_id": "claude-haiku-4-5", "percent": 0 }),
    )
    .await;
    gate.finish();
    common::v1::read_until(&mut stream, "message_stop").await;
    drop(stream);
    common::eventually("the stream is recorded", || async {
        !env.capture.all().is_empty()
    })
    .await;
    let o = last(&env).await;
    assert_eq!(o.price_origin.as_ref().unwrap().source, PriceSource::Kpmr);
    assert!(
        charged(&o) > Decimal::ZERO,
        "admitted at the catalogue's price"
    );

    ask(&env, "claude-haiku-4-5").await;
    assert_eq!(
        charged(&last(&env).await),
        Decimal::ZERO,
        "the next is free"
    );
}

#[tokio::test]
async fn prices_in_model_overrides_are_project_prices_and_old_clients_keep_working() {
    let env = env().await;
    let model = model_entry(&env, "gpt-4o").await;
    let path = format!("{}/models/{}", base(&env), model["id"].as_str().unwrap());
    let r = env
        .app
        .call(
            Method::PATCH,
            &path,
            Some(json!({ "overrides": { "input_price": "5", "display_name": "Four" } })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["overrides"]["input_price"], "5");
    assert_eq!(r.body["overrides"]["display_name"], "Four");
    let list = env
        .app
        .get(&format!("{}/prices", base(&env)), &env.owner.cookie)
        .await;
    assert_eq!(
        list.body["data"][0]["current"]["prices"]["input_price"],
        "5"
    );

    env.app.clock.advance(time::Duration::seconds(1));
    let r = env
        .app
        .call(
            Method::PATCH,
            &path,
            Some(json!({ "overrides": { "output_price": "6" } })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.body["overrides"]["input_price"], "5", "{:?}", r.body);
    assert_eq!(r.body["overrides"]["output_price"], "6");
    ask(&env, "gpt-4o").await;
    let o = last(&env).await;
    assert_eq!(charged(&o), cost_at(&o, &at(d("5"), d("6"))));

    env.app.clock.advance(time::Duration::seconds(1));
    let r = env
        .app
        .call(
            Method::PATCH,
            &path,
            Some(json!({ "overrides": { "input_price": null, "output_price": null } })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert!(r.body["overrides"].get("input_price").is_none());
    assert_eq!(r.body["overrides"]["display_name"], "Four");
    assert_eq!(r.body["price_source"], "kpmr");
    let history = env
        .app
        .get(&format!("{}/prices/history", base(&env)), &env.owner.cookie)
        .await;
    let removed: Vec<bool> = history.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["removed"].as_bool().unwrap())
        .collect();
    assert_eq!(removed, vec![true, false, false], "newest first");
}

// What earlier releases stored: prices in a model's overrides. The migration moves them into the project's
// prices, and requests cost exactly what they did.
#[tokio::test]
async fn prices_moved_from_model_overrides_cost_what_they_did() {
    let env = env().await;
    let base = base(&env);
    let r = env
        .app
        .post(
            &format!("{base}/models"),
            json!({ "provider": "openai", "model_id": "gpt-4.1", "overrides": {
                "input_price": "1.5", "cache_read_price": "0.25", "currency": "USD",
                "timeout_seconds": 30 } }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    ask(&env, "gpt-4.1").await;
    let then = charged(&last(&env).await);

    let pg = &env.app.state.pg;
    sqlx::query("DELETE FROM project_prices")
        .execute(pg)
        .await
        .unwrap();
    let migration =
        include_str!("../../../kaeso-store/migrations/postgres/20261219231000_project_prices.sql");
    let start = migration.find("INSERT INTO project_prices").unwrap();
    let end = migration.find("-- Jobs billed").unwrap();
    sqlx::raw_sql(sqlx::AssertSqlSafe(migration[start..end].to_owned()))
        .execute(pg)
        .await
        .unwrap();
    // The moved price starts when the model was last changed, by the database's clock.
    env.app
        .clock
        .set(time::OffsetDateTime::now_utc() + time::Duration::seconds(1));
    kaeso_server::services::catalogue::forget(&env.app.state, uuid(&env.project)).await;

    ask(&env, "gpt-4.1").await;
    let now = last(&env).await;
    assert_eq!(charged(&now), then);
    assert_eq!(now.price_origin.unwrap().source, PriceSource::Project);
    let moved: (String, String, Value) = sqlx::query_as(
        "SELECT note, created_by_kind, prices FROM project_prices WHERE model_id = 'gpt-4.1'",
    )
    .fetch_one(pg)
    .await
    .unwrap();
    assert_eq!(moved.0, "Moved from model overrides");
    assert_eq!(moved.1, "system");
    assert_eq!(
        moved.2,
        json!({ "input_price": "1.5", "cache_read_price": "0.25", "currency": "USD" })
    );
    let others: i64 = sqlx::query_scalar("SELECT count(*) FROM project_prices")
        .fetch_one(pg)
        .await
        .unwrap();
    assert_eq!(others, 1, "gpt-4o-mini's timeout alone is no price");
}

fn uuid(id: &str) -> uuid::Uuid {
    common::uuid(id)
}

#[tokio::test]
async fn under_a_spend_budget_the_hold_and_the_charge_use_the_projects_price() {
    let env = common::v1::env(None, None).await;
    let r = env
        .app
        .post(
            &format!("{}/limits", base(&env)),
            json!({ "level": "project", "kind": "spend_budget", "period": "month", "amount": "0.000001" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let body = messages("claude-haiku-4-5", "Hello");
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(body.clone()),
    )
    .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());

    priced(
        &env,
        json!({ "provider": "anthropic", "model_id": "claude-haiku-4-5", "percent": 0,
                "note": "Self-hosted" }),
    )
    .await;
    for _ in 0..3 {
        let r = call(
            &env,
            "/v1/messages",
            Some(&env.key),
            true,
            Some(body.clone()),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        assert_eq!(r.header("kaeso-cost"), Some("0"));
    }
}

#[tokio::test]
async fn only_price_managers_change_prices_and_no_built_in_role_gained_it() {
    let env = env().await;
    let project = env.project.clone();
    let (viewer, viewer_id) = common::join(
        &env.app,
        &env.owner,
        json!({ "email": "viewer@example.com", "preset": "member",
                "project_roles": [{ "project_id": project, "role": "viewer" }] }),
        "Viewer",
    )
    .await;
    let (billing, _) = common::join(
        &env.app,
        &env.owner,
        json!({ "email": "billing@example.com", "preset": "billing" }),
        "Billing",
    )
    .await;
    let body = json!({ "provider": "openai", "model_id": "gpt-4o", "percent": 90 });
    let path = format!("{}/prices", base(&env));
    let r = env.app.post(&path, body.clone(), Some(&viewer)).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    let r = env.app.get(&path, &viewer).await;
    assert_eq!(r.status, StatusCode::OK, "viewers see prices: {:?}", r.body);
    let r = env.app.post(&path, body.clone(), Some(&billing)).await;
    assert!(
        r.status == StatusCode::FORBIDDEN || r.status == StatusCode::NOT_FOUND,
        "Billing sees no project's models: {:?}",
        r.body
    );

    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("{}/members/{viewer_id}", base(&env)),
            Some(json!({ "role": "viewer", "rights_added": ["prices.manage"] })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let r = env.app.post(&path, body, Some(&viewer)).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let r = env
        .app
        .post(
            &format!("{}/models", base(&env)),
            json!({ "provider": "openai", "model_id": "gpt-4.1" }),
            Some(&viewer),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "prices, not models");
}

#[tokio::test]
async fn one_projects_prices_never_reach_another_project() {
    let env = env().await;
    let other =
        common::create_project(&env.app, &env.owner.org_id, &env.owner.cookie, "Other").await;
    let other_base = format!("/orgs/{}/projects/{other}", env.owner.org_id);
    let r = env
        .app
        .post(
            &format!("{other_base}/models"),
            json!({ "provider": "openai", "model_id": "gpt-4o" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let other_key = env
        .app
        .post(
            &format!("{other_base}/keys"),
            json!({ "name": "other" }),
            Some(&env.owner.cookie),
        )
        .await
        .body["secret"]
        .as_str()
        .unwrap()
        .to_owned();
    priced(&env, json!({ "provider": "openai", "percent": 0 })).await;
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&other_key),
        false,
        Some(chat("gpt-4o", "Hello")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let o = last(&env).await;
    assert_eq!(o.price_origin.as_ref().unwrap().source, PriceSource::Kpmr);
    assert!(charged(&o) > Decimal::ZERO);
    let r = env
        .app
        .get(&format!("{other_base}/prices"), &env.owner.cookie)
        .await;
    assert_eq!(r.body["data"], json!([]));
}

#[tokio::test]
async fn a_price_takes_only_prices_known_providers_and_models_of_the_catalogue() {
    let env = env().await;
    for (body, param) in [
        (
            json!({ "provider": "openai", "model_id": "gpt-4o", "prices": { "context_limit": 5 } }),
            "context_limit",
        ),
        (
            json!({ "provider": "openai", "model_id": "gpt-4o" }),
            "prices",
        ),
        (
            json!({ "provider": "openai", "model_id": "o3-pro", "percent": 50 }),
            "model_id",
        ),
        (json!({ "provider": "nobody", "percent": 50 }), "provider"),
        (
            json!({ "provider": "openai", "prices": { "input_price": "1" } }),
            "prices",
        ),
        (
            json!({ "provider": "openai", "model_id": "gpt-4o", "percent": "1000.1" }),
            "percent",
        ),
        (
            json!({ "provider": "openai", "model_id": "gpt-4o", "percent": 50, "note": "a\nb" }),
            "note",
        ),
        (
            json!({ "provider": "openai", "model_id": "gpt-4o", "prices": { "input_price": "1", "currency": "XYZ" } }),
            "currency",
        ),
    ] {
        let r = set(&env, body.clone()).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{body}: {:?}", r.body);
        assert_eq!(r.body["error"]["param"], param, "{body}: {:?}", r.body);
    }
    let r = set(
        &env,
        json!({ "provider": "openai", "model_id": "gpt-4o", "removed": true }),
    )
    .await;
    assert_eq!(
        r.status,
        StatusCode::NOT_FOUND,
        "nothing to remove: {:?}",
        r.body
    );
}

#[tokio::test]
async fn a_batch_sets_all_prices_or_none() {
    let env = env().await;
    let r = env
        .app
        .post(
            &format!("{}/prices/batch", base(&env)),
            json!({ "prices": [
                { "provider": "openai", "model_id": "gpt-4o", "percent": 70 },
                { "provider": "openai", "model_id": "nope", "percent": 70 },
            ] }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "prices[1].model_id");
    let list = env
        .app
        .get(&format!("{}/prices", base(&env)), &env.owner.cookie)
        .await;
    assert_eq!(list.body["data"], json!([]));

    let r = env
        .app
        .post(
            &format!("{}/prices/batch", base(&env)),
            json!({ "prices": [
                { "provider": "openai", "model_id": "gpt-4o", "percent": 70 },
                { "provider": "anthropic", "model_id": "claude-haiku-4-5",
                  "prices": { "input_price": "0.5" } },
            ] }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert_eq!(r.body["data"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn removing_a_model_ends_its_price() {
    let env = env().await;
    priced(
        &env,
        json!({ "provider": "openai", "model_id": "gpt-4o", "percent": 60 }),
    )
    .await;
    let later = {
        use kaeso_core::clock::Clock;
        env.app.clock.now() + time::Duration::days(3)
    };
    priced(
        &env,
        json!({ "provider": "openai", "model_id": "gpt-4o", "percent": 50,
                "starts_at": later.format(&time::format_description::well_known::Rfc3339).unwrap() }),
    )
    .await;
    let model = model_entry(&env, "gpt-4o").await;
    let r = env
        .app
        .call(
            Method::DELETE,
            &format!("{}/models/{}", base(&env), model["id"].as_str().unwrap()),
            None,
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
    let r = env
        .app
        .post(
            &format!("{}/models", base(&env)),
            json!({ "provider": "openai", "model_id": "gpt-4o" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED);
    assert_eq!(r.body["price_source"], "kpmr");
    let events: Vec<String> = sqlx::query_scalar(
        "SELECT action FROM audit_events WHERE target_kind = 'project_price' ORDER BY at, action",
    )
    .fetch_all(&env.app.state.pg)
    .await
    .unwrap();
    assert_eq!(
        events
            .iter()
            .filter(|a| *a == "project_price.cancel")
            .count(),
        1,
        "the scheduled price's end is audited: {events:?}"
    );
    assert!(
        events.contains(&"project_price.remove".to_owned()),
        "{events:?}"
    );
}

#[tokio::test]
async fn the_request_log_keeps_the_price_a_request_was_costed_at_and_where_it_came_from() {
    let env = common::v1::env(None, None).await;
    env.app
        .state
        .clickhouse
        .as_ref()
        .unwrap()
        .migrate(&env.app.state.pg)
        .await
        .unwrap();
    let v = priced(
        &env,
        json!({ "provider": "openai", "model_id": "gpt-4o",
                "prices": { "input_price": "1", "output_price": "2" } }),
    )
    .await;
    let priced_id = ask(&env, "gpt-4o")
        .await
        .header("kaeso-request-id")
        .unwrap()
        .to_owned();
    let listed_id = ask(&env, "gpt-4o-mini")
        .await
        .header("kaeso-request-id")
        .unwrap()
        .to_owned();
    priced(
        &env,
        json!({ "provider": "openai", "model_id": "gpt-4o", "removed": true }),
    )
    .await;
    env.app.state.in_flight.settled().await;
    kaeso_server::services::logs::flush_all(&env.app.state, std::time::Duration::from_secs(10))
        .await;
    let logged = |id: String| {
        let env = &env;
        async move {
            env.app
                .get(&format!("{}/logs/{id}", base(env)), &env.owner.cookie)
                .await
                .body
        }
    };
    let entry = logged(priced_id).await;
    assert_eq!(entry["price_source"], "project", "{entry}");
    assert_eq!(entry["price_id"], v["id"]);
    assert_eq!(entry["prices"]["input_price"], "1");
    assert_eq!(entry["prices"]["output_price"], "2");
    let entry = logged(listed_id).await;
    assert_eq!(entry["price_source"], "kpmr", "{entry}");
    assert_eq!(entry["price_id"], Value::Null);
    assert_eq!(entry["prices"]["input_price"], "0.15");
}

#[tokio::test]
async fn managing_models_alone_changes_no_prices_and_a_price_change_moves_the_models_etag() {
    let env = env().await;
    let (manager, manager_id) = common::join(
        &env.app,
        &env.owner,
        json!({ "email": "models@example.com", "preset": "member",
                "project_roles": [{ "project_id": env.project.clone(), "role": "viewer" }] }),
        "Models",
    )
    .await;
    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("{}/members/{manager_id}", base(&env)),
            Some(json!({ "role": "viewer", "rights_added": ["models.manage"] })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let model = model_entry(&env, "gpt-4o").await;
    let path = format!("{}/models/{}", base(&env), model["id"].as_str().unwrap());
    let r = env
        .app
        .call(
            Method::PATCH,
            &path,
            Some(json!({ "overrides": { "input_price": "1" } })),
            Some(&manager),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    let r = env
        .app
        .call(
            Method::PATCH,
            &path,
            Some(json!({ "overrides": { "display_name": "Four" } })),
            Some(&manager),
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::OK,
        "other values stay open: {:?}",
        r.body
    );
    let revision = r.body["revision"].as_i64().unwrap();

    priced(
        &env,
        json!({ "provider": "openai", "model_id": "gpt-4o", "prices": { "input_price": "1" } }),
    )
    .await;
    let after = model_entry(&env, "gpt-4o").await;
    assert!(after["revision"].as_i64().unwrap() > revision, "{after}");
    let req = axum::http::Request::builder()
        .method(Method::PATCH)
        .uri(format!("/platform/v1{path}"))
        .header(
            axum::http::header::COOKIE,
            format!("__Host-kaeso_session={}", env.owner.cookie),
        )
        .header(axum::http::header::ORIGIN, common::ORIGIN)
        .header(axum::http::header::IF_MATCH, format!("\"{revision}\""))
        .header(axum::http::header::CONTENT_TYPE, "application/json")
        .body(axum::body::Body::from(
            serde_json::to_vec(&json!({ "overrides": { "display_name": "Five" } })).unwrap(),
        ))
        .unwrap();
    let r = env.app.raw(req).await;
    assert_eq!(r.status, StatusCode::PRECONDITION_FAILED, "{:?}", r.body);
}

#[tokio::test]
async fn a_providers_reported_charge_follows_the_percentage_and_stays_what_overrides_charged() {
    let env = env().await;
    let org = env.owner.org_id.clone();
    let r = env
        .app
        .post(
            &format!("/orgs/{org}/credentials"),
            json!({ "provider": "openrouter", "name": "openrouter",
                    "secret": "sk-or-v1-test-openrouter-credential-0004" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let r = env
        .app
        .post(
            &format!("{}/models", base(&env)),
            json!({ "provider": "openrouter", "model_id": "z-ai/glm-5.2",
                    "overrides": { "input_price": "100", "output_price": "100" } }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let ask_glm = || async {
        let r = call(
            &env,
            "/v1/chat/completions",
            Some(&env.key),
            false,
            Some(chat(
                "openrouter/z-ai/glm-5.2",
                "What is the capital of France? [mock:fixture=providers/openrouter/doc-usage-cost]",
            )),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        charged(&last(&env).await)
    };
    assert_eq!(
        ask_glm().await,
        d("0.95"),
        "OpenRouter's charge, as with overrides"
    );
    priced(&env, json!({ "provider": "openrouter", "percent": 50 })).await;
    priced(
        &env,
        json!({ "provider": "openrouter", "model_id": "z-ai/glm-5.2", "removed": true }),
    )
    .await;
    assert_eq!(ask_glm().await, d("0.475"), "half of the charge");
}

#[tokio::test]
async fn the_history_pages_newest_first() {
    let env = env().await;
    for percent in [90, 80, 70] {
        priced(
            &env,
            json!({ "provider": "openai", "model_id": "gpt-4o", "percent": percent }),
        )
        .await;
        env.app.clock.advance(time::Duration::seconds(1));
    }
    let page = |after: Option<String>| {
        let env = &env;
        async move {
            let q = after.map(|a| format!("&after={a}")).unwrap_or_default();
            env.app
                .get(
                    &format!("{}/prices/history?limit=2{q}", base(env)),
                    &env.owner.cookie,
                )
                .await
                .body
        }
    };
    let first = page(None).await;
    let percents = |b: &Value| -> Vec<String> {
        b["data"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["percent"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(percents(&first), ["70", "80"]);
    assert_eq!(first["has_more"], true);
    let second = page(first["next_cursor"].as_str().map(str::to_owned)).await;
    assert_eq!(percents(&second), ["90"]);
    assert_eq!(second["has_more"], false);
}

#[tokio::test]
async fn a_price_change_reaches_every_gateway_at_once() {
    let env = env().await;
    let other = env.second_gateway().await;
    let ask_other = || {
        common::v1::call_app(
            &other,
            "/v1/chat/completions",
            Some(&env.key),
            false,
            Some(chat("gpt-4o", "Hello")),
        )
    };
    let r = ask_other().await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let listed = r.header("kaeso-cost").unwrap().to_owned();
    priced(
        &env,
        json!({ "provider": "openai", "model_id": "gpt-4o", "percent": 0 }),
    )
    .await;
    common::eventually("the other gateway costs the project's price", || async {
        ask_other().await.header("kaeso-cost") == Some("0")
    })
    .await;
    assert_ne!(listed, "0");
}
