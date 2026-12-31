#![allow(clippy::unwrap_used)]

use crate::common;

use std::collections::BTreeMap;
use std::time::Duration;

use axum::http::StatusCode;
use common::v1::{Env, call, chat, messages};
use serde_json::{Value, json};
use uuid::Uuid;

use common::uuid;
use kaeso_core::clock::Clock;
use secrecy::ExposeSecret;

fn base(env: &Env) -> String {
    format!("/orgs/{}/projects/{}", env.owner.org_id, env.project)
}

async fn create(env: &Env, path: &str, body: Value) -> Value {
    let r = env
        .app
        .post(
            &format!("{}{path}", base(env)),
            body,
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    r.body
}

type Counts = BTreeMap<String, (u64, u64, u64)>;

async fn postgres(env: &Env) -> Counts {
    let rows: Vec<(String, String, i64, i64, i64)> = sqlx::query_as(
        "SELECT provider, model_id, sum(requests)::bigint, sum(errors)::bigint, sum(input_tokens)::bigint \
         FROM usage_daily WHERE project_id = $1 GROUP BY provider, model_id",
    )
    .bind(uuid(&env.project))
    .fetch_all(&env.app.state.pg)
    .await
    .unwrap();
    rows.into_iter()
        .map(|(p, m, r, e, i)| {
            let n = |v: i64| u64::try_from(v).unwrap();
            (format!("{p}/{m}"), (n(r), n(e), n(i)))
        })
        .collect()
}

async fn usage_api(env: &Env, group: &str) -> Counts {
    let today = env.app.clock.now().date();
    let r = env
        .app
        .get(
            &format!(
                "{}/usage?group_by={group}&from={}&to={}",
                base(env),
                today - time::Duration::days(1),
                today + time::Duration::days(1)
            ),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body
        .get("data")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .map(|g| {
            let n = |f: &str| g.get(f).and_then(Value::as_u64).unwrap();
            (
                g.get("key").and_then(Value::as_str).unwrap().to_owned(),
                (n("requests"), n("errors"), n("input_tokens")),
            )
        })
        .collect()
}

async fn request_log(env: &Env, key: &str) -> Counts {
    #[derive(clickhouse::Row, serde::Deserialize)]
    struct Group {
        key: String,
        requests: u64,
        errors: u64,
        input_tokens: u64,
    }
    env.app
        .state
        .clickhouse
        .as_ref()
        .unwrap()
        .client()
        .query(&format!(
            "SELECT {key} AS key, count() AS requests, countIf(status >= 400) AS errors, \
             sum(input_tokens) AS input_tokens FROM request_log WHERE project_id = ? GROUP BY key"
        ))
        .bind(uuid(&env.project))
        .fetch_all::<Group>()
        .await
        .unwrap()
        .into_iter()
        .map(|g| (g.key, (g.requests, g.errors, g.input_tokens)))
        .collect()
}

async fn ask(env: &Env, key: &str, body: Value) -> common::v1::Answer {
    call(env, "/v1/messages", Some(key), true, Some(body)).await
}

#[tokio::test]
async fn usage_counts_the_requests_and_errors_the_request_log_holds() {
    let env = common::v1::env(None, None).await;
    let state = &env.app.state;
    state
        .clickhouse
        .as_ref()
        .unwrap()
        .migrate(&state.pg)
        .await
        .unwrap();
    assert_eq!(
        ask(&env, &env.key, messages("claude-haiku-4-5", "Hi"))
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        ask(&env, &env.key, messages("claude-haiku-4-5", "Hi again"))
            .await
            .status,
        StatusCode::OK
    );
    let r = ask(
        &env,
        &env.key,
        messages("claude-haiku-4-5", "[mock:error=overloaded]"),
    )
    .await;
    assert!(r.status.is_server_error(), "{}", r.text());
    let r = ask(&env, &env.key, messages("claude-unknown-9", "Hi")).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.text());
    let r = ask(&env, &env.key, json!({ "max_tokens": 5 })).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    let limited = create(&env, "/keys", json!({ "name": "limited" })).await;
    let secret = limited["secret"].as_str().unwrap().to_owned();
    create(
        &env,
        "/limits",
        json!({ "level": "key", "key": limited["id"], "kind": "request_rate", "period": "minute", "amount": 1 }),
    )
    .await;
    assert_eq!(
        ask(&env, &secret, messages("claude-haiku-4-5", "Hi"))
            .await
            .status,
        StatusCode::OK
    );
    let r = ask(&env, &secret, messages("claude-haiku-4-5", "Hi")).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    let mut cut = chat("claude-haiku-4-5", "[mock:cut]");
    cut["stream"] = json!(true);
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(cut),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);

    env.app.state.in_flight.settled().await;

    kaeso_server::services::usage::flush(&env.app.state)
        .await
        .unwrap();
    env.app.state.in_flight.settled().await;
    kaeso_server::services::logs::flush_all(&env.app.state, Duration::from_secs(10)).await;
    assert_eq!(env.app.state.logs.len(), 0, "the log buffer drained");
    let pg = postgres(&env).await;
    assert_eq!(
        pg,
        usage_api(&env, "model").await,
        "the API and PostgreSQL disagree"
    );
    assert_eq!(
        pg,
        request_log(&env, "concat(provider, '/', resolved_model)").await,
        "usage and the request log disagree"
    );
    let haiku = pg["anthropic/claude-haiku-4-5"];
    assert_eq!((haiku.0, haiku.1), (6, 3), "{pg:?}");
    assert!(haiku.2 > 0);
    assert_eq!(pg["/"], (2, 2, 0), "{pg:?}");

    let by_key: Counts = request_log(&env, "toString(key_id)").await;
    let api_keys = usage_api(&env, "key").await;
    assert_eq!(api_keys.len(), by_key.len(), "{api_keys:?}");
    let pg_keys: Vec<(Uuid, i64, i64)> = sqlx::query_as(
        "SELECT api_key_id, sum(requests)::bigint, sum(errors)::bigint FROM usage_daily \
         WHERE project_id = $1 GROUP BY api_key_id",
    )
    .bind(uuid(&env.project))
    .fetch_all(&env.app.state.pg)
    .await
    .unwrap();
    assert_eq!(pg_keys.len(), by_key.len());
    for (key, requests, errors) in pg_keys {
        let c = by_key[&key.to_string()];
        assert_eq!(
            (c.0, c.1),
            (
                u64::try_from(requests).unwrap(),
                u64::try_from(errors).unwrap()
            ),
            "key {key}"
        );
    }
    let limited_counts = by_key[&uuid(limited["id"].as_str().unwrap()).to_string()];
    assert_eq!((limited_counts.0, limited_counts.1), (2, 1));
    let limited_api = api_keys[limited["id"].as_str().unwrap()];
    assert_eq!((limited_api.0, limited_api.1), (2, 1));
}

