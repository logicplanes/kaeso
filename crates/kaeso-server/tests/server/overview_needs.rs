#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;
use crate::overview::{NOW, Used, add, env, get, org, project, weeks_ago};

use axum::http::{Method, StatusCode};
use common::uuid;
use common::v1::Env;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::format_description::well_known::Rfc3339;
use time::macros::{date, datetime};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

fn pg(env: &Env) -> &PgPool {
    &env.app.state.pg
}

// Runs `sql`, in which $1 is the organization, $2 the project and $3 the time.
async fn set(env: &Env, project: &str, at: OffsetDateTime, sql: &str) {
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(uuid(&env.owner.org_id))
        .bind(uuid(project))
        .bind(at)
        .execute(pg(env))
        .await
        .unwrap();
}

fn ago(hours: i64) -> OffsetDateTime {
    NOW - Duration::hours(hours)
}

async fn call_model(env: &Env, project: &str, provider: &str, model: &str, at: OffsetDateTime) {
    sqlx::query(
        "INSERT INTO usage_daily (day, org_id, project_id, provider, model_id, requests) \
         VALUES ($1, $2, $3, $4, $5, 1)",
    )
    .bind(at.date())
    .bind(uuid(&env.owner.org_id))
    .bind(uuid(project))
    .bind(provider)
    .bind(model)
    .execute(pg(env))
    .await
    .unwrap();
}

async fn refused_key(env: &Env, project: &str) {
    set(
        env,
        project,
        ago(1),
        "UPDATE provider_credentials SET refused_at = $3 WHERE org_id = $1 AND provider = 'openai' AND $2::uuid IS NOT NULL",
    )
    .await;
}

async fn stopped_webhooks(env: &Env, project: &str, n: i64) {
    set(
        env,
        project,
        ago(4),
        &format!(
            "INSERT INTO notification_webhooks (id, org_id, project_id, name, url, format, kinds, ciphertext, nonce, \
             wrapped_key, key_id, enabled, disabled_reason, last_status, last_attempt_at, created_by_kind) \
             SELECT gen_random_uuid(), $1, $2, 'On-call ' || n, 'https://hooks.example.com/secret-path', 'json', \
             ARRAY['spikes'], '', '', '', 'k1', false, 'failures', 503, $3 - make_interval(mins => n), 'system' \
             FROM generate_series(1, {n}) n"
        ),
    )
    .await;
}

// Hours of today by how many of 100 requests failed.
async fn hours(env: &Env, project: &str, failed: &[(i64, i64)]) {
    let rows: Vec<Used> = failed
        .iter()
        .map(|(hour, errors)| Used {
            project,
            at: weeks_ago(0) + Duration::hours(*hour),
            requests: 100,
            errors: *errors,
            cost: "0",
        })
        .collect();
    add(env, &rows).await;
}

async fn log_failures(env: &Env, project: &str, hour: i64, kind: &str, provider: &str, n: u64) {
    let at = weeks_ago(0) + Duration::hours(hour) + Duration::minutes(5);
    let logs: Vec<_> = (0..n)
        .map(|i| {
            let (mut log, _) = crate::logs::row(uuid(&env.owner.org_id), uuid(project), at, i);
            log.status = 502;
            log.error_kind = kind.into();
            log.provider = provider.into();
            log
        })
        .collect();
    let ch = env.app.state.clickhouse.as_ref().unwrap();
    ch.migrate(pg(env)).await.unwrap();
    kaeso_store::clickhouse::logs::insert_logs(ch, &logs)
        .await
        .unwrap();
}

