#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use axum::http::{Method, StatusCode};
use common::uuid;
use common::v1::Env;
use kaeso_store::pg::limits::{UsageRow, add_usage};
use rust_decimal::Decimal;
use serde_json::{Value, json};
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

// A Monday, 14:20 UTC: a third into its 58th quarter of an hour.
pub(crate) const NOW: OffsetDateTime = datetime!(2026-12-28 14:20 UTC);

pub(crate) struct Used<'a> {
    pub project: &'a str,
    pub at: OffsetDateTime,
    pub requests: i64,
    pub errors: i64,
    pub cost: &'a str,
}

pub(crate) async fn env() -> Env {
    let env = common::v1::env(None, None).await;
    env.app.clock.set(NOW);
    // As an install that has kept quarter hours for long.
    sqlx::query("UPDATE usage_quarter_hours_since SET since = $1")
        .bind(NOW - Duration::days(90))
        .execute(&env.app.state.pg)
        .await
        .unwrap();
    env
}

pub(crate) fn row(env: &Env, u: &Used<'_>) -> UsageRow {
    UsageRow {
        day: u.at.date(),
        quarter: Some(u.at),
        org_id: uuid(&env.owner.org_id),
        project_id: uuid(u.project),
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
        requests: u.requests,
        errors: u.errors,
        input_tokens: u.requests * 10,
        output_tokens: 0,
        cache_read_tokens: 0,
        cache_write_tokens: 0,
        reasoning_tokens: 0,
        cost: u.cost.parse::<Decimal>().unwrap(),
        media: Default::default(),
    }
}

