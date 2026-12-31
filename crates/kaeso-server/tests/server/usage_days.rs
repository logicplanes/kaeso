//! Usage by day of the install's time zone: counted beside the UTC days, again after a change of
//! the zone, and never half.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::collections::BTreeMap;

use crate::common;

use axum::http::StatusCode;
use common::uuid;
use common::v1::Env;
use kaeso_core::calendar::Zone;
use kaeso_core::clock::Clock;
use kaeso_store::pg::limits::{MediaSums, UsageRow, add_usage};
use kaeso_store::pg::usage::{ToolUsageRow, add_tool_usage};
use kaeso_store::pg::zone_days::{self, Step, Tidied};
use rust_decimal::Decimal;
use serde_json::Value;
use sqlx::Row;
use time::macros::{date, datetime};
use time::{Date, Duration, OffsetDateTime};
use uuid::Uuid;

const NOW: OffsetDateTime = datetime!(2026-12-30 10:20 UTC);

async fn env() -> Env {
    let env = common::v1::env(None, None).await;
    env.app.clock.set(NOW);
    sqlx::query("UPDATE usage_quarter_hours_since SET since = $1")
        .bind(NOW - Duration::days(400))
        .execute(&env.app.state.pg)
        .await
        .unwrap();
    env
}

async fn zone_is(env: &Env, zone: &str) {
    sqlx::query("UPDATE instance_settings SET timezone = $1")
        .bind(zone)
        .execute(&env.app.state.pg)
        .await
        .unwrap();
}

async fn step(env: &Env, zone: &str) -> Step {
    step_of(env, &env.app.state.usage_days_tidied, zone).await
}

async fn step_of(env: &Env, tidied: &Tidied, zone: &str) -> Step {
    let zone = Zone::new(zone);
    zone_days::step(&env.app.state.pg, tidied, &zone, env.app.clock.now())
        .await
        .unwrap()
}

async fn settle(env: &Env, zone: &str) {
    zone_is(env, zone).await;
    let mut steps = 0;
    while step(env, zone).await != Step::Settled {
        steps += 1;
        assert!(steps < 400, "{zone} is never counted");
    }
}

fn used(env: &Env, at: OffsetDateTime, requests: i64) -> UsageRow {
    UsageRow {
        day: at.date(),
        quarter: Some(at),
        org_id: uuid(&env.owner.org_id),
        project_id: uuid(&env.project),
        user_id: None,
        service_account_id: None,
        api_key_id: None,
        catalogue_model_id: None,
        model_id: "gpt-5".into(),
        provider: "openai".into(),
        ingress_dialect: "openai_chat".into(),
        egress_dialect: "openai_chat".into(),
        credential_id: None,
        source_id: None,
        requests,
        errors: 0,
        input_tokens: requests * 100,
        output_tokens: 0,
        cache_read_tokens: 0,
        cache_write_tokens: 0,
        reasoning_tokens: requests * 10,
        cost: Decimal::new(requests, 2),
        media: MediaSums::default(),
    }
}

async fn add(env: &Env, rows: &[UsageRow]) {
    add_usage(&env.app.state.pg, rows).await.unwrap();
}

async fn by_day(env: &Env, from: Date, zone: &str) -> BTreeMap<String, u64> {
    let path = format!(
        "/orgs/{}/usage?from={from}&to=2026-12-31&time_zone={zone}",
        env.owner.org_id
    );
    let r = env.app.get(&path, &env.owner.cookie).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let rows = r.body["data"].as_array().unwrap().iter();
    rows.map(|r| {
        (
            r["key"].as_str().unwrap().to_owned(),
            r["requests"].as_u64().unwrap(),
        )
    })
    .collect()
}

fn days<const N: usize>(all: [(&str, u64); N]) -> BTreeMap<String, u64> {
    all.map(|(d, n)| (d.to_owned(), n)).into()
}

async fn sums(env: &Env, table: &str) -> Vec<Decimal> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT sum(requests)::numeric, sum(input_tokens)::numeric, sum(reasoning_tokens)::numeric, \
         sum(cost), sum(images)::numeric, sum(unpriced)::numeric FROM {table}"
    )))
    .fetch_one(&env.app.state.pg)
    .await
    .unwrap();
    (0..6)
        .map(|i| {
            row.get::<Option<Decimal>, _>(i)
                .unwrap_or_default()
                .normalize()
        })
        .collect()
}