async fn budget(env: &Env, project: &str, more: Value) -> String {
    let mut body =
        json!({ "level": "project", "kind": "spend_budget", "period": "month", "amount": "100" });
    body.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    let path = format!("/orgs/{}/projects/{project}/limits", env.owner.org_id);
    env.app
        .post(&path, body, Some(&env.owner.cookie))
        .await
        .expect_status(StatusCode::CREATED)
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn spent<'a>(project: &'a str, at: OffsetDateTime, cost: &'static str) -> Used<'a> {
    Used {
        project,
        at,
        requests: 1,
        errors: 0,
        cost,
    }
}

// One of each kind in one project.
pub(crate) async fn one_of_each(env: &Env) {
    let p = env.project.as_str();
    refused_key(env, p).await;
    budget(env, p, json!({ "hard": false })).await;
    add(env, &[spent(p, ago(2), "95")]).await;
    let shutdown = date!(2027 - 01 - 10);
    crate::model_lifecycle::publish(env, &[("gpt-4o", shutdown, None)]).await;
    call_model(env, p, "openai", "gpt-4o", ago(24 * 20)).await;
    for sql in [
        "UPDATE catalogue_models SET line_target = 'claude-haiku-4-5' WHERE org_id = $1 AND project_id = $2 \
         AND model_id = 'claude-haiku-4-5' AND $3::timestamptz IS NOT NULL",
        "INSERT INTO catalogue_lines (catalogue_model_id, org_id, project_id, provider, line, since, policy, \
         pending, pending_since, updated_at) SELECT id, $1, $2, provider, 'claude-haiku', $3, 'ask', \
         'claude-haiku-5-5', $3, $3 FROM catalogue_models WHERE project_id = $2 AND model_id = 'claude-haiku-4-5'",
        "INSERT INTO mcp_servers (id, org_id, handle, name, url, auth_method, created_by_kind) \
         SELECT gen_random_uuid(), $1, 'linear', 'Linear', 'https://mcp.example.com/mcp', 'header', 'system' \
         WHERE $2::uuid IS NOT NULL AND $3::timestamptz IS NOT NULL",
        "INSERT INTO project_mcp_servers (project_id, org_id, server_id, created_at) SELECT $2, $1, id, $3 FROM mcp_servers",
        "INSERT INTO mcp_connections (id, server_id, org_id, kind, header_name, ciphertext, nonce, wrapped_key, key_id, \
         last4, auth_error, updated_at) SELECT gen_random_uuid(), id, $1, 'header', 'x-api-key', '', '', '', 'k1', \
         'wxyz', 'signed_out', $3::timestamptz - interval '1 hour' FROM mcp_servers WHERE $2::uuid IS NOT NULL",
        "INSERT INTO mcp_tools (id, server_id, org_id, name, input_schema, definition_hash, state, first_seen_at, changed_at) \
         SELECT gen_random_uuid(), id, $1, 'tool-' || n, '{}', sha256('a'), \
         CASE WHEN n < 4 THEN 'changed' ELSE 'active' END, $3, $3::timestamptz - make_interval(hours => n) \
         FROM mcp_servers, generate_series(1, 4) n WHERE $2::uuid IS NOT NULL",
        // The third changed tool is switched off everywhere, so nobody waits for it.
        "INSERT INTO project_tools (project_id, server_id, tool_id, enabled, updated_at) \
         SELECT $2, server_id, id, name <> 'tool-3', $3 FROM mcp_tools WHERE org_id = $1",
        "UPDATE api_keys SET expires_at = $3::timestamptz + interval '5 days', last_used_at = $3::timestamptz \
         WHERE org_id = $1 AND project_id = $2",
    ] {
        set(env, p, ago(3), sql).await;
    }
    stopped_webhooks(env, p, 1).await;
    hours(env, p, &[(8, 0), (9, 40), (10, 60), (12, 19)]).await;
    log_failures(env, p, 9, "rate_limited", "anthropic", 3).await;
    log_failures(env, p, 10, "overloaded", "anthropic", 1).await;
}

fn kinds(o: &Value) -> Vec<&str> {
    let rows = o["needs"]["data"].as_array().unwrap();
    rows.iter().map(|r| r["kind"].as_str().unwrap()).collect()
}

fn of_kind<'a>(o: &'a Value, kind: &str) -> Vec<&'a Value> {
    let rows = o["needs"]["data"].as_array().unwrap();
    rows.iter().filter(|r| r["kind"] == kind).collect()
}

fn at(t: OffsetDateTime) -> String {
    t.format(&Rfc3339).unwrap()
}

const EVERY: [&str; 9] = [
    "mcp_sign_in",
    "provider_key",
    "key_expiring",
    "model_retiring",
    "budget",
    "tool_change",
    "webhook_off",
    "model_line",
    "failures",
];

