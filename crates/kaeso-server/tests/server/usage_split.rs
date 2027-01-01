#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;
use crate::overview::{NOW, Used, add, env, get, row};

use axum::http::{Method, StatusCode};
use common::uuid;
use common::v1::Env;
use kaeso_core::clock::Clock;
use kaeso_store::pg::usage::{ToolUsageRow, add_tool_usage};
use serde_json::{Value, json};
use time::macros::datetime;
use time::{Date, Duration, OffsetDateTime, Time};
use uuid::Uuid;

fn org(env: &Env, query: &str) -> String {
    format!("/orgs/{}/usage/split?{query}", env.owner.org_id)
}

async fn split(env: &Env, query: &str) -> Value {
    get(env, &org(env, query), &env.owner.cookie).await
}

async fn refusal(env: &Env, query: &str) -> String {
    let r = env.app.get(&org(env, query), &env.owner.cookie).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{query}: {:?}", r.body);
    r.body["error"]["message"].as_str().unwrap().to_owned()
}

fn on(day: &str) -> OffsetDateTime {
    let format = time::macros::format_description!("[year]-[month]-[day]");
    let day = Date::parse(day, &format).unwrap();
    day.with_time(Time::from_hms(9, 0, 0).unwrap()).assume_utc()
}

fn used<'a>(project: &'a str, at: OffsetDateTime, requests: i64, cost: &'a str) -> Used<'a> {
    Used {
        project,
        at,
        requests,
        errors: 1,
        cost,
    }
}

async fn projects(env: &Env, n: usize) -> Vec<String> {
    let mut ids = vec![env.project.clone()];
    for i in 1..n {
        let name = format!("Project {i}");
        ids.push(
            common::create_project(&env.app, &env.owner.org_id, &env.owner.cookie, &name).await,
        );
    }
    ids
}

fn requests(group: &Value, steps: &str) -> Vec<i64> {
    let list = group[steps]["requests"].as_array().unwrap();
    list.iter().map(|n| n.as_i64().unwrap()).collect()
}

#[tokio::test]
async fn each_group_has_its_days_the_days_before_and_its_change() {
    let env = env().await;
    let ids = projects(&env, 4).await;
    let [a, b, c, d] = [0, 1, 2, 3].map(|i| ids[i].as_str());
    add(
        &env,
        &[
            used(a, on("2026-01-05"), 1, "0"),
            // The same three weekdays a week earlier, and a day between the two that counts for none.
            used(a, on("2026-12-20"), 1000, "100"),
            used(a, on("2026-12-16"), 10, "1"),
            used(b, on("2026-12-17"), 40, "8"),
            used(c, on("2026-12-18"), 3, "0.5"),
            // The period.
            used(a, on("2026-12-23"), 30, "3"),
            used(a, on("2026-12-25"), 5, "0.5"),
            used(b, on("2026-12-24"), 20, "2"),
            used(c, on("2026-12-24"), 2, "0.25"),
            used(d, on("2026-12-25"), 1, "0.25"),
            used(a, on("2026-12-26"), 500, "50"),
        ],
    )
    .await;
    let calls = |project: &str, day: &str, calls| ToolUsageRow {
        day: on(day).date(),
        org_id: uuid(&env.owner.org_id),
        project_id: uuid(project),
        server_id: Uuid::now_v7(),
        calls,
        errors: 0,
    };
    let rows = [
        calls(b, "2026-12-24", 6),
        calls(d, "2026-12-18", 8),
        calls(d, "2026-12-20", 100),
    ];
    add_tool_usage(&env.app.state.pg, env.app.clock.now(), &rows)
        .await
        .unwrap();

    let s = split(&env, "by=project&from=2026-12-23&to=2026-12-25&top=2").await;
    assert_eq!(s["step"], "day");
    assert_eq!(
        s["steps"],
        json!(["2026-12-23", "2026-12-24", "2026-12-25"])
    );
    assert_eq!(
        s["steps_before"],
        json!(["2026-12-16", "2026-12-17", "2026-12-18"])
    );
    assert_eq!(
        (&s["before_from"], &s["before_to"]),
        (&json!("2026-12-16"), &json!("2026-12-18"))
    );
    assert_eq!(s["before_counted"], "whole");
    assert_eq!(s["compared_until"], "2026-12-26T00:00:00Z");
    assert_eq!(s["groups_total"], 4);

    // What b used before counts too when the largest are chosen; the period alone orders them.
    let groups = s["groups"].as_array().unwrap();
    let keys: Vec<&Value> = groups.iter().map(|g| &g["key"]).collect();
    assert_eq!(keys, [a, b]);
    assert_eq!(requests(&groups[0], "steps"), [30, 0, 5]);
    assert_eq!(requests(&groups[0], "steps_before"), [10, 0, 0]);
    assert_eq!(groups[0]["steps"]["cost"], json!(["3", "0", "0.5"]));
    assert_eq!(groups[0]["change"]["requests"], 25);
    assert_eq!(groups[1]["change"]["requests"], -20);
    assert_eq!(groups[1]["change"]["cost"], "-6");
    assert_eq!(groups[1]["steps"]["tool_calls"], json!([0, 6, 0]));

    let other = &s["other"];
    assert_eq!(other["key"], Value::Null);
    assert_eq!(requests(other, "steps"), [0, 2, 1]);
    assert_eq!(requests(other, "steps_before"), [0, 0, 3]);
    assert_eq!(other["change"]["tool_calls"], -8);
    for figure in ["requests", "errors", "input_tokens", "tool_calls"] {
        for of in ["sum", "compared", "before", "change"] {
            let sum: i64 = groups
                .iter()
                .chain([other])
                .map(|g| g[of][figure].as_i64().unwrap())
                .sum();
            assert_eq!(s["total"][of][figure], sum, "{of} {figure}");
        }
    }
    assert_eq!(s["total"]["change"]["cost"], "-3.5");

    let few = split(&env, "by=project&from=2026-12-23&to=2026-12-25").await;
    assert_eq!(few["groups"].as_array().unwrap().len(), 4);
    assert_eq!(few["other"], Value::Null, "every group is listed");
}