#[tokio::test]
async fn usage_by_route_shows_how_much_of_the_input_each_route_read_from_the_cache() {
    let env = common::v1::env(None, None).await;
    let cached = "Hi [mock:gen=5] [mock:in=100] [mock:cached=80]";
    let uncached = "Hi [mock:gen=5] [mock:in=100] [mock:cached=0]";
    for text in [cached, cached] {
        let r = ask(&env, &env.key, messages("claude-haiku-4-5", text)).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    }
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat("claude-haiku-4-5", uncached)),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    env.app.state.in_flight.settled().await;
    kaeso_server::services::usage::flush(&env.app.state)
        .await
        .unwrap();

    let rate = |body: &Value| -> Vec<(String, u64, Option<f64>)> {
        body["data"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                (
                    r["key"].as_str().unwrap().to_owned(),
                    r["requests"].as_u64().unwrap(),
                    r["cache_hit_rate"].as_f64(),
                )
            })
            .collect()
    };
    for scope in [format!("/orgs/{}", env.owner.org_id), base(&env)] {
        let r = env
            .app
            .get(&format!("{scope}/usage?group_by=route"), &env.owner.cookie)
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        assert_eq!(
            rate(&r.body),
            vec![
                (
                    "anthropic_messages:anthropic_messages:anthropic".to_owned(),
                    2,
                    Some(0.8)
                ),
                (
                    "openai_chat:anthropic_messages:anthropic".to_owned(),
                    1,
                    Some(0.0)
                ),
            ]
        );
    }
    let r = env
        .app
        .get(
            &format!("{}/usage?group_by=model", base(&env)),
            &env.owner.cookie,
        )
        .await;
    let both = 160.0 / 300.0;
    assert_eq!(
        rate(&r.body),
        vec![("anthropic/claude-haiku-4-5".to_owned(), 3, Some(both))]
    );
}

#[tokio::test]
async fn embedding_routes_have_no_cache_hit_rate() {
    let env = common::v1::env(None, None).await;
    let r = call(
        &env,
        "/v1/embeddings",
        Some(&env.key),
        false,
        Some(json!({ "model": "text-embedding-3-small", "input": "hello" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let gemini_app = axum::http::Request::builder()
        .uri("/v1beta/models/text-embedding-3-small:embedContent")
        .method("POST")
        .header("x-goog-api-key", &env.key)
        .header("content-type", "application/json")
        .body(axum::body::Body::from(
            json!({ "content": { "parts": [{ "text": "hello" }] } }).to_string(),
        ))
        .unwrap();
    let answered = tower::ServiceExt::oneshot(env.app.router.clone(), gemini_app)
        .await
        .unwrap();
    assert_eq!(answered.status(), StatusCode::OK);
    env.app.state.in_flight.settled().await;
    kaeso_server::services::usage::flush(&env.app.state)
        .await
        .unwrap();

    let r = env
        .app
        .get(
            &format!("{}/usage?group_by=route", base(&env)),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let rows = r.body["data"].as_array().unwrap();
    let mut keys: Vec<&str> = rows
        .iter()
        .map(|row| row["key"].as_str().unwrap())
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "gemini_embeddings:openai_embeddings:openai",
            "openai_embeddings:openai_embeddings:openai"
        ]
    );
    for row in rows {
        assert!(row["input_tokens"].as_u64().unwrap() > 0, "{row}");
        assert_eq!(row["cache_hit_rate"], Value::Null, "{row}");
    }
}

async fn rollup_day(env: &Env, day: &str, requests: i64) {
    let format = time::macros::format_description!("[year]-[month]-[day]");
    kaeso_store::pg::limits::add_usage(
        &env.app.state.pg,
        &[kaeso_store::pg::limits::UsageRow {
            requests,
            ..usage_row(
                time::Date::parse(day, &format).unwrap(),
                uuid(&env.owner.org_id),
                uuid(&env.project),
                1,
            )
        }],
    )
    .await
    .unwrap();
}

fn keyed(body: &Value) -> Vec<(String, u64)> {
    body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["key"].as_str().unwrap().to_owned(),
                r["requests"].as_u64().unwrap(),
            )
        })
        .collect()
}

