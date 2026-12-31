#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;
use crate::overview::{Used, add, env, env_at, get, org, ten, weeks_ago};
use crate::overview_needs::{Reader, one_of_each};

use axum::http::StatusCode;
use common::uuid;
use common::v1::Env;
use serde_json::{Value, json};
use time::Duration;
use time::macros::datetime;

const TODAY: &str = "/me/today";

fn of<'a>(today: &'a Value, org: &str) -> Option<&'a Value> {
    let orgs = today["organizations"].as_array().unwrap();
    orgs.iter().find(|o| o["org_id"] == org)
}

async fn second_org(env: &Env) -> String {
    let body = json!({ "name": "Side project" });
    let r = env.app.post("/me/orgs", body, Some(&env.owner.cookie));
    let made = r.await.expect_status(StatusCode::CREATED).body;
    made["id"].as_str().unwrap().to_owned()
}

async fn require_2fa(env: &Env, org: &str) {
    sqlx::query("UPDATE organizations SET require_2fa = true WHERE id = $1")
        .bind(uuid(org))
        .execute(&env.app.state.pg)
        .await
        .unwrap();
}

#[tokio::test]
async fn it_says_what_each_organizations_overview_says() {
    let env = env().await;
    let p = env.project.as_str();
    for weeks in 1..=8 {
        let used = Used {
            project: p,
            at: weeks_ago(weeks) + Duration::hours(9),
            requests: 10 * weeks,
            errors: weeks,
            cost: "1.5",
        };
        add(&env, &[used]).await;
    }
    one_of_each(&env).await;
    let other = second_org(&env).await;

    let mine = get(&env, TODAY, &env.owner.cookie).await;
    assert_eq!(mine["at"], "2026-12-28T14:20:00Z");
    assert_eq!(
        (&mine["day"], &mine["time_zone"]),
        (&json!("2026-12-28"), &json!("UTC"))
    );
    assert_eq!(mine["organizations"].as_array().unwrap().len(), 2);

    for path in [org(&env), format!("/orgs/{other}/overview")] {
        let whole = get(&env, &path, &env.owner.cookie).await;
        let id = path.split('/').nth(2).unwrap();
        let brief = of(&mine, id).unwrap();
        assert_eq!(brief["currency"], whole["currency"]);
        let (today, month) = (&whole["today"], &whole["month"]);
        assert_eq!(brief["today"]["so_far"], today["so_far"], "{path}");
        assert_eq!(brief["today"]["usual_by_now"], today["usual"]["by_now"]);
        assert_eq!(brief["today"]["usual_day"], today["usual"]["whole_day"]);
        for figure in ["requests", "cost", "projected_cost", "budget"] {
            assert_eq!(brief["month"][figure], month[figure], "{path}: {figure}");
        }
        assert_eq!(brief["needs"]["total"], whole["needs"]["total"]);
        let (listed, all) = (&brief["needs"]["data"], whole["needs"]["data"].as_array());
        let first: Vec<&Value> = all.unwrap().iter().take(10).collect();
        assert_eq!(listed, &json!(first), "{path}");
    }

    let first = of(&mine, &env.owner.org_id).unwrap();
    assert!(first["today"]["usual_by_now"]["requests"].as_u64().unwrap() > 0);
    let hours = first["today"]["hours"]["requests"].as_array().unwrap();
    assert_eq!(hours.len(), 15, "to the hour that runs");
    let sum: u64 = hours.iter().map(|h| h.as_u64().unwrap()).sum();
    assert_eq!(json!(sum), first["today"]["so_far"]["requests"]);
    let failed = &first["today"]["hours"]["errors"];
    assert_eq!((&hours[10], &failed[10]), (&json!(100), &json!(60)));
}