#[tokio::test]
async fn a_request_after_midnight_counts_for_the_installs_day_in_winter_and_in_summer() {
    let env = env().await;
    // 23:30 and 0:30 in Berlin, on a winter and on a summer night.
    add(
        &env,
        &[
            used(&env, datetime!(2026-12-28 22:30 UTC), 1),
            used(&env, datetime!(2026-12-28 23:30 UTC), 2),
            used(&env, datetime!(2026-10-14 21:30 UTC), 4),
            used(&env, datetime!(2026-10-14 22:30 UTC), 8),
        ],
    )
    .await;
    settle(&env, "Europe/Berlin").await;
    let from = date!(2026 - 10 - 01);
    let berlin = days([
        ("2026-10-14", 4),
        ("2026-10-15", 8),
        ("2026-12-28", 1),
        ("2026-12-29", 2),
    ]);
    assert_eq!(by_day(&env, from, "instance").await, berlin);
    assert_eq!(by_day(&env, from, "Europe/Berlin").await, berlin);
    // Whoever says nothing gets UTC days, as before.
    let utc = days([("2026-10-14", 12), ("2026-12-28", 3)]);
    assert_eq!(by_day(&env, from, "UTC").await, utc);
    // What comes in from now on counts for both at once.
    add(&env, &[used(&env, datetime!(2026-12-29 23:15 UTC), 16)]).await;
    let last = date!(2026 - 12 - 29);
    let berlin = days([("2026-12-29", 2), ("2026-12-30", 16)]);
    assert_eq!(by_day(&env, last, "instance").await, berlin);
    let utc = days([("2026-12-29", 16)]);
    assert_eq!(by_day(&env, last, "UTC").await, utc);
    let r = env
        .app
        .get(
            &format!("/orgs/{}/usage?time_zone=Asia/Tokyo", env.owner.org_id),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.body["error"]["param"], "time_zone");
}

#[tokio::test]
async fn nothing_is_lost_or_doubled_in_any_zone_and_after_any_change() {
    let env = env().await;
    let mut rows = Vec::new();
    // Every third hour for 120 days, of which the first are older than the quarter hours kept.
    for h in 0..960 {
        let at = NOW - Duration::hours(3 * h);
        let at = at
            .replace_minute(15 * u8::try_from(h % 4).unwrap())
            .unwrap();
        let mut row = used(&env, at, 1 + h % 7);
        // Some differ only in what quarter hours don't know.
        if h % 3 == 0 {
            row.credential_id = Some(Uuid::from_u128(7));
            row.media.images = 2;
        }
        if h % 5 == 0 {
            row.ingress_dialect = "anthropic_messages".into();
            row.media.unpriced = 1;
        }
        rows.push(row);
    }
    add(&env, &rows).await;
    let all = sums(&env, "usage_daily").await;
    for zone in [
        "Europe/Berlin",
        "America/New_York",
        "Asia/Kolkata",
        "Asia/Kathmandu",
        "Pacific/Kiritimati",
        "America/Santiago",
        "UTC",
        "Africa/Cairo",
    ] {
        settle(&env, zone).await;
        assert_eq!(sums(&env, "usage_local_days").await, all, "{zone}");
        // The days counted in the zone are those its quarter hours fall in.
        let zone_of = Zone::new(zone);
        let from = zone_days::counted(&env.app.state.pg)
            .await
            .unwrap()
            .whole_since
            .unwrap();
        let mut real: BTreeMap<String, u64> = BTreeMap::new();
        for r in &rows {
            let day = zone_of.date(r.quarter.unwrap());
            if day >= from {
                *real.entry(day.to_string()).or_default() += u64::try_from(r.requests).unwrap();
            }
        }
        assert_eq!(by_day(&env, from, "instance").await, real, "{zone}");
    }
}

#[tokio::test]
async fn until_all_days_are_counted_the_old_ones_show_and_a_stop_loses_nothing() {
    let env = env().await;
    add(
        &env,
        &[
            used(&env, datetime!(2026-11-02 23:30 UTC), 1),
            used(&env, datetime!(2026-12-28 23:30 UTC), 2),
        ],
    )
    .await;
    zone_is(&env, "Europe/Berlin").await;
    let utc = days([("2026-11-02", 1), ("2026-12-28", 2)]);
    let from = date!(2026 - 11 - 01);
    let system = || async {
        let r = env.app.get("/instance/system", &env.owner.cookie).await;
        r.body["usage_days"].clone()
    };
    assert_eq!(system().await, Value::Null);
    let mut steps = 0;
    // Each step is a call of its own, as after a stop.
    while step(&env, "Europe/Berlin").await == Step::Going {
        steps += 1;
        assert_eq!(by_day(&env, from, "instance").await, utc, "after {steps}");
        if steps == 20 {
            // While they are counted, usage goes on, on a counted day and on one to come.
            let more = [
                used(&env, datetime!(2026-12-28 23:45 UTC), 4),
                used(&env, datetime!(2026-11-02 23:45 UTC), 8),
            ];
            add(&env, &more).await;
            let progress = system().await;
            assert_eq!(progress["time_zone"], "Europe/Berlin");
            assert!(progress["days"].as_i64().unwrap() < progress["of"].as_i64().unwrap());
            break;
        }
    }
    assert_eq!(steps, 20);
    settle(&env, "Europe/Berlin").await;
    assert_eq!(system().await, Value::Null);
    let berlin = days([("2026-11-03", 9), ("2026-12-29", 6)]);
    assert_eq!(by_day(&env, from, "instance").await, berlin);
}

#[tokio::test]
async fn a_zone_that_changes_while_it_is_counted_starts_anew() {
    let env = env().await;
    add(&env, &[used(&env, datetime!(2026-12-28 23:30 UTC), 2)]).await;
    zone_is(&env, "Europe/Berlin").await;
    for _ in 0..10 {
        assert_eq!(step(&env, "Europe/Berlin").await, Step::Going);
    }
    settle(&env, "America/New_York").await;
    let from = date!(2026 - 12 - 01);
    assert_eq!(
        by_day(&env, from, "instance").await,
        days([("2026-12-28", 2)])
    );
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM usage_zone_days")
        .fetch_one(&env.app.state.pg)
        .await
        .unwrap();
    assert_eq!(left, 1, "nothing of Berlin is left");
}