#[tokio::test]
async fn today_shows_but_no_change_counts_it() {
    let env = env().await;
    let p = env.project.as_str();
    add(
        &env,
        &[
            used(p, on("2026-01-05"), 1, "0"),
            used(p, on("2026-12-20"), 7, "0"),
            used(p, on("2026-12-21"), 100, "0"),
            used(p, on("2026-12-27"), 9, "0"),
            used(p, on("2026-12-28"), 4, "0"),
        ],
    )
    .await;
    let s = split(&env, "by=model&from=2026-12-27").await;
    let total = &s["total"];
    assert_eq!(s["compared_until"], "2026-12-28T00:00:00Z");
    assert_eq!(total["sum"]["requests"], 13);
    assert_eq!(total["compared"]["requests"], 9);
    assert_eq!(
        total["before"]["requests"], 7,
        "the 21st stands beside today"
    );
    assert_eq!(total["change"]["requests"], 2);
    assert_eq!(requests(total, "steps_before"), [7, 100]);
    assert_eq!(s["groups"][0]["key"], "anthropic/claude-haiku-4-5");
    assert_eq!(s["groups"][0]["name"], "Claude Haiku 4.5 (latest)");

    let only_today = split(&env, "by=model&from=2026-12-28").await;
    assert_eq!(only_today["compared_until"], Value::Null);
    assert_eq!(only_today["total"]["change"], Value::Null);
    assert_eq!(only_today["total"]["sum"]["requests"], 4);
}

#[tokio::test]
async fn a_year_so_far_stands_beside_the_same_days_of_the_year_before() {
    let env = env().await;
    let p = env.project.as_str();
    add(
        &env,
        &[
            used(p, on("2024-03-01"), 1, "0"),
            used(p, on("2025-01-01"), 10, "0"),
            used(p, on("2025-12-27"), 20, "0"),
            used(p, on("2025-12-28"), 40, "0"),
            used(p, on("2025-12-29"), 80, "0"),
            used(p, on("2026-01-01"), 5, "0"),
            used(p, on("2026-12-27"), 6, "0"),
            used(p, on("2026-12-28"), 7, "0"),
        ],
    )
    .await;
    let s = split(&env, "by=project&step=month&from=2026-01-01").await;
    assert_eq!(
        (&s["before_from"], &s["before_to"]),
        (&json!("2025-01-01"), &json!("2025-12-28"))
    );
    let steps = s["steps"].as_array().unwrap();
    assert_eq!(
        (steps.len(), &steps[0], &steps[11]),
        (12, &json!("2026-01-01"), &json!("2026-12-01"))
    );
    assert_eq!(s["steps_before"][11], "2025-12-01");
    assert_eq!(
        (&s["first_partial"], &s["last_partial"]),
        (&json!(false), &json!(true))
    );
    let total = &s["total"];
    assert_eq!(
        (requests(total, "steps")[0], requests(total, "steps")[11]),
        (5, 13)
    );
    assert_eq!(
        requests(total, "steps_before")[11],
        60,
        "without the 29th, which is to come"
    );
    assert_eq!(
        (&total["compared"]["requests"], &total["before"]["requests"]),
        (&json!(11), &json!(30))
    );

    // Twelve months that begin within one are thirteen steps, and still twelve months back.
    let s = split(&env, "by=project&step=month&from=2025-12-29&to=2026-12-28").await;
    assert_eq!(s["steps"].as_array().unwrap().len(), 13);
    assert_eq!(
        (&s["before_from"], &s["before_to"]),
        (&json!("2024-12-29"), &json!("2025-12-28"))
    );
    assert_eq!(s["first_partial"], true);
    assert_eq!(requests(&s["total"], "steps")[0], 80);
}

#[tokio::test]
async fn weeks_begin_on_monday_and_say_when_they_are_cut() {
    let env = env().await;
    let p = env.project.as_str();
    add(
        &env,
        &[
            used(p, on("2025-06-01"), 1, "0"),
            used(p, on("2026-12-06"), 3, "0"),
            used(p, on("2026-12-09"), 10, "0"),
            used(p, on("2026-12-13"), 20, "0"),
            used(p, on("2026-12-14"), 40, "0"),
        ],
    )
    .await;
    // Wednesday to the Monday after next: two weeks cut at both ends, two weeks back.
    let s = split(&env, "by=project&step=week&from=2026-12-09&to=2026-12-14").await;
    assert_eq!(s["steps"], json!(["2026-12-07", "2026-12-14"]));
    assert_eq!(s["steps_before"], json!(["2026-11-30", "2026-12-07"]));
    assert_eq!(
        (&s["before_from"], &s["before_to"]),
        (&json!("2026-12-02"), &json!("2026-12-07"))
    );
    assert_eq!(
        (&s["first_partial"], &s["last_partial"]),
        (&json!(true), &json!(true))
    );
    assert_eq!(requests(&s["total"], "steps"), [30, 40]);
    assert_eq!(
        requests(&s["total"], "steps_before"),
        [3, 0],
        "the 9th belongs to the period"
    );

    let whole = split(&env, "by=project&step=week&from=2026-12-07&to=2026-12-13").await;
    assert_eq!(
        (&whole["first_partial"], &whole["last_partial"]),
        (&json!(false), &json!(false))
    );
}