#[tokio::test]
async fn one_of_each_kind_is_listed_the_most_urgent_first() {
    let env = env().await;
    one_of_each(&env).await;
    let p = env.project.as_str();
    for path in [org(&env), project(&env, p)] {
        let o = get(&env, &path, &env.owner.cookie).await;
        assert_eq!(kinds(&o), EVERY, "{path}: {:#}", o["needs"]);
        assert_eq!(o["needs"]["total"], 9);
        assert_eq!(o["needs"]["missing"], json!([]));
        for row in o["needs"]["data"].as_array().unwrap() {
            assert_eq!(row["projects"], json!([p]), "{row}");
            assert_eq!(row["projects_total"], 1);
            assert_eq!(row["can_act"], row["kind"] != "failures", "{row}");
        }
        let one = |kind: &str| of_kind(&o, kind)[0].clone();

        let key = one("provider_key");
        assert_eq!(key["urgency"], "failing");
        assert_eq!(key["since"], at(ago(1)));
        assert_eq!(key["right"], "provider_credentials.replace");
        assert_eq!(
            (&key["provider"], &key["auth_error"], &key["failed_today"]),
            (&json!("openai"), &Value::Null, &json!(0))
        );

        let budget = one("budget");
        assert_eq!(budget["urgency"], "soon");
        assert_eq!(
            (&budget["level"], &budget["period"]),
            (&json!("project"), &json!("month"))
        );
        assert_eq!(
            (&budget["used"], &budget["amount"], &budget["percent"]),
            (&json!("95"), &json!("100"), &json!(95))
        );
        assert_eq!(budget["due"], Value::Null, "nothing was spent last week");
        assert_eq!(budget["resets_at"], "2027-01-01T00:00:00Z");

        let model = one("model_retiring");
        assert_eq!(model["due"], "2027-01-10T00:00:00Z");
        assert_eq!(
            (&model["model_id"], &model["shutdown_on"]),
            (&json!("gpt-4o"), &json!("2027-01-10"))
        );

        let line = one("model_line");
        assert_eq!(
            (&line["urgency"], &line["since"]),
            (&json!("waiting"), &json!(at(ago(3))))
        );
        assert_eq!(
            (&line["from"], &line["to"]),
            (&json!("claude-haiku-4-5"), &json!("claude-haiku-5-5"))
        );

        let tools = one("tool_change");
        assert_eq!(
            (&tools["name"], &tools["tools"]),
            (&json!("Linear"), &json!(2))
        );
        assert_eq!(
            tools["since"],
            at(ago(5)),
            "the oldest change that is switched on"
        );

        assert_eq!(one("mcp_sign_in")["since"], at(ago(4)));
        assert_eq!(one("key_expiring")["due"], at(ago(3) + Duration::days(5)));

        let webhook = one("webhook_off");
        assert_eq!(
            (&webhook["name"], &webhook["last_status"]),
            (&json!("On-call 1"), &json!(503))
        );
        assert!(!o.to_string().contains("secret-path"));

        let failures = of_kind(&o, "failures");
        assert_eq!(failures.len(), 1, "19 failures are too few");
        assert_eq!(
            json!([
                failures[0]["urgency"],
                failures[0]["since"],
                failures[0]["until"]
            ]),
            json!(["past", "2026-12-28T09:00:00Z", "2026-12-28T11:00:00Z"])
        );
        assert_eq!(
            (&failures[0]["requests"], &failures[0]["errors"]),
            (&json!(200), &json!(100))
        );
        assert_eq!(
            failures[0]["reason"],
            json!({ "error_kind": "rate_limited", "status": 502, "provider": "anthropic", "count": 3 })
        );
    }
}

pub(crate) struct Reader {
    pub(crate) cookie: String,
    id: String,
}

impl Reader {
    pub(crate) async fn join(env: &Env) -> Reader {
        let invite = json!({ "email": "reader@example.com", "role": "member" });
        let (cookie, id) = common::join_first_project(&env.app, &env.owner, invite, "Reader").await;
        Reader { cookie, id }
    }

    // Leaves the member only `org` in the organization, and `project` in the first project.
    pub(crate) async fn may(&self, env: &Env, org: &[&str], project: &[&str]) {
        let of_org = format!("/orgs/{}/members/{}", env.owner.org_id, self.id);
        let of_project = format!(
            "/orgs/{}/projects/{}/members/{}",
            env.owner.org_id, env.project, self.id
        );
        let viewer: Vec<&str> = kaeso_core::rights::ProjectPreset::Viewer
            .rights()
            .iter()
            .map(|r| r.as_str())
            .filter(|r| *r != "project.view")
            .collect();
        let removed: Vec<&&str> = viewer.iter().filter(|r| !project.contains(r)).collect();
        let added: Vec<&&str> = project.iter().filter(|r| !viewer.contains(r)).collect();
        for (path, grant) in [
            (&of_org, json!({ "role": "member", "rights_added": org })),
            (
                &of_project,
                json!({ "role": "viewer", "rights_removed": removed, "rights_added": added }),
            ),
        ] {
            let cookie = Some(env.owner.cookie.as_str());
            let r = env.app.call(Method::PATCH, path, Some(grant), cookie).await;
            assert_eq!(r.status, StatusCode::OK, "{path}: {:?}", r.body);
        }
    }
}