#[tokio::test]
async fn what_an_older_gateway_writes_beside_is_added_and_utc_needs_no_days() {
    let env = env().await;
    settle(&env, "UTC").await;
    let runs: i64 = sqlx::query_scalar("SELECT count(*) FROM usage_zone_runs")
        .fetch_one(&env.app.state.pg)
        .await
        .unwrap();
    assert_eq!(runs, 0);

    settle(&env, "Europe/Berlin").await;
    let late = datetime!(2026-12-29 23:30 UTC);
    add(&env, &[used(&env, late, 2)]).await;
    // One of a version before writes the other two tables only.
    sqlx::query("DELETE FROM usage_zone_days")
        .execute(&env.app.state.pg)
        .await
        .unwrap();
    assert_eq!(step(&env, "Europe/Berlin").await, Step::Settled);
    let from = date!(2026 - 12 - 01);
    let berlin = days([("2026-12-30", 2)]);
    assert_eq!(by_day(&env, from, "instance").await, berlin);
}

// As a gateway of a version before these days writes usage: to the UTC days and quarter hours only.
async fn add_the_old_way(env: &Env, rows: &[UsageRow]) {
    let pg = &env.app.state.pg;
    sqlx::query("CREATE TABLE as_it_was AS SELECT * FROM usage_zone_days")
        .execute(pg)
        .await
        .unwrap();
    add(env, rows).await;
    for sql in [
        "DELETE FROM usage_zone_days",
        "INSERT INTO usage_zone_days SELECT * FROM as_it_was",
        "DROP TABLE as_it_was",
    ] {
        sqlx::query(sql).execute(pg).await.unwrap();
    }
}

// In an update the old gateway serves beside the new one for a while, and several gateways are
// replaced one after the other.
#[tokio::test]
async fn what_an_older_gateway_writes_after_the_count_comes_in_once() {
    let env = env().await;
    let known = [
        used(&env, datetime!(2026-12-30 8:00 UTC), 1),
        used(&env, datetime!(2026-12-29 23:30 UTC), 2),
        used(&env, datetime!(2026-12-29 8:00 UTC), 4),
        used(&env, datetime!(2026-11-20 23:30 UTC), 8),
    ];
    add(&env, &known).await;
    settle(&env, "Europe/Berlin").await;

    // One row it adds to, one hour of its own, late in the evening of the day before, and what it
    // delivers late after it was away.
    let old = [
        used(&env, datetime!(2026-12-30 8:00 UTC), 16),
        used(&env, datetime!(2026-12-30 9:15 UTC), 32),
        used(&env, datetime!(2026-12-29 22:45 UTC), 64),
        used(&env, datetime!(2026-11-20 23:45 UTC), 128),
        used(&env, datetime!(2026-12-02 12:00 UTC), 256),
    ];
    add_the_old_way(&env, &old).await;
    let from = date!(2026 - 11 - 01);
    let before = days([("2026-11-21", 8), ("2026-12-29", 4), ("2026-12-30", 3)]);
    assert_eq!(by_day(&env, from, "instance").await, before);

    // The next run of the job, a minute later at most.
    assert_eq!(step(&env, "Europe/Berlin").await, Step::Settled);
    let now = by_day(&env, from, "instance").await;
    assert_eq!((now["2026-12-29"], now["2026-12-30"]), (68, 51));

    // The older days have their turn within an hour and a half; further rounds change nothing.
    let whole = days([
        ("2026-11-21", 136),
        ("2026-12-02", 256),
        ("2026-12-29", 68),
        ("2026-12-30", 51),
    ]);
    for round in 1..=2 {
        for _ in 0..91 {
            env.app.clock.advance(Duration::MINUTE);
            assert_eq!(step(&env, "Europe/Berlin").await, Step::Settled);
        }
        assert_eq!(by_day(&env, from, "instance").await, whole, "round {round}");
        let (local, utc) = (
            sums(&env, "usage_local_days").await,
            sums(&env, "usage_daily").await,
        );
        assert_eq!(local, utc, "round {round}");
    }

    // And what both write at once afterwards, on one row.
    add(&env, &[used(&env, datetime!(2026-12-30 9:15 UTC), 3)]).await;
    add_the_old_way(&env, &[used(&env, datetime!(2026-12-30 9:15 UTC), 5)]).await;
    for _ in 0..3 {
        assert_eq!(step(&env, "Europe/Berlin").await, Step::Settled);
        let now = by_day(&env, from, "instance").await;
        assert_eq!(now["2026-12-30"], 59);
    }
}

