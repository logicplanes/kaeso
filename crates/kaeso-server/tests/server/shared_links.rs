#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

// Read-only links to usage, member stats and budgets that people without an account can open.

use crate::common;

use axum::http::{Method, StatusCode};
use common::uuid;
use common::v1::Env;
use kaeso_core::clock::Clock;
use kaeso_testkit::webhooks::MockReceiver;
use serde_json::{Value, json};

const LOOPBACK: (&str, &str) = ("KAESO_WEBHOOKS_ALLOWED_NETWORKS", "127.0.0.0/8");

async fn env() -> Env {
    common::v1::env(None, Some(&[LOOPBACK])).await
}

fn links(env: &Env) -> String {
    format!("/orgs/{}/shared-links", env.owner.org_id)
}

async fn allow(env: &Env, allow: &str, max_days: Value) {
    let r = env
        .app
        .call(
            Method::PUT,
            &format!("/orgs/{}/security/shared-links", env.owner.org_id),
            Some(json!({ "allow": allow, "max_days": max_days })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
}

async fn share(env: &Env, cookie: &str, body: Value) -> common::Resp {
    env.app.post(&links(env), body, Some(cookie)).await
}

async fn made(env: &Env, body: Value) -> (String, String) {
    let r = share(env, &env.owner.cookie, body).await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let url = r.body["url"].as_str().unwrap();
    let token = url.rsplit_once("/share/").unwrap().1.to_owned();
    (r.body["link"]["id"].as_str().unwrap().to_owned(), token)
}

async fn open(env: &Env, token: &str, cookie: Option<&str>) -> common::Resp {
    env.app
        .call(Method::GET, &format!("/share/{token}"), None, cookie)
        .await
}

async fn spend(env: &Env, day: &str, model: &str, requests: i64, cost: &str) {
    let format = time::macros::format_description!("[year]-[month]-[day]");
    kaeso_store::pg::limits::add_usage(
        &env.app.state.pg,
        &[kaeso_store::pg::limits::UsageRow {
            day: time::Date::parse(day, &format).unwrap(),
            quarter: None,
            org_id: uuid(&env.owner.org_id),
            project_id: uuid(&env.project),
            user_id: Some(uuid(&env.owner.user_id)),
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
            input_tokens: 100,
            output_tokens: 10,
            cache_read_tokens: 0,
            cache_write_tokens: 0,
            reasoning_tokens: 0,
            cost: cost.parse().unwrap(),
            media: Default::default(),
        }],
    )
    .await
    .unwrap();
}

fn today(env: &Env) -> String {
    env.app.clock.now().date().to_string()
}

fn breakdown<'a>(view: &'a Value, by: &str) -> &'a Vec<Value> {
    view["breakdowns"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["by"] == by)
        .unwrap_or_else(|| panic!("no {by} in {view:?}"))["rows"]
        .as_array()
        .unwrap()
}

#[tokio::test]
async fn anyone_with_the_link_sees_the_live_usage_without_what_it_hides() {
    let env = env().await;
    allow(&env, "anyone", json!(90)).await;
    let day = today(&env);
    spend(&env, &day, "gpt-4o", 7, "1.5").await;
    let (id, token) = made(
        &env,
        json!({
            "kind": "analytics", "project": env.project, "audience": "anyone",
            "days": 7, "expires_in_days": 30, "hide_members": true, "metric": "tokens",
        }),
    )
    .await;

    let r = open(&env, &token, None).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.headers.get("x-robots-tag").unwrap(), "noindex, nofollow");
    let v = &r.body;
    assert_eq!(v["kind"], "analytics");
    assert_eq!(v["title"], "Checkout usage");
    assert_eq!(
        (&v["organization"], &v["project"]),
        (&json!("Acme"), &json!("Checkout"))
    );
    assert_eq!(
        (v["live"].as_bool(), &v["metric"]),
        (Some(true), &json!("tokens"))
    );
    assert_eq!(v["to"], day.as_str());
    assert_eq!(v["costs"], false);
    assert_eq!(v["made_with_kaeso"], true);
    assert_eq!(v["days"][0]["key"], day.as_str());
    assert_eq!(v["days"][0]["requests"], 7);
    assert_eq!(v["days"][0]["cost"], Value::Null);
    assert_eq!(breakdown(v, "model")[0]["key"], "openai/gpt-4o");
    let member = &breakdown(v, "member")[0];
    assert_eq!(
        (&member["name"], &member["number"]),
        (&Value::Null, &json!(1))
    );
    assert_eq!(member["key"], Value::Null, "no ids of people");

    let listed = env.app.get(&links(&env), &env.owner.cookie).await;
    let row = &listed.body["data"][0];
    assert_eq!((&row["id"], &row["views"]), (&json!(id), &json!(1)));
    assert!(row["last_opened_at"].is_string());
    assert!(row.get("url").is_none(), "the address isn't listed");
    assert_eq!(row["can_copy"], true);
    let audit = env
        .app
        .get(
            &format!("/orgs/{}/audit-log", env.owner.org_id),
            &env.owner.cookie,
        )
        .await;
    let actions: Vec<&str> = audit.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["action"].as_str().unwrap())
        .collect();
    assert!(
        actions.contains(&"shared_link.create") && actions.contains(&"shared_link.open"),
        "{actions:?}"
    );
    env.app.state.in_flight.settled().await;
    assert!(
        r.body.to_string().find(&token).is_none(),
        "the view never repeats its token"
    );
}

#[tokio::test]
async fn costs_show_only_when_asked_for_by_someone_who_sees_them() {
    let env = env().await;
    spend(&env, &today(&env), "gpt-4o", 2, "0.75").await;
    let (_, token) = made(
        &env,
        json!({ "kind": "project_card", "project": env.project, "show_costs": true, "expires_in_days": 7 }),
    )
    .await;
    let r = open(&env, &token, Some(&env.owner.cookie)).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["costs"], true);
    assert_eq!(r.body["days"][0]["cost"], "0.75");
    assert_eq!(r.body["title"], "Checkout summary");

    // A member sees their own usage, but not its cost.
    let (eve, eve_id) = common::join(
        &env.app,
        &env.owner,
        json!({ "email": "eve@example.com", "role": "member" }),
        "Eve",
    )
    .await;
    let mine = json!({ "kind": "member", "member": eve_id, "expires_in_days": 7 });
    let refused = share(
        &env,
        &eve,
        json!({ "kind": "member", "member": eve_id, "show_costs": true, "expires_in_days": 7 }),
    )
    .await;
    assert_eq!(
        refused.status,
        StatusCode::BAD_REQUEST,
        "{:?}",
        refused.body
    );
    assert_eq!(refused.body["error"]["param"], "show_costs");
    let ok = share(&env, &eve, mine).await;
    assert_eq!(ok.status, StatusCode::CREATED, "{:?}", ok.body);
    assert_eq!(ok.body["link"]["title"], "Eve's usage");
    let others = share(
        &env,
        &eve,
        json!({ "kind": "member", "member": env.owner.user_id, "expires_in_days": 7 }),
    )
    .await;
    assert_eq!(others.status, StatusCode::FORBIDDEN, "{:?}", others.body);
    let project = share(
        &env,
        &eve,
        json!({ "kind": "analytics", "project": env.project, "expires_in_days": 7 }),
    )
    .await;
    assert_eq!(project.status, StatusCode::FORBIDDEN, "not in the project");
}