#[tokio::test]
async fn each_kind_needs_its_right_and_hidden_projects_never_show() {
    let env = env().await;
    let (org_id, cookie) = (&env.owner.org_id, &env.owner.cookie);
    let hidden = common::create_project(&env.app, org_id, cookie, "Hidden").await;
    one_of_each(&env).await;
    // The same key, a budget, a webhook and failures in a project the member isn't in.
    budget(&env, &hidden, json!({ "hard": true, "amount": "1" })).await;
    add(&env, &[spent(&hidden, ago(2), "95")]).await;
    hours(&env, &hidden, &[(3, 90)]).await;
    set(
        &env,
        &hidden,
        ago(0),
        "INSERT INTO project_provider_keys (project_id, provider, org_id, credential_id) \
         SELECT $2, provider, $1, id FROM provider_credentials WHERE provider = 'openai' AND $3::timestamptz IS NOT NULL",
    )
    .await;

    let reader = Reader::join(&env).await;
    let paths = [org(&env), project(&env, &env.project)];
    for (of_org, of_project, expected) in [
        (&[][..], &[][..], &[][..]),
        (&["provider_credentials.view"], &[], &["provider_key"]),
        (&["mcp_servers.view"], &[], &["mcp_sign_in", "tool_change"]),
        (&["webhooks.view"], &[], &["webhook_off"]),
        // That a model is still called is usage.
        (&[], &["models.view"], &["model_line"]),
        (
            &[],
            &["models.view", "usage.view"],
            &["model_retiring", "model_line", "failures"],
        ),
        (&[], &["limits.view"], &["budget"]),
        (&[], &["keys.all.view"], &["key_expiring"]),
        (&[], &["usage.view"], &["failures"]),
    ] {
        reader.may(&env, of_org, of_project).await;
        for path in &paths {
            let o = get(&env, path, &reader.cookie).await;
            assert_eq!(
                kinds(&o),
                expected,
                "{path} with {of_org:?} and {of_project:?}"
            );
            assert_eq!(o["needs"]["total"], expected.len());
            assert!(!o["needs"].to_string().contains(&hidden), "{path}: {o}");
            for row in o["needs"]["data"].as_array().unwrap() {
                assert_eq!(row["can_act"], false, "{row}");
                assert_eq!(row["projects"], json!([env.project]), "{row}");
            }
        }
    }
    let reason = async || {
        let o = get(&env, &paths[1], &reader.cookie).await;
        of_kind(&o, "failures")[0]["reason"].clone()
    };
    assert_eq!(reason().await, Value::Null, "without the right to logs");
    reader
        .may(&env, &[], &["usage.view", "logs.metadata.view"])
        .await;
    assert_eq!(reason().await["error_kind"], "rate_limited");

    reader.may(&env, &["provider_credentials.view"], &[]).await;
    let o = get(&env, &paths[0], &reader.cookie).await;
    assert_eq!(of_kind(&o, "provider_key")[0]["failed_today"], Value::Null);

    let owner = get(&env, &paths[0], cookie).await;
    assert_eq!(owner["needs"]["total"], 11, "{:#}", owner["needs"]);
    assert_eq!(of_kind(&owner, "provider_key")[0]["projects_total"], 2);
}

#[tokio::test]
async fn an_agent_sees_what_its_grant_covers() {
    let env = env().await;
    one_of_each(&env).await;
    let path = format!("/platform/v1{}", org(&env));
    for (rights, expected) in [
        (&[][..], &[][..]),
        (
            &["project.view", "models.view", "usage.view"],
            &["model_retiring", "model_line", "failures"],
        ),
    ] {
        let agent =
            common::clients::agent_with(&env.app, &env.owner.cookie, &env.owner.org_id, rights)
                .await;
        let request = axum::http::Request::builder()
            .uri(&path)
            .header("authorization", format!("Bearer {}", agent.access_token()))
            .body(axum::body::Body::empty())
            .unwrap();
        let r = env.app.raw(request).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        assert_eq!(kinds(&r.body), expected);
    }
}

#[tokio::test]
async fn a_store_that_does_not_answer_is_named_and_the_others_still_come() {
    let env = env().await;
    one_of_each(&env).await;
    sqlx::query("ALTER TABLE mcp_connections RENAME TO gone")
        .execute(pg(&env))
        .await
        .unwrap();
    let o = get(&env, &org(&env), &env.owner.cookie).await;
    assert_eq!(o["needs"]["missing"], json!(["mcp_sign_in"]));
    assert_eq!(kinds(&o), EVERY[1..]);
}

#[tokio::test]
async fn budgets_are_missing_while_their_counters_cannot_be_read() {
    let valkey = common::flaky_valkey::FlakyValkey::start().await;
    let env = common::v1::env(None, Some(&[("KAESO_VALKEY_URL", valkey.url.as_str())])).await;
    budget(&env, &env.project, json!({})).await;
    let missing = async || {
        let o = get(&env, &org(&env), &env.owner.cookie).await;
        o["needs"]["missing"].clone()
    };
    assert_eq!(missing().await, json!([]));
    valkey.refuse(":lim:");
    assert_eq!(missing().await, json!(["budget"]));
}