#[tokio::test]
async fn tool_calls_count_for_the_day_it_is_when_they_are_written() {
    let env = env().await;
    settle(&env, "Europe/Berlin").await;
    let day = date!(2026 - 12 - 28);
    for (now, calls) in [
        (datetime!(2026-12-28 22:59 UTC), 1),
        (datetime!(2026-12-28 23:30 UTC), 2),
        // The last of the UTC day, written seconds after it, and some that were kept for a day.
        (datetime!(2026-12-29 0:00:08 UTC), 4),
        (datetime!(2026-12-30 9:00 UTC), 8),
    ] {
        let row = ToolUsageRow {
            day,
            org_id: uuid(&env.owner.org_id),
            project_id: uuid(&env.project),
            server_id: Uuid::from_u128(1),
            calls,
            errors: 0,
        };
        add_tool_usage(&env.app.state.pg, now, &[row])
            .await
            .unwrap();
    }
    let counted: Vec<(Date, i64)> =
        sqlx::query_as("SELECT day, calls FROM tool_usage_local_days ORDER BY day")
            .fetch_all(&env.app.state.pg)
            .await
            .unwrap();
    assert_eq!(counted, [(day, 9), (date!(2026 - 12 - 29), 6)]);
}

// Which transactions wrote the rows of a day: others once it is counted again.
async fn written(env: &Env, day: Date) -> String {
    sqlx::query_scalar(
        "SELECT coalesce(string_agg(xmin::text, ' ' ORDER BY model_id), '') FROM usage_zone_days WHERE day = $1",
    )
    .bind(day)
    .fetch_one(&env.app.state.pg)
    .await
    .unwrap()
}

#[tokio::test]
async fn a_day_that_cant_match_its_quarter_hours_is_counted_again_once() {
    let env = env().await;
    let (today, late) = (date!(2026 - 12 - 30), date!(2026 - 12 - 29));
    let noon = datetime!(2026-12-29 11:00 UTC);
    let morning = datetime!(2026-12-30 8:00 UTC);
    add(&env, &[used(&env, noon, 2), used(&env, morning, 1)]).await;
    settle(&env, "Europe/Berlin").await;
    // A quarter hour of each day whose daily row is missing.
    for at in [noon, morning] {
        sqlx::query(
            "INSERT INTO usage_quarter_hours (quarter, org_id, project_id, model_id, provider, requests, cost) \
             VALUES ($1, $2, $3, 'gone', 'openai', 7, 0.07)",
        )
        .bind(at)
        .bind(uuid(&env.owner.org_id))
        .bind(uuid(&env.project))
        .execute(&env.app.state.pg)
        .await
        .unwrap();
    }
    let first = (written(&env, late).await, written(&env, today).await);
    let turn = async || {
        env.app.clock.advance(Duration::MINUTE);
        assert_eq!(step(&env, "Europe/Berlin").await, Step::Settled);
        (written(&env, late).await, written(&env, today).await)
    };
    let counted = turn().await;
    assert!(
        counted.0 != first.0 && counted.1 != first.1,
        "{first:?} {counted:?}"
    );
    for _ in 0..2 {
        assert_eq!(turn().await, counted, "it didn't help, so it is left alone");
    }

    // What comes in adds to it, and doesn't have it counted again either.
    let mut other = used(&env, noon, 4);
    other.model_id = "o4".into();
    add(&env, std::slice::from_ref(&other)).await;
    let with_more = written(&env, late).await;
    assert!(with_more.starts_with(&counted.0), "{with_more}");
    assert_eq!(turn().await.0, with_more);
    let from = date!(2026 - 12 - 01);
    let expect = days([("2026-12-29", 6), ("2026-12-30", 1)]);
    assert_eq!(by_day(&env, from, "instance").await, expect);

    // What an older gateway writes beside still comes in, once.
    add_the_old_way(&env, &[used(&env, noon, 8)]).await;
    let mended = turn().await;
    let expect = days([("2026-12-29", 14), ("2026-12-30", 1)]);
    assert_eq!(by_day(&env, from, "instance").await, expect);
    assert_eq!(turn().await.0, mended.0);
}

// A token of a cheap model can cost less than the last of the nine places a table keeps, and the keys
// of a pool take turns: one row of a quarter hour, and one for each key of the day.
fn paid_by(env: &Env, key: u128, at: OffsetDateTime, cost: Decimal) -> UsageRow {
    UsageRow {
        credential_id: Some(Uuid::from_u128(key)),
        cost,
        ..used(env, at, 1)
    }
}

// Each table rounds what it adds up: of two, 0.000000074 dollars for the day and 0.000000073 for the hour.
const TOKEN: Decimal = Decimal::from_parts(365, 0, 0, false, 10);
// Nothing for the day, and 0.000000001 for the hour.
const LEAST: Decimal = Decimal::from_parts(4, 0, 0, false, 10);

async fn cost_in(env: &Env, table: &str) -> String {
    let sql = format!("SELECT sum(cost)::text FROM {table}");
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_one(&env.app.state.pg)
        .await
        .unwrap()
}

async fn gaps(env: &Env) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM usage_zone_gaps")
        .fetch_one(&env.app.state.pg)
        .await
        .unwrap()
}

// What each provider key paid for on a day of the zone, in requests, cost and images.
async fn keys_of(env: &Env, day: Date) -> Vec<(i64, String, i64)> {
    sqlx::query_as(
        "SELECT sum(requests)::bigint, sum(cost)::text, sum(images)::bigint FROM usage_zone_days WHERE day = $1 \
         GROUP BY credential_id ORDER BY credential_id",
    )
    .bind(day)
    .fetch_all(&env.app.state.pg)
    .await
    .unwrap()
}