#[tokio::test]
async fn long_periods_go_by_week_or_month_from_the_first_day_with_usage() {
    let env = common::v1::env(None, None).await;
    let org = format!("/orgs/{}", env.owner.org_id);
    let get = async |path: String| env.app.get(&path, &env.owner.cookie).await;

    for scope in [org.clone(), base(&env)] {
        let r = get(format!("{scope}/usage/span")).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        assert_eq!(
            r.body,
            json!({ "first_day": null, "last_day": null, "time_zone": "UTC", "time_zone_since": null })
        );
    }

    for (day, requests) in [
        ("2024-01-01", 3),
        ("2024-01-03", 5),
        ("2024-01-08", 7),
        ("2024-02-15", 11),
        ("2025-03-10", 13),
    ] {
        rollup_day(&env, day, requests).await;
    }
    for scope in [org.clone(), base(&env)] {
        let r = get(format!("{scope}/usage/span")).await;
        assert_eq!(
            r.body,
            json!({ "first_day": "2024-01-01", "last_day": "2025-03-10", "time_zone": "UTC", "time_zone_since": null })
        );
    }

    let period = "from=2024-01-01&to=2025-12-31";
    let weeks = get(format!("{}/usage?{period}&group_by=week", base(&env))).await;
    assert_eq!(weeks.status, StatusCode::OK, "{:?}", weeks.body);
    let expect = |rows: &[(&str, u64)]| {
        rows.iter()
            .map(|(k, n)| ((*k).to_owned(), *n))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        keyed(&weeks.body),
        expect(&[
            ("2024-01-01", 8),
            ("2024-01-08", 7),
            ("2024-02-12", 11),
            ("2025-03-10", 13)
        ])
    );
    let months = get(format!("{org}/usage?{period}&group_by=month")).await;
    assert_eq!(
        keyed(&months.body),
        expect(&[("2024-01-01", 15), ("2024-02-01", 11), ("2025-03-01", 13)])
    );
    let part = get(format!(
        "{}/usage?from=2024-01-02&to=2024-01-09&group_by=week",
        base(&env)
    ))
    .await;
    assert_eq!(
        keyed(&part.body),
        expect(&[("2024-01-01", 5), ("2024-01-08", 7)])
    );
    let models = get(format!(
        "{}/usage?from=1900-01-01&group_by=model",
        base(&env)
    ))
    .await;
    assert_eq!(models.status, StatusCode::OK, "{:?}", models.body);
    assert_eq!(
        keyed(&models.body),
        expect(&[("anthropic/claude-haiku-4-5", 39)])
    );

    let r = get(format!("{}/usage?{period}&group_by=day", base(&env))).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "from", "{:?}", r.body);
    let r = get(format!(
        "{}/usage?from=2025-01-02&to=2025-01-01",
        base(&env)
    ))
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
}

#[tokio::test]
async fn usage_by_model_names_the_models_kpmr_knows_and_models_named_at_a_setting() {
    let env = common::v1::env(None, None).await;
    let today = env.app.clock.now().date();
    let (org, project) = (uuid(&env.owner.org_id), uuid(&env.project));
    let rows = [
        ("google", "gemini-4-carbon-high"),
        ("google", "gemini-4-carbon"),
        ("anthropic", "claude-opus-4-6-thinking"),
        ("anthropic", "claude-opus-4-6-xhigh"),
        ("azure", "gpt-5.1-codex-max"),
        ("google", "made-up-model-high"),
        ("alibaba", "qwen3-vl-235b-a22b-thinking"),
        ("venice", "qwen3-vl-235b-a22b-thinking"),
    ]
    .map(|(provider, model)| kaeso_store::pg::limits::UsageRow {
        provider: provider.into(),
        model_id: model.into(),
        ..usage_row(today, org, project, 1)
    });
    kaeso_store::pg::limits::add_usage(&env.app.state.pg, &rows)
        .await
        .unwrap();

    for scope in [format!("/orgs/{}", env.owner.org_id), base(&env)] {
        let r = env
            .app
            .get(&format!("{scope}/usage?group_by=model"), &env.owner.cookie)
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        let names: Vec<(&str, &Value)> = r.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| (row["key"].as_str().unwrap(), &row["name"]))
            .collect();
        assert_eq!(
            names,
            [
                (
                    "alibaba/qwen3-vl-235b-a22b-thinking",
                    &json!("Qwen3-VL 235B-A22B (thinking)")
                ),
                (
                    "anthropic/claude-opus-4-6-thinking",
                    &json!("Claude Opus 4.6 (thinking)")
                ),
                ("anthropic/claude-opus-4-6-xhigh", &Value::Null),
                ("azure/gpt-5.1-codex-max", &json!("GPT-5.1 Codex Max")),
                ("google/gemini-4-carbon", &json!("Gemini 4 Carbon")),
                (
                    "google/gemini-4-carbon-high",
                    &json!("Gemini 4 Carbon (high)")
                ),
                ("google/made-up-model-high", &Value::Null),
                // Venice lists the model without reasoning, whatever Alibaba says.
                ("venice/qwen3-vl-235b-a22b-thinking", &Value::Null),
            ],
            "{scope}"
        );
    }
    let days = env
        .app
        .get(
            &format!("{}/usage?group_by=day", base(&env)),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(days.body["data"][0]["name"], Value::Null, "{:?}", days.body);
}