#[tokio::test]
async fn at_most_fifty_are_listed_and_all_are_counted() {
    let env = env().await;
    stopped_webhooks(&env, &env.project, 60).await;
    let o = get(&env, &org(&env), &env.owner.cookie).await;
    assert_eq!(kinds(&o).len(), 50);
    assert_eq!(o["needs"]["total"], 60);
    assert_eq!(
        o["needs"]["data"][0]["name"], "On-call 60",
        "the oldest first"
    );
}

#[tokio::test]
async fn a_budget_shows_when_the_week_leads_past_its_end() {
    let env = env().await;
    let (org_id, cookie) = (&env.owner.org_id, &env.owner.cookie);
    let steady = env.project.as_str();
    let slow = common::create_project(&env.app, org_id, cookie, "Slow").await;
    let spent_up = common::create_project(&env.app, org_id, cookie, "Spent").await;
    let quiet = common::create_project(&env.app, org_id, cookie, "Quiet").await;
    // 80 of 100, 7 a day: used up after 2.857 days, before the month ends in 3.4.
    for day in 1..=7 {
        add(&env, &[spent(steady, NOW - Duration::days(day), "7")]).await;
    }
    add(
        &env,
        &[spent(steady, datetime!(2026-12-02 12:00 UTC), "31")],
    )
    .await;
    // As much used, but none of it last week.
    add(&env, &[spent(&slow, datetime!(2026-12-02 12:00 UTC), "80")]).await;
    add(&env, &[spent(&spent_up, ago(1), "120")]).await;
    // Used up last month, so nothing of this one.
    add(
        &env,
        &[spent(&quiet, datetime!(2026-11-30 12:00 UTC), "120")],
    )
    .await;
    for p in [steady, &slow, &spent_up, &quiet] {
        budget(&env, p, json!({})).await;
        // Rates, sessions and hours are over before anybody has read them.
        budget(&env, p, json!({ "period": "hour", "amount": "1" })).await;
    }

    let o = get(&env, &org(&env), cookie).await;
    let shown: Vec<Value> = of_kind(&o, "budget")
        .iter()
        .map(|b| json!([b["projects"][0], b["urgency"], b["percent"], b["due"]]))
        .collect();
    assert_eq!(
        shown,
        [
            json!([spent_up, "failing", 120, null]),
            json!([
                steady,
                "soon",
                80,
                at(NOW + Duration::seconds(20 * 86_400 / 7))
            ]),
        ]
    );
}

#[tokio::test]
async fn an_organizations_budget_shows_in_its_projects_only_with_the_right_to_it() {
    let env = env().await;
    let base = format!("/orgs/{}/limits", env.owner.org_id);
    let body = json!({ "kind": "spend_budget", "period": "month", "amount": "10" });
    env.app
        .post(&base, body, Some(&env.owner.cookie))
        .await
        .expect_status(StatusCode::CREATED);
    add(&env, &[spent(&env.project, ago(1), "10")]).await;
    let reader = Reader::join(&env).await;
    reader.may(&env, &[], &["limits.view"]).await;
    for path in [org(&env), project(&env, &env.project)] {
        let o = get(&env, &path, &env.owner.cookie).await;
        let rows = of_kind(&o, "budget");
        assert_eq!(rows.len(), 1, "{path}");
        assert_eq!(
            (&rows[0]["level"], &rows[0]["urgency"]),
            (&json!("org"), &json!("failing"))
        );
        assert_eq!(rows[0]["right"], "org.limits.manage");
        assert!(
            kinds(&get(&env, &path, &reader.cookie).await).is_empty(),
            "{path}"
        );
    }
}