async fn next_minute(env: &Env) {
    env.app.clock.advance(Duration::MINUTE);
    assert_eq!(step(env, "Europe/Berlin").await, Step::Settled);
}

#[tokio::test]
async fn costs_finer_than_a_table_keeps_leave_each_provider_key_what_it_paid_for() {
    let env = env().await;
    settle(&env, "Europe/Berlin").await;
    let day = date!(2026 - 12 - 30);
    // The first key's evening, and a day of both.
    let evening = datetime!(2026-12-29 22:45 UTC);
    let night = datetime!(2026-12-29 23:15 UTC);
    let mut rows = [
        paid_by(&env, 1, evening, TOKEN),
        paid_by(&env, 1, night, TOKEN),
        paid_by(&env, 2, night, TOKEN),
    ];
    rows[2].media.images = 3;
    add(&env, &rows).await;
    let exact = [
        (1, "0.000000037".to_owned(), 0),
        (1, "0.000000036".to_owned(), 3),
    ];
    assert_eq!(keys_of(&env, day).await, exact);
    let first = written(&env, day).await;
    for _ in 0..3 {
        next_minute(&env).await;
        assert_eq!(keys_of(&env, day).await, exact);
        assert_eq!(written(&env, day).await, first, "it isn't counted again");
    }
    // The tables of versions before keep what they kept.
    assert_eq!(cost_in(&env, "usage_daily").await, "0.000000110");
    assert_eq!(cost_in(&env, "usage_quarter_hours").await, "0.000000110");
}

#[tokio::test]
async fn days_an_older_version_rounded_apart_are_counted_once_and_left_alone() {
    let env = env().await;
    let days = [
        date!(2026 - 12 - 30),
        date!(2026 - 12 - 29),
        date!(2026 - 11 - 20),
        date!(2026 - 10 - 02),
    ];
    let mut rows = Vec::new();
    for day in days {
        let at = day.with_hms(9, 0, 0).unwrap().assume_utc();
        rows.extend([1, 2].map(|key| paid_by(&env, key, at, TOKEN)));
        if day.day() % 2 == 0 {
            rows.extend([1, 2].map(|key| UsageRow {
                model_id: "nano".into(),
                ..paid_by(&env, key, at, LEAST)
            }));
        }
    }
    add(&env, &rows).await;
    assert_eq!(cost_in(&env, "usage_daily").await, "0.000000296");
    assert_eq!(cost_in(&env, "usage_quarter_hours").await, "0.000000295");
    settle(&env, "Europe/Berlin").await;
    assert_eq!(cost_in(&env, "usage_zone_days").await, "0.000000295");
    let all = async || {
        let mut all = Vec::new();
        for day in days {
            all.push(written(&env, day).await);
        }
        all
    };
    let counted = all().await;
    // Every older day has had its turn once.
    for minute in 0..93 {
        next_minute(&env).await;
        assert_eq!(all().await, counted, "after {minute} minutes");
    }
    assert_eq!(gaps(&env).await, 0, "and none is said to differ");
}

#[tokio::test]
async fn an_older_gateway_that_rounds_apart_has_a_day_counted_again_once_for_what_it_wrote() {
    let env = env().await;
    settle(&env, "Europe/Berlin").await;
    let day = date!(2026 - 12 - 30);
    let at = datetime!(2026-12-30 9:00 UTC);
    let pair = |at| [1, 2].map(|key| paid_by(&env, key, at, TOKEN));
    let least = |at| {
        [1, 2].map(|key| UsageRow {
            model_id: "nano".into(),
            ..paid_by(&env, key, at, LEAST)
        })
    };
    add(&env, &pair(at)).await;
    add_the_old_way(&env, &pair(at)).await;
    add_the_old_way(&env, &least(at)).await;
    let before = written(&env, day).await;
    next_minute(&env).await;
    let counted = written(&env, day).await;
    assert_ne!(counted, before, "what it wrote comes in");
    assert_eq!(cost_in(&env, "usage_zone_days").await, "0.000000147");
    assert_eq!(cost_in(&env, "usage_quarter_hours").await, "0.000000147");
    for _ in 0..3 {
        next_minute(&env).await;
        assert_eq!(written(&env, day).await, counted);
    }
    // Once it is gone, each provider key's own figures come in as they are.
    let mut last = pair(datetime!(2026-12-30 9:15 UTC));
    last[1].media.images = 3;
    add(&env, &last).await;
    let exact = keys_of(&env, day).await;
    assert_eq!(exact.iter().map(|k| k.2).collect::<Vec<_>>(), [0, 3]);
    let with_more = written(&env, day).await;
    next_minute(&env).await;
    assert_eq!(keys_of(&env, day).await, exact);
    assert_eq!(written(&env, day).await, with_more);
    assert_eq!(gaps(&env).await, 0);
}