#[tokio::test]
async fn hours_go_up_to_the_one_that_runs() {
    let env = env().await;
    let p = env.project.as_str();
    let today = |hour| datetime!(2026-12-28 00:15 UTC) + Duration::hours(hour);
    let week = Duration::weeks(1);
    add(
        &env,
        &[
            used(p, today(9) - Duration::weeks(3), 1, "0"),
            used(p, today(9), 5, "2"),
            used(p, today(9) + Duration::minutes(30), 6, "1"),
            used(p, today(14), 8, "0"),
            used(p, today(9) - week, 2, "0"),
            used(p, today(14) - week, 100, "0"),
            used(p, today(20) - week, 1000, "0"),
        ],
    )
    .await;
    let s = split(&env, "by=model&step=hour&from=2026-12-28").await;
    let steps = s["steps"].as_array().unwrap();
    assert_eq!(
        (steps.len(), &steps[14]),
        (15, &json!("2026-12-28T14:00:00Z"))
    );
    assert_eq!(s["steps_before"][14], "2026-12-21T14:00:00Z");
    assert_eq!(s["compared_until"], "2026-12-28T14:00:00Z");
    let total = &s["total"];
    let hours = requests(total, "steps");
    assert_eq!((hours[9], hours[14], hours.len()), (11, 8, 15));
    assert_eq!(total["steps"]["cost"][9], "3");
    assert_eq!(
        (&total["compared"]["requests"], &total["before"]["requests"]),
        (&json!(11), &json!(2))
    );
    assert_eq!(total["sum"]["tool_calls"], Value::Null);

    assert_eq!(
        refusal(&env, "by=model&step=hour&from=2026-12-21").await,
        "By hour, a split covers at most 7 days; use `day`."
    );
    split(&env, "by=model&step=hour&from=2026-12-22").await;
    assert_eq!(
        refusal(&env, "by=model&step=hour&from=2026-09-24&to=2026-09-24").await,
        "Hours are kept for 95 days; use `day`."
    );
    split(&env, "by=model&step=hour&from=2026-09-25&to=2026-09-25").await;
    for by in ["billed_to", "route"] {
        assert_eq!(
            refusal(&env, &format!("by={by}&step=hour")).await,
            "By hour, a split covers at most 7 days; use `day`."
        );
        assert_eq!(
            refusal(&env, &format!("by={by}&step=hour&from=2026-12-28")).await,
            "Hours don't tell `route` and `billed_to` apart; use `day`."
        );
    }
}

#[tokio::test]
async fn what_was_never_counted_is_no_growth() {
    let env = env().await;
    let p = env.project.as_str();
    let s = split(&env, "by=project").await;
    assert_eq!(
        (&s["counted_since"], &s["before_counted"]),
        (&Value::Null, &json!("none"))
    );
    assert_eq!(s["groups"], json!([]));

    add(
        &env,
        &[
            used(p, on("2026-12-20"), 5, "0"),
            used(p, on("2026-12-26"), 9, "0"),
        ],
    )
    .await;
    for (from, counted, before) in [
        ("2026-12-19", "none", Value::Null),
        ("2026-12-20", "none", Value::Null),
        ("2026-12-21", "part", json!(5)),
        ("2026-12-27", "whole", json!(5)),
    ] {
        let s = split(&env, &format!("by=project&from={from}&to=2026-12-27")).await;
        assert_eq!(s["counted_since"], "2026-12-20T00:00:00Z");
        assert_eq!(s["before_counted"], counted, "{from}");
        for group in [&s["total"], &s["groups"][0]] {
            assert_eq!(group["before"]["requests"], before, "{from}");
            assert_eq!(group["change"].is_null(), counted == "none", "{from}");
            assert_eq!(group["steps_before"].is_null(), counted == "none", "{from}");
        }
    }
    // Counting began between the two stretches: the 15th to the 17th came before the first request.
    let s = split(&env, "by=project&from=2026-12-22&to=2026-12-24").await;
    assert_eq!(s["before_to"], "2026-12-17");
    assert_eq!(s["before_counted"], "none");
    assert_eq!(s["total"]["change"], Value::Null);
    // Hours only since Kaeso keeps them, however old the first request is.
    sqlx::query("UPDATE usage_quarter_hours_since SET since = $1")
        .bind(datetime!(2026-12-27 18:00 UTC))
        .execute(&env.app.state.pg)
        .await
        .unwrap();
    let s = split(&env, "by=project&step=hour&from=2026-12-28").await;
    assert_eq!(s["counted_since"], "2026-12-27T18:00:00Z");
    assert_eq!(
        s["before_counted"], "none",
        "the hours a week earlier are older"
    );
    sqlx::query("UPDATE usage_quarter_hours_since SET since = $1")
        .bind(datetime!(2026-12-21 05:00 UTC))
        .execute(&env.app.state.pg)
        .await
        .unwrap();
    let s = split(&env, "by=project&step=hour&from=2026-12-28").await;
    assert_eq!(s["before_counted"], "part");
}