#[tokio::test]
async fn a_project_whose_replacement_answers_needs_nobody() {
    let env = env().await;
    let gone = date!(2026 - 12 - 20);
    crate::model_lifecycle::publish(
        &env,
        &[
            ("gpt-4o", gone, Some("gpt-4o-mini")),
            // Too far away, and nobody calls the third.
            ("gpt-4o-mini", date!(2027 - 01 - 28), None),
            ("text-embedding-3-small", gone, None),
        ],
    )
    .await;
    call_model(&env, &env.project, "openai", "gpt-4o", ago(24 * 5)).await;
    call_model(&env, &env.project, "openai", "gpt-4o-mini", ago(24)).await;
    call_model(
        &env,
        &env.project,
        "openai",
        "text-embedding-3-small",
        ago(24 * 31),
    )
    .await;
    let retiring = async || {
        let o = get(&env, &org(&env), &env.owner.cookie).await;
        let rows = of_kind(&o, "model_retiring");
        rows.iter()
            .map(|r| json!([r["model_id"], r["urgency"], r["since"], r["replacement"]]))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        retiring().await,
        [json!([
            "gpt-4o",
            "failing",
            "2026-12-20T00:00:00Z",
            "gpt-4o-mini"
        ])]
    );
    set(
        &env,
        &env.project,
        NOW,
        "INSERT INTO project_model_lifecycle (project_id, move_on_shutdown, serve_replacement, updated_at) \
         SELECT $2, true, false, $3 WHERE $1::uuid IS NOT NULL",
    )
    .await;
    assert_eq!(
        retiring().await.len(),
        1,
        "only aliases move, calls by name fail"
    );
    set(
        &env,
        &env.project,
        NOW,
        "UPDATE project_model_lifecycle SET serve_replacement = true, updated_at = $3 \
         WHERE project_id = $2 AND $1::uuid IS NOT NULL",
    )
    .await;
    assert_eq!(retiring().await, [] as [Value; 0]);
}

#[tokio::test]
async fn hours_that_always_fail_or_have_a_refused_key_have_no_row() {
    let env = env().await;
    let p = env.project.as_str();
    let mut rows = vec![spent(p, weeks_ago(8), "0")];
    for week in 1..=4 {
        rows.push(Used {
            project: p,
            at: weeks_ago(week) + Duration::minutes(9 * 60 + 45),
            requests: 100,
            errors: 20,
            cost: "0",
        });
    }
    add(&env, &rows).await;
    // 59 isn't three times the usual 20 at nine; at 14:00 the hour still runs.
    hours(&env, p, &[(9, 59), (11, 30), (14, 30)]).await;
    log_failures(&env, p, 11, "authentication", "openai", 2).await;
    log_failures(&env, p, 14, "authentication", "anthropic", 2).await;
    let listed = async || {
        let o = get(&env, &org(&env), &env.owner.cookie).await;
        let rows = of_kind(&o, "failures");
        rows.iter()
            .map(|r| json!([r["since"], r["until"], r["urgency"]]))
            .collect::<Vec<_>>()
    };
    let running = json!(["2026-12-28T14:00:00Z", null, "failing"]);
    let over = json!(["2026-12-28T11:00:00Z", "2026-12-28T12:00:00Z", "past"]);
    assert_eq!(listed().await, [running.clone(), over]);
    refused_key(&env, p).await;
    assert_eq!(listed().await, [running], "the refused key's row says it");
}

#[tokio::test]
async fn a_key_is_its_owners_to_rotate() {
    let env = env().await;
    let reader = Reader::join(&env).await;
    reader
        .may(&env, &[], &["keys.own.create", "keys.own.manage"])
        .await;
    let keys = format!("/orgs/{}/projects/{}/keys", env.owner.org_id, env.project);
    env.app
        .post(&keys, json!({ "name": "mine" }), Some(&reader.cookie))
        .await
        .expect_status(StatusCode::CREATED);
    set(
        &env,
        &env.project,
        NOW + Duration::days(6),
        "UPDATE api_keys SET expires_at = $3, last_used_at = $3::timestamptz - interval '7 days' \
         WHERE org_id = $1 AND project_id = $2",
    )
    .await;
    let listed = async |cookie: &str| {
        let o = get(&env, &org(&env), cookie).await;
        let mut rows: Vec<Value> = of_kind(&o, "key_expiring")
            .iter()
            .map(|r| json!([r["name"], r["can_act"], r["right"]]))
            .collect();
        rows.sort_by_key(ToString::to_string);
        rows
    };
    assert_eq!(
        listed(&reader.cookie).await,
        [json!(["mine", true, "keys.own.create"])]
    );
    assert_eq!(
        listed(&env.owner.cookie).await,
        [
            json!(["app", true, "keys.own.create"]),
            json!(["mine", false, "keys.own.create"]),
        ]
    );
    // Nobody has used them for more than a week.
    set(
        &env,
        &env.project,
        ago(24 * 8),
        "UPDATE api_keys SET last_used_at = $3 WHERE org_id = $1 AND project_id = $2",
    )
    .await;
    assert_eq!(listed(&env.owner.cookie).await, [] as [Value; 0]);
}