// The older gateway doesn't know the lock under which a day is counted again.
#[tokio::test]
async fn what_an_older_gateway_writes_while_a_day_is_counted_again_comes_in_a_minute_later() {
    const HELD: i64 = 4711;
    let env = env().await;
    settle(&env, "Europe/Berlin").await;
    // Beside the gateway's own pool, which has one connection here.
    let pg = &env.services.pg;
    let at = datetime!(2026-12-30 9:00 UTC);
    add_the_old_way(&env, &[used(&env, at, 1)]).await;
    // The day has been counted once this waits, and nothing has looked at it since.
    for sql in [
        format!(
            "CREATE FUNCTION wait_here() RETURNS trigger LANGUAGE plpgsql AS \
             $$ BEGIN PERFORM pg_advisory_xact_lock({HELD}); RETURN NULL; END $$"
        ),
        "CREATE TRIGGER wait_here AFTER INSERT ON usage_zone_days FOR EACH STATEMENT \
         EXECUTE FUNCTION wait_here()"
            .to_owned(),
    ] {
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .execute(pg)
            .await
            .unwrap();
    }
    let mut older = pg.acquire().await.unwrap();
    sqlx::query("SELECT pg_advisory_lock($1)")
        .bind(HELD)
        .execute(&mut *older)
        .await
        .unwrap();
    let meanwhile = async {
        common::eventually("the day is counted", || async {
            sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM pg_locks l JOIN pg_database d ON d.oid = l.database \
                 WHERE d.datname = current_database() AND l.locktype = 'advisory' AND l.objid::bigint = $1 AND NOT l.granted)",
            )
            .bind(HELD)
            .fetch_one(pg)
            .await
            .unwrap()
        })
        .await;
        let sql = "WITH day AS (INSERT INTO usage_daily (day, org_id, project_id, model_id, provider, ingress_dialect, \
               egress_dialect, requests, cost) VALUES ($1::timestamptz::date, $2, $3, 'late', 'openai', 'openai_chat', \
               'openai_chat', 2, 0.02)) \
             INSERT INTO usage_quarter_hours (quarter, org_id, project_id, model_id, provider, requests, cost) \
             VALUES ($1, $2, $3, 'late', 'openai', 2, 0.02)";
        sqlx::query(sql)
            .bind(at)
            .bind(uuid(&env.owner.org_id))
            .bind(uuid(&env.project))
            .execute(&mut *older)
            .await
            .unwrap();
        sqlx::query("SELECT pg_advisory_unlock($1)")
            .bind(HELD)
            .execute(&mut *older)
            .await
            .unwrap();
    };
    let (counted, ()) = tokio::join!(step(&env, "Europe/Berlin"), meanwhile);
    assert_eq!(counted, Step::Settled);
    assert_eq!(
        gaps(&env).await,
        0,
        "it isn't taken for a day that can't match"
    );
    let from = date!(2026 - 12 - 01);
    assert_eq!(
        by_day(&env, from, "instance").await,
        days([("2026-12-30", 1)])
    );
    next_minute(&env).await;
    assert_eq!(
        by_day(&env, from, "instance").await,
        days([("2026-12-30", 3)])
    );
    assert_eq!(gaps(&env).await, 0);
}

// Rows of a run that ended, as a gateway leaves them that is killed before it has deleted them.
async fn leave_rows_of_an_ended_run(env: &Env) {
    sqlx::query(
        "INSERT INTO usage_zone_days (run, day, org_id, project_id, model_id, provider, ingress_dialect, \
           egress_dialect, requests) \
         SELECT -1, day, org_id, project_id, 'ended', provider, ingress_dialect, egress_dialect, 1000 \
         FROM usage_zone_days WHERE run > 0",
    )
    .execute(&env.app.state.pg)
    .await
    .unwrap();
}

async fn rows_of_an_ended_run(env: &Env) -> i64 {
    let sql = "SELECT count(*) FROM usage_zone_days WHERE run <> ALL(ARRAY(SELECT run FROM usage_zone_runs))";
    sqlx::query_scalar(sql)
        .fetch_one(&env.app.state.pg)
        .await
        .unwrap()
}

// Looking for them reads every day there is, so a gateway doesn't each minute.
#[tokio::test]
async fn rows_of_an_ended_run_are_looked_for_once_and_gone_before_another_begins() {
    let env = env().await;
    let known = [
        used(&env, datetime!(2026-10-03 12:00 UTC), 1),
        used(&env, datetime!(2026-12-28 12:00 UTC), 2),
    ];
    add(&env, &known).await;
    settle(&env, "Europe/Berlin").await;
    let from = date!(2026 - 10 - 01);
    let shown = days([("2026-10-03", 1), ("2026-12-28", 2)]);

    leave_rows_of_an_ended_run(&env).await;
    assert_eq!(step(&env, "Europe/Berlin").await, Step::Settled);
    assert_eq!(rows_of_an_ended_run(&env).await, 2, "nobody looked");
    assert_eq!(by_day(&env, from, "instance").await, shown);

    // One that starts looks once.
    let started = Tidied::default();
    assert_eq!(step_of(&env, &started, "Europe/Berlin").await, Step::Going);
    assert_eq!(rows_of_an_ended_run(&env).await, 0);

    // Days later, the first ones are too old to be counted again: they stay as they are, alone.
    env.app.clock.advance(Duration::days(6));
    leave_rows_of_an_ended_run(&env).await;
    settle(&env, "Asia/Kolkata").await;
    assert_eq!(by_day(&env, from, "instance").await, shown);
    assert_eq!(
        rows_of_an_ended_run(&env).await,
        1,
        "the day before the seam"
    );

    // A zone that another gateway counts and that is taken back meanwhile leaves nothing either.
    zone_is(&env, "America/New_York").await;
    for _ in 0..20 {
        let counted = step_of(&env, &started, "America/New_York").await;
        assert_eq!(counted, Step::Going);
    }
    settle(&env, "Asia/Kolkata").await;
    assert_eq!(by_day(&env, from, "instance").await, shown);
    assert_eq!(rows_of_an_ended_run(&env).await, 1);
}