fn usage_row(
    day: time::Date,
    org: Uuid,
    project: Uuid,
    input_tokens: i64,
) -> kaeso_store::pg::limits::UsageRow {
    kaeso_store::pg::limits::UsageRow {
        day,
        quarter: None,
        org_id: org,
        project_id: project,
        user_id: None,
        service_account_id: None,
        api_key_id: None,
        catalogue_model_id: None,
        model_id: "claude-haiku-4-5".into(),
        provider: "anthropic".into(),
        ingress_dialect: "anthropic_messages".into(),
        egress_dialect: "anthropic_messages".into(),
        credential_id: None,
        source_id: None,
        requests: 1,
        errors: 0,
        input_tokens,
        output_tokens: 0,
        cache_read_tokens: 0,
        cache_write_tokens: 0,
        reasoning_tokens: 0,
        cost: rust_decimal::Decimal::ZERO,
        media: Default::default(),
    }
}

#[tokio::test]
async fn a_usage_row_postgres_refuses_never_blocks_the_others() {
    let env = common::v1::env(None, None).await;
    let state = &env.app.state;
    let (org, project) = (uuid(&env.owner.org_id), uuid(&env.project));
    let today = env.app.clock.now().date();
    assert_eq!(
        ask(&env, &env.key, messages("claude-haiku-4-5", "Hi"))
            .await
            .status,
        StatusCode::OK
    );
    state.in_flight.settled().await;
    state
        .usage
        .add(usage_row(today, Uuid::new_v4(), Uuid::new_v4(), 5));
    assert!(postgres(&env).await.is_empty());
    assert_eq!(
        kaeso_server::services::usage::flush(state).await.unwrap(),
        1
    );
    assert!(
        state.usage.is_empty(),
        "the row PostgreSQL refused is dropped"
    );
    let recorded = postgres(&env).await;
    let recorded = *recorded.get("anthropic/claude-haiku-4-5").unwrap();
    assert_eq!(recorded.0, 1);
    state.usage.add(usage_row(today, org, project, 7));
    assert_eq!(
        kaeso_server::services::usage::flush(state).await.unwrap(),
        1
    );
    assert_eq!(
        postgres(&env).await.get("anthropic/claude-haiku-4-5"),
        Some(&(2, 0, recorded.2 + 7))
    );
}

#[test]
fn pending_usage_saturates_instead_of_overflowing() {
    let batch = kaeso_server::services::usage::Batch::default();
    let (org, project) = (Uuid::new_v4(), Uuid::new_v4());
    let day = time::OffsetDateTime::UNIX_EPOCH.date();
    batch.add(usage_row(day, org, project, i64::MAX - 1));
    batch.add(usage_row(day, org, project, 5));
    let every = kaeso_core::limits::Limit {
        id: Uuid::nil(),
        subject: kaeso_core::limits::Subject::Project(project),
        kind: kaeso_core::limits::Kind::TokenBudget,
        scope: kaeso_core::limits::Scope::default(),
        period: kaeso_core::limits::Period::Total,
        rolling: None,
        resets: kaeso_core::limits::Resets::default(),
        measure: kaeso_core::limits::Measure::All,
        zone: None,
        zone_changed: None,
        amount: rust_decimal::Decimal::ONE,
        currency: None,
        hard: true,
        thresholds: Vec::new(),
        projects: Vec::new(),
        session: None,
        each: false,
        bound: None,
        bound_org: None,
    };
    let reading = batch.reading();
    let mut pending = kaeso_store::pg::limits::Used::default();
    assert!(reading.each_unwritten(
        &reading.writes(),
        &kaeso_store::pg::limits::Beside::default(),
        (project, &every),
        |r| pending.add(&kaeso_server::services::usage::used_of(r)),
    ));
    drop(reading);
    assert_eq!((pending.tokens, pending.succeeded), (i64::MAX, 2));
    let rows = batch.take().unwrap().rows;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows.first().unwrap().input_tokens, i64::MAX);
}