#[tokio::test]
async fn a_long_period_lists_fewer_groups_and_the_rest_is_other() {
    let env = env().await;
    let ids = projects(&env, 30).await;
    let rows: Vec<Used> = ids
        .iter()
        .zip(1..)
        .flat_map(|(p, n)| ["2024-06-01", "2026-12-01"].map(|d| used(p, on(d), 10 * n, "0")))
        .collect();
    add(&env, &rows).await;
    let sizes = async |query: &str| {
        let s = split(&env, query).await;
        let groups = s["groups"].as_array().unwrap().clone();
        let listed: i64 = groups
            .iter()
            .chain([&s["other"]])
            .filter_map(|g| g["sum"]["requests"].as_i64())
            .sum();
        assert_eq!(s["total"]["sum"]["requests"], listed);
        assert_eq!(s["groups_total"], 30);
        (s["steps"].as_array().unwrap().len(), groups.len())
    };
    // 12,000 cells with parts: 5 groups of 401 days. 50,000 without: all 30, and 25 of 1931 weeks.
    assert_eq!(sizes("by=project&top=500&from=2025-11-23").await, (401, 30));
    let with_parts = "by=project&then=model&then_top=12&top=20&from=2025-11-23";
    assert_eq!(sizes(with_parts).await, (401, 5));
    assert_eq!(
        sizes("by=project&top=500&step=month&from=2016-01-01").await,
        (132, 30)
    );
    assert_eq!(
        sizes("by=project&top=500&step=week&from=1990-01-01").await,
        (1931, 25)
    );
    assert_eq!(
        refusal(&env, "by=project&from=2025-11-22").await,
        "By day, `from` and `to` are at most 400 days apart; use `week` or `month`."
    );
    assert_eq!(
        refusal(&env, "by=project&step=week&from=1980-01-01").await,
        "By week, a split covers at most 2000 weeks; use `month`."
    );
    assert_eq!(
        refusal(&env, "by=project&step=month&from=1800-01-01").await,
        "`from` is too long ago for a split."
    );
}

#[tokio::test]
async fn a_split_adds_up_to_what_usage_says_and_refuses_what_it_cannot_split() {
    let env = env().await;
    let ids = projects(&env, 3).await;
    let rows: Vec<Used> = (0..60)
        .map(|i| {
            let at = NOW - Duration::days(i * 7 % 41) - Duration::minutes(i * 15);
            used(&ids[(i % 3) as usize], at, 1 + i % 5, "0.125")
        })
        .collect();
    add(&env, &rows).await;
    for query in [
        "",
        "&provider=anthropic",
        "&provider=openai",
        &format!("&project={}", ids[1]),
    ] {
        let period = format!("from=2026-12-01&to=2026-12-20{query}");
        let split = split(&env, &format!("by=project&top=1&{period}")).await;
        let path = format!("/orgs/{}/usage?group_by=day&{period}", env.owner.org_id);
        let usage = get(&env, &path, &env.owner.cookie).await;
        let mut days = vec![0; 20];
        for row in usage["data"].as_array().unwrap() {
            let day: usize = row["key"].as_str().unwrap()[8..].parse().unwrap();
            days[day - 1] = row["requests"].as_i64().unwrap();
        }
        assert_eq!(requests(&split["total"], "steps"), days, "{query}");
    }
    let field = "Use `project`, `billed_to` or what a project's usage groups by, such as `day`.";
    for (query, message) in [
        ("", field),
        ("by=size", field),
        (
            "by=week",
            "`by` splits by something other than time, such as `model`; `step` sets the time.",
        ),
        ("by=model&then=size", field),
        (
            "by=client&from=2026-09-29",
            "From the request log, a split covers at most 90 days.",
        ),
        (
            "by=model&then=error_kind&step=week&from=2026-09-29",
            "From the request log, a split covers at most 90 days.",
        ),
        (
            "by=model&then=model",
            "`then` splits by something other than `by` and time.",
        ),
        (
            "by=model&then=month",
            "`then` splits by something other than `by` and time.",
        ),
        (
            "by=model&then=key&then_top=501",
            "`then_top` is out of range.",
        ),
        ("by=model&top=0", "`top` is out of range."),
        ("by=model&top=501", "`top` is out of range."),
        (
            "by=model&top_by=name",
            "Use `requests`, `tokens`, `errors` or `cost`.",
        ),
        (
            "by=model&step=year",
            "Use `hour`, `day`, `week` or `month`.",
        ),
        (
            "by=model&from=2026-12-02&to=2026-12-01",
            "`from` must be on or before `to`.",
        ),
    ] {
        assert_eq!(refusal(&env, query).await, message, "{query}");
    }
}