#[tokio::test]
async fn an_archived_project_needs_nobody() {
    let env = env().await;
    one_of_each(&env).await;
    let all = get(&env, &org(&env), &env.owner.cookie).await;
    assert_eq!(kinds(&all), EVERY);
    set(
        &env,
        &env.project,
        NOW,
        "UPDATE projects SET archived_at = $3 WHERE org_id = $1 AND id = $2",
    )
    .await;
    let o = get(&env, &org(&env), &env.owner.cookie).await;
    assert_eq!(kinds(&o), [] as [&str; 0], "{:#}", o["needs"]);
    assert_eq!(o["needs"]["missing"], json!([]));
}

#[tokio::test]
async fn a_rotated_key_needs_nobody() {
    let env = env().await;
    set(
        &env,
        &env.project,
        NOW,
        "UPDATE api_keys SET expires_at = $3::timestamptz + interval '1 day', last_used_at = $3 \
         WHERE org_id = $1 AND project_id = $2",
    )
    .await;
    let listed = async || {
        let o = get(&env, &org(&env), &env.owner.cookie).await;
        of_kind(&o, "key_expiring").len()
    };
    assert_eq!(listed().await, 1);
    let keys = format!("/orgs/{}/projects/{}/keys", env.owner.org_id, env.project);
    let id = env.app.get(&keys, &env.owner.cookie).await.body["data"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    env.app
        .post(
            &format!("{keys}/{id}/rotate"),
            json!({ "grace_hours": 24 }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    assert_eq!(listed().await, 0, "its successor is there already");
}

// Sets a budget's counter as the requests of its window leave it.
async fn count(env: &Env, limit: &str, window: &str, fields: &[(String, i64)]) {
    let key = format!("lim:{}:{window}", uuid(limit));
    let mut conn = env.app.state.valkey.conn();
    let mut set = redis::cmd("HSET");
    set.arg(env.app.state.valkey.key(&key));
    for (field, value) in fields {
        set.arg(field).arg(value);
    }
    set.query_async::<()>(&mut conn).await.unwrap();
}

#[tokio::test]
async fn budgets_are_read_from_their_counters() {
    let env = env().await;
    let p = env.project.as_str();
    let dollar = 1_000_000_000;
    // The database knows less than the counters do.
    add(&env, &[spent(p, ago(2), "1")]).await;
    let monthly = budget(&env, p, json!({})).await;
    count(
        &env,
        &monthly,
        "m2026-12",
        &[("v".into(), 93 * dollar), ("n".into(), 4)],
    )
    .await;
    let rolling = budget(&env, p, json!({ "period": "hour", "rolling": 168 })).await;
    let hour = |ago: i64| (NOW.unix_timestamp() / 3600 - ago) * 3600;
    let hours = [
        ("a".to_owned(), 1),
        (format!("b{}", hour(3)), 60 * dollar),
        (format!("b{}", hour(100)), 45 * dollar),
        // It has left the window.
        (format!("b{}", hour(200)), 500 * dollar),
    ];
    count(&env, &rolling, "r168", &hours).await;
    for path in [org(&env), project(&env, p)] {
        let o = get(&env, &path, &env.owner.cookie).await;
        let rows: Vec<Value> = of_kind(&o, "budget")
            .iter()
            .map(|b| {
                json!([
                    b["limit_id"],
                    b["period"],
                    b["rolling"],
                    b["used"],
                    b["percent"],
                    b["urgency"]
                ])
            })
            .collect();
        assert_eq!(
            rows,
            [
                json!([rolling, "hour", true, "105", 105, "failing"]),
                json!([monthly, "month", false, "93", 93, "soon"]),
            ],
            "{path}"
        );
    }
}

#[tokio::test]
async fn idle_keys_budgets_are_unused_and_not_missing() {
    let env = env().await;
    let p = env.project.as_str();
    set(
        &env,
        p,
        NOW,
        "WITH keys AS (INSERT INTO api_keys (id, org_id, project_id, user_id, name, secret_hash, secret_prefix, \
         secret_last4, inference, platform, created_by_kind) SELECT gen_random_uuid(), $1, $2, u.id, 'k' || n, \
         sha256(n::text::bytea), 'abcdef', 'wxyz', true, false, 'system' FROM users u, generate_series(1, 120) n \
         WHERE $3::timestamptz IS NOT NULL RETURNING id) \
         INSERT INTO limits (id, org_id, project_id, level, api_key_id, kind, period, amount, currency, hard, \
         alert_thresholds) SELECT gen_random_uuid(), $1, $2, 'key', id, 'spend_budget', 'month', 10, 'USD', true, '{}' FROM keys",
    )
    .await;
    // One of them is used up; Valkey has no counter of any.
    let key: Uuid = sqlx::query_scalar("SELECT api_key_id FROM limits LIMIT 1")
        .fetch_one(pg(&env))
        .await
        .unwrap();
    let row = kaeso_store::pg::limits::UsageRow {
        api_key_id: Some(key),
        ..crate::overview::row(&env, &spent(p, ago(2), "10"))
    };
    kaeso_store::pg::limits::add_usage(pg(&env), &[row])
        .await
        .unwrap();
    let o = get(&env, &project(&env, p), &env.owner.cookie).await;
    assert_eq!(o["needs"]["missing"], json!([]));
    let rows = of_kind(&o, "budget");
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (&rows[0]["level"], &rows[0]["api_key_id"]),
        (
            &json!("key"),
            &json!(kaeso_core::id::ApiKeyId::from_uuid(key).to_string())
        )
    );
}

#[tokio::test]
async fn an_organizations_budget_names_its_projects_and_counts_them_on_any_page() {
    let env = env().await;
    let (org_id, cookie) = (&env.owner.org_id, &env.owner.cookie);
    let quiet = common::create_project(&env.app, org_id, cookie, "Quiet").await;
    let limits = format!("/orgs/{org_id}/limits");
    let limit = async |more: Value| {
        let mut body = json!({ "kind": "spend_budget", "period": "month", "amount": "100" });
        body.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        env.app
            .post(&limits, body, Some(cookie))
            .await
            .expect_status(StatusCode::CREATED);
    };
    limit(json!({ "projects": [env.project] })).await;
    limit(json!({})).await;
    add(&env, &[spent(&env.project, ago(1), "95")]).await;
    let o = get(&env, &org(&env), cookie).await;
    let mut named: Vec<Value> = of_kind(&o, "budget")
        .iter()
        .map(|b| json!([b["projects"], b["projects_total"]]))
        .collect();
    named.sort_by_key(ToString::to_string);
    assert_eq!(named, [json!([[env.project], 1]), json!([[], 0])]);
    // The quiet project's requests would be refused all the same.
    let o = get(&env, &project(&env, &quiet), cookie).await;
    let used: Vec<&Value> = of_kind(&o, "budget").iter().map(|b| &b["used"]).collect();
    assert_eq!(used, ["95"], "only the one that counts it");
}

#[tokio::test]
async fn who_sees_every_project_sees_which_a_key_serves() {
    let env = env().await;
    refused_key(&env, &env.project).await;
    let invite = json!({ "email": "keys@example.com", "role": "member" });
    let (cookie, id) = common::join(&env.app, &env.owner, invite, "Keys").await;
    let path = format!("/orgs/{}/members/{id}", env.owner.org_id);
    for (rights, projects) in [
        (json!(["provider_credentials.view"]), json!([])),
        (
            json!(["provider_credentials.view", "projects.view.all"]),
            json!([env.project]),
        ),
    ] {
        let grant = json!({ "role": "member", "rights_added": rights });
        let r = env
            .app
            .call(Method::PATCH, &path, Some(grant), Some(&env.owner.cookie))
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        let o = get(&env, &org(&env), &cookie).await;
        assert_eq!(of_kind(&o, "provider_key")[0]["projects"], projects);
    }
}

#[tokio::test]
async fn a_line_that_stays_on_a_retiring_model_needs_somebody() {
    let env = env().await;
    let gone = date!(2027 - 01 - 10);
    crate::model_lifecycle::publish(&env, &[("gpt-4o", gone, None)]).await;
    call_model(&env, &env.project, "openai", "gpt-4o", ago(24)).await;
    for sql in [
        "UPDATE catalogue_models SET model_id = 'gpt-latest', line_target = 'gpt-4o' WHERE org_id = $1 \
         AND project_id = $2 AND model_id = 'gpt-4o' AND $3::timestamptz IS NOT NULL",
        "INSERT INTO catalogue_lines (catalogue_model_id, org_id, project_id, provider, line, since, policy, updated_at) \
         SELECT id, $1, $2, provider, model_id, $3, 'pin', $3 FROM catalogue_models WHERE model_id = 'gpt-latest'",
    ] {
        set(&env, &env.project, ago(48), sql).await;
    }
    let retiring = async || {
        let o = get(&env, &org(&env), &env.owner.cookie).await;
        let rows = of_kind(&o, "model_retiring");
        rows.iter()
            .map(|r| r["model_id"].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(retiring().await, ["gpt-4o"]);
    set(
        &env,
        &env.project,
        NOW,
        "UPDATE catalogue_lines SET policy = 'follow' WHERE org_id = $1 AND project_id = $2 AND $3::timestamptz IS NOT NULL",
    )
    .await;
    assert_eq!(retiring().await, [] as [Value; 0], "it moves by itself");
}