#[tokio::test]
async fn usage_by_member_and_key_names_people_service_accounts_and_the_playground() {
    let env = common::v1::env(None, None).await;
    let (org, project) = (uuid(&env.owner.org_id), uuid(&env.project));
    let today = env.app.clock.now().date();
    let (user, account, key) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
    kaeso_store::pg::limits::add_usage(
        &env.app.state.pg,
        &[
            kaeso_store::pg::limits::UsageRow {
                user_id: Some(user),
                ..usage_row(today, org, project, 1)
            },
            kaeso_store::pg::limits::UsageRow {
                service_account_id: Some(account),
                api_key_id: Some(key),
                requests: 2,
                ..usage_row(today, org, project, 1)
            },
        ],
    )
    .await
    .unwrap();
    let get = async |group: &str| {
        let r = env
            .app
            .get(
                &format!("{}/usage?group_by={group}", base(&env)),
                &env.owner.cookie,
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        keyed(&r.body)
    };
    let mut members = vec![
        (
            format!(
                "service_account:{}",
                kaeso_core::id::ServiceAccountId::from_uuid(account)
            ),
            2,
        ),
        (
            format!("user:{}", kaeso_core::id::UserId::from_uuid(user)),
            1,
        ),
    ];
    members.sort();
    assert_eq!(get("member").await, members);
    let mut keys = vec![
        ("playground".to_owned(), 1),
        (kaeso_core::id::ApiKeyId::from_uuid(key).to_string(), 2),
    ];
    keys.sort();
    let mut got = get("key").await;
    got.sort();
    assert_eq!(got, keys);
}

#[tokio::test]
async fn usage_is_written_as_soon_as_shutdown_begins_and_while_requests_drain() {
    let env = common::v1::env(None, None).await;
    let (draining, stop) = (
        tokio_util::sync::CancellationToken::new(),
        tokio_util::sync::CancellationToken::new(),
    );
    kaeso_server::serve::spawn_usage_flusher(env.app.state.clone(), draining.clone(), stop.clone());
    let written = |n: u64| {
        let env = &env;
        async move {
            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            loop {
                let requests: u64 = postgres(env).await.values().map(|c| c.0).sum();
                if requests >= n {
                    return;
                }
                assert!(
                    std::time::Instant::now() < deadline,
                    "{requests} of {n} requests written"
                );
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        }
    };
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
    draining.cancel();
    written(1).await;
    assert_eq!(ask().await.status, StatusCode::OK, "requests still drain");
    env.app.state.in_flight.settled().await;
    written(2).await;
    stop.cancel();
}

pub(crate) struct SpoolDir(std::path::PathBuf);

impl SpoolDir {
    pub(crate) fn new() -> SpoolDir {
        SpoolDir(std::env::temp_dir().join(format!("kaeso-usage-spool-{}", Uuid::now_v7())))
    }

    pub(crate) fn path(&self) -> &str {
        self.0.to_str().unwrap()
    }

    // The usage files in the spool and the journal folders in it.
    pub(crate) fn files(&self) -> Vec<std::path::PathBuf> {
        let mut files = Vec::new();
        let mut dirs = vec![self.0.clone()];
        while let Some(dir) = dirs.pop() {
            let Ok(entries) = std::fs::read_dir(dir) else {
                continue;
            };
            for path in entries.map(|e| e.unwrap().path()) {
                if path.is_dir() {
                    dirs.push(path);
                } else if path.extension().is_some_and(|e| e == "jsonl") {
                    files.push(path);
                }
            }
        }
        files.sort();
        files
    }
}

impl Drop for SpoolDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const HAIKU: &str = "anthropic/claude-haiku-4-5";

async fn quarter_hours(env: &Env) -> i64 {
    sqlx::query_scalar(
        "SELECT coalesce(sum(requests), 0)::bigint FROM usage_quarter_hours WHERE project_id = $1",
    )
    .bind(uuid(&env.project))
    .fetch_one(&env.app.state.pg)
    .await
    .unwrap()
}

async fn lock_waits(env: &Env) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock'",
    )
    .fetch_one(&env.services.pg)
    .await
    .unwrap()
}

#[tokio::test]
async fn usage_postgres_refuses_at_shutdown_waits_in_the_spool_and_the_next_start_adds_it_once() {
    let env = common::v1::env(None, None).await;
    let (org, project) = (uuid(&env.owner.org_id), uuid(&env.project));
    let today = env.app.clock.now().date();
    let spool = SpoolDir::new();
    let pg =
        common::flaky_postgres::FlakyPostgres::start(env.services.pg_url.expose_secret()).await;
    let old = env
        .app
        .second_instance_with(
            &env.services,
            &[
                ("KAESO_POSTGRES_URL", pg.url.as_str()),
                common::RACING,
                ("KAESO_USAGE_SPOOL_DIR", spool.path()),
            ],
        )
        .await;
    old.state.usage.add(usage_row(today, org, project, 7));
    pg.cut();
    let stopped =
        kaeso_server::services::usage::flush_at_shutdown(&old.state, Duration::from_millis(600))
            .await;
    assert_eq!(
        stopped,
        kaeso_server::services::usage::AtShutdown {
            written: 0,
            spooled: 1,
            lost: 0
        }
    );
    assert!(postgres(&env).await.is_empty());
    let [file] = &spool.files()[..] else {
        panic!("one spool file: {:?}", spool.files());
    };
    let spooled = std::fs::read(file).unwrap();

    let next = env
        .app
        .second_instance_with(&env.services, &[("KAESO_USAGE_SPOOL_DIR", spool.path())])
        .await;
    assert_eq!(
        kaeso_server::services::usage::spool::replay(&next.state).await,
        1
    );
    assert_eq!(postgres(&env).await.get(HAIKU), Some(&(1, 0, 7)));
    assert_eq!(quarter_hours(&env).await, 1);
    assert!(spool.files().is_empty(), "written, so removed");
    assert!(next.state.usage.is_empty());

    // A gateway stopped after its replay committed and before it removed the file.
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, &spooled).unwrap();
    let after_a_crash = env
        .app
        .second_instance_with(&env.services, &[("KAESO_USAGE_SPOOL_DIR", spool.path())])
        .await;
    assert_eq!(
        kaeso_server::services::usage::spool::replay(&after_a_crash.state).await,
        1
    );
    assert_eq!(
        postgres(&env).await.get(HAIKU),
        Some(&(1, 0, 7)),
        "counted once"
    );
    assert_eq!(quarter_hours(&env).await, 1);
    assert!(spool.files().is_empty());
}