#[tokio::test]
async fn a_group_that_is_asked_for_is_listed_however_small_it_is() {
    let env = env().await;
    let ids = projects(&env, 6).await;
    let rows: Vec<Used> = ids
        .iter()
        .zip(1..)
        .map(|(p, n)| used(p, on("2026-12-24"), 10 * n, "0"))
        .collect();
    add(&env, &rows).await;
    let listed = async |also: &str| {
        let query = format!("by=project&top=3&from=2026-12-24&to=2026-12-24{also}");
        let s = split(&env, &query).await;
        assert_eq!(s["groups_total"], 6);
        let groups = s["groups"].as_array().unwrap();
        let keys: Vec<String> = groups
            .iter()
            .map(|g| g["key"].as_str().unwrap().to_owned())
            .collect();
        (keys, s["other"]["sum"]["requests"].as_i64().unwrap())
    };
    let of = |places: [usize; 3]| places.map(|i| ids[i].clone()).to_vec();
    assert_eq!(listed("").await, (of([5, 4, 3]), 60));
    let smallest = format!("&also={}", ids[0]);
    assert_eq!(listed(&smallest).await, (of([5, 4, 0]), 90));
    let largest = format!("&also={}", ids[5]);
    assert_eq!(listed(&largest).await, (of([5, 4, 3]), 60));
    assert_eq!(listed("&also=nobody").await, (of([5, 4, 3]), 60));
}

#[tokio::test]
async fn costs_stay_hidden_without_their_right() {
    let env = env().await;
    let p = env.project.as_str();
    add(
        &env,
        &[
            used(p, on("2026-12-20"), 5, "3.75"),
            used(p, on("2026-10-30"), 5, "3.75"),
        ],
    )
    .await;
    let invite = json!({ "email": "reader@example.com", "role": "member" });
    let (cookie, reader) = common::join_first_project(&env.app, &env.owner, invite, "Reader").await;
    let path = format!(
        "/orgs/{}/projects/{p}/usage/split?by=model",
        env.owner.org_id
    );
    let member = format!("/orgs/{}/projects/{p}/members/{reader}", env.owner.org_id);
    let grant = json!({ "role": "viewer", "rights_removed": ["costs.view"] });
    let r = env
        .app
        .call(Method::PATCH, &member, Some(grant), Some(&env.owner.cookie))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);

    let s = get(&env, &path, &cookie).await;
    assert_eq!(s["total"]["sum"]["requests"], 5);
    for part in ["sum", "steps"] {
        assert_eq!(s["total"][part]["cost"], Value::Null);
    }
    assert_eq!(s["total"]["cost_usd"], Value::Null);
    assert!(!s.to_string().contains("3.75"), "{s}");
    let r = env.app.get(&format!("{path}&top_by=cost"), &cookie).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(
        r.body["error"]["message"],
        "`top_by=cost` needs the right to see costs."
    );
    let s = get(&env, &format!("{path}&top_by=cost"), &env.owner.cookie).await;
    assert_eq!(s["total"]["sum"]["cost"], "3.75");
}

#[tokio::test]
async fn each_group_holds_its_parts_and_they_add_up_to_it() {
    let env = env().await;
    let ids = projects(&env, 3).await;
    let models = [
        "claude-haiku-4-5",
        "claude-sonnet-5",
        "claude-opus-5",
        "gpt-4o",
    ];
    let mut rows = vec![row(&env, &used(&ids[0], on("2026-01-05"), 1, "0"))];
    for (i, day) in ["2026-12-16", "2026-12-18", "2026-12-23", "2026-12-25"]
        .iter()
        .enumerate()
    {
        for (p, project) in ids.iter().enumerate() {
            for (m, model) in models.iter().enumerate().skip(p) {
                let n = i64::try_from((i + 1) * (p + 2) * (m + 1)).unwrap();
                rows.push(kaeso_store::pg::limits::UsageRow {
                    model_id: (*model).into(),
                    provider: if m == 3 { "openai" } else { "anthropic" }.into(),
                    ..row(&env, &used(project, on(day), n, "0.5"))
                });
            }
        }
    }
    kaeso_store::pg::limits::add_usage(&env.app.state.pg, &rows)
        .await
        .unwrap();
    let period = "from=2026-12-23&to=2026-12-25";
    let s = split(
        &env,
        &format!("by=project&then=model&then_top=2&top=2&{period}"),
    )
    .await;
    let groups = s["groups"].as_array().unwrap();
    assert_eq!(groups.len(), 2);
    for (group, (id, parts)) in groups.iter().zip([(&ids[2], 2), (&ids[1], 3)]) {
        assert_eq!(group["key"], id.as_str());
        assert_eq!(group["groups_total"], parts);
        let listed = group["groups"].as_array().unwrap();
        let keys: Vec<&Value> = listed.iter().map(|g| &g["key"]).collect();
        assert_eq!(keys, ["openai/gpt-4o", "anthropic/claude-opus-5"]);
        assert_eq!(listed[0]["name"], "GPT-4o");
        assert_eq!(group["other"].is_null(), parts == 2);
        assert_eq!(listed[0]["sum"]["tool_calls"], Value::Null);
        let all = || {
            listed
                .iter()
                .chain([&group["other"]])
                .filter(|g| !g.is_null())
        };
        for of in ["sum", "compared", "before", "change"] {
            let sum: i64 = all().map(|g| g[of]["requests"].as_i64().unwrap()).sum();
            assert_eq!(group[of]["requests"], sum, "{of}");
        }
        for of in ["steps", "steps_before"] {
            let mut sum = vec![0; 3];
            for part in all() {
                for (a, b) in sum.iter_mut().zip(requests(part, of)) {
                    *a += b;
                }
            }
            assert_eq!(requests(group, of), sum, "{of}");
        }
    }
    let plain = split(&env, &format!("by=project&top=2&{period}")).await;
    for of in ["total", "other"] {
        assert_eq!(
            s[of], plain[of],
            "a second grouping changes no figure of the first"
        );
    }
    for (with, without) in groups.iter().zip(plain["groups"].as_array().unwrap()) {
        assert_eq!(with["steps"], without["steps"]);
        assert_eq!(
            (&without["groups"], &without["groups_total"]),
            (&Value::Null, &Value::Null)
        );
    }
}