#[tokio::test]
async fn it_shows_a_member_no_more_than_the_overview_does() {
    let env = env().await;
    one_of_each(&env).await;
    let reader = Reader::join(&env).await;
    reader.may(&env, &[], &["limits.view"]).await;
    let mine = get(&env, TODAY, &reader.cookie).await;
    let own = of(&mine, &env.owner.org_id).unwrap();
    assert_eq!((&own["today"], &own["month"]), (&Value::Null, &Value::Null));
    let whole = get(&env, &org(&env), &reader.cookie).await;
    assert_eq!(own["needs"], whole["needs"]);
    assert_eq!(own["needs"]["data"][0]["kind"], "budget");

    // Usage without costs.
    reader.may(&env, &["usage.org.view"], &[]).await;
    let mine = get(&env, TODAY, &reader.cookie).await;
    let own = of(&mine, &env.owner.org_id).unwrap();
    assert!(own["today"]["so_far"]["requests"].as_u64().unwrap() > 0);
    assert_eq!(own["today"]["so_far"]["cost"], Value::Null);
    assert_eq!(own["today"]["hours"]["cost"], Value::Null);
    assert_eq!(
        (&own["month"]["cost"], &own["month"]["budget"]),
        (&Value::Null, &Value::Null)
    );
}

#[tokio::test]
async fn it_names_no_organization_the_person_is_no_member_of() {
    let env = env().await;
    let reader = Reader::join(&env).await;
    let other = second_org(&env).await;
    let ids = |today: &Value| -> Vec<String> {
        let orgs = today["organizations"].as_array().unwrap().iter();
        orgs.map(|o| o["org_id"].as_str().unwrap().to_owned())
            .collect()
    };
    let own = get(&env, TODAY, &reader.cookie).await;
    assert_eq!(ids(&own), std::slice::from_ref(&env.owner.org_id));
    assert!(!own.to_string().contains("Side project"));
    let owners = ids(&get(&env, TODAY, &env.owner.cookie).await);
    assert!(owners.contains(&other), "{owners:?}");
}

#[tokio::test]
async fn its_day_is_one_of_the_installs_time_zone() {
    // 0:30 on 15 July in Berlin, still 14 July in UTC.
    let env = env_at("Europe/Berlin", datetime!(2026-07-14 22:30 UTC)).await;
    let p = env.project.as_str();
    let midnight = datetime!(2026-07-14 22:00 UTC);
    let quarter = Duration::minutes(15);
    let used = [midnight - quarter, midnight, midnight + quarter].map(|at| ten(p, at));
    add(&env, &used).await;
    let mine = get(&env, TODAY, &env.owner.cookie).await;
    assert_eq!(
        (&mine["time_zone"], &mine["day"]),
        (&json!("Europe/Berlin"), &json!("2026-07-15"))
    );
    assert_eq!(mine["starts_at"], "2026-07-14T22:00:00Z");
    assert_eq!(mine["ends_at"], "2026-07-15T22:00:00Z");
    let own = of(&mine, &env.owner.org_id).unwrap();
    assert_eq!(own["today"]["so_far"]["requests"], 20);
    assert_eq!(own["today"]["hours"]["requests"], json!([20]));
    let whole = get(&env, &org(&env), &env.owner.cookie).await;
    for figure in ["requests", "cost", "projected_cost"] {
        assert_eq!(own["month"][figure], whole["month"][figure], "{figure}");
    }
}

#[tokio::test]
async fn an_organization_that_refuses_the_session_is_left_out() {
    let env = env().await;
    let cookie = &env.owner.cookie;
    assert!(of(&get(&env, TODAY, cookie).await, &env.owner.org_id).is_some());
    require_2fa(&env, &env.owner.org_id).await;
    let r = env.app.get(&org(&env), cookie).await;
    assert!(r.status.is_client_error(), "{:?}", r.body);
    assert_eq!(get(&env, TODAY, cookie).await["organizations"], json!([]));
}

#[tokio::test]
async fn only_a_session_reads_it() {
    let env = env().await;
    let r = env.app.get(TODAY, "").await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{:?}", r.body);
}