#[tokio::test]
async fn a_replay_racing_the_old_gateways_write_under_way_counts_its_usage_once() {
    let env = common::v1::env(None, None).await;
    let (org, project) = (uuid(&env.owner.org_id), uuid(&env.project));
    let today = env.app.clock.now().date();
    let spool = SpoolDir::new();
    let spooling = [("KAESO_USAGE_SPOOL_DIR", spool.path()), common::RACING];
    let old = env.app.second_instance_with(&env.services, &spooling).await;
    // The test holds the day's usage row, so the old gateway's write stops right after it
    // recorded its id and before it commits.
    kaeso_store::pg::limits::add_usage(
        &env.app.state.pg,
        &[kaeso_store::pg::limits::UsageRow {
            requests: 0,
            ..usage_row(today, org, project, 0)
        }],
    )
    .await
    .unwrap();
    let mut holder = env.services.pg.begin().await.unwrap();
    sqlx::query("SELECT 1 FROM usage_daily WHERE project_id = $1 FOR UPDATE")
        .bind(project)
        .execute(&mut *holder)
        .await
        .unwrap();
    old.state.usage.add(usage_row(today, org, project, 7));
    let flusher = tokio::spawn({
        let state = old.state.clone();
        async move { kaeso_server::services::usage::flush(&state).await }
    });
    common::eventually("the old gateway's write waits", || async {
        lock_waits(&env).await == 1
    })
    .await;
    let stopped =
        kaeso_server::services::usage::flush_at_shutdown(&old.state, Duration::from_millis(200))
            .await;
    assert_eq!(
        (stopped.written, stopped.spooled),
        (0, 1),
        "the write under way stays in the spool under its id"
    );

    let next = env.app.second_instance_with(&env.services, &spooling).await;
    let replay = tokio::spawn({
        let state = next.state.clone();
        async move { kaeso_server::services::usage::spool::replay(&state).await }
    });
    common::eventually("the replay waits for the old gateway's write", || async {
        lock_waits(&env).await == 2
    })
    .await;
    holder.commit().await.unwrap();
    assert_eq!(flusher.await.unwrap().unwrap(), 1);
    assert_eq!(replay.await.unwrap(), 1);
    assert_eq!(postgres(&env).await.get(HAIKU), Some(&(1, 0, 7)));
    assert_eq!(quarter_hours(&env).await, 1);
    assert!(spool.files().is_empty(), "the replay found it written");
    assert!(next.state.usage.is_empty());
}

#[tokio::test]
async fn usage_the_last_flush_could_not_write_at_first_is_written_once_postgres_answers() {
    let env = common::v1::env(None, None).await;
    let (org, project) = (uuid(&env.owner.org_id), uuid(&env.project));
    let today = env.app.clock.now().date();
    let spool = SpoolDir::new();
    let pg =
        common::flaky_postgres::FlakyPostgres::start(env.services.pg_url.expose_secret()).await;
    let old = env
        .app
        .second_instance_with(
            &env.services,
            &[
                ("KAESO_POSTGRES_URL", pg.url.as_str()),
                common::RACING,
                ("KAESO_USAGE_SPOOL_DIR", spool.path()),
            ],
        )
        .await;
    old.state.usage.add(usage_row(today, org, project, 7));
    pg.cut();
    let stopping = tokio::spawn({
        let state = old.state.clone();
        async move {
            kaeso_server::services::usage::flush_at_shutdown(&state, Duration::from_secs(30)).await
        }
    });
    common::eventually("PostgreSQL turned the gateway away", || async {
        pg.turned_away() > 0
    })
    .await;
    pg.restore();
    assert_eq!(
        stopping.await.unwrap(),
        kaeso_server::services::usage::AtShutdown {
            written: 1,
            spooled: 0,
            lost: 0
        }
    );
    assert_eq!(postgres(&env).await.get(HAIKU), Some(&(1, 0, 7)));
    assert!(spool.files().is_empty());
}

#[tokio::test]
async fn usage_with_nowhere_to_spool_is_counted_as_lost_at_shutdown() {
    let env = common::v1::env(None, None).await;
    let (org, project) = (uuid(&env.owner.org_id), uuid(&env.project));
    let today = env.app.clock.now().date();
    let spool = SpoolDir::new();
    std::fs::write(&spool.0, b"a file, not a folder").unwrap();
    let below_a_file = spool.0.join("spool");
    let pg =
        common::flaky_postgres::FlakyPostgres::start(env.services.pg_url.expose_secret()).await;
    for dir in ["off", below_a_file.to_str().unwrap()] {
        let old = env
            .app
            .second_instance_with(
                &env.services,
                &[
                    ("KAESO_POSTGRES_URL", pg.url.as_str()),
                    common::RACING,
                    ("KAESO_USAGE_SPOOL_DIR", dir),
                ],
            )
            .await;
        old.state.usage.add(usage_row(today, org, project, 7));
        pg.cut();
        let stopped = kaeso_server::services::usage::flush_at_shutdown(
            &old.state,
            Duration::from_millis(300),
        )
        .await;
        assert_eq!(
            stopped,
            kaeso_server::services::usage::AtShutdown {
                written: 0,
                spooled: 0,
                lost: 1
            },
            "{dir}"
        );
        pg.restore();
    }
    std::fs::remove_file(&spool.0).unwrap();
}