#[tokio::test]
async fn whole_months_stand_beside_whole_months() {
    let env = env().await;
    let p = env.project.as_str();
    add(
        &env,
        &[
            used(p, on("2025-01-05"), 1, "0"),
            used(p, on("2025-09-01"), 10, "0"),
            used(p, on("2026-01-31"), 20, "0"),
            used(p, on("2026-06-30"), 40, "0"),
        ],
    )
    .await;
    let s = split(&env, "by=project&step=month&from=2026-02-01&to=2026-06-30").await;
    assert_eq!(
        (&s["before_from"], &s["before_to"]),
        (&json!("2025-09-01"), &json!("2026-01-31"))
    );
    assert_eq!(requests(&s["total"], "steps_before"), [10, 0, 0, 0, 20]);
    assert_eq!(s["total"]["before"]["requests"], 30);
    // A period that begins within a month keeps its days, and the two never overlap.
    let s = split(&env, "by=project&step=month&from=2026-01-29&to=2026-02-28").await;
    assert_eq!(
        (&s["before_from"], &s["before_to"]),
        (&json!("2025-12-29"), &json!("2026-01-28"))
    );
}

#[tokio::test]
async fn tool_calls_of_the_day_after_a_period_count_for_none_of_it() {
    let env = env().await;
    let ids = projects(&env, 2).await;
    let [a, b] = [ids[0].as_str(), ids[1].as_str()];
    let calls = |project: &str, day: &str, calls| ToolUsageRow {
        day: on(day).date(),
        org_id: uuid(&env.owner.org_id),
        project_id: uuid(project),
        server_id: Uuid::now_v7(),
        calls,
        errors: 0,
    };
    add(
        &env,
        &[
            // Something from before all of it, so there is a time to compare with.
            used(a, on("2025-01-05"), 1, "0"),
            used(a, on("2026-11-12"), 9, "0"),
            used(b, on("2026-11-12"), 1, "0"),
        ],
    )
    .await;
    for (ask, last, after) in [
        (
            "step=day&from=2026-11-10&to=2026-11-12",
            "2026-11-12",
            "2026-11-13",
        ),
        (
            "step=week&from=2026-11-09&to=2026-11-15",
            "2026-11-15",
            "2026-11-16",
        ),
        (
            "step=month&from=2026-11-01&to=2026-11-30",
            "2026-11-30",
            "2026-12-01",
        ),
    ] {
        sqlx::query("DELETE FROM tool_usage_daily")
            .execute(&env.app.state.pg)
            .await
            .unwrap();
        let ask = format!("by=project&top=1&{ask}");
        let before = split(&env, &ask).await;
        let day_of = |key: &str| on(before[key].as_str().unwrap()).date();
        let earlier = (day_of("before_from") - Duration::DAY).to_string();
        let last_before = day_of("before_to").to_string();
        let rows = [
            calls(a, last, 3),
            calls(b, last, 4),
            calls(a, after, 100),
            calls(b, after, 1000),
            calls(a, &last_before, 5),
            calls(b, &last_before, 6),
            calls(a, &earlier, 10_000),
        ];
        add_tool_usage(&env.app.state.pg, env.app.clock.now(), &rows)
            .await
            .unwrap();
        let s = split(&env, &ask).await;
        let group = &s["groups"][0];
        assert_eq!(group["key"], a);
        for (part, now, was) in [(&s["total"], 7, 11), (group, 3, 5), (&s["other"], 4, 6)] {
            assert_eq!(part["sum"]["tool_calls"], now, "{ask}");
            assert_eq!(part["before"]["tool_calls"], was, "{ask}");
        }
    }
}

#[tokio::test]
async fn a_project_that_only_called_tools_has_a_row_where_there_is_room() {
    let env = env().await;
    let ids = projects(&env, 3).await;
    add(&env, &[used(&ids[0], on("2026-12-24"), 5, "0")]).await;
    let calls: Vec<ToolUsageRow> = [(&ids[1], 6), (&ids[2], 8)]
        .into_iter()
        .map(|(project, calls)| ToolUsageRow {
            day: on("2026-12-24").date(),
            org_id: uuid(&env.owner.org_id),
            project_id: uuid(project),
            server_id: Uuid::now_v7(),
            calls,
            errors: 0,
        })
        .collect();
    add_tool_usage(&env.app.state.pg, env.app.clock.now(), &calls)
        .await
        .unwrap();
    for (top, listed, other) in [(7, 3, Value::Null), (1, 1, json!(14))] {
        let s = split(
            &env,
            &format!("by=project&top={top}&from=2026-12-24&to=2026-12-24"),
        )
        .await;
        assert_eq!(s["groups"].as_array().unwrap().len(), listed);
        assert_eq!(s["groups_total"], 3);
        assert_eq!(s["total"]["sum"]["tool_calls"], 14);
        assert_eq!(s["other"]["sum"]["tool_calls"], other);
    }
    // A last day that is to come is today, also without a first one.
    let s = split(&env, "by=project&to=2027-01-31").await;
    assert_eq!(
        (&s["from"], &s["to"]),
        (&json!("2026-11-29"), &json!("2026-12-28"))
    );
}

