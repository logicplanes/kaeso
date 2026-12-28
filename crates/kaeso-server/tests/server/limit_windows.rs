#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use crate::common;
use crate::limits::{MOCK_OUTPUT_TOKENS, TOKENS, base, capped, key_of, limit, limits_of, used};

use axum::http::{Method, StatusCode};
use common::v1::{Answer, Env, call};
use kaeso_core::clock::Clock;
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::macros::datetime;

async fn ask(env: &Env, key: &str) -> Answer {
    call(
        env,
        "/v1/messages",
        Some(key),
        true,
        Some(capped("Hi", MOCK_OUTPUT_TOKENS)),
    )
    .await
}

async fn settle(env: &Env) {
    env.app.state.in_flight.settled().await;
    kaeso_server::services::usage::flush(&env.app.state)
        .await
        .unwrap();
}

fn message(r: &Answer) -> String {
    r.json()["error"]["message"].as_str().unwrap().to_owned()
}

fn at(v: &Value) -> OffsetDateTime {
    OffsetDateTime::parse(
        v.as_str().unwrap(),
        &time::format_description::well_known::Rfc3339,
    )
    .unwrap()
}

async fn refused(env: &Env, body: Value) -> Value {
    let r = env
        .app
        .post(
            &format!("{}/limits", base(env)),
            body,
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    r.body["error"].clone()
}

#[tokio::test]
async fn a_request_budget_counts_the_requests_of_its_window() {
    let env = common::v1::env(None, None).await;
    let lim = limit(
        &env,
        json!({ "level": "project", "kind": "request_budget", "period": "day", "amount": 2 }),
    )
    .await;
    assert_eq!(lim["description"], "daily request budget of 2 requests");
    assert_eq!(lim["alert_thresholds"], json!([50, 80, 100]));
    for _ in 0..2 {
        assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
        settle(&env).await;
    }
    used(&env, lim["id"].as_str().unwrap(), "2").await;
    let r = ask(&env, &env.key).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert!(
        message(&r).starts_with(
            "Budget used up: the project's daily request budget of 2 requests; it resets at "
        ),
        "{}",
        message(&r)
    );
    let told = limits_of(&r);
    assert!(
        told.iter()
            .any(|l| l.starts_with("\"project.requests.day\";limit=2;remaining=0;")),
        "{told:?}"
    );
}

#[tokio::test]
async fn an_output_token_budget_counts_only_output_tokens() {
    let env = common::v1::env(None, None).await;
    let out = i64::try_from(MOCK_OUTPUT_TOKENS).unwrap();
    let lim = limit(
        &env,
        json!({ "level": "project", "kind": "token_budget", "period": "week", "measure": "output", "amount": 2 * out }),
    )
    .await;
    assert_eq!(
        lim["description"],
        format!("weekly output token budget of {} tokens", 2 * out)
    );
    assert_eq!(lim["measure"], "output");
    let id = lim["id"].as_str().unwrap();
    let r = ask(&env, &env.key).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    settle(&env).await;
    used(&env, id, &out.to_string()).await;
    let r = ask(&env, &env.key).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(
        limits_of(&r)
            .iter()
            .any(|l| l.starts_with("\"project.output_tokens.week\";")),
        "{:?}",
        limits_of(&r)
    );
    settle(&env).await;
    used(&env, id, &(2 * out).to_string()).await;
    assert_eq!(
        ask(&env, &env.key).await.status,
        StatusCode::TOO_MANY_REQUESTS
    );
}

#[tokio::test]
async fn a_rolling_window_frees_its_oldest_hour_as_it_moves() {
    let env = common::v1::env(None, None).await;
    let (secret, key) = key_of(&env, "rolling", json!({})).await;
    let now = env.app.clock.now().replace_nanosecond(400_000_000).unwrap();
    env.app.clock.set(now);
    let hour = OffsetDateTime::from_unix_timestamp(now.unix_timestamp() / 3600 * 3600).unwrap();
    for _ in 0..2 {
        assert_eq!(ask(&env, &secret).await.status, StatusCode::OK);
        settle(&env).await;
    }
    // Its counter starts from the hours it covers, so both requests count.
    let lim = limit(
        &env,
        json!({ "level": "key", "key": key, "kind": "token_budget", "period": "hour", "rolling": 2, "amount": 2 * TOKENS }),
    )
    .await;
    assert_eq!(
        lim["description"],
        format!("token budget of {} tokens over 2 hours", 2 * TOKENS)
    );
    assert_eq!(
        (&lim["resets_at"], &lim["rolling"], &lim["used"]),
        (&Value::Null, &json!(2), &json!((2 * TOKENS).to_string()))
    );
    assert_eq!(at(&lim["window_start"]), hour - time::Duration::HOUR);
    let r = ask(&env, &secret).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    let freed = hour + time::Duration::hours(2);
    assert_eq!(
        message(&r),
        format!(
            "Budget used up: this key's token budget of 56 tokens over 2 hours; its oldest use leaves the window at {}.",
            freed
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap()
        )
    );
    let wait: i64 = r.header("retry-after").unwrap().parse().unwrap();
    assert_eq!(wait, (freed - now).whole_seconds() + 1, "{wait} vs {freed}");
    assert!(
        limits_of(&r)
            .iter()
            .any(|l| l.starts_with("\"key.tokens.2h\";limit=56;remaining=0;")),
        "{:?}",
        limits_of(&r)
    );

    // An hour later its first hour still counts; two hours later it has left the window.
    env.app.clock.set(hour + time::Duration::hours(1));
    assert_eq!(
        ask(&env, &secret).await.status,
        StatusCode::TOO_MANY_REQUESTS
    );
    env.app.clock.set(freed);
    let r = ask(&env, &secret).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
}

#[tokio::test]
async fn a_rolling_counter_is_rebuilt_hour_by_hour() {
    let env = common::v1::env(None, None).await;
    let lim = limit(
        &env,
        json!({ "level": "project", "kind": "token_budget", "period": "day", "rolling": 1, "amount": 10 * TOKENS }),
    )
    .await;
    let id = lim["id"].as_str().unwrap();
    let r = ask(&env, &env.key).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    settle(&env).await;
    env.app.clock.advance(time::Duration::hours(3));
    assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
    settle(&env).await;
    used(&env, id, &(2 * TOKENS).to_string()).await;

    let mut conn = env.services.valkey.conn();
    let keys: Vec<String> = redis::cmd("KEYS")
        .arg(format!("{}lim:*", env.services.valkey_prefix))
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
    // Both hours are back, and the first leaves the window a day after it.
    assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
    settle(&env).await;
    used(&env, id, &(3 * TOKENS).to_string()).await;
    env.app.clock.advance(time::Duration::hours(22));
    used(&env, id, &(2 * TOKENS).to_string()).await;
}

#[tokio::test]
async fn calendar_windows_follow_the_organizations_time_zone_and_reset_settings() {
    let env = common::v1::env(None, None).await;
    let org = format!("/orgs/{}", env.owner.org_id);
    let r = env
        .app
        .call(
            Method::PATCH,
            &org,
            Some(json!({ "limits_time_zone": "Mars/Olympus" })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "limits_time_zone");
    let r = env
        .app
        .call(
            Method::PATCH,
            &org,
            Some(json!({ "limits_time_zone": "Asia/Tokyo" })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["limits_time_zone"], "Asia/Tokyo");

    let lim = limit(
        &env,
        json!({ "level": "project", "kind": "spend_budget", "period": "week", "week_starts_on": "friday", "reset_hour": 9, "amount": "100" }),
    )
    .await;
    let (start, end) = (at(&lim["window_start"]), at(&lim["resets_at"]));
    let tokyo = time::UtcOffset::from_hms(9, 0, 0).unwrap();
    assert_eq!(end - start, time::Duration::weeks(1));
    assert_eq!(
        (
            start.to_offset(tokyo).weekday(),
            start.to_offset(tokyo).hour()
        ),
        (time::Weekday::Friday, 9)
    );
    let now = env.app.clock.now();
    assert!(start <= now && now < end);
    assert_eq!(
        (&lim["week_starts_on"], &lim["reset_hour"]),
        (&json!("friday"), &json!(9))
    );

    // Back to the instance's time zone, UTC here: the same limit's window moves with it.
    env.app
        .call(
            Method::PATCH,
            &org,
            Some(json!({ "limits_time_zone": null })),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    let r = env
        .app
        .get(
            &format!("{}/limits/{}", base(&env), lim["id"].as_str().unwrap()),
            &env.owner.cookie,
        )
        .await;
    let start = at(&r.body["window_start"]);
    assert_eq!((start.weekday(), start.hour()), (time::Weekday::Friday, 9));

    let month = limit(
        &env,
        json!({ "level": "project", "kind": "token_budget", "period": "month", "reset_day": 15, "amount": 1000 }),
    )
    .await;
    assert_eq!(at(&month["window_start"]).day(), 15);
}

#[tokio::test]
async fn window_settings_belong_to_the_windows_they_move() {
    let env = common::v1::env(None, None).await;
    let budget = |more: Value| {
        let mut body =
            json!({ "level": "project", "kind": "spend_budget", "period": "week", "amount": "10" });
        body.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        body
    };
    let e = refused(&env, budget(json!({ "rolling": 3 }))).await;
    assert_eq!(
        (&e["param"], &e["message"]),
        (
            &json!("rolling"),
            &json!("Only hourly and daily budgets roll; give `hour` or `day`.")
        )
    );
    let e = refused(&env, budget(json!({ "measure": "output" }))).await;
    assert_eq!(e["param"], "measure");
    let e = refused(&env, budget(json!({ "week_starts_on": "funday" }))).await;
    assert_eq!(
        (&e["param"], &e["message"]),
        (
            &json!("week_starts_on"),
            &json!("Use a weekday from `monday` to `sunday`.")
        )
    );
    let e = refused(
        &env,
        budget(json!({ "period": "day", "week_starts_on": "sunday" })),
    )
    .await;
    assert_eq!(e["param"], "week_starts_on");
    let e = refused(&env, budget(json!({ "period": "month", "reset_day": 31 }))).await;
    assert_eq!(e["param"], "reset_day");
    let e = refused(&env, budget(json!({ "period": "hour", "rolling": 721 }))).await;
    assert_eq!(e["message"], "A rolling window is 1 to 720 hours.");
    let e = refused(&env, budget(json!({ "period": "fortnight" }))).await;
    assert_eq!(e["param"], "period");

    // Two budgets of one kind and period may count different tokens or windows.
    limit(
        &env,
        json!({ "level": "project", "kind": "token_budget", "period": "day", "amount": 100 }),
    )
    .await;
    limit(&env, json!({ "level": "project", "kind": "token_budget", "period": "day", "measure": "input", "amount": 100 })).await;
    limit(&env, json!({ "level": "project", "kind": "token_budget", "period": "day", "rolling": 2, "amount": 100 })).await;
    let r = env
        .app
        .post(
            &format!("{}/limits", base(&env)),
            json!({ "level": "project", "kind": "token_budget", "period": "day", "measure": "input", "amount": 50 }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
}

#[tokio::test]
async fn a_preview_shows_what_a_limit_would_have_used() {
    let env = common::v1::env(None, None).await;
    for _ in 0..2 {
        assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
    }
    settle(&env).await;
    let r = env
        .app
        .post(
            &format!("{}/limits/preview", base(&env)),
            json!({ "level": "project", "kind": "token_budget", "period": "day", "amount": 100 }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        (&r.body["used"], &r.body["description"]),
        (
            &json!((2 * TOKENS).to_string()),
            &json!("daily token budget of 100 tokens")
        )
    );
    let r = env
        .app
        .post(
            &format!("{}/limits/preview", base(&env)),
            json!({ "level": "project", "kind": "token_budget", "period": "hour", "rolling": 3, "measure": "output", "amount": 100 }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.body["used"], (2 * MOCK_OUTPUT_TOKENS).to_string());
    assert_eq!(r.body["resets_at"], Value::Null);
    let r = env
        .app
        .post(
            &format!("/orgs/{}/limits/preview", env.owner.org_id),
            json!({ "kind": "request_budget", "period": "month", "amount": 10 }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["used"], "2");
    let r = env
        .app
        .post(
            &format!("{}/limits/preview", base(&env)),
            json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": 10 }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.body["used"], Value::Null, "a rate counts only its minute");
    // Nothing was set.
    let r = env
        .app
        .get(&format!("{}/limits", base(&env)), &env.owner.cookie)
        .await;
    assert_eq!(r.body["data"], json!([]));
}

async fn set_zone(env: &Env, zone: Value) {
    env.app
        .call(
            Method::PATCH,
            &format!("/orgs/{}", env.owner.org_id),
            Some(json!({ "limits_time_zone": zone })),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
}

fn tomorrow(env: &Env) -> time::Date {
    env.app.clock.now().date().next_day().unwrap()
}

fn utc(day: time::Date, hour: u8, minute: u8) -> OffsetDateTime {
    day.with_hms(hour, minute, 0).unwrap().assume_utc()
}

#[tokio::test]
async fn a_window_that_starts_on_the_half_hour_leaves_out_what_came_before_it() {
    let env = common::v1::env(None, None).await;
    let day = tomorrow(&env);
    // Midnight in Kolkata is 18:30 UTC.
    set_zone(&env, json!("Asia/Kolkata")).await;
    env.app.clock.set(utc(day, 18, 20));
    assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
    settle(&env).await;
    env.app.clock.set(utc(day, 18, 40));
    let lim = limit(
        &env,
        json!({ "level": "project", "kind": "request_budget", "period": "day", "amount": 1 }),
    )
    .await;
    assert_eq!(at(&lim["window_start"]), utc(day, 18, 30));
    assert_eq!(lim["used"], "0");
    // Its counter is built from the stored usage after 18:30, without the request at 18:20.
    assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
    settle(&env).await;
    let r = ask(&env, &env.key).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
}

// As after an update from a release without quarter hours, which ran at `since`.
async fn quarters_began(env: &Env, since: OffsetDateTime) {
    let pg = &env.app.state.pg;
    sqlx::query("DELETE FROM usage_quarter_hours WHERE quarter < $1")
        .bind(since)
        .execute(pg)
        .await
        .unwrap();
    sqlx::query("UPDATE usage_quarter_hours_since SET since = $1")
        .bind(since)
        .execute(pg)
        .await
        .unwrap();
}

fn request_budget(amount: u32, window: &Value) -> Value {
    let mut body = json!({ "level": "project", "kind": "request_budget", "amount": amount });
    body.as_object_mut()
        .unwrap()
        .extend(window.as_object().unwrap().clone());
    body
}

// Quarter hours are kept since the release that brought them, so on the day it was installed only
// the day's total holds what was used before.
#[tokio::test]
async fn budgets_count_what_was_used_on_the_day_quarter_hours_began() {
    let env = common::v1::env(None, None).await;
    let day = tomorrow(&env);
    set_zone(&env, json!("Europe/Berlin")).await;
    for hour in [8, 9] {
        env.app.clock.set(utc(day, hour, 5));
        assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
        settle(&env).await;
    }
    quarters_began(&env, utc(day, 10, 0)).await;
    env.app.clock.set(utc(day, 10, 20));
    assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
    settle(&env).await;

    for window in [
        json!({ "period": "day" }),
        json!({ "period": "month" }),
        json!({ "period": "day", "rolling": 3 }),
    ] {
        let lim = limit(&env, request_budget(4, &window)).await;
        assert_eq!(lim["used"], "3", "{window}");
    }
    // A window that starts later that day knows only the quarter hours.
    let lim = limit(&env, request_budget(4, &json!({ "period": "hour" }))).await;
    assert_eq!(lim["used"], "1");

    // The counters admission reads are built from the same usage.
    assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
    settle(&env).await;
    let r = ask(&env, &env.key).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
}

// An install set up or updated in the first hour of a UTC day has quarters from that midnight on,
// which hold the whole day.
#[tokio::test]
async fn budgets_count_a_day_whose_quarter_hours_began_at_its_midnight_once() {
    let env = common::v1::env(None, None).await;
    let before = tomorrow(&env);
    let day = before.next_day().unwrap();
    for at in [utc(before, 12, 5), utc(day, 0, 5), utc(day, 1, 5)] {
        env.app.clock.set(at);
        assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
        settle(&env).await;
    }
    quarters_began(&env, utc(day, 0, 0)).await;
    env.app.clock.set(utc(day, 2, 20));

    let midnight = json!({ "period": "hour", "rolling": 3 });
    let lim = limit(&env, request_budget(3, &midnight)).await;
    assert_eq!(at(&lim["window_start"]), utc(day, 0, 0));
    assert_eq!(lim["used"], "2");
    let day_before = json!({ "period": "hour", "rolling": 27 });
    let lim = limit(&env, request_budget(100, &day_before)).await;
    assert_eq!(at(&lim["window_start"]), utc(before, 0, 0));
    assert_eq!(lim["used"], "3");
    // Berlin's day begins within the day before, which is known only as a whole and left out.
    set_zone(&env, json!("Europe/Berlin")).await;
    let lim = limit(&env, request_budget(100, &json!({ "period": "day" }))).await;
    assert!(at(&lim["window_start"]) < utc(day, 0, 0));
    assert_eq!(lim["used"], "2");

    // The counter of the budget from midnight on lets through only what is left of it.
    assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
    settle(&env).await;
    let r = ask(&env, &env.key).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
}

#[tokio::test]
async fn a_window_leaves_out_what_a_clock_that_ran_ahead_recorded_after_it() {
    let env = common::v1::env(None, None).await;
    let day = tomorrow(&env);
    for at in [day + time::Duration::days(2), day] {
        env.app.clock.set(utc(at, 12, 5));
        assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
    }
    env.app.state.in_flight.settled().await;
    let mut limits = Vec::new();
    for (zone, window, counted) in [
        (Value::Null, json!({ "period": "day" }), "1"),
        (Value::Null, json!({ "period": "hour", "rolling": 3 }), "1"),
        (Value::Null, json!({ "period": "total" }), "2"),
        (json!("Europe/Berlin"), json!({ "period": "hour" }), "1"),
    ] {
        set_zone(&env, zone).await;
        let lim = limit(&env, request_budget(100, &window)).await;
        assert_eq!(lim["used"], counted, "{window}, not written yet");
        limits.push((lim["id"].as_str().unwrap().to_owned(), window, counted));
    }
    settle(&env).await;
    for (id, window, counted) in limits {
        let r = env
            .app
            .get(&format!("{}/limits/{id}", base(&env)), &env.owner.cookie)
            .await;
        assert_eq!(r.body["used"], counted, "{window}, written");
    }
}

#[tokio::test]
async fn a_time_zone_that_comes_back_counts_what_was_used_meanwhile() {
    let env = common::v1::env(None, None).await;
    let day = tomorrow(&env);
    env.app.clock.set(utc(day, 12, 0));
    limit(
        &env,
        json!({ "level": "project", "kind": "request_budget", "period": "day", "amount": 2 }),
    )
    .await;
    assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
    settle(&env).await;
    // Tokyo's day began at 15:00 UTC yesterday, so it counts the first request too.
    set_zone(&env, json!("Asia/Tokyo")).await;
    assert_eq!(ask(&env, &env.key).await.status, StatusCode::OK);
    settle(&env).await;
    set_zone(&env, Value::Null).await;
    let r = ask(&env, &env.key).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
}

#[tokio::test]
async fn a_rolling_window_lets_go_of_reservations_from_hours_it_has_left() {
    use crate::limits::admit_alone;
    use kaeso_core::id::RequestId;
    use kaeso_core::limits::WorstCase;
    let env = common::v1::env(None, None).await;
    let day = tomorrow(&env);
    let (_, key) = key_of(&env, "rolling-holds", json!({})).await;
    limit(
        &env,
        json!({ "level": "key", "key": key, "kind": "token_budget", "period": "hour", "rolling": 1, "amount": 100 }),
    )
    .await;
    let worst = WorstCase {
        output: 20,
        tokens: 80,
        nano_usd: 0,
        bounded: true,
        requests: 1,
    };
    env.app.clock.set(utc(day, 10, 58));
    let now = env.app.clock.now();
    assert_eq!(
        admit_alone(&env, &key, now, worst, RequestId::new()).await,
        Ok(())
    );
    let busy = admit_alone(&env, &key, now, worst, RequestId::new())
        .await
        .unwrap_err();
    assert!(
        busy.message
            .contains("nearly used up by requests in progress"),
        "{}",
        busy.message
    );
    // At 11:01 the first request still runs, but what it will use belongs to 10:00, which a
    // window of the last hour no longer counts.
    env.app.clock.set(utc(day, 11, 1));
    let now = env.app.clock.now();
    assert_eq!(
        admit_alone(&env, &key, now, worst, RequestId::new()).await,
        Ok(())
    );
}

#[tokio::test]
async fn a_rolling_budget_says_when_a_request_that_fits_it_can_try_again() {
    use crate::limits::{admit_alone, caller};
    use kaeso_core::id::RequestId;
    use kaeso_core::limits::WorstCase;
    let env = common::v1::env(None, None).await;
    let day = tomorrow(&env);
    let (_, key) = key_of(&env, "rolling-retry", json!({})).await;
    limit(
        &env,
        json!({ "level": "key", "key": key, "kind": "token_budget", "period": "hour", "rolling": 2, "amount": 100 }),
    )
    .await;
    let worst = |tokens| WorstCase {
        output: 0,
        tokens,
        nano_usd: 0,
        bounded: true,
        requests: 1,
    };
    env.app.clock.set(utc(day, 10, 30));
    let at = env.app.clock.now();
    let first = RequestId::new();
    assert_eq!(admit_alone(&env, &key, at, worst(60), first).await, Ok(()));
    let ids = (
        env.owner
            .org_id
            .parse::<kaeso_core::id::OrgId>()
            .unwrap()
            .uuid(),
        env.project
            .parse::<kaeso_core::id::ProjectId>()
            .unwrap()
            .uuid(),
        key.parse::<kaeso_core::id::ApiKeyId>().unwrap().uuid(),
    );
    kaeso_server::services::limits::charge(
        &env.app.state,
        &caller(ids.0, ids.1, ids.2),
        kaeso_core::limits::Target::new(uuid::Uuid::nil(), "", ""),
        None,
        (&first.to_string(), at),
        kaeso_server::services::limits::Charge {
            tokens: 60,
            input: 60,
            output: 0,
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
    // 60 more doesn't fit beside the 60 used, but will once 10:00 leaves the window at 12:00.
    let later = admit_alone(&env, &key, at, worst(60), RequestId::new())
        .await
        .unwrap_err();
    assert_eq!(
        later.retry_after,
        Some(std::time::Duration::from_secs(90 * 60))
    );
    assert!(
        later.message.starts_with("Budget used up: "),
        "{}",
        later.message
    );
    // More than the whole budget never fits.
    let never = admit_alone(&env, &key, at, worst(150), RequestId::new())
        .await
        .unwrap_err();
    assert_eq!(never.retry_after, None);
}

async fn admit_held(
    env: &Env,
    key: &str,
    at: OffsetDateTime,
    tokens: i64,
    timeout: std::time::Duration,
) -> Result<
    (
        kaeso_core::id::RequestId,
        kaeso_server::model_api::hooks::Reservation,
    ),
    kaeso_server::model_api::hooks::Refusal,
> {
    use kaeso_server::model_api::hooks::{Admission, Limits};
    let ids = (
        env.owner
            .org_id
            .parse::<kaeso_core::id::OrgId>()
            .unwrap()
            .uuid(),
        env.project
            .parse::<kaeso_core::id::ProjectId>()
            .unwrap()
            .uuid(),
        key.parse::<kaeso_core::id::ApiKeyId>().unwrap().uuid(),
    );
    let request_id = kaeso_core::id::RequestId::new();
    let admission = Admission {
        request_id,
        caller: crate::limits::caller(ids.0, ids.1, ids.2),
        catalogue_model_id: uuid::Uuid::nil(),
        model_id: String::new(),
        further: Vec::new(),
        provider: Default::default(),
        kind: kaeso_kpp::RequestKind::Generate,
        at,
        timeout,
        spend_bounded: true,
        worst: kaeso_core::limits::WorstCase {
            output: 0,
            tokens,
            nano_usd: 0,
            bounded: true,
            requests: 1,
        },
        unpriced: None,
        sends_audio: false,
        runs_searches: false,
        session: None,
    };
    kaeso_server::services::limits::ValkeyLimits
        .admit(&env.app.state, &admission)
        .await
        .map(|held| (request_id, held))
}

#[tokio::test]
async fn a_batch_holds_a_rolling_budget_until_it_settles_however_long_it_runs() {
    let env = common::v1::env(None, None).await;
    let day = tomorrow(&env);
    let (_, key) = key_of(&env, "rolling-batch", json!({})).await;
    limit(
        &env,
        json!({ "level": "key", "key": key, "kind": "token_budget", "period": "hour", "rolling": 1, "amount": 100 }),
    )
    .await;
    let day_long = std::time::Duration::from_secs(25 * 3600);
    env.app.clock.set(utc(day, 10, 50));
    let (id, held) = admit_held(&env, &key, env.app.clock.now(), 80, day_long)
        .await
        .unwrap();
    kaeso_server::services::limits::note_batch_hold(&env.app.state, &id.to_string(), &held).await;
    // Its results are charged when they settle, so at 11:30 it still holds the window.
    env.app.clock.set(utc(day, 11, 30));
    let refused = admit_held(
        &env,
        &key,
        env.app.clock.now(),
        80,
        std::time::Duration::from_secs(60),
    )
    .await
    .unwrap_err();
    assert!(
        refused
            .message
            .contains("nearly used up by requests in progress"),
        "{}",
        refused.message
    );
}

#[tokio::test]
async fn a_time_zone_edit_that_leaves_the_window_in_place_keeps_what_is_held() {
    let env = common::v1::env(None, None).await;
    let day = tomorrow(&env);
    let (_, key) = key_of(&env, "zone-holds", json!({})).await;
    limit(
        &env,
        json!({ "level": "key", "key": key, "kind": "token_budget", "period": "day", "amount": 100 }),
    )
    .await;
    env.app.clock.set(utc(day, 12, 0));
    let ten_minutes = std::time::Duration::from_secs(600);
    admit_held(&env, &key, env.app.clock.now(), 80, ten_minutes)
        .await
        .unwrap();
    // UTC by choice instead of the instance's UTC: the same day, so the same reservations.
    set_zone(&env, json!("UTC")).await;
    let refused = admit_held(&env, &key, env.app.clock.now(), 80, ten_minutes)
        .await
        .unwrap_err();
    assert!(
        refused
            .message
            .contains("nearly used up by requests in progress"),
        "{}",
        refused.message
    );
}

// Berlin's 31 October 2027 has 25 hours and ends its month: 02:30 comes twice, and both the day
// and the month end at 23:00 UTC, an hour later than the day before.
#[tokio::test]
async fn every_request_counts_once_in_its_day_and_month_where_the_clocks_change() {
    let env = common::v1::env(None, None).await;
    env.app.clock.set(datetime!(2027-10-30 21:50 UTC));
    // The setup's requests left the session in the cache as it was ten months before.
    let sessions: Vec<Vec<u8>> = sqlx::query_scalar(
        "UPDATE sessions SET expires_at = '2100-01-01', last_used_at = '2027-10-30' RETURNING token_hash",
    )
    .fetch_all(&env.app.state.pg)
    .await
    .unwrap();
    kaeso_server::auth::sessions::forget(&env.app.state, &sessions).await;
    set_zone(&env, json!("Europe/Berlin")).await;
    let (secret, key) = key_of(&env, "autumn", json!({})).await;
    let mut ids = Vec::new();
    for period in ["day", "month"] {
        let lim = limit(
            &env,
            json!({ "level": "key", "key": key, "kind": "token_budget", "period": period, "amount": 1000 * TOKENS }),
        )
        .await;
        ids.push(lim["id"].as_str().unwrap().to_owned());
    }
    let counted = async |day: i64, month: i64| {
        used(&env, &ids[0], &(day * TOKENS).to_string()).await;
        used(&env, &ids[1], &(month * TOKENS).to_string()).await;
    };
    for (now, day, month) in [
        (datetime!(2027-10-30 21:50 UTC), 1, 1),
        (datetime!(2027-10-30 22:10 UTC), 1, 2),
        (datetime!(2027-10-31 00:30 UTC), 2, 3),
        (datetime!(2027-10-31 01:30 UTC), 3, 4),
        (datetime!(2027-10-31 22:50 UTC), 4, 5),
        (datetime!(2027-10-31 23:10 UTC), 1, 1),
    ] {
        env.app.clock.set(now);
        assert_eq!(ask(&env, &secret).await.status, StatusCode::OK, "{now}");
        settle(&env).await;
        counted(day, month).await;
        // Counted again from the stored usage, it is the same.
        crate::limits::lose_valkey(&env).await;
        counted(day, month).await;
    }
    let r = env
        .app
        .get(
            &format!("{}/limits/{}", base(&env), ids[1]),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(at(&r.body["window_start"]), datetime!(2027-10-31 23:00 UTC));
    assert_eq!(at(&r.body["resets_at"]), datetime!(2027-11-30 23:00 UTC));
    let stored: i64 = sqlx::query_scalar(
        "SELECT sum(requests)::bigint FROM usage_daily WHERE api_key_id IS NOT NULL",
    )
    .fetch_one(&env.app.state.pg)
    .await
    .unwrap();
    assert_eq!(stored, 6);
}