#[tokio::test]
async fn usage_filters_take_the_keys_groupings_return_and_combine_with_any_grouping() {
    let env = common::v1::env(None, None).await;
    let (org, project) = (uuid(&env.owner.org_id), uuid(&env.project));
    let other_id =
        common::create_project(&env.app, &env.owner.org_id, &env.owner.cookie, "Other").await;
    let other = uuid(&other_id);
    let today = env.app.clock.now().date();
    let yesterday = today - time::Duration::days(1);
    let (user, account) = (Uuid::now_v7(), Uuid::now_v7());
    let (key, account_key, other_key) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
    let row = |day, project, requests| kaeso_store::pg::limits::UsageRow {
        user_id: Some(user),
        api_key_id: Some(key),
        requests,
        ..usage_row(day, org, project, 1)
    };
    kaeso_store::pg::limits::add_usage(
        &env.app.state.pg,
        &[
            row(yesterday, project, 2),
            kaeso_store::pg::limits::UsageRow {
                model_id: "gpt-5".into(),
                provider: "openai".into(),
                ingress_dialect: "openai_chat".into(),
                egress_dialect: "openai_responses".into(),
                ..row(today, project, 3)
            },
            kaeso_store::pg::limits::UsageRow {
                user_id: None,
                service_account_id: Some(account),
                api_key_id: Some(account_key),
                ..row(today, project, 5)
            },
            kaeso_store::pg::limits::UsageRow {
                api_key_id: None,
                ..row(today, project, 7)
            },
            kaeso_store::pg::limits::UsageRow {
                api_key_id: Some(other_key),
                ..row(today, other, 11)
            },
        ],
    )
    .await
    .unwrap();
    kaeso_store::pg::usage::add_tool_usage(
        &env.app.state.pg,
        env.app.clock.now(),
        &[kaeso_store::pg::usage::ToolUsageRow {
            day: today,
            org_id: org,
            project_id: project,
            server_id: Uuid::now_v7(),
            calls: 4,
            errors: 1,
        }],
    )
    .await
    .unwrap();
    let get = async |path: String| {
        let r = env.app.get(&path, &env.owner.cookie).await;
        assert_eq!(r.status, StatusCode::OK, "{path}: {:?}", r.body);
        r.body
    };
    let rows = |pairs: &[(&str, u64)]| -> Vec<(String, u64)> {
        pairs.iter().map(|(k, n)| ((*k).to_owned(), *n)).collect()
    };
    let (key_id, user_id, account_id) = (
        kaeso_core::id::ApiKeyId::from_uuid(key).to_string(),
        format!("user:{}", kaeso_core::id::UserId::from_uuid(user)),
        format!(
            "service_account:{}",
            kaeso_core::id::ServiceAccountId::from_uuid(account)
        ),
    );
    let (today, yesterday) = (today.to_string(), yesterday.to_string());
    let p = base(&env);

    let one_model_through_one_key = get(format!(
        "{p}/usage?group_by=day&model=anthropic/claude-haiku-4-5&key={key_id}"
    ))
    .await;
    assert_eq!(keyed(&one_model_through_one_key), rows(&[(&yesterday, 2)]));
    let any_provider = get(format!("{p}/usage?group_by=day&model=claude-haiku-4-5")).await;
    assert_eq!(keyed(&any_provider), rows(&[(&yesterday, 2), (&today, 12)]));
    let by_provider = get(format!("{p}/usage?group_by=provider")).await;
    assert_eq!(
        keyed(&by_provider),
        rows(&[("anthropic", 14), ("openai", 3)])
    );
    let one_provider = get(format!("{p}/usage?group_by=model&provider=openai")).await;
    assert_eq!(keyed(&one_provider), rows(&[("openai/gpt-5", 3)]));
    let one_route = get(format!(
        "{p}/usage?group_by=model&route=openai_chat:openai_responses:openai"
    ))
    .await;
    assert_eq!(keyed(&one_route), rows(&[("openai/gpt-5", 3)]));
    let mut keys_of_user = keyed(&get(format!("{p}/usage?group_by=key&member={user_id}")).await);
    keys_of_user.sort();
    let mut expected = rows(&[(&key_id, 5), ("playground", 7)]);
    expected.sort();
    assert_eq!(keys_of_user, expected);
    let playground = get(format!("{p}/usage?group_by=member&key=playground")).await;
    assert_eq!(keyed(&playground), rows(&[(&user_id, 7)]));

    let unfiltered = get(format!("{p}/usage?group_by=day")).await;
    assert_eq!(unfiltered["data"][1]["key"], today.as_str());
    assert_eq!(unfiltered["data"][1]["tool_calls"], 4);
    let account_days = get(format!("{p}/usage?group_by=day&member={account_id}")).await;
    assert_eq!(keyed(&account_days), rows(&[(&today, 5)]));
    assert_eq!(
        account_days["data"][0]["tool_calls"], 0,
        "tool calls are not counted by member"
    );

    let o = format!("/orgs/{}", env.owner.org_id);
    let by_project = get(format!(
        "{o}/usage?group_by=project&model=anthropic/claude-haiku-4-5"
    ))
    .await;
    let mut got = keyed(&by_project);
    got.sort();
    let mut expected = rows(&[(&env.project, 14), (&other_id, 11)]);
    expected.sort();
    assert_eq!(got, expected);
    let other_days = get(format!("{o}/usage?group_by=day&project={other_id}")).await;
    assert_eq!(keyed(&other_days), rows(&[(&today, 11)]));

    for (path, param, message) in [
        (
            format!("{p}/usage?key=nope"),
            "key",
            "`key` must be a `key` that grouping by `key` returns.",
        ),
        (
            format!("{p}/usage?member=user:nope"),
            "member",
            "`member` must be a `key` that grouping by `member` returns.",
        ),
        (
            format!("{p}/usage?member=robot"),
            "member",
            "`member` must be a `key` that grouping by `member` returns.",
        ),
        (
            format!("{o}/usage?route=openai_chat:openai"),
            "route",
            "`route` must be a `key` that grouping by `route` returns.",
        ),
        (
            format!("{p}/usage?billed_to=nope"),
            "billed_to",
            "`billed_to` must be a `key` that grouping by `billed_to` returns.",
        ),
        (
            format!("{p}/usage?provider=Open%20AI"),
            "provider",
            "`provider` must be a provider id, such as `openai`.",
        ),
        (
            format!("{p}/usage?group_by=project"),
            "group_by",
            "Use a grouping the usage API lists, such as `day`, `model`, `key` or `source`.",
        ),
        (
            format!("{o}/usage?group_by=hour"),
            "group_by",
            "Use `project`, `billed_to` or what a project's usage groups by, such as `day`.",
        ),
    ] {
        let r = env.app.get(&path, &env.owner.cookie).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{path}: {:?}", r.body);
        assert_eq!(r.body["error"]["param"], param, "{path}");
        assert_eq!(r.body["error"]["message"], message, "{path}");
    }
}