#[tokio::test]
async fn an_answer_says_from_which_day_on_the_zone_holds() {
    let env = env().await;
    add(
        &env,
        &[
            used(&env, datetime!(2026-08-01 23:30 UTC), 1),
            used(&env, datetime!(2026-12-28 23:30 UTC), 2),
        ],
    )
    .await;
    settle(&env, "Europe/Berlin").await;
    let span = format!("/orgs/{}/usage/span?time_zone=instance", env.owner.org_id);
    let r = env.app.get(&span, &env.owner.cookie).await;
    assert_eq!(r.body["time_zone"], "Europe/Berlin");
    assert_eq!(
        r.body["first_day"], "2026-08-01",
        "too old to be counted again"
    );
    assert_eq!(r.body["last_day"], "2026-12-29");
    // The first of the 93 days whose quarter hours are read again, and one for the seam.
    assert_eq!(r.body["time_zone_since"], "2026-09-30");
    let split = format!(
        "/orgs/{}/usage/split?by=model&step=month&from=2026-08-01&time_zone=instance",
        env.owner.org_id
    );
    let r = env.app.get(&split, &env.owner.cookie).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["time_zone_since"], "2026-09-30");
    assert_eq!(r.body["total"]["sum"]["requests"], 3);
}

async fn split(env: &Env, ask: &str) -> Value {
    let path = format!("/orgs/{}/usage/split?by=model&{ask}", env.owner.org_id);
    let r = env.app.get(&path, &env.owner.cookie).await;
    assert_eq!(r.status, StatusCode::OK, "{ask}: {:?}", r.body);
    r.body
}