struct Logged<'a> {
    project: &'a str,
    at: OffsetDateTime,
    app: &'a str,
    model: &'a str,
    failed: &'a str,
    ms: u32,
}

async fn log(env: &Env, logged: &[Logged<'_>]) {
    let ch = env.app.state.clickhouse.as_ref().unwrap();
    ch.migrate(&env.app.state.pg).await.unwrap();
    let rows: Vec<_> = logged
        .iter()
        .map(|l| {
            let (mut row, _) = crate::logs::row(uuid(&env.owner.org_id), uuid(l.project), l.at, 10);
            row.user_agent = l.app.into();
            row.resolved_model = l.model.into();
            row.error_kind = l.failed.into();
            row.status = if l.failed.is_empty() { 200 } else { 429 };
            row.duration_ms = l.ms;
            // Half a dollar.
            row.cost = 500_000_000_000;
            row.cost_known = l.failed != "overloaded";
            row
        })
        .collect();
    kaeso_store::clickhouse::logs::insert_logs(ch, &rows)
        .await
        .unwrap();
}

#[tokio::test]
async fn apps_and_kinds_of_failure_are_split_from_the_request_log() {
    let env = env().await;
    let other = projects(&env, 2).await[1].clone();
    let p = env.project.as_str();
    let (claude, python) = ("claude-cli/2.1.0 (external, cli)", "openai-python/2.8.0");
    let at = |day, app, model, failed, ms| Logged {
        project: p,
        at: on(day),
        app,
        model,
        failed,
        ms,
    };
    add(&env, &[used(p, on("2026-01-05"), 1, "0")]).await;
    log(
        &env,
        &[
            at("2026-12-16", claude, "sonnet", "", 100),
            // Between the two stretches.
            at("2026-12-20", claude, "sonnet", "", 100),
            at("2026-12-23", claude, "sonnet", "", 100),
            at("2026-12-23", claude, "sonnet", "", 300),
            at("2026-12-24", claude, "haiku", "", 500),
            at("2026-12-24", claude, "haiku", "rate_limited", 1),
            at("2026-12-25", python, "haiku", "overloaded", 1),
            at("2026-12-25", python, "haiku", "rate_limited", 1),
            Logged {
                project: &other,
                ..at("2026-12-25", python, "haiku", "", 9000)
            },
        ],
    )
    .await;
    let period = "from=2026-12-23&to=2026-12-25";
    let by_app = split(&env, &format!("by=client&then=model&times=true&{period}")).await;
    let groups = by_app["groups"].as_array().unwrap();
    assert_eq!(groups.len(), 2);
    assert_eq!(by_app["groups_total"], 2);
    assert_eq!(by_app["before_counted"], "whole");
    let first = &groups[0];
    assert!(
        first["key"]
            .as_str()
            .unwrap()
            .to_lowercase()
            .contains("claude"),
        "{first}"
    );
    assert_eq!(requests(first, "steps"), [2, 2, 0]);
    assert_eq!(requests(first, "steps_before"), [1, 0, 0]);
    assert_eq!(first["change"]["requests"], 3);
    assert_eq!(
        (&first["sum"]["errors"], &first["sum"]["cost"]),
        (&json!(1), &json!("2"))
    );
    assert_eq!(first["groups_total"], 2);
    assert_eq!(first["groups"][0]["key"], "anthropic/haiku");
    assert_eq!(requests(&first["groups"][1], "steps"), [2, 0, 0]);
    // Of what was answered: 100, 300 and 500.
    assert_eq!(first["answer_time"]["requests"], 3);
    assert_eq!(first["answer_time"]["median_ms"], 300);
    assert_eq!(first["groups"][1]["answer_time"]["median_ms"], 200);
    assert_eq!(by_app["total"]["answer_time"]["requests"], 4);
    assert_eq!(by_app["total"]["sum"]["requests"], 7);
    assert_eq!(
        (&by_app["total"]["unpriced"], &first["unpriced"]),
        (&json!(1), &json!(0))
    );
    assert_eq!(by_app["total"]["cost_usd"], "3.5");
    assert_eq!(
        by_app["total"]["media"],
        Value::Null,
        "the totals alone have it"
    );

    let smallest = groups[1]["key"].as_str().unwrap();
    let asked: String = url::form_urlencoded::byte_serialize(smallest.as_bytes()).collect();
    let one = split(&env, &format!("by=client&top=1&also={asked}&{period}")).await;
    assert_eq!(one["groups"].as_array().unwrap().len(), 1);
    assert_eq!(one["groups"][0]["key"], smallest);
    assert_eq!(one["other"]["sum"], first["sum"]);

    let kinds = split(&env, &format!("by=error_kind&top_by=errors&top=2&{period}")).await;
    let failed: Vec<Value> = kinds["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| json!([g["key"], g["sum"]["errors"]]))
        .collect();
    assert_eq!(
        failed,
        [json!(["rate_limited", 2]), json!(["overloaded", 1])]
    );
    assert_eq!(
        kinds["other"]["sum"]["requests"], 4,
        "those that didn't fail"
    );
    assert_eq!(kinds["other"]["sum"]["errors"], 0);

    let own = format!(
        "/orgs/{}/projects/{p}/usage/split?by=client&{period}",
        env.owner.org_id
    );
    let own = get(&env, &own, &env.owner.cookie).await;
    assert_eq!(
        own["total"]["sum"]["requests"], 6,
        "not the other project's"
    );

    // The log goes back as far as the organization keeps it.
    sqlx::query(
        "UPDATE organizations SET metadata_retention_days = 10, content_retention_days = 5",
    )
    .execute(&env.app.state.pg)
    .await
    .unwrap();
    let s = split(&env, &format!("by=client&{period}")).await;
    assert_eq!(s["counted_since"], "2026-12-19T00:00:00Z");
    assert_eq!(s["before_counted"], "none");
    let s = split(&env, "by=project&times=true&from=2026-12-01").await;
    assert_eq!(s["total"]["answer_time"], Value::Null, "older than the log");
}

#[tokio::test]
async fn answer_times_stand_beside_the_daily_totals() {
    let env = env().await;
    let p = env.project.as_str();
    add(&env, &[used(p, on("2026-12-24"), 3, "1")]).await;
    let at = |ms| Logged {
        project: p,
        at: on("2026-12-24"),
        app: "",
        model: "claude-haiku-4-5",
        failed: "",
        ms,
    };
    log(&env, &[at(100), at(200), at(900)]).await;
    let query = "by=project&then=model&from=2026-12-24&to=2026-12-24";
    let s = split(&env, &format!("{query}&times=true")).await;
    let group = &s["groups"][0];
    for part in [&s["total"], group, &group["groups"][0]] {
        assert_eq!(part["sum"]["requests"], 3, "{part}");
        assert_eq!(
            part["answer_time"],
            json!({ "requests": 3, "median_ms": 200, "p95_ms": 830 })
        );
    }
    let s = split(&env, query).await;
    assert_eq!(
        s["total"]["answer_time"],
        Value::Null,
        "only when asked for"
    );
}

#[tokio::test]
async fn unpriced_requests_media_and_dollars_stand_beside_each_group() {
    let env = env().await;
    let ids = projects(&env, 3).await;
    let media = |project: &str, day: &str, model: &str, unpriced, images| {
        let sums = kaeso_store::pg::limits::MediaSums {
            unpriced,
            images,
            video_ms: images * 1000,
            ..Default::default()
        };
        kaeso_store::pg::limits::UsageRow {
            model_id: model.into(),
            media: sums,
            ..row(&env, &used(project, on(day), 10, "1.5"))
        }
    };
    let rows = [
        media(&ids[0], "2026-12-16", "a", 100, 100),
        media(&ids[0], "2026-12-23", "a", 1, 2),
        media(&ids[0], "2026-12-24", "b", 0, 4),
        media(&ids[0], "2026-12-24", "c", 3, 0),
        media(&ids[1], "2026-12-24", "a", 0, 0),
        media(&ids[1], "2026-12-25", "a", 0, 0),
        media(&ids[2], "2026-12-25", "a", 5, 7),
    ];
    kaeso_store::pg::limits::add_usage(&env.app.state.pg, &rows)
        .await
        .unwrap();
    let query = "by=project&then=model&top=2&then_top=1&from=2026-12-23&to=2026-12-25";
    let s = split(&env, query).await;
    let figures = |g: &Value| {
        json!([
            g["unpriced"],
            g["media"]["images"],
            g["media"]["video_ms"],
            g["cost_usd"]
        ])
    };
    assert_eq!(figures(&s["total"]), json!([9, 13, 13_000, "9"]));
    let first = &s["groups"][0];
    assert_eq!(first["key"], ids[0].as_str());
    assert_eq!(
        figures(first),
        json!([4, 6, 6000, "4.5"]),
        "the period alone"
    );
    assert_eq!(figures(&first["groups"][0]), json!([1, 2, 2000, "1.5"]));
    assert_eq!(figures(&first["other"]), json!([3, 4, 4000, "3"]));
    assert_eq!(figures(&s["groups"][1]), json!([0, 0, 0, "3"]));
    assert_eq!(figures(&s["other"]), json!([5, 7, 7000, "1.5"]));
    // The same as `usage` says.
    let path = format!(
        "/orgs/{}/usage?group_by=project&from=2026-12-23&to=2026-12-25",
        env.owner.org_id
    );
    for row in get(&env, &path, &env.owner.cookie).await["data"]
        .as_array()
        .unwrap()
    {
        let group = s["groups"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["key"] == row["key"])
            .unwrap_or(&s["other"]);
        for figure in ["unpriced", "media"] {
            assert_eq!(group[figure], row[figure], "{figure} of {}", row["key"]);
        }
        assert_eq!(group["cost_usd"], row["cost"]);
    }

    let hourly = split(&env, "by=project&step=hour&from=2026-12-25&to=2026-12-25").await;
    let total = &hourly["total"];
    assert_eq!(
        (&total["unpriced"], &total["media"]),
        (&Value::Null, &Value::Null)
    );
    assert_eq!(total["cost_usd"], "3");
}