#[tokio::test]
async fn usage_shows_what_media_requests_made_and_how_many_had_no_known_price() {
    let env = common::v1::env(None, None).await;
    let day = time::macros::date!(2026 - 11 - 02);
    let mut row = usage_row(day, uuid(&env.owner.org_id), uuid(&env.project), 0);
    row.requests = 3;
    row.media = kaeso_store::pg::limits::MediaSums {
        unpriced: 2,
        images: 4,
        characters: 120,
        audio_ms: 6_500,
        videos: 1,
        video_ms: 8_000,
    };
    for row in [row.clone(), row] {
        kaeso_store::pg::limits::add_usage(&env.app.state.pg, &[row])
            .await
            .unwrap();
    }
    let r = env
        .app
        .get(
            &format!(
                "{}/usage?group_by=day&from=2026-11-01&to=2026-11-03",
                base(&env)
            ),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let got = &r.body["data"][0];
    assert_eq!(got["requests"], 6);
    assert_eq!(got["unpriced"], 4);
    assert_eq!(
        got["media"],
        json!({ "images": 8, "characters": 240, "audio_ms": 13000, "videos": 2, "video_ms": 16000 })
    );
}

// PostgreSQL committed the write and failed over before its answer came: the connection stays open
// and silent, and new connections reach the server again.
#[tokio::test]
async fn a_usage_write_whose_commit_is_never_answered_gives_up_and_counts_once() {
    let env = common::v1::env(None, None).await;
    let (org, project) = (uuid(&env.owner.org_id), uuid(&env.project));
    let today = env.app.clock.now().date();
    let pg =
        common::flaky_postgres::FlakyPostgres::start(env.services.pg_url.expose_secret()).await;
    let gateway = env
        .app
        .second_instance_with(
            &env.services,
            &[("KAESO_POSTGRES_URL", pg.url.as_str()), common::RACING],
        )
        .await;
    gateway.state.usage.add(usage_row(today, org, project, 7));
    pg.freeze_the_answer_to(b"COMMIT");
    let started = std::time::Instant::now();
    let first = tokio::time::timeout(
        Duration::from_secs(40),
        kaeso_server::services::usage::flush(&gateway.state),
    )
    .await
    .unwrap_or_else(|_| panic!("the usage write still waits after {:?}", started.elapsed()));
    assert!(first.is_err(), "{first:?}");
    assert_eq!(pg.frozen(), 1, "the commit was sent");
    assert_eq!(
        postgres(&env).await.get(HAIKU),
        Some(&(1, 0, 7)),
        "PostgreSQL took it"
    );
    let mut written = None;
    for _ in 0..6 {
        if let Ok(n) = kaeso_server::services::usage::flush(&gateway.state).await {
            written = Some(n);
            break;
        }
    }
    assert_eq!(written, Some(0), "the write's id says it is in");
    assert!(gateway.state.usage.is_empty());
    assert_eq!(
        postgres(&env).await.get(HAIKU),
        Some(&(1, 0, 7)),
        "counted once"
    );
}