pub(crate) async fn add(env: &Env, used: &[Used<'_>]) {
    let rows: Vec<UsageRow> = used.iter().map(|u| row(env, u)).collect();
    add_usage(&env.app.state.pg, &rows).await.unwrap();
}

pub(crate) async fn get(env: &Env, path: &str, cookie: &str) -> Value {
    let r = env.app.get(path, cookie).await;
    assert_eq!(r.status, StatusCode::OK, "{path}: {:?}", r.body);
    r.body
}

pub(crate) fn org(env: &Env) -> String {
    format!("/orgs/{}/overview", env.owner.org_id)
}

pub(crate) fn project(env: &Env, id: &str) -> String {
    format!("/orgs/{}/projects/{id}/overview", env.owner.org_id)
}

pub(crate) fn weeks_ago(weeks: i64) -> OffsetDateTime {
    datetime!(2026-12-28 00:00 UTC) - Duration::weeks(weeks)
}

#[tokio::test]
async fn today_stands_beside_the_median_of_the_last_four_mondays() {
    let env = env().await;
    let p = env.project.as_str();
    let used = |at, requests, errors, cost| Used {
        project: p,
        at,
        requests,
        errors,
        cost,
    };
    // The first request ever, long ago.
    add(&env, &[used(weeks_ago(8), 1, 0, "0")]).await;
    for (week, requests, cost) in [(1, 10, "1"), (2, 20, "2"), (3, 30, "3"), (4, 1000, "100")] {
        let day = weeks_ago(week);
        add(
            &env,
            &[
                used(day + Duration::hours(9), requests, 2, cost),
                // The quarter that runs at 14:20, a third of which is over.
                used(day + Duration::minutes(14 * 60 + 15), 30, 3, "0.3"),
                used(day + Duration::hours(20), 50, 0, "5"),
            ],
        )
        .await;
    }
    // A Sunday says nothing about a Monday.
    add(
        &env,
        &[used(weeks_ago(0) - Duration::hours(3), 5000, 0, "50")],
    )
    .await;
    add(
        &env,
        &[
            used(weeks_ago(0) + Duration::hours(9), 40, 4, "4"),
            used(weeks_ago(0) + Duration::minutes(14 * 60 + 15), 6, 1, "0.6"),
        ],
    )
    .await;

    for path in [org(&env), project(&env, p)] {
        let o = get(&env, &path, &env.owner.cookie).await;
        assert_eq!(o["at"], "2026-12-28T14:20:00Z");
        let today = &o["today"];
        assert_eq!(today["day"], "2026-12-28");
        assert_eq!(
            today["so_far"],
            json!({ "requests": 46, "errors": 5, "tokens": 460, "cost": "4.6" })
        );
        let quarters = today["quarters"].as_array().unwrap();
        assert_eq!(quarters.len(), 58, "to the quarter that runs");
        assert_eq!(quarters[36]["requests"], 40);
        assert_eq!(quarters[57]["requests"], 6);
        assert_eq!(
            quarters[0],
            json!({ "requests": 0, "errors": 0, "tokens": 0, "cost": "0" })
        );

        // The organization's project and the project's model have the same day.
        let (rows, name) = if path.contains("/projects/") {
            assert_eq!(today["projects"], json!([]));
            assert_eq!(today["models_total"], 1);
            (&today["models"], json!("anthropic/claude-haiku-4-5"))
        } else {
            assert_eq!(today["models"], json!([]));
            assert_eq!(today["projects_total"], 1);
            (&today["projects"], json!(p))
        };
        let row = &rows[0];
        assert_eq!(row.get("key").or(row.get("project_id")), Some(&name));
        assert_eq!(row["so_far"], today["so_far"]);
        let hours = &row["hours"];
        for (figure, nine, two) in [
            ("requests", json!(40), json!(6)),
            ("errors", json!(4), json!(1)),
            ("tokens", json!(400), json!(60)),
            ("cost", json!("4"), json!("0.6")),
        ] {
            let of = hours[figure].as_array().unwrap();
            assert_eq!((of.len(), &of[9], &of[14]), (15, &nine, &two), "{figure}");
        }

        let usual = &today["usual"];
        assert_eq!(usual["basis"], "weekday");
        assert_eq!(
            usual["days"],
            json!(["2026-12-21", "2026-12-14", "2026-12-07", "2026-11-30"])
        );
        // 20, 30, 40 and 1010 requests by now: the one wild Monday doesn't move the middle.
        assert_eq!(
            usual["by_now"],
            json!({ "requests": 35, "errors": 3, "tokens": 350, "cost": "2.6" })
        );
        assert_eq!(
            usual["whole_day"],
            json!({ "requests": 105, "errors": 5, "tokens": 1050, "cost": "7.8" })
        );
        assert_eq!(usual["quarters"].as_array().unwrap().len(), 96);
        // 10, 20, 30 and 1000 at nine.
        assert_eq!(
            usual["quarters"][36],
            json!({ "requests": 25, "errors": 2, "tokens": 250, "cost": "2.5" })
        );
        assert_eq!(usual["quarters"][80]["requests"], 50);
    }
}

#[tokio::test]
async fn a_young_project_is_compared_with_its_week_and_a_younger_one_with_nothing() {
    let env = env().await;
    let (org_id, cookie) = (&env.owner.org_id, &env.owner.cookie);
    let young = common::create_project(&env.app, org_id, cookie, "Young").await;
    let new = common::create_project(&env.app, org_id, cookie, "New").await;
    let quiet = common::create_project(&env.app, org_id, cookie, "Quiet").await;
    let used = |project, at, requests| Used {
        project,
        at,
        requests,
        errors: 0,
        cost: "0",
    };
    let nine = |days: i64| weeks_ago(0) - Duration::days(days) + Duration::hours(9);
    let old = env.project.as_str();
    let mut rows = vec![used(old, nine(60), 1), used(&quiet, nine(60), 1)];
    rows.extend((1..=4).map(|w| used(old, nine(7 * w), 10)));
    rows.extend((1..=9).map(|d| used(&young, nine(d), d)));
    rows.extend((1..=3).map(|d| used(&new, nine(d), 100)));
    rows.extend([
        used(old, nine(0), 5),
        used(&young, nine(0), 7),
        used(&new, nine(0), 9),
    ]);
    add(&env, &rows).await;

    let o = get(&env, &org(&env), cookie).await;
    let projects = o["today"]["projects"].as_array().unwrap();
    let row = |id: &str| projects.iter().find(|p| p["project_id"] == id);
    let order: Vec<&str> = projects
        .iter()
        .map(|p| p["project_id"].as_str().unwrap())
        .collect();
    assert_eq!(
        order,
        [new.as_str(), young.as_str(), old],
        "the busiest first"
    );
    assert_eq!(row(old).unwrap()["usual_by_now"]["requests"], 10);
    assert_eq!(row(&young).unwrap()["usual_by_now"]["requests"], 4);
    assert_eq!(row(&new).unwrap()["usual_by_now"], Value::Null);
    assert_eq!(row(&quiet), None, "neither used today nor usually");

    let basis = async |id: &str| {
        get(&env, &project(&env, id), cookie).await["today"]["usual"]["basis"].clone()
    };
    assert_eq!(basis(old).await, "weekday");
    assert_eq!(basis(&young).await, "week");
    let week = get(&env, &project(&env, &young), cookie).await["today"]["usual"].clone();
    assert_eq!(
        week["quarters"],
        Value::Null,
        "days that differ make no day"
    );
    assert_eq!(week["by_now"]["requests"], 4);
    assert_eq!(basis(&new).await, Value::Null);
}

#[tokio::test]
async fn days_before_quarter_hours_were_kept_make_no_usual_day() {
    let env = env().await;
    let p = env.project.as_str();
    for week in 1..=4 {
        let at = weeks_ago(week) + Duration::hours(9);
        add(
            &env,
            &[Used {
                project: p,
                at,
                requests: 10,
                errors: 0,
                cost: "0",
            }],
        )
        .await;
    }
    sqlx::query("UPDATE usage_quarter_hours_since SET since = $1")
        .bind(NOW - Duration::days(3))
        .execute(&env.app.state.pg)
        .await
        .unwrap();
    let o = get(&env, &org(&env), &env.owner.cookie).await;
    assert_eq!(o["today"]["usual"], Value::Null);
}

#[tokio::test]
async fn the_month_ends_where_the_last_seven_days_lead() {
    let env = env().await;
    let p = env.project.as_str();
    let midday = |day: i64| datetime!(2026-12-01 12:00 UTC) + Duration::days(day - 1);
    let used = |day, cost| Used {
        project: p,
        at: midday(day),
        requests: 1,
        errors: 0,
        cost,
    };
    let mut rows = vec![used(1, "50"), used(28, "3")];
    rows.extend((21..=27).map(|d| used(d, "2")));
    // November is another month.
    rows.push(Used {
        project: p,
        at: datetime!(2026-11-30 12:00 UTC),
        requests: 1,
        errors: 0,
        cost: "900",
    });
    add(&env, &rows).await;
    let limits = format!("/orgs/{}/projects/{p}/limits", env.owner.org_id);
    let limit = async |body: Value| {
        env.app
            .post(&limits, body, Some(&env.owner.cookie))
            .await
            .expect_status(StatusCode::CREATED)
            .body
    };
    let budget = |amount: &str, more: Value| {
        let mut b = json!({ "level": "project", "kind": "spend_budget", "period": "month", "amount": amount });
        b.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        b
    };
    limit(budget("20", json!({ "providers": ["openai"] }))).await;
    let whole = limit(budget("100", json!({ "hard": false }))).await;

    let month = get(&env, &project(&env, p), &env.owner.cookie).await["month"].clone();
    assert_eq!(month["cost"], "67");
    // 64 without today, the 3 of today, and 2 for each of the three days to come.
    assert_eq!(month["projected_cost"], "73");
    assert_eq!(month["requests"], 9);
    assert_eq!(month["projected_requests"], 12);
    let days = month["days"].as_array().unwrap();
    assert_eq!(days.len(), 28);
    assert_eq!(
        days[0],
        json!({ "day": "2026-12-01", "requests": 1, "cost": "50" })
    );
    assert_eq!(
        days[1],
        json!({ "day": "2026-12-02", "requests": 0, "cost": "0" })
    );
    assert_eq!(
        month["budget"],
        json!({
            "limit_id": whole["id"], "currency": "USD", "amount": "100", "used": "67", "hard": false,
            "resets_at": "2027-01-01T00:00:00Z",
        }),
        "the budget of one provider isn't the month's"
    );
}

#[tokio::test]
async fn each_part_needs_its_own_right_and_costs_never_shine_through() {
    let env = env().await;
    let p = env.project.as_str();
    let other =
        common::create_project(&env.app, &env.owner.org_id, &env.owner.cookie, "Other").await;
    for project in [p, other.as_str()] {
        add(
            &env,
            &[Used {
                project,
                at: weeks_ago(0) + Duration::hours(9),
                requests: 4,
                errors: 1,
                cost: "4",
            }],
        )
        .await;
    }
    let base = format!("/orgs/{}/projects/{p}", env.owner.org_id);
    env.app
        .post(
            &format!("{base}/limits"),
            json!({ "level": "project", "kind": "spend_budget", "period": "month", "amount": "100" }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let (cookie, reader) = common::join_first_project(
        &env.app,
        &env.owner,
        json!({ "email": "reader@example.com", "role": "member" }),
        "Reader",
    )
    .await;
    let may = async |org_added: Value, project_removed: Value| {
        for (path, grant) in [
            (
                format!("/orgs/{}/members/{reader}", env.owner.org_id),
                json!({ "role": "member", "rights_added": org_added }),
            ),
            (
                format!("{base}/members/{reader}"),
                json!({ "role": "viewer", "rights_removed": project_removed }),
            ),
        ] {
            let r = env
                .app
                .call(Method::PATCH, &path, Some(grant), Some(&env.owner.cookie))
                .await;
            assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        }
    };

    may(
        json!([]),
        json!(["usage.view", "costs.view", "limits.view"]),
    )
    .await;
    for path in [org(&env), project(&env, p)] {
        let o = get(&env, &path, &cookie).await;
        assert_eq!((&o["today"], &o["month"]), (&Value::Null, &Value::Null));
    }
    may(json!(["usage.org.view"]), json!(["costs.view"])).await;
    for (path, requests) in [(org(&env), 8), (project(&env, p), 4)] {
        let o = get(&env, &path, &cookie).await;
        assert_eq!(o["today"]["so_far"]["requests"], requests, "{path}");
        let month = &o["month"];
        assert_eq!(month["requests"], requests, "{path}");
        assert_eq!(
            (&month["cost"], &month["projected_cost"]),
            (&Value::Null, &Value::Null)
        );
        assert_eq!(month["budget"], Value::Null, "it would tell the cost");
        for part in ["today", "month"] {
            let text = o[part].to_string();
            assert!(
                !text.contains(r#""cost":""#) && !text.contains(r#""cost":["#),
                "{path}: {o}"
            );
        }
    }
    may(
        json!(["usage.org.view", "costs.org.view"]),
        json!(["limits.view"]),
    )
    .await;
    let o = get(&env, &project(&env, p), &cookie).await;
    assert_eq!(
        o["today"]["so_far"]["cost"], "4",
        "its own, not the other's"
    );
    assert_eq!(o["month"]["cost"], "4");
    assert_eq!(
        o["month"]["budget"],
        Value::Null,
        "without the right to limits"
    );
    let o = get(&env, &org(&env), &cookie).await;
    assert_eq!(o["month"]["cost"], "8");

    let r = env.app.get(&project(&env, &other), &cookie).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{:?}", r.body);
}

#[tokio::test]
async fn an_organization_without_usage_has_a_whole_answer() {
    let env = env().await;
    let o = get(&env, &org(&env), &env.owner.cookie).await;
    assert_eq!(o["today"]["so_far"]["requests"], 0);
    assert_eq!(o["today"]["usual"], Value::Null);
    assert_eq!(o["today"]["projects"], json!([]));
    assert_eq!(o["month"]["cost"], "0");
    assert_eq!(o["month"]["projected_cost"], Value::Null);
    assert_eq!(o["month"]["budget"], Value::Null);
    let unknown = format!(
        "/orgs/{}/projects/{}/overview",
        env.owner.org_id,
        kaeso_core::id::ProjectId::from_uuid(Uuid::now_v7())
    );
    let r = env.app.get(&unknown, &env.owner.cookie).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{:?}", r.body);
}

#[tokio::test]
async fn the_last_hours_answers_stand_beside_the_day_before() {
    let env = env().await;
    let other =
        common::create_project(&env.app, &env.owner.org_id, &env.owner.cookie, "Other").await;
    let today = async |path: String| {
        get(&env, &path, &env.owner.cookie).await["today"]["answer_time"].clone()
    };
    assert_eq!(
        today(org(&env)).await,
        Value::Null,
        "the log has no tables yet"
    );
    let ch = env.app.state.clickhouse.as_ref().unwrap();
    ch.migrate(&env.app.state.pg).await.unwrap();
    assert_eq!(today(org(&env)).await, Value::Null, "nothing was answered");

    let mut logs = Vec::new();
    for (project, minutes_ago, ms, status) in [
        (&env.project, 5, 100, 200),
        (&env.project, 30, 300, 200),
        (&env.project, 59, 800, 200),
        // A refusal is quick, and no answer.
        (&env.project, 10, 1, 401),
        (&env.project, 61, 1000, 200),
        (&env.project, 24 * 60, 3000, 200),
        (&env.project, 26 * 60, 90_000, 200),
        (&other, 5, 50_000, 200),
    ] {
        let at = NOW - Duration::minutes(minutes_ago);
        let (mut log, _) = crate::logs::row(uuid(&env.owner.org_id), uuid(project), at, 1);
        log.duration_ms = ms;
        log.status = status;
        logs.push(log);
    }
    kaeso_store::clickhouse::logs::insert_logs(ch, &logs)
        .await
        .unwrap();
    assert_eq!(
        today(project(&env, &env.project)).await,
        json!({ "requests": 3, "median_ms": 300, "p95_ms": 750, "usual_median_ms": 2000 })
    );
    assert_eq!(today(org(&env)).await["requests"], 4);
    assert_eq!(
        today(project(&env, &other)).await["usual_median_ms"],
        Value::Null
    );
}

#[tokio::test]
async fn a_young_month_is_projected_from_the_whole_days_there_are() {
    let env = env().await;
    let p = env.project.as_str();
    let on = |day: i64, cost| Used {
        project: p,
        at: weeks_ago(0) - Duration::days(day) + Duration::hours(9),
        requests: 10,
        errors: 0,
        cost,
    };
    let month = async || get(&env, &org(&env), &env.owner.cookie).await["month"].clone();
    add(&env, &[on(0, "100")]).await;
    let first_day = month().await;
    assert_eq!(first_day["cost"], "100");
    assert_eq!(first_day["projected_cost"], Value::Null, "no whole day yet");
    assert_eq!(first_day["projected_requests"], Value::Null);
    // It began three days ago, in the middle of that day: 6 and 8 are the whole ones.
    add(&env, &[on(3, "1"), on(2, "6"), on(1, "8")]).await;
    let month = month().await;
    // 15 until yesterday, 100 today, 7 for each of three days.
    assert_eq!(month["projected_cost"], "136");
    assert_eq!(month["projected_requests"], 70);
}

// An install in that zone that has kept quarter hours for a year.
pub(crate) async fn env_at(zone: &str, now: OffsetDateTime) -> Env {
    let env = env().await;
    env.app.clock.set(now);
    sqlx::query("UPDATE usage_quarter_hours_since SET since = $1")
        .bind(now - Duration::days(365))
        .execute(&env.app.state.pg)
        .await
        .unwrap();
    sqlx::query("UPDATE instance_settings SET timezone = $1")
        .bind(zone)
        .execute(&env.app.state.pg)
        .await
        .unwrap();
    env
}

pub(crate) fn ten(project: &str, at: OffsetDateTime) -> Used<'_> {
    Used {
        project,
        at,
        requests: 10,
        errors: 0,
        cost: "1",
    }
}

fn requests(quarters: &Value) -> Vec<i64> {
    let all = quarters.as_array().unwrap().iter();
    all.map(|q| q["requests"].as_i64().unwrap()).collect()
}

#[tokio::test]
async fn half_past_midnight_begins_the_installs_day_in_winter_and_in_summer() {
    for (now, start, day, starts_at) in [
        (
            datetime!(2026-01-14 23:30 UTC),
            datetime!(2026-01-14 23:00 UTC),
            "2026-01-15",
            "2026-01-14T23:00:00Z",
        ),
        (
            datetime!(2026-07-14 22:30 UTC),
            datetime!(2026-07-14 22:00 UTC),
            "2026-07-15",
            "2026-07-14T22:00:00Z",
        ),
    ] {
        let env = env_at("Europe/Berlin", now).await;
        let p = env.project.as_str();
        let quarter = Duration::minutes(15);
        add(
            &env,
            &[
                ten(p, start - quarter),
                ten(p, start),
                ten(p, start + quarter),
            ],
        )
        .await;
        let body = get(&env, &org(&env), &env.owner.cookie).await;
        assert_eq!(body["time_zone"], "Europe/Berlin");
        let today = &body["today"];
        assert_eq!(today["day"], day);
        assert_eq!(today["starts_at"], starts_at);
        assert_eq!(today["so_far"]["requests"], 20, "{now}");
        assert_eq!(requests(&today["quarters"]), [10, 10, 0], "{now}");
        assert_eq!(today["projects"][0]["hours"]["requests"], json!([20]));
    }
}

#[tokio::test]
async fn a_day_of_25_hours_has_them_all_and_a_usual_one_twice_what_comes_twice() {
    // 23:50 on the Sunday the clocks went back.
    let env = env_at("Europe/Berlin", datetime!(2026-10-25 22:50 UTC)).await;
    let p = env.project.as_str();
    let midnight = datetime!(2026-10-24 22:00 UTC);
    let mut used = vec![ten(p, datetime!(2026-08-01 9:00 UTC))];
    // Every hour of the day, and at 2:00 and 12:00 of the four Sundays before.
    used.extend((0..25).map(|h| ten(p, midnight + Duration::hours(h))));
    for week in 1..=4 {
        let midnight = midnight - Duration::weeks(week);
        used.push(ten(p, midnight + Duration::hours(2)));
        used.push(ten(p, midnight + Duration::hours(12)));
    }
    add(&env, &used).await;
    let body = get(&env, &org(&env), &env.owner.cookie).await;
    let today = &body["today"];
    assert_eq!(today["starts_at"], "2026-10-24T22:00:00Z");
    assert_eq!(today["ends_at"], "2026-10-25T23:00:00Z");
    assert_eq!(today["so_far"]["requests"], 250);
    assert_eq!(today["quarters"].as_array().unwrap().len(), 100);
    assert_eq!(
        today["projects"][0]["hours"]["requests"],
        json!(vec![10; 25])
    );
    let usual = &today["usual"];
    assert_eq!(usual["basis"], "weekday");
    let quarters = requests(&usual["quarters"]);
    let used: Vec<usize> = (0..quarters.len()).filter(|i| quarters[*i] == 10).collect();
    // 2:00 in summer time, 2:00 in winter time, and noon an hour further on.
    assert_eq!(used, [8, 12, 52]);
    assert_eq!(usual["whole_day"]["requests"], 20);
    assert_eq!(usual["by_now"]["requests"], 20);
}

#[tokio::test]
async fn a_day_of_23_hours_stands_beside_whole_ones_by_what_the_clocks_show() {
    // Ten past three, ten minutes after the clocks went forward from two.
    let env = env_at("Europe/Berlin", datetime!(2026-03-29 1:10 UTC)).await;
    let p = env.project.as_str();
    let mut used = vec![ten(p, datetime!(2026-01-05 9:00 UTC))];
    for week in 1..=4 {
        let midnight = datetime!(2026-03-28 23:00 UTC) - Duration::weeks(week);
        used.push(ten(p, midnight + Duration::hours(2)));
        used.push(ten(p, midnight + Duration::hours(4)));
    }
    add(&env, &used).await;
    let body = get(&env, &org(&env), &env.owner.cookie).await;
    let today = &body["today"];
    assert_eq!(today["ends_at"], "2026-03-29T22:00:00Z");
    assert_eq!(today["quarters"].as_array().unwrap().len(), 9);
    let usual = &today["usual"];
    let quarters = requests(&usual["quarters"]);
    assert_eq!(quarters.len(), 92);
    assert_eq!(quarters[12], 10, "four o'clock is three hours in");
    assert_eq!(
        usual["by_now"]["requests"], 10,
        "what usually comes at two is over"
    );
    assert_eq!(usual["whole_day"]["requests"], 20);
}

#[tokio::test]
async fn a_zone_off_the_hour_has_days_of_its_own() {
    // 0:20 in Kathmandu.
    let env = env_at("Asia/Kathmandu", datetime!(2026-07-14 18:35 UTC)).await;
    let p = env.project.as_str();
    add(
        &env,
        &[
            ten(p, datetime!(2026-07-14 18:00 UTC)),
            ten(p, datetime!(2026-07-14 18:15 UTC)),
            ten(p, datetime!(2026-07-14 18:30 UTC)),
        ],
    )
    .await;
    let body = get(&env, &org(&env), &env.owner.cookie).await;
    assert_eq!(body["today"]["day"], "2026-07-15");
    assert_eq!(body["today"]["so_far"]["requests"], 20);
}