#[tokio::test]
async fn a_day_by_the_hour_has_25_of_them_and_stands_beside_the_same_time_of_day() {
    let env = env().await;
    env.app.clock.set(datetime!(2026-10-26 9:00 UTC));
    let mut rows = Vec::new();
    // One request at the beginning of each hour of the long Sunday, two in the hours of the one before.
    for h in 0..25 {
        rows.push(used(
            &env,
            datetime!(2026-10-24 22:00 UTC) + Duration::hours(h),
            1,
        ));
    }
    for h in 0..24 {
        rows.push(used(
            &env,
            datetime!(2026-10-17 22:00 UTC) + Duration::hours(h),
            2,
        ));
    }
    add(&env, &rows).await;
    settle(&env, "Europe/Berlin").await;
    let day = "from=2026-10-25&to=2026-10-25&time_zone=instance";
    let s = split(&env, &format!("{day}&step=hour")).await;
    assert_eq!(s["time_zone"], "Europe/Berlin");
    let steps = s["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 25);
    assert_eq!(steps[0], "2026-10-24T22:00:00Z");
    assert_eq!(steps[24], "2026-10-25T22:00:00Z");
    assert_eq!(
        s["total"]["steps"]["requests"],
        serde_json::json!(vec![1; 25])
    );
    // Both hours from two to three stand beside the one a week before, and the last beside the last.
    let before = s["steps_before"].as_array().unwrap();
    assert_eq!(before.len(), 25);
    assert_eq!(before[2], "2026-10-18T00:00:00Z");
    assert_eq!(before[3], before[2]);
    assert_eq!(before[24], "2026-10-18T21:00:00Z");
    assert_eq!(
        s["total"]["steps_before"]["requests"],
        serde_json::json!(vec![2; 25])
    );
    // The sum counts it once.
    assert_eq!(s["total"]["before"]["requests"], 48);
    assert_eq!(s["total"]["compared"]["requests"], 25);
    assert_eq!(s["compared_until"], "2026-10-25T23:00:00Z");

    // The same day as one step, and a week across the change.
    let s = split(&env, &format!("{day}&step=day")).await;
    assert_eq!(s["total"]["sum"]["requests"], 25);
    let s = split(
        &env,
        "from=2026-10-19&to=2026-10-25&step=week&time_zone=instance",
    )
    .await;
    assert_eq!(s["steps"], serde_json::json!(["2026-10-19"]));
    assert_eq!(s["total"]["sum"]["requests"], 25);
    assert_eq!(s["total"]["before"]["requests"], 48);
    // UTC days are what they were.
    let s = split(&env, "from=2026-10-25&to=2026-10-25&step=hour").await;
    assert_eq!(s["time_zone"], "UTC");
    assert_eq!(s["steps"].as_array().unwrap().len(), 24);
    assert_eq!(s["total"]["sum"]["requests"], 23);
}

// Each hour once, the day before and the day after apart: by the hour, as a day and in the month.
#[tokio::test]
async fn days_the_clocks_change_have_their_own_hours_in_every_zone() {
    for (zone, day, start, hours) in [
        (
            "Europe/Berlin",
            date!(2026 - 03 - 29),
            datetime!(2026-03-28 23:00 UTC),
            23,
        ),
        (
            "America/New_York",
            date!(2026 - 03 - 08),
            datetime!(2026-03-08 5:00 UTC),
            23,
        ),
        (
            "America/New_York",
            date!(2026 - 11 - 01),
            datetime!(2026-11-01 4:00 UTC),
            25,
        ),
        (
            "America/New_York",
            date!(2026 - 10 - 25),
            datetime!(2026-10-25 4:00 UTC),
            24,
        ),
        (
            "Asia/Kolkata",
            date!(2026 - 10 - 25),
            datetime!(2026-10-24 18:30 UTC),
            24,
        ),
        // Midnight itself is skipped, and comes twice.
        (
            "America/Santiago",
            date!(2026 - 09 - 06),
            datetime!(2026-09-06 4:00 UTC),
            23,
        ),
        (
            "America/Santiago",
            date!(2026 - 04 - 04),
            datetime!(2026-04-04 3:00 UTC),
            25,
        ),
    ] {
        let env = env().await;
        env.app
            .clock
            .set(start + Duration::days(2) + Duration::hours(9));
        // One in every hour of the day, and many just before and just after it.
        let mut rows = vec![
            used(&env, start - Duration::minutes(15), 100),
            used(&env, start + Duration::hours(hours), 100),
        ];
        rows.extend((0..hours).map(|h| used(&env, start + Duration::hours(h), 1)));
        add(&env, &rows).await;
        settle(&env, zone).await;
        let whole = u64::try_from(hours).unwrap();
        let ask = format!("from={day}&to={day}&time_zone=instance");
        let s = split(&env, &format!("{ask}&step=hour")).await;
        let each = vec![1; usize::try_from(hours).unwrap()];
        assert_eq!(
            s["total"]["steps"]["requests"],
            serde_json::json!(each),
            "{zone} {day}"
        );
        let mut steps: Vec<_> = s["steps"].as_array().unwrap().iter().collect();
        steps.dedup();
        assert_eq!(
            steps.len(),
            each.len(),
            "{zone} {day}: no hour stands twice"
        );
        assert_eq!(s["total"]["sum"]["requests"], whole, "{zone} {day}");
        let s = split(&env, &format!("{ask}&step=day")).await;
        assert_eq!(s["total"]["sum"]["requests"], whole, "{zone} {day}");
        let all = by_day(&env, day - Duration::days(1), "instance").await;
        let expect = [
            (day - Duration::days(1), 100),
            (day, whole),
            (day + Duration::days(1), 100),
        ];
        assert_eq!(
            all,
            expect.map(|(d, n)| (d.to_string(), n)).into(),
            "{zone} {day}"
        );
    }
}

#[tokio::test]
async fn an_install_on_utc_answers_the_same_whichever_way_it_is_asked() {
    let env = env().await;
    let rows: Vec<_> = (0..96)
        .map(|h| used(&env, NOW - Duration::hours(h), 1 + h % 5))
        .collect();
    add(&env, &rows).await;
    settle(&env, "UTC").await;
    let org = format!("/orgs/{}", env.owner.org_id);
    for path in [
        "usage?from=2026-12-20",
        "usage?group_by=month",
        "usage/span?",
        "usage/split?by=model&from=2026-12-01",
        "usage/split?by=project&step=hour&from=2026-12-29&to=2026-12-29",
    ] {
        let mut answers = Vec::new();
        for zone in ["", "&time_zone=UTC", "&time_zone=instance"] {
            let path = format!("{org}/{path}{zone}");
            let r = env.app.get(&path, &env.owner.cookie).await;
            assert_eq!(r.status, StatusCode::OK, "{path}: {:?}", r.body);
            answers.push(r.body);
        }
        assert_eq!(answers[0], answers[1], "{path}");
        assert_eq!(answers[0], answers[2], "{path}");
        assert!(!answers[0].to_string().contains("time_zone_since\":\""));
    }
}

#[tokio::test]
async fn half_past_midnight_analytics_and_the_month_have_the_new_day() {
    for (now, day, month) in [
        (datetime!(2026-12-31 23:30 UTC), "2027-01-01", 1),
        (datetime!(2026-07-31 22:30 UTC), "2026-08-01", 1),
    ] {
        let env = env().await;
        env.app.clock.set(now);
        let start = now - Duration::minutes(30);
        let rows = [
            used(&env, start - Duration::minutes(15), 4),
            used(&env, start + Duration::minutes(15), 2),
        ];
        add(&env, &rows).await;
        settle(&env, "Europe/Berlin").await;
        let s = split(&env, &format!("step=hour&from={day}&time_zone=instance")).await;
        assert_eq!(
            (&s["from"], &s["to"]),
            (&Value::from(day), &Value::from(day))
        );
        assert_eq!(s["total"]["sum"]["requests"], 2);
        assert_eq!(s["steps"].as_array().unwrap().len(), 1);
        let path = format!("/orgs/{}/overview", env.owner.org_id);
        let r = env.app.get(&path, &env.owner.cookie).await;
        let days = r.body["month"]["days"].as_array().unwrap();
        assert_eq!(days.len(), month);
        assert_eq!(days[0]["day"], day);
        assert_eq!(r.body["month"]["requests"], 2);
        assert_eq!(r.body["today"]["so_far"]["requests"], 2);
    }
}