#[tokio::test]
async fn members_only_links_need_a_members_session_and_the_policy_holds() {
    let env = env().await;
    let (_, token) = made(&env, json!({ "kind": "analytics", "expires_in_days": 30 })).await;
    let r = open(&env, &token, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{:?}", r.body);
    assert_eq!(
        r.body["error"]["message"],
        "This link is for the organization's members; sign in to see it."
    );
    assert_eq!(
        open(&env, &token, Some(&env.owner.cookie)).await.status,
        StatusCode::OK
    );
    assert_eq!(
        open(&env, &token, Some(&env.owner.cookie)).await.body["project"],
        Value::Null
    );

    // The default policy allows members only, and links that last at most 90 days.
    let public = share(
        &env,
        &env.owner.cookie,
        json!({ "kind": "analytics", "audience": "anyone", "expires_in_days": 7 }),
    )
    .await;
    assert_eq!(public.status, StatusCode::FORBIDDEN, "{:?}", public.body);
    let forever = share(&env, &env.owner.cookie, json!({ "kind": "analytics" })).await;
    assert_eq!(forever.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        forever.body["error"]["message"],
        "The organization allows at most 90 days."
    );
    allow(&env, "anyone", Value::Null).await;
    let (_, public) = made(&env, json!({ "kind": "analytics", "audience": "anyone" })).await;
    assert_eq!(open(&env, &public, None).await.status, StatusCode::OK);

    // Tightened again, the public link needs a member; turned off, no link works.
    allow(&env, "members", json!(30)).await;
    assert_eq!(
        open(&env, &public, None).await.status,
        StatusCode::UNAUTHORIZED
    );
    allow(&env, "off", json!(30)).await;
    assert_eq!(
        open(&env, &public, Some(&env.owner.cookie)).await.status,
        StatusCode::NOT_FOUND
    );
    let off = share(
        &env,
        &env.owner.cookie,
        json!({ "kind": "analytics", "expires_in_days": 7 }),
    )
    .await;
    assert_eq!(off.status, StatusCode::FORBIDDEN);

    // Nor while the install turns shared links off.
    allow(&env, "anyone", json!(90)).await;
    let r = env
        .app
        .call(
            Method::PATCH,
            "/instance/settings",
            Some(json!({ "shared_links": false, "share_mark": false })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        (&r.body["shared_links"], &r.body["share_mark"]),
        (&json!(false), &json!(false))
    );
    assert_eq!(
        open(&env, &public, None).await.status,
        StatusCode::NOT_FOUND
    );
    env.app
        .call(
            Method::PATCH,
            "/instance/settings",
            Some(json!({ "shared_links": true })),
            Some(&env.owner.cookie),
        )
        .await;
    let back = open(&env, &public, None).await;
    assert_eq!(back.status, StatusCode::OK);
    assert_eq!(back.body["made_with_kaeso"], false);
}

#[tokio::test]
async fn a_members_only_link_needs_a_console_session_that_meets_the_organizations_sign_in_rules() {
    let env = env().await;
    let org = env.owner.org_id.clone();
    let (_, token) = made(&env, json!({ "kind": "analytics", "expires_in_days": 30 })).await;
    let elsewhere = env
        .app
        .post(
            "/me/orgs",
            json!({ "name": "Elsewhere" }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let project = common::create_project(&env.app, &elsewhere, &env.owner.cookie, "Side").await;
    let mut keys = Vec::new();
    for (org, project) in [(&elsewhere, &project), (&org, &env.project)] {
        keys.push(
            env.app
                .post(
                    &format!("/orgs/{org}/projects/{project}/keys"),
                    json!({ "name": "script", "access": "both" }),
                    Some(&env.owner.cookie),
                )
                .await
                .expect_status(StatusCode::CREATED)
                .body["secret"]
                .as_str()
                .unwrap()
                .to_owned(),
        );
    }
    for key in &keys {
        let r = env
            .app
            .with_key(Method::GET, &format!("/share/{token}"), None, key)
            .await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{:?}", r.body);
        assert_eq!(
            r.body["error"]["message"],
            "This link is for the organization's members; sign in to see it."
        );
    }
    assert_eq!(
        open(&env, &token, Some(&env.owner.cookie)).await.status,
        StatusCode::OK
    );

    let r = env
        .app
        .call(
            Method::PUT,
            &format!("/orgs/{org}/security/require-2fa"),
            Some(json!({ "enabled": true })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let r = open(&env, &token, Some(&env.owner.cookie)).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    assert_eq!(
        r.body["error"]["message"],
        "This organization requires two-factor authentication; set it up, then sign in again."
    );
    assert_eq!(r.body["error"]["type"], "permission_denied", "{:?}", r.body);
}

#[tokio::test]
async fn whoever_has_a_link_learns_what_became_of_it_and_a_guess_nothing() {
    let env = env().await;
    allow(&env, "anyone", json!(90)).await;
    let (_, soon) = made(
        &env,
        json!({ "kind": "analytics", "audience": "anyone", "expires_in_days": 1 }),
    )
    .await;
    let (id, revoked) = made(
        &env,
        json!({ "kind": "analytics", "audience": "anyone", "expires_in_days": 30 }),
    )
    .await;
    let r = env
        .app
        .call(
            Method::DELETE,
            &format!("{}/{id}", links(&env)),
            None,
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);
    env.app.clock.advance(time::Duration::days(2));
    for (token, says) in [
        (
            soon.as_str(),
            "This shared link has expired; ask whoever sent it for a new one.",
        ),
        (
            revoked.as_str(),
            "This shared link was turned off; ask whoever sent it for a new one.",
        ),
        (
            "not-a-token",
            "This shared link doesn't exist, has expired or was revoked.",
        ),
    ] {
        for path in ["", "/image.png", "/picture"] {
            let r = env
                .app
                .call(Method::GET, &format!("/share/{token}{path}"), None, None)
                .await;
            assert_eq!(r.status, StatusCode::NOT_FOUND, "{token}{path}");
            assert_eq!(r.body["error"]["message"], says);
        }
    }
    let listed = env.app.get(&links(&env), &env.owner.cookie).await;
    assert_eq!(listed.body["data"], json!([]));
}

#[tokio::test]
async fn a_link_stops_when_its_maker_can_no_longer_see_it_and_only_they_or_a_manager_revoke_it() {
    let env = env().await;
    allow(&env, "anyone", json!(90)).await;
    let (dev, dev_id) = common::join(
        &env.app,
        &env.owner,
        json!({ "email": "dev@example.com", "role": "developer" }),
        "Dev",
    )
    .await;
    let r = share(
        &env,
        &dev,
        json!({ "kind": "analytics", "audience": "anyone", "expires_in_days": 7 }),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let token = r.body["url"]
        .as_str()
        .unwrap()
        .rsplit_once("/share/")
        .unwrap()
        .1
        .to_owned();
    let (owners, _) = made(&env, json!({ "kind": "analytics", "expires_in_days": 7 })).await;

    // A maker without `usage.share.manage` sees and revokes only their own links.
    let theirs = env.app.get(&links(&env), &dev).await;
    assert_eq!(theirs.body["data"].as_array().unwrap().len(), 1);
    let r = env
        .app
        .call(
            Method::DELETE,
            &format!("{}/{owners}", links(&env)),
            None,
            Some(&dev),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    assert_eq!(
        env.app.get(&links(&env), &env.owner.cookie).await.body["data"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    assert_eq!(open(&env, &token, None).await.status, StatusCode::OK);
    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("/orgs/{}/members/{dev_id}", env.owner.org_id),
            Some(json!({ "role": "member" })),
            Some(&env.owner.cookie),
        )
        .await;
    assert!(r.status.is_success(), "{:?}", r.body);
    assert_eq!(
        open(&env, &token, None).await.status,
        StatusCode::NOT_FOUND,
        "a member can't see the org's usage"
    );
    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("/orgs/{}/members/{dev_id}", env.owner.org_id),
            Some(json!({ "role": "developer" })),
            Some(&env.owner.cookie),
        )
        .await;
    assert!(r.status.is_success(), "{:?}", r.body);
    assert_eq!(open(&env, &token, None).await.status, StatusCode::OK);
    let r = env
        .app
        .call(
            Method::DELETE,
            &format!("/orgs/{}/members/{dev_id}", env.owner.org_id),
            None,
            Some(&env.owner.cookie),
        )
        .await;
    assert!(r.status.is_success(), "{:?}", r.body);
    assert_eq!(
        open(&env, &token, None).await.status,
        StatusCode::NOT_FOUND,
        "the maker left"
    );
}

#[tokio::test]
async fn a_snapshot_keeps_the_numbers_it_was_made_with() {
    let env = env().await;
    let day = today(&env);
    spend(&env, &day, "gpt-4o", 3, "1").await;
    let (_, frozen) = made(
        &env,
        json!({ "kind": "analytics", "project": env.project, "live": false, "from": day, "to": day, "expires_in_days": 7, "show_costs": true }),
    )
    .await;
    let (_, live) = made(
        &env,
        json!({ "kind": "analytics", "project": env.project, "days": 1, "expires_in_days": 7 }),
    )
    .await;
    spend(&env, &day, "gpt-4o", 5, "2").await;
    let kept = open(&env, &frozen, Some(&env.owner.cookie)).await;
    assert_eq!(
        (
            kept.body["live"].as_bool(),
            &kept.body["days"][0]["requests"]
        ),
        (Some(false), &json!(3))
    );
    assert_eq!(kept.body["days"][0]["cost"], "1");
    let now = open(&env, &live, Some(&env.owner.cookie)).await;
    assert_eq!(now.body["days"][0]["requests"], 8);

    let wrong = share(
        &env,
        &env.owner.cookie,
        json!({ "kind": "analytics", "live": false, "from": day, "expires_in_days": 7 }),
    )
    .await;
    assert_eq!(wrong.status, StatusCode::BAD_REQUEST);
    assert_eq!(wrong.body["error"]["param"], "from");
}

#[tokio::test]
async fn a_budget_link_shows_the_projects_limits_and_spend_budgets_only_with_costs() {
    let env = env().await;
    for body in [
        json!({ "level": "project", "kind": "spend_budget", "period": "month", "amount": "50" }),
        json!({ "level": "project", "kind": "token_budget", "period": "day", "rolling": 7, "measure": "output", "amount": 100000 }),
        json!({ "level": "member", "user": env.owner.user_id, "kind": "request_rate", "period": "minute", "amount": 60 }),
    ] {
        let r = env
            .app
            .post(
                &format!("/orgs/{}/projects/{}/limits", env.owner.org_id, env.project),
                body,
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    }
    let (_, plain) = made(&env, json!({ "kind": "budget", "project": env.project, "expires_in_days": 7, "hide_members": true })).await;
    let r = open(&env, &plain, Some(&env.owner.cookie)).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let kinds: Vec<&str> = r.body["limits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds.len(), 2, "{kinds:?}");
    assert!(!kinds.contains(&"spend_budget"));
    let tokens = r.body["limits"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["kind"] == "token_budget")
        .unwrap();
    assert_eq!(
        (
            &tokens["period"],
            &tokens["rolling"],
            &tokens["measure"],
            &tokens["resets_at"]
        ),
        (&json!("day"), &json!(7), &json!("output"), &Value::Null)
    );
    let member = r.body["limits"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["level"] == "member")
        .unwrap();
    assert_eq!(
        (&member["name"], &member["number"]),
        (&Value::Null, &json!(1))
    );
    let (_, priced) = made(&env, json!({ "kind": "budget", "project": env.project, "expires_in_days": 7, "show_costs": true })).await;
    let r = open(&env, &priced, Some(&env.owner.cookie)).await;
    let spend = r.body["limits"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["kind"] == "spend_budget")
        .unwrap();
    assert_eq!(
        (&spend["amount"], &spend["used"]),
        (&json!("50"), &json!("0"))
    );
    let member = r.body["limits"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["level"] == "member")
        .unwrap();
    assert_eq!(member["name"], "Owner");

    let missing = share(
        &env,
        &env.owner.cookie,
        json!({ "kind": "budget", "expires_in_days": 7 }),
    )
    .await;
    assert_eq!(missing.status, StatusCode::BAD_REQUEST);
    assert_eq!(missing.body["error"]["param"], "project");
    let kind = share(
        &env,
        &env.owner.cookie,
        json!({ "kind": "logs", "expires_in_days": 7 }),
    )
    .await;
    assert_eq!(
        kind.body["error"]["message"],
        "`logs` is not one of analytics, member, budget, project_card."
    );
}

#[tokio::test]
async fn the_preview_is_an_image_and_a_members_only_link_shows_no_numbers_in_it() {
    let env = env().await;
    allow(&env, "anyone", json!(90)).await;
    spend(&env, &today(&env), "gpt-4o", 3, "1").await;
    let (_, public) = made(
        &env,
        json!({ "kind": "analytics", "audience": "anyone", "expires_in_days": 7 }),
    )
    .await;
    let (_, members) = made(&env, json!({ "kind": "analytics", "expires_in_days": 7 })).await;
    let mut sizes = Vec::new();
    for token in [&public, &members] {
        let req = axum::http::Request::get(format!("/platform/v1/share/{token}/image.png"))
            .body(axum::body::Body::empty())
            .unwrap();
        let (status, headers, png) = env.app.raw_bytes(req).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers.get("content-type").unwrap(), "image/png");
        assert_eq!(
            headers.get("cache-control").unwrap(),
            "private, max-age=600"
        );
        assert_eq!(&png[1..4], b"PNG");
        sizes.push(png.len());
    }
    assert_ne!(
        sizes[0], sizes[1],
        "the public link's chart differs from the plain cover"
    );
    let listed = env.app.get(&links(&env), &env.owner.cookie).await;
    assert!(
        listed.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .all(|l| l["views"] == 0),
        "previews aren't opens"
    );
}

#[tokio::test]
async fn a_new_link_reaches_the_organizations_webhooks_as_share_created() {
    let env = env().await;
    allow(&env, "anyone", json!(90)).await;
    let receiver = MockReceiver::start().await;
    let r = env
        .app
        .post(
            &format!("/orgs/{}/webhooks", env.owner.org_id),
            json!({ "name": "Security", "url": receiver.url, "kinds": ["org_security"] }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    made(&env, json!({ "kind": "analytics", "audience": "anyone", "expires_in_days": 7, "title": "October" })).await;
    for _ in 0..200 {
        env.app.state.in_flight.settled().await;
        kaeso_server::services::webhooks::run(env.app.state.clone())
            .await
            .unwrap();
        if !receiver.got().is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let [got] = &receiver.got()[..] else {
        panic!("{:?}", receiver.got());
    };
    let event = got.json();
    assert_eq!(event["type"], "share.created");
    assert_eq!(event["data"]["title"], "October");
    assert_eq!(event["data"]["audience"], "anyone");
    assert_eq!(event["data"]["by"], "Owner");
}

async fn act(
    env: &Env,
    method: Method,
    path: &str,
    body: Option<Value>,
    who: &str,
) -> common::Resp {
    env.app
        .call(method, &format!("{}/{path}", links(env)), body, Some(who))
        .await
}

async fn copy(env: &Env, id: &str, who: &str) -> common::Resp {
    act(env, Method::POST, &format!("{id}/copy"), None, who).await
}

async fn change(env: &Env, id: &str, body: Value, who: &str) -> common::Resp {
    act(env, Method::PATCH, id, Some(body), who).await
}

fn token_in(url: &Value) -> String {
    let (_, token) = url.as_str().unwrap().rsplit_once("/share/").unwrap();
    token.to_owned()
}

async fn sql(env: &Env, query: &'static str) {
    sqlx::query(query).execute(&env.app.state.pg).await.unwrap();
}

async fn member(env: &Env, name: &str, role: &str) -> (String, String) {
    common::join(
        &env.app,
        &env.owner,
        json!({ "email": format!("{}@example.com", name.to_lowercase()), "role": role }),
        name,
    )
    .await
}

/// A member with a role of exactly these rights.
async fn with_rights(env: &Env, name: &str, rights: &[&str]) -> String {
    let role = env
        .app
        .post(
            &format!("/orgs/{}/roles", env.owner.org_id),
            json!({ "scope": "org", "name": "Link keeper", "rights": rights }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let (cookie, _) = member(env, name, role.body["id"].as_str().unwrap()).await;
    cookie
}

/// A member who manages links but doesn't see what anything costs.
async fn manager_without_costs(env: &Env) -> String {
    let rights = [
        "org.view",
        "members.view",
        "usage.org.view",
        "usage.share",
        "usage.share.manage",
    ];
    with_rights(env, "Kim", &rights).await
}

async fn actions(env: &Env) -> Vec<Value> {
    let audit = env
        .app
        .get(
            &format!("/orgs/{}/audit-log", env.owner.org_id),
            &env.owner.cookie,
        )
        .await;
    audit.body["data"].as_array().unwrap().clone()
}

#[tokio::test]
async fn a_link_can_be_copied_again_and_a_new_address_ends_the_old_one() {
    let env = env().await;
    allow(&env, "anyone", json!(90)).await;
    let who = env.owner.cookie.clone();
    let (id, token) = made(
        &env,
        json!({ "kind": "analytics", "audience": "anyone", "expires_in_days": 7 }),
    )
    .await;
    // One's own needs no recent sign-in: the same link anew asks for none either.
    env.app.clock.advance(time::Duration::minutes(20));
    let again = copy(&env, &id, &who).await;
    assert_eq!(again.status, StatusCode::OK, "{:?}", again.body);
    assert_eq!(token_in(&again.body["url"]), token);

    let renewed = act(&env, Method::POST, &format!("{id}/renew"), None, &who).await;
    assert_eq!(renewed.status, StatusCode::OK, "{:?}", renewed.body);
    let next = token_in(&renewed.body["url"]);
    assert_ne!(next, token);
    assert_eq!(renewed.body["link"]["id"], id.as_str());
    assert_eq!(open(&env, &token, None).await.status, StatusCode::NOT_FOUND);
    assert_eq!(open(&env, &next, None).await.status, StatusCode::OK);
    assert_eq!(token_in(&copy(&env, &id, &who).await.body["url"]), next);

    // Neither the audit log nor the database holds an address.
    let log = json!(actions(&env).await).to_string();
    for action in ["shared_link.copy", "shared_link.renew"] {
        assert!(log.contains(action), "{action} in {log}");
    }
    let row: String = sqlx::query_scalar("SELECT to_jsonb(l)::text FROM shared_links l")
        .fetch_one(&env.app.state.pg)
        .await
        .unwrap();
    let hex: String = next.bytes().map(|b| format!("{b:02x}")).collect();
    for kept in [&log, &row] {
        assert!(!kept.contains(&token) && !kept.contains(&next) && !kept.contains(&hex));
    }

    let r = act(&env, Method::DELETE, &id, None, &who).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(copy(&env, &id, &who).await.status, StatusCode::NOT_FOUND);
    let sealed: Option<Vec<u8>> = sqlx::query_scalar("SELECT token_ciphertext FROM shared_links")
        .fetch_one(&env.app.state.pg)
        .await
        .unwrap();
    assert!(sealed.is_none(), "a revoked link keeps no address");
}

#[tokio::test]
async fn only_its_maker_or_a_manager_who_sees_all_of_it_gets_a_links_address() {
    let env = env().await;
    let (dev, _) = member(&env, "Dev", "developer").await;
    let keeper = manager_without_costs(&env).await;
    let key = env
        .app
        .post(
            &format!("/orgs/{}/platform-keys", env.owner.org_id),
            json!({ "name": "script" }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let key = key.body["secret"].as_str().unwrap().to_owned();
    let priced = made(
        &env,
        json!({ "kind": "analytics", "expires_in_days": 7, "show_costs": true }),
    )
    .await
    .0;
    let plain = made(&env, json!({ "kind": "analytics", "expires_in_days": 7 }))
        .await
        .0;

    for path in ["copy", "renew"] {
        let at = |id: &str| format!("{id}/{path}");
        let r = act(&env, Method::POST, &at(&plain), None, &dev).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{path} {:?}", r.body);
        // What it costs is more than the manager sees, and its address would show it.
        let r = act(&env, Method::POST, &at(&priced), None, &keeper).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{path} {:?}", r.body);
        let r = act(&env, Method::POST, &at(&plain), None, &keeper).await;
        assert_eq!(r.status, StatusCode::OK, "{path} {:?}", r.body);
    }
    let seen = act(
        &env,
        Method::GET,
        &format!("{priced}/preview"),
        None,
        &keeper,
    )
    .await;
    assert_eq!(seen.status, StatusCode::FORBIDDEN, "{:?}", seen.body);

    env.app.clock.advance(time::Duration::minutes(20));
    for path in ["copy", "renew"] {
        let r = act(
            &env,
            Method::POST,
            &format!("{plain}/{path}"),
            None,
            &keeper,
        )
        .await;
        assert_eq!(r.error_type(), "recent_sign_in_required", "{path}");
    }

    // The address is for a person at the console, whatever a key may do.
    for path in ["copy", "renew"] {
        let at = format!("{}/{plain}/{path}", links(&env));
        let r = env.app.with_key(Method::POST, &at, None, &key).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{path} {:?}", r.body);
        assert_eq!(
            r.body["error"]["message"],
            "Only a console session can do this; API keys and agents can't."
        );
    }
}

#[tokio::test]
async fn a_link_without_a_kept_address_says_so_and_takes_a_new_one() {
    let env = env().await;
    let who = env.owner.cookie.clone();
    let (id, token) = made(&env, json!({ "kind": "analytics", "expires_in_days": 7 })).await;
    let listed = async || env.app.get(&links(&env), &who).await.body["data"][0]["can_copy"].clone();
    assert_eq!(listed().await, true);

    // As a link from before addresses were kept, and as one whose master key is gone.
    for lost in [
        "UPDATE shared_links SET token_ciphertext = NULL, token_nonce = NULL, token_wrapped_key = NULL, token_key_id = NULL",
        "UPDATE shared_links SET token_key_id = 'gone'",
    ] {
        sql(&env, lost).await;
        assert_eq!(listed().await, false);
        let r = copy(&env, &id, &who).await;
        assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
        assert_eq!(
            r.body["error"]["message"],
            "Kaeso can't read this link's address any more; give it a new one."
        );
        // Neither the start nor a new master key trips over it.
        kaeso_server::services::master_key::check(&env.app.state.pg, &env.app.state.keyring)
            .await
            .unwrap();
        kaeso_server::services::master_key::rewrap(&env.app.state.pg, &env.app.state.keyring)
            .await
            .unwrap();
        let opened = open(&env, &token, Some(&who)).await;
        let r = act(&env, Method::POST, &format!("{id}/renew"), None, &who).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        assert_eq!(r.body["link"]["can_copy"], true);
        assert!(opened.status == StatusCode::OK || opened.status == StatusCode::NOT_FOUND);
        assert_eq!(copy(&env, &id, &who).await.status, StatusCode::OK);
    }
}

#[tokio::test]
async fn a_new_master_key_takes_the_addresses_along() {
    const K1: &str = "k1:AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE=";
    const K2: &str = "k2:AgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgI=";
    let env = env().await;
    let (id, token) = made(&env, json!({ "kind": "analytics", "expires_in_days": 7 })).await;
    let keys = format!("{K2},{K1}");
    let rotated = env
        .second_gateway_with(&[("KAESO_MASTER_KEYS", keys.as_str())])
        .await;
    kaeso_server::services::master_key::rewrap(&rotated.state.pg, &rotated.state.keyring)
        .await
        .unwrap();
    let key: String = sqlx::query_scalar("SELECT token_key_id FROM shared_links")
        .fetch_one(&rotated.state.pg)
        .await
        .unwrap();
    assert_eq!(key, "k2");
    let r = rotated
        .post(
            &format!("{}/{id}/copy", links(&env)),
            json!({}),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(token_in(&r.body["url"]), token);
}

#[tokio::test]
async fn a_link_changes_and_its_address_stays() {
    let env = env().await;
    allow(&env, "anyone", json!(90)).await;
    let who = env.owner.cookie.clone();
    spend(&env, &today(&env), "gpt-4o", 4, "2").await;
    let (id, token) = made(&env, json!({ "kind": "analytics", "expires_in_days": 7 })).await;
    let r = change(
        &env,
        &id,
        json!({ "title": "For finance", "audience": "anyone", "expires_in_days": 90, "show_costs": true, "metric": "cost", "hide_members": true, "hide_projects": true, "hide_organization": true, "days": 2 }),
        &who,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        (&r.body["days"], &r.body["metric"]),
        (&json!(2), &json!("cost"))
    );
    let v = open(&env, &token, None).await;
    assert_eq!(v.status, StatusCode::OK, "{:?}", v.body);
    assert_eq!(v.body["title"], "For finance");
    assert_eq!(v.body["organization"], "");
    assert_eq!(v.body["organization_picture"], false);
    assert_eq!(v.body["days"][0]["cost"], "2");
    assert_eq!(breakdown(&v.body, "member")[0]["number"], 1);
    assert_eq!(breakdown(&v.body, "project")[0]["name"], Value::Null);
    let expires = |b: &Value| b["expires_at"].as_str().unwrap()[..10].to_owned();
    let in_90 = (env.app.clock.now() + time::Duration::days(90))
        .date()
        .to_string();
    assert_eq!(expires(&r.body), in_90);

    for (body, param) in [
        (json!({ "title": " " }), "title"),
        (json!({ "metric": "joy" }), "metric"),
        (json!({ "audience": "friends" }), "audience"),
        (json!({ "expires_in_days": 5 }), "expires_in_days"),
        (json!({ "expires_in_days": null }), "expires_in_days"),
        (json!({ "days": 0 }), "days"),
        (json!({ "live": false }), "from"),
    ] {
        let r = change(&env, &id, body.clone(), &who).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{body} {:?}", r.body);
        assert_eq!(r.body["error"]["param"], param, "{body}");
    }
    allow(&env, "anyone", Value::Null).await;
    let r = change(&env, &id, json!({ "expires_in_days": null }), &who).await;
    assert_eq!(r.body["expires_at"], Value::Null, "{:?}", r.body);

    // Narrower rules hold for a change as for a new link, and leave the rest of it alone.
    allow(&env, "members", json!(30)).await;
    let (inside, _) = made(&env, json!({ "kind": "analytics", "expires_in_days": 7 })).await;
    let r = change(&env, &inside, json!({ "audience": "anyone" }), &who).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    let r = change(&env, &id, json!({ "title": "Still mine" }), &who).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    allow(&env, "off", json!(30)).await;
    for r in [
        change(&env, &id, json!({ "title": "No" }), &who).await,
        copy(&env, &id, &who).await,
    ] {
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    }
    let update = actions(&env)
        .await
        .into_iter()
        .find(|e| {
            e["action"] == "shared_link.update"
                && e["after"]["title"] == "For finance"
                && e["before"]["title"] != "For finance"
        })
        .unwrap();
    assert_eq!(update["before"]["audience"], "members");
    assert_eq!(update["after"]["audience"], "anyone");
}

#[tokio::test]
async fn a_link_never_grows_past_what_its_maker_and_whoever_changes_it_see() {
    let env = env().await;
    allow(&env, "anyone", json!(90)).await;
    let keeper = manager_without_costs(&env).await;
    let (dev, _) = member(&env, "Dev", "developer").await;
    let owners = made(&env, json!({ "kind": "analytics", "expires_in_days": 7 }))
        .await
        .0;
    let keepers = share(
        &env,
        &keeper,
        json!({ "kind": "analytics", "expires_in_days": 7 }),
    )
    .await;
    let keepers = keepers.body["link"]["id"].as_str().unwrap().to_owned();
    let priced = made(
        &env,
        json!({ "kind": "analytics", "expires_in_days": 7, "show_costs": true }),
    )
    .await
    .0;

    let r = change(&env, &owners, json!({ "title": "Mine now" }), &dev).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "not theirs: {:?}", r.body);
    for (id, who, why) in [
        (&owners, &keeper, "whoever changes it sees no costs"),
        (&keepers, &env.owner.cookie, "its maker sees no costs"),
    ] {
        let r = change(&env, id, json!({ "show_costs": true }), who).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{why}: {:?}", r.body);
        assert_eq!(r.body["error"]["param"], "show_costs");
    }
    // Opening it to anyone would hand out costs the manager doesn't see; hiding and closing are fine.
    let r = change(&env, &priced, json!({ "audience": "anyone" }), &keeper).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    let r = change(
        &env,
        &priced,
        json!({ "show_costs": false, "hide_members": true }),
        &keeper,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
}

#[tokio::test]
async fn what_a_snapshot_shows_changes_and_its_numbers_never_do() {
    let env = env().await;
    let who = env.owner.cookie.clone();
    let day = today(&env);
    spend(&env, &day, "gpt-4o", 3, "1").await;
    let body = json!({ "kind": "analytics", "live": false, "from": day, "to": day, "expires_in_days": 7, "hide_members": true });
    let (id, token) = made(&env, body).await;
    spend(&env, &day, "gpt-4o", 5, "2").await;
    let seen = async || open(&env, &token, Some(&who)).await.body;

    let before = seen().await;
    assert_eq!(before["days"][0]["cost"], Value::Null);
    let stored: Value = sqlx::query_scalar("SELECT snapshot FROM shared_links")
        .fetch_one(&env.app.state.pg)
        .await
        .unwrap();
    assert!(
        !stored.to_string().contains("Owner"),
        "a gateway from before reads this one, so it holds no hidden name"
    );

    let r = change(
        &env,
        &id,
        json!({ "show_costs": true, "hide_members": false }),
        &who,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let more = seen().await;
    assert_eq!(more["days"][0]["requests"], 3);
    assert_eq!(more["days"][0]["cost"], "1");
    assert_eq!(breakdown(&more, "member")[0]["name"], "Owner");
    assert_eq!(more["as_of"], before["as_of"]);

    // One from before Kaeso kept all of it can hide more, never show more.
    sql(&env, "UPDATE shared_links SET kept = NULL").await;
    let r = change(
        &env,
        &id,
        json!({ "hide_members": true, "show_costs": false }),
        &who,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let less = seen().await;
    assert_eq!(
        (
            &breakdown(&less, "member")[0]["name"],
            &breakdown(&less, "member")[0]["number"]
        ),
        (&Value::Null, &json!(1))
    );
    assert_eq!(less["days"][0]["cost"], Value::Null);
    let r = change(&env, &id, json!({ "hide_members": false }), &who).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);

    // Live again, it counts what came since, and as a snapshot anew it keeps that.
    let r = change(&env, &id, json!({ "live": true, "days": 1 }), &who).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(seen().await["days"][0]["requests"], 8);
    let r = change(
        &env,
        &id,
        json!({ "live": false, "from": day, "to": day }),
        &who,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    spend(&env, &day, "gpt-4o", 1, "1").await;
    assert_eq!(seen().await["days"][0]["requests"], 8);
}

#[tokio::test]
async fn a_preview_shows_every_choice_and_makes_nothing() {
    let env = env().await;
    let who = env.owner.cookie.clone();
    spend(&env, &today(&env), "gpt-4o", 4, "2").await;
    let ask = json!({ "kind": "analytics", "project": env.project, "days": 7, "expires_in_days": 7, "show_costs": true, "hide_members": true });
    let r = act(&env, Method::POST, "preview", Some(ask.clone()), &who).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let row = &breakdown(&r.body, "member")[0];
    assert_eq!((&row["name"], &row["number"]), (&json!("Owner"), &json!(1)));
    assert_eq!(r.body["days"][0]["cost"], "2");
    assert_eq!(breakdown(&r.body, "route")[0]["name"], "OpenAI");
    let listed = env.app.get(&links(&env), &who).await;
    assert_eq!(listed.body["data"], json!([]));

    let (id, _) = made(&env, ask).await;
    let of = act(&env, Method::GET, &format!("{id}/preview"), None, &who).await;
    assert_eq!(breakdown(&of.body, "member")[0]["name"], "Owner");
    let listed = env.app.get(&links(&env), &who).await;
    assert_eq!(listed.body["data"][0]["views"], 0);

    // Without costs or names of one's own to see, a preview has none either, and is refused as the link would be.
    let keeper = manager_without_costs(&env).await;
    let ask = json!({ "kind": "analytics", "expires_in_days": 7 });
    let r = act(&env, Method::POST, "preview", Some(ask), &keeper).await;
    assert_eq!(r.body["days"][0]["cost"], Value::Null, "{:?}", r.body);
    let (eve, _) = member(&env, "Eve", "member").await;
    let ask = json!({ "kind": "analytics", "expires_in_days": 7 });
    let r = act(&env, Method::POST, "preview", Some(ask), &eve).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
}

#[tokio::test]
async fn an_address_sent_as_a_name_shows_as_a_number() {
    let env = env().await;
    allow(&env, "anyone", json!(90)).await;
    spend(&env, &today(&env), "gpt-4o", 4, "2").await;
    sql(&env, "UPDATE users SET name = upper(email)").await;
    let (_, token) = made(&env, json!({ "kind": "member", "member": env.owner.user_id, "audience": "anyone", "expires_in_days": 7 })).await;
    let r = open(&env, &token, None).await;
    assert_eq!(r.body["title"], "A member's usage");
    assert_eq!(r.body["member"], Value::Null);
    let (_, token) = made(
        &env,
        json!({ "kind": "analytics", "audience": "anyone", "expires_in_days": 7 }),
    )
    .await;
    let r = open(&env, &token, None).await;
    assert_eq!(breakdown(&r.body, "member")[0]["number"], 1);
    assert!(!r.body.to_string().contains('@'), "{:?}", r.body);
}

#[tokio::test]
async fn the_organizations_picture_shows_to_whoever_may_open_the_link() {
    let env = env().await;
    allow(&env, "anyone", json!(90)).await;
    let picture = async |token: &str, cookie: Option<&str>| {
        let mut req = axum::http::Request::get(format!("/platform/v1/share/{token}/picture"));
        if let Some(c) = cookie {
            req = req.header("cookie", format!("__Host-kaeso_session={c}"));
        }
        env.app
            .raw_bytes(req.body(axum::body::Body::empty()).unwrap())
            .await
    };
    let ask = |audience: &str, hide: bool| json!({ "kind": "analytics", "audience": audience, "expires_in_days": 7, "hide_organization": hide });
    let (_, public) = made(&env, ask("anyone", false)).await;
    let (_, hidden) = made(&env, ask("anyone", true)).await;
    let (_, inside) = made(&env, ask("members", false)).await;
    assert_eq!(
        picture(&public, None).await.0,
        StatusCode::NOT_FOUND,
        "none yet"
    );
    let r = env
        .app
        .call(
            Method::PUT,
            &format!("/orgs/{}/avatar", env.owner.org_id),
            Some(crate::avatars::upload(crate::avatars::PNG, "image/png")),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let (status, headers, bytes) = picture(&public, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers.get("content-type").unwrap(), "image/png");
    assert_eq!(headers.get("x-content-type-options").unwrap(), "nosniff");
    assert_eq!(bytes, crate::avatars::PNG);
    assert_eq!(picture(&hidden, None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(picture(&inside, None).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(
        picture(&inside, Some(&env.owner.cookie)).await.0,
        StatusCode::OK
    );
    assert_eq!(
        open(&env, &public, None).await.body["organization_picture"],
        true
    );
}

#[tokio::test]
async fn opening_a_link_up_to_anyone_is_news_and_closing_it_is_not() {
    let env = env().await;
    allow(&env, "anyone", json!(90)).await;
    let receiver = MockReceiver::start().await;
    let who = env.owner.cookie.clone();
    let (id, _) = made(
        &env,
        json!({ "kind": "analytics", "expires_in_days": 7, "title": "October" }),
    )
    .await;
    env.app.state.in_flight.settled().await;
    env.app
        .post(
            &format!("/orgs/{}/webhooks", env.owner.org_id),
            json!({ "name": "Security", "url": receiver.url, "kinds": ["org_security"] }),
            Some(&who),
        )
        .await
        .expect_status(StatusCode::CREATED);
    for body in [
        json!({ "title": "Renamed" }),
        json!({ "audience": "anyone" }),
        json!({ "title": "October again" }),
        json!({ "audience": "members" }),
    ] {
        let r = change(&env, &id, body, &who).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        env.app.state.in_flight.settled().await;
    }
    for _ in 0..200 {
        env.app.state.in_flight.settled().await;
        kaeso_server::services::webhooks::run(env.app.state.clone())
            .await
            .unwrap();
        if !receiver.got().is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let got: Vec<Value> = receiver.got().iter().map(|g| g.json()).collect();
    let shared: Vec<&Value> = got
        .iter()
        .filter(|e| e["type"] == "share.created")
        .collect();
    assert_eq!(shared.len(), 1, "{got:?}");
    assert_eq!(shared[0]["data"]["title"], "Renamed");
    assert_eq!(shared[0]["data"]["audience"], "anyone");
}

#[tokio::test]
async fn a_title_nobody_gave_names_only_what_the_link_shows() {
    let env = env().await;
    let who = env.owner.cookie.clone();
    let hidden = share(
        &env,
        &who,
        json!({ "kind": "analytics", "hide_organization": true, "expires_in_days": 7 }),
    )
    .await;
    assert_eq!(hidden.body["link"]["title"], "Usage", "{:?}", hidden.body);
    let (id, _) = made(&env, json!({ "kind": "analytics", "expires_in_days": 7 })).await;
    let (own, _) = made(
        &env,
        json!({ "kind": "member", "member": env.owner.user_id, "expires_in_days": 7 }),
    )
    .await;
    let (named, _) = made(
        &env,
        json!({ "kind": "analytics", "title": "Acme in October", "expires_in_days": 7 }),
    )
    .await;
    let hide = json!({ "hide_organization": true, "hide_members": true });
    for (id, title) in [
        (&id, "Usage"),
        (&own, "A member's usage"),
        (&named, "Acme in October"),
    ] {
        let r = change(&env, id, hide.clone(), &who).await;
        assert_eq!(r.body["title"], title, "{:?}", r.body);
    }
    let r = change(&env, &id, json!({ "hide_organization": false }), &who).await;
    assert_eq!(r.body["title"], "Acme usage");
    let r = change(&env, &id, json!({ "title": "Us\u{202e}age" }), &who).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
}

#[tokio::test]
async fn of_two_changes_at_once_the_second_is_checked_anew() {
    let env = env().await;
    let who = env.owner.cookie.clone();
    let (id, _) = made(
        &env,
        json!({ "kind": "analytics", "expires_in_days": 7, "show_costs": true }),
    )
    .await;
    let mut first = env.services.pg.begin().await.unwrap();
    sqlx::query("UPDATE shared_links SET show_costs = false")
        .execute(&mut *first)
        .await
        .unwrap();
    let second = change(&env, &id, json!({ "title": "Renamed" }), &who);
    let then = async {
        for _ in 0..500 {
            let waiting: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock'",
            )
            .fetch_one(&env.services.pg)
            .await
            .unwrap();
            if waiting > 0 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        first.commit().await.unwrap();
    };
    let (r, ()) = tokio::join!(second, then);
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    let r = change(&env, &id, json!({ "title": "Renamed" }), &who).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["show_costs"], false, "what was hidden stays hidden");
}

#[tokio::test]
async fn an_address_in_a_name_kept_long_ago_shows_as_a_number() {
    let env = env().await;
    allow(&env, "anyone", json!(90)).await;
    let day = today(&env);
    spend(&env, &day, "gpt-4o", 4, "2").await;
    let (_, token) = made(&env, json!({ "kind": "analytics", "audience": "anyone", "live": false, "from": day, "to": day, "expires_in_days": 7 })).await;
    // As snapshots were kept: a name without its place.
    sql(&env, "UPDATE shared_links SET kept = NULL, snapshot = replace(snapshot::text, '\"Owner\"', '\"owner@example.com\"')::jsonb").await;
    let r = open(&env, &token, None).await;
    assert_eq!(breakdown(&r.body, "member")[0]["number"], 1);
    assert!(!r.body.to_string().contains('@'), "{:?}", r.body);
    // Not only the address of today: one from before, or with words around it.
    sql(&env, "UPDATE users SET name = 'Old <old@example.org>'").await;
    let (_, token) = made(
        &env,
        json!({ "kind": "analytics", "audience": "anyone", "expires_in_days": 7 }),
    )
    .await;
    let r = open(&env, &token, None).await;
    assert_eq!(breakdown(&r.body, "member")[0]["number"], 1);
    assert!(!r.body.to_string().contains('@'), "{:?}", r.body);
}

#[tokio::test]
async fn whoever_sees_no_names_manages_the_links_that_show_none() {
    let env = env().await;
    allow(&env, "anyone", json!(90)).await;
    spend(&env, &today(&env), "gpt-4o", 4, "2").await;
    let keeper = with_rights(
        &env,
        "Kim",
        &[
            "org.view",
            "usage.org.view",
            "usage.share",
            "usage.share.manage",
        ],
    )
    .await;
    let body = json!({ "kind": "analytics", "expires_in_days": 7 });
    let r = share(&env, &keeper, body.clone()).await;
    let id = r.body["link"]["id"].as_str().unwrap().to_owned();
    let r = act(&env, Method::GET, &format!("{id}/preview"), None, &keeper).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let r = change(
        &env,
        &id,
        json!({ "days": 7, "audience": "anyone", "expires_in_days": 90 }),
        &keeper,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);

    // The owner's shows names, and so does a snapshot that was made with them.
    let (named, _) = made(&env, body).await;
    let day = today(&env);
    let (fixed, _) = made(
        &env,
        json!({ "kind": "analytics", "live": false, "from": day, "to": day, "expires_in_days": 7 }),
    )
    .await;
    for id in [&named, &fixed] {
        let r = act(&env, Method::GET, &format!("{id}/preview"), None, &keeper).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
        for more in [
            json!({ "expires_in_days": 90 }),
            json!({ "audience": "anyone" }),
        ] {
            let r = change(&env, id, more, &keeper).await;
            assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
        }
        let r = change(&env, id, json!({ "expires_in_days": 1 }), &keeper).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    }
}

#[tokio::test]
async fn costs_a_snapshot_was_made_without_never_come_later() {
    let env = env().await;
    let day = today(&env);
    spend(&env, &day, "gpt-4o", 4, "2").await;
    let keeper = manager_without_costs(&env).await;
    let r = share(
        &env,
        &keeper,
        json!({ "kind": "analytics", "live": false, "from": day, "to": day, "expires_in_days": 7 }),
    )
    .await;
    let id = r.body["link"]["id"].as_str().unwrap().to_owned();
    sql(
        &env,
        "UPDATE shared_links SET created_by = (SELECT id FROM users WHERE email = 'owner@example.com')",
    )
    .await;
    let r = change(&env, &id, json!({ "show_costs": true }), &env.owner.cookie).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
}

#[tokio::test]
async fn another_master_key_under_the_same_name_reads_no_address() {
    const K1: &str = "k1:AwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwM=";
    const K2: &str = "k2:AgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgI=";
    let env = env().await;
    let (id, _) = made(&env, json!({ "kind": "analytics", "expires_in_days": 7 })).await;
    // Whatever else the lost key sealed was entered anew.
    sql(&env, "DELETE FROM provider_credentials").await;
    let keys = format!("{K2},{K1}");
    let other = env
        .second_gateway_with(&[("KAESO_MASTER_KEYS", keys.as_str())])
        .await;
    kaeso_server::services::master_key::rewrap(&other.state.pg, &other.state.keyring)
        .await
        .unwrap();
    let r = other
        .post(
            &format!("{}/{id}/copy", links(&env)),
            json!({}),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
}

#[tokio::test]
async fn a_revoked_links_address_is_forgotten_whoever_revoked_it() {
    let env = env().await;
    made(&env, json!({ "kind": "analytics", "expires_in_days": 7 })).await;
    // As a gateway from before addresses were kept revokes.
    sql(&env, "UPDATE shared_links SET revoked_at = now()").await;
    kaeso_server::jobs::cleanup::run(env.app.state.clone())
        .await
        .unwrap();
    let kept: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM shared_links WHERE token_ciphertext IS NOT NULL OR token_key_id IS NOT NULL",
    )
    .fetch_one(&env.app.state.pg)
    .await
    .unwrap();
    assert_eq!(kept, 0);
}

async fn spend_in(env: &Env, project: &str, model: &str, requests: i64, cost: &str) {
    kaeso_store::pg::limits::add_usage(
        &env.app.state.pg,
        &[kaeso_store::pg::limits::UsageRow {
            day: env.app.clock.now().date(),
            quarter: None,
            org_id: uuid(&env.owner.org_id),
            project_id: uuid(project),
            user_id: Some(uuid(&env.owner.user_id)),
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
            input_tokens: 100,
            output_tokens: 10,
            cache_read_tokens: 0,
            cache_write_tokens: 0,
            reasoning_tokens: 0,
            cost: cost.parse().unwrap(),
            media: Default::default(),
        }],
    )
    .await
    .unwrap();
}

/// Two projects, the one with fewer requests costing far more. The second one's id.
async fn two_projects(env: &Env) -> String {
    let other = common::create_project(
        &env.app,
        &env.owner.org_id,
        &env.owner.cookie,
        "Secret plans",
    )
    .await;
    spend_in(env, &env.project, "gpt-4o", 10, "1").await;
    spend_in(env, &env.project, "gpt-4o-mini", 5, "0.5").await;
    spend_in(env, &other, "gpt-4o", 3, "90").await;
    other
}

fn split<'a>(view: &'a Value, by: &str) -> &'a Value {
    let splits = view["splits"].as_array().unwrap();
    splits
        .iter()
        .find(|s| s["by"] == by)
        .unwrap_or_else(|| panic!("no split by {by} in {view:?}"))
}

/// Every group of every split that says what it is made of.
fn pairs(view: &Value) -> usize {
    let splits = view["splits"].as_array().unwrap();
    let groups = splits.iter().flat_map(|s| s["groups"].as_array().unwrap());
    groups
        .filter(|g| !g["groups"].is_null() || !g["other"].is_null() || !g["groups_total"].is_null())
        .count()
}

/// The names of the fields that hold something, wherever they are.
fn held<'a>(v: &'a Value, name: &str, out: &mut Vec<&'a Value>) {
    match v {
        Value::Object(fields) => {
            for (k, v) in fields {
                if k == name && !v.is_null() {
                    out.push(v);
                }
                held(v, name, out);
            }
        }
        Value::Array(all) => all.iter().for_each(|v| held(v, name, out)),
        _ => {}
    }
}

async fn seen(env: &Env, token: &str) -> Value {
    open(env, token, Some(&env.owner.cookie))
        .await
        .expect_status(StatusCode::OK)
        .body
}

#[tokio::test]
async fn a_new_link_shows_which_project_uses_which_model_and_each_step_by_step() {
    let env = env().await;
    two_projects(&env).await;
    let (_, token) = made(
        &env,
        json!({ "kind": "analytics", "days": 7, "show_costs": true, "expires_in_days": 7 }),
    )
    .await;
    let v = seen(&env, &token).await;
    let by_project = split(&v, "project");
    assert_eq!(by_project["step"], "day");
    assert_eq!(by_project["steps"].as_array().unwrap().len(), 7);
    let checkout = &by_project["groups"][0];
    assert_eq!(
        (&checkout["name"], &checkout["key"], &checkout["number"]),
        (&json!("Checkout"), &Value::Null, &Value::Null),
        "a name, and neither an id nor a place"
    );
    assert_eq!(checkout["sum"]["requests"], 15);
    assert_eq!(
        (&checkout["swatch"], &by_project["groups"][1]["swatch"]),
        (&json!(0), &json!(1)),
        "the console's colours, by age"
    );
    assert_eq!(checkout["steps"]["requests"][6], 15);
    let models: Vec<&Value> = checkout["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| &m["key"])
        .collect();
    assert_eq!(models, ["openai/gpt-4o", "openai/gpt-4o-mini"]);
    let gpt = &split(&v, "model")["groups"][0];
    let projects: Vec<&Value> = gpt["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| &p["name"])
        .collect();
    assert_eq!(projects, ["Checkout", "Secret plans"]);
    assert_eq!(split(&v, "provider")["groups"][0]["name"], "OpenAI");
    assert_eq!(split(&v, "member")["groups"][0]["name"], "Owner");
    assert_eq!(split(&v, "member")["groups"][0]["groups"], Value::Null);
}

#[tokio::test]
async fn a_link_from_before_says_nothing_of_which_project_uses_which_model_until_it_is_changed() {
    let env = env().await;
    two_projects(&env).await;
    let day = today(&env);
    let live = json!({ "kind": "analytics", "days": 7, "expires_in_days": 7 });
    let still = json!({
        "kind": "analytics", "live": false, "from": day, "to": day, "expires_in_days": 7,
    });
    let (id, token) = made(&env, live.clone()).await;
    let (renewed, _) = made(&env, live).await;
    let (snap, snap_token) = made(&env, still.clone()).await;
    let (moved, moved_token) = made(&env, still).await;
    // As links stand that were made before, the snapshots without what wasn't kept then.
    sql(
        &env,
        "UPDATE shared_links SET detailed = false, kept = kept - 'splits', snapshot = snapshot - 'splits'",
    )
    .await;

    let v = seen(&env, &token).await;
    assert_eq!(pairs(&v), 0);
    assert_eq!(split(&v, "project")["groups"].as_array().unwrap().len(), 2);
    let listed = env.app.get(&links(&env), &env.owner.cookie).await;
    let all = listed.body["data"].as_array().unwrap();
    assert!(all.iter().all(|l| l["detailed"] == false), "{all:?}");
    let v = seen(&env, &snap_token).await;
    assert_eq!(v["splits"], json!([]), "a snapshot shows what it kept");

    let who = &env.owner.cookie;
    let before = act(&env, Method::GET, &format!("{id}/preview"), None, who).await;
    assert!(
        pairs(&before.body) > 0,
        "the window shows what a change brings"
    );
    let r = change(&env, &id, json!({ "title": "Autumn" }), who).await;
    assert_eq!(r.body["detailed"], true, "{:?}", r.body);
    assert!(pairs(&seen(&env, &token).await) > 0);
    let r = act(&env, Method::POST, &format!("{renewed}/renew"), None, who).await;
    assert_eq!(r.body["link"]["detailed"], true, "{:?}", r.body);
    assert!(pairs(&seen(&env, &token_in(&r.body["url"])).await) > 0);

    let r = change(&env, &snap, json!({ "title": "Autumn" }), who).await;
    assert_eq!(
        r.body["detailed"], false,
        "its numbers stay, and they never held it"
    );
    assert_eq!(seen(&env, &snap_token).await["splits"], json!([]));
    let r = change(&env, &moved, json!({ "live": true, "days": 7 }), who).await;
    assert_eq!(r.body["detailed"], true, "{:?}", r.body);
    assert!(pairs(&seen(&env, &moved_token).await) > 0);
}

#[tokio::test]
async fn a_snapshot_that_holds_the_pairs_shows_them_only_once_somebody_was_told() {
    let env = env().await;
    two_projects(&env).await;
    let day = today(&env);
    let (id, token) = made(
        &env,
        json!({ "kind": "analytics", "live": false, "from": day, "to": day, "expires_in_days": 7 }),
    )
    .await;
    assert!(pairs(&seen(&env, &token).await) > 0);
    sql(&env, "UPDATE shared_links SET detailed = false").await;
    assert_eq!(pairs(&seen(&env, &token).await), 0);
    let r = change(&env, &id, json!({ "title": "Told" }), &env.owner.cookie).await;
    assert_eq!(r.body["detailed"], true);
    assert!(pairs(&seen(&env, &token).await) > 0);
}

#[tokio::test]
async fn whoever_does_not_see_the_usage_changes_a_link_from_before_without_growing_it() {
    let env = env().await;
    two_projects(&env).await;
    let (id, token) = made(
        &env,
        json!({ "kind": "analytics", "days": 7, "expires_in_days": 30 }),
    )
    .await;
    sql(&env, "UPDATE shared_links SET detailed = false").await;
    let keeper = with_rights(
        &env,
        "Kim",
        &["org.view", "usage.share", "usage.share.manage"],
    )
    .await;
    let r = change(&env, &id, json!({ "expires_in_days": 1 }), &keeper).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["detailed"], false);
    assert_eq!(pairs(&seen(&env, &token).await), 0);
}

#[tokio::test]
async fn what_a_link_leaves_out_is_nowhere_in_its_answer() {
    let env = env().await;
    two_projects(&env).await;
    let day = today(&env);
    let who = &env.owner.cookie;
    let parts = ["project", "model", "member", "provider", "client"];
    for live in [true, false] {
        let body = if live {
            json!({ "kind": "analytics", "days": 7, "expires_in_days": 7, "leave_out": parts })
        } else {
            json!({
                "kind": "analytics", "live": false, "from": day, "to": day,
                "expires_in_days": 7, "leave_out": parts,
            })
        };
        let (id, token) = made(&env, body).await;
        let v = seen(&env, &token).await;
        assert_eq!((&v["splits"], &v["breakdowns"]), (&json!([]), &json!([])));
        assert_eq!(
            v["days"][0]["requests"], 18,
            "the whole stays, live: {live}"
        );
        let text = v.to_string();
        for word in ["Checkout", "Secret plans", "gpt-4o", "Owner", "openai"] {
            assert!(!text.contains(word), "{word} in {text}");
        }

        for (off, on) in [("project", "model"), ("model", "project")] {
            let r = change(&env, &id, json!({ "leave_out": [off] }), who).await;
            assert_eq!(r.body["leave_out"], json!([off]), "{:?}", r.body);
            let v = seen(&env, &token).await;
            assert_eq!(pairs(&v), 0, "both parts or no pairs");
            split(&v, on);
            let text = v.to_string();
            let hidden = if off == "project" {
                "Checkout"
            } else {
                "gpt-4o"
            };
            assert!(!text.contains(hidden), "{hidden} in {text}");
        }
        let r = change(&env, &id, json!({ "leave_out": ["member"] }), who).await;
        assert_eq!(r.body["leave_out"], json!(["member"]));
        let v = seen(&env, &token).await;
        assert!(pairs(&v) > 0);
        assert!(!v.to_string().contains("Owner"));
        let r = change(&env, &id, json!({ "leave_out": [] }), who).await;
        assert_eq!(r.body["leave_out"], json!([]));
        assert!(seen(&env, &token).await.to_string().contains("Owner"));
    }
}

#[tokio::test]
async fn a_link_leaves_out_only_parts_its_page_has() {
    let env = env().await;
    let refused = |body: Value| {
        let env = &env;
        async move {
            let r = share(env, &env.owner.cookie, body).await;
            assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
            r.body["error"]["message"].as_str().unwrap().to_owned()
        }
    };
    let said =
        refused(json!({ "kind": "analytics", "leave_out": ["key"], "expires_in_days": 7 })).await;
    assert!(
        said.contains("project, model, member, provider, client"),
        "{said}"
    );
    let said = refused(json!({
        "kind": "analytics", "project": env.project, "leave_out": ["project"], "expires_in_days": 7,
    }))
    .await;
    assert!(
        said.contains("model, key, member, provider, client"),
        "{said}"
    );
    let said = refused(json!({
        "kind": "budget", "project": env.project, "leave_out": ["member"], "expires_in_days": 7,
    }))
    .await;
    assert!(said.contains("no parts to leave out"), "{said}");
}

#[tokio::test]
async fn hidden_costs_are_nowhere_in_the_answer_not_even_as_an_order() {
    let env = env().await;
    two_projects(&env).await;
    let day = today(&env);
    let who = &env.owner.cookie;
    let shown = json!({
        "kind": "analytics", "live": false, "from": day, "to": day, "show_costs": true,
        "metric": "cost", "expires_in_days": 7,
    });
    let (id, token) = made(&env, shown).await;
    let order = |v: &Value| -> Vec<Value> {
        let groups = split(v, "project")["groups"].as_array().unwrap().clone();
        groups.iter().map(|g| g["name"].clone()).collect()
    };
    let v = seen(&env, &token).await;
    let mut costs = Vec::new();
    held(&v["splits"], "cost", &mut costs);
    assert!(!costs.is_empty());
    assert_eq!(v["unpriced"], 0);
    // What the split has beyond the page: nobody chose to share it.
    for name in ["cost_usd", "media"] {
        let mut beyond = Vec::new();
        held(&v, name, &mut beyond);
        assert_eq!(beyond, Vec::<&Value>::new(), "{name}");
    }
    let with_costs = order(&v);

    change(&env, &id, json!({ "show_costs": false }), who)
        .await
        .expect_status(StatusCode::OK);
    let v = seen(&env, &token).await;
    let mut costs = Vec::new();
    held(&v, "cost", &mut costs);
    held(&v, "converted_cost", &mut costs);
    held(&v, "cost_usd", &mut costs);
    held(&v, "unpriced", &mut costs);
    assert_eq!(costs, Vec::<&Value>::new());
    assert_eq!(order(&v), ["Checkout", "Secret plans"], "by requests");
    assert_eq!(with_costs, order(&v), "the order never followed the costs");

    let (_, token) = made(
        &env,
        json!({ "kind": "analytics", "days": 7, "expires_in_days": 7 }),
    )
    .await;
    let v = seen(&env, &token).await;
    let mut costs = Vec::new();
    held(&v, "cost", &mut costs);
    assert_eq!(costs, Vec::<&Value>::new());
}

#[tokio::test]
async fn requests_without_a_known_price_are_told_apart_from_free_ones() {
    let env = env().await;
    spend(&env, &today(&env), "gpt-4o", 4, "0").await;
    let link = json!({
        "kind": "analytics", "days": 7, "show_costs": true, "metric": "cost", "expires_in_days": 7,
    });
    let (_, token) = made(&env, link).await;
    assert_eq!(seen(&env, &token).await["unpriced"], 0, "free");
    sql(&env, "UPDATE usage_daily SET unpriced = requests").await;
    let v = seen(&env, &token).await;
    assert_eq!(
        (&v["unpriced"], &v["days"][0]["requests"]),
        (&json!(4), &json!(4))
    );
}

#[tokio::test]
async fn a_hidden_project_goes_by_one_place_everywhere_and_nothing_names_it() {
    let env = env().await;
    let other = two_projects(&env).await;
    let (_, token) = made(
        &env,
        json!({
            "kind": "analytics", "days": 7, "expires_in_days": 7,
            "hide_projects": true, "hide_members": true,
        }),
    )
    .await;
    let v = seen(&env, &token).await;
    let text = v.to_string();
    for word in ["Checkout", "Secret plans", "Owner", &env.project, &other] {
        assert!(!text.contains(word), "{word} in {text}");
    }
    let mut colours = Vec::new();
    held(&v, "swatch", &mut colours);
    assert_eq!(
        colours,
        Vec::<&Value>::new(),
        "a colour names a project too"
    );
    let places = |rows: &Value| -> Vec<(Value, i64)> {
        let rows = rows.as_array().unwrap();
        rows.iter()
            .map(|r| (r["number"].clone(), r["sum"]["requests"].as_i64().unwrap()))
            .collect()
    };
    let by_project = [(json!(1), 15), (json!(2), 3)];
    assert_eq!(places(&split(&v, "project")["groups"]), by_project);
    assert_eq!(breakdown(&v, "project")[1]["number"], 2);
    assert_eq!(breakdown(&v, "project")[1]["requests"], 3);
    let gpt = &split(&v, "model")["groups"][0];
    assert_eq!(places(&gpt["groups"]), [(json!(1), 10), (json!(2), 3)]);
    assert_eq!(split(&v, "member")["groups"][0]["number"], 1);
}

#[tokio::test]
async fn a_members_link_has_their_projects_and_models_and_a_long_one_goes_by_week() {
    let env = env().await;
    two_projects(&env).await;
    let (_, token) = made(
        &env,
        json!({
            "kind": "member", "member": env.owner.user_id, "days": 365, "expires_in_days": 7,
        }),
    )
    .await;
    let v = seen(&env, &token).await;
    let by_project = split(&v, "project");
    assert_eq!(by_project["step"], "week");
    assert!(pairs(&v) > 0);
    let by: Vec<&Value> = v["splits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| &s["by"])
        .collect();
    assert_eq!(by, ["project", "model"]);
}

#[tokio::test]
async fn a_link_from_before_does_not_tell_the_days_of_a_member_or_key_until_it_is_changed() {
    let env = env().await;
    two_projects(&env).await;
    let ended = common::create_project(
        &env.app,
        &env.owner.org_id,
        &env.owner.cookie,
        "Ended early",
    )
    .await;
    let earlier = env.app.clock.now().date() - time::Duration::days(8);
    spend(&env, &earlier.to_string(), "gpt-4o", 1, "1").await;
    sqlx::query("UPDATE usage_daily SET project_id = $1 WHERE day = $2")
        .bind(uuid(&ended))
        .bind(earlier)
        .execute(&env.app.state.pg)
        .await
        .unwrap();
    let who = &env.owner.cookie;
    let link = json!({ "kind": "analytics", "days": 7, "expires_in_days": 7 });
    let (id, token) = made(&env, link).await;
    let (own, own_token) = made(
        &env,
        json!({ "kind": "analytics", "project": env.project, "days": 7, "expires_in_days": 7 }),
    )
    .await;
    sql(&env, "UPDATE shared_links SET detailed = false").await;
    let by = |v: &Value| -> Vec<String> {
        let splits = v["splits"].as_array().unwrap();
        splits
            .iter()
            .map(|s| s["by"].as_str().unwrap().to_owned())
            .collect()
    };

    let v = seen(&env, &token).await;
    assert_eq!(by(&v), ["project", "model", "provider"]);
    assert_eq!(breakdown(&v, "member")[0]["name"], "Owner", "its sum stays");
    assert!(
        !v.to_string().contains("Ended early"),
        "nothing used only before the period is named"
    );
    assert_eq!(split(&v, "project")["groups_total"], 2);
    let v = seen(&env, &own_token).await;
    assert_eq!(by(&v), ["model", "provider"]);

    change(&env, &id, json!({ "title": "Autumn" }), who).await;
    let v = seen(&env, &token).await;
    assert_eq!(by(&v), ["project", "model", "member", "provider"]);
    assert_eq!(split(&v, "project")["groups_total"], 3);
    change(&env, &own, json!({ "title": "Autumn" }), who).await;
    let v = seen(&env, &own_token).await;
    assert_eq!(by(&v), ["model", "key", "member", "provider"]);
}

#[tokio::test]
async fn a_new_address_says_in_the_audit_log_what_the_link_shows_from_then_on() {
    let env = env().await;
    let link = json!({ "kind": "analytics", "days": 7, "expires_in_days": 7 });
    let (id, _) = made(&env, link).await;
    sql(&env, "UPDATE shared_links SET detailed = false").await;
    act(
        &env,
        Method::POST,
        &format!("{id}/renew"),
        None,
        &env.owner.cookie,
    )
    .await
    .expect_status(StatusCode::OK);
    let all = actions(&env).await;
    let renewed = all
        .iter()
        .find(|e| e["action"] == "shared_link.renew")
        .unwrap();
    let text = renewed.to_string();
    assert!(
        text.contains("detailed"),
        "what it shows from then on: {text}"
    );
}

#[tokio::test]
async fn a_part_comes_back_only_for_somebody_who_sees_it_and_from_numbers_that_hold_it() {
    let env = env().await;
    two_projects(&env).await;
    let day = today(&env);
    let (id, token) = made(
        &env,
        json!({ "kind": "analytics", "days": 7, "expires_in_days": 7, "leave_out": ["project"] }),
    )
    .await;
    let blind = with_rights(
        &env,
        "Kim",
        &["org.view", "usage.share", "usage.share.manage"],
    )
    .await;
    let r = change(&env, &id, json!({ "leave_out": [] }), &blind).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    assert!(!seen(&env, &token).await.to_string().contains("Checkout"));
    let r = change(
        &env,
        &id,
        json!({ "leave_out": ["project", "model"] }),
        &blind,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "less needs no right to see it");

    let (fixed, _) = made(
        &env,
        json!({
            "kind": "analytics", "live": false, "from": day, "to": day,
            "expires_in_days": 7, "leave_out": ["project"],
        }),
    )
    .await;
    // As snapshots were kept that hold only what they show.
    sql(&env, "UPDATE shared_links SET kept = NULL").await;
    let r = change(&env, &fixed, json!({ "leave_out": [] }), &env.owner.cookie).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
}

#[tokio::test]
async fn a_projects_link_hides_its_keys_by_place_and_the_playground_goes_by_itself() {
    let env = env().await;
    spend(&env, &today(&env), "gpt-4o", 4, "2").await;
    let (_, token) = made(
        &env,
        json!({
            "kind": "analytics", "project": env.project, "days": 7,
            "expires_in_days": 7, "hide_keys": true,
        }),
    )
    .await;
    let v = seen(&env, &token).await;
    let key = &split(&v, "key")["groups"][0];
    assert_eq!(
        (&key["key"], &key["name"], &key["number"]),
        (&json!("playground"), &Value::Null, &Value::Null)
    );
    assert_eq!(key["groups"], Value::Null, "a project has one level");
}

#[tokio::test]
async fn a_single_day_goes_by_the_hour_once_hours_were_kept_all_day() {
    let env = env().await;
    spend(&env, &today(&env), "gpt-4o", 4, "2").await;
    let link = json!({ "kind": "analytics", "days": 1, "expires_in_days": 7 });
    let (_, token) = made(&env, link).await;
    // Where the install began to keep hours during the day, only the day has all of it.
    for (hour, step) in [(12, "day"), (0, "hour")] {
        let at = time::Time::from_hms(hour, 0, 0).unwrap();
        sqlx::query("UPDATE usage_quarter_hours_since SET since = $1")
            .bind(env.app.clock.now().replace_time(at))
            .execute(&env.app.state.pg)
            .await
            .unwrap();
        let v = seen(&env, &token).await;
        assert_eq!(split(&v, "project")["step"], step, "kept since {hour}:00");
    }
}

#[tokio::test]
async fn the_list_of_links_works_without_reading_their_numbers() {
    let env = env().await;
    two_projects(&env).await;
    let day = today(&env);
    let still =
        json!({ "kind": "analytics", "live": false, "from": day, "to": day, "expires_in_days": 7 });
    let (id, token) = made(&env, still).await;
    let org = uuid(&env.owner.org_id);
    let now = env.app.clock.now();
    let listed = kaeso_store::pg::shared_links::list(&env.app.state.pg, org, None, now)
        .await
        .unwrap();
    assert!(listed[0].snapshot.is_none() && listed[0].kept.is_none());
    let hash = kaeso_core::secret::hash(&token);
    let opened = kaeso_store::pg::shared_links::by_token(&env.app.state.pg, &hash)
        .await
        .unwrap()
        .unwrap();
    assert!(opened.snapshot.is_some() && opened.kept.is_none());
    // What everyone could see is still there for a change.
    let r = change(
        &env,
        &id,
        json!({ "hide_projects": true }),
        &env.owner.cookie,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert!(!seen(&env, &token).await.to_string().contains("Checkout"));
}
