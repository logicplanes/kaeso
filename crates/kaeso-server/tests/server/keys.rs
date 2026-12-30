#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::time::Duration;

use axum::http::{Method, StatusCode};
use common::{App, Owner};
use kaeso_core::clock::Clock;
use kaeso_server::jobs::Ran;
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};

use common::PASSWORD;

async fn key(app: &App, owner: &Owner, project: &str, body: Value) -> (String, Value) {
    let r = app
        .post(
            &format!("/orgs/{}/projects/{project}/keys", owner.org_id),
            body,
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    (
        r.body["secret"].as_str().unwrap().to_owned(),
        r.body.clone(),
    )
}

#[tokio::test]
async fn keys_show_their_secret_once_and_follow_the_expiry_rules() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let project = common::first_project(&app, &owner).await;
    let (secret, created) = key(
        &app,
        &owner,
        &project,
        json!({ "name": "bot", "expires_in_days": 30 }),
    )
    .await;
    assert!(
        secret.starts_with("sk-kso-") && secret.len() == 55,
        "{secret}"
    );
    assert_eq!(created["access"], "inference");
    assert_eq!(created["state"], "active");
    assert_eq!(created["principal"]["id"], owner.user_id);
    let redacted = created["redacted"].as_str().unwrap();
    assert!(redacted.starts_with(&secret[..13]) && redacted.ends_with(&secret[secret.len() - 4..]));
    let list = app
        .get(
            &format!("/orgs/{}/projects/{project}/keys", owner.org_id),
            &owner.cookie,
        )
        .await;
    assert!(!list.body.to_string().contains(&secret));
    let (stored,): (i64,) = sqlx::query_as("SELECT count(*) FROM api_keys WHERE secret_hash = $1")
        .bind(secret.as_bytes())
        .fetch_one(&app.state.pg)
        .await
        .unwrap();
    assert_eq!(stored, 0);

    let base = format!("/orgs/{}/projects/{project}/keys", owner.org_id);
    assert_eq!(
        app.post(
            &base,
            json!({ "name": "x", "expires_in_days": 5 }),
            Some(&owner.cookie)
        )
        .await
        .status,
        StatusCode::BAD_REQUEST
    );
    app.call(
        Method::PUT,
        &format!("/orgs/{}/security/key-policy", owner.org_id),
        Some(json!({ "max_key_lifetime_days": 30 })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    let r = app
        .post(
            &base,
            json!({ "name": "x", "expires_in_days": 90 }),
            Some(&owner.cookie),
        )
        .await;
    assert!(
        r.body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("30 days"),
        "{:?}",
        r.body
    );
    let r = app
        .post(&base, json!({ "name": "x" }), Some(&owner.cookie))
        .await;
    assert!(
        r.body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("never"),
        "{:?}",
        r.body
    );
    s.cleanup().await;
}

#[tokio::test]
async fn a_key_expires_on_the_date_sent_and_a_misspelt_field_is_refused() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let project = common::first_project(&app, &owner).await;
    let base = format!("/orgs/{}/projects/{project}/keys", owner.org_id);
    let on = (app.clock.now() + time::Duration::days(20)).date();
    let (_, created) = key(
        &app,
        &owner,
        &project,
        json!({ "name": "dated", "expires_on": on.to_string() }),
    )
    .await;
    assert_eq!(created["expires_at"], format!("{on}T00:00:00Z"));

    let refused = |body: Value| {
        let (app, owner, base) = (&app, &owner, &base);
        async move {
            let r = app.post(base, body, Some(&owner.cookie)).await;
            assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
            (
                r.body["error"]["param"].clone(),
                r.body["error"]["message"].clone(),
            )
        }
    };
    refused(json!({ "name": "x", "expires_on": "18.11.2026" })).await;
    let today = app.clock.now().date();
    let (param, message) = refused(json!({ "name": "x", "expires_on": today.to_string() })).await;
    assert_eq!(param, "expires_on");
    assert_eq!(message, "The expiry date must be in the future.");
    let (param, message) = refused(json!({ "name": "x", "expires_in_day": 30 })).await;
    assert_eq!(param, "expires_in_day");
    assert_eq!(message, "`expires_in_day` is not a field of this request.");

    // The same date in the instance's zone, by either name, and in no other.
    app.call(
        Method::PATCH,
        "/instance/settings",
        Some(json!({ "timezone": "Asia/Kolkata" })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    let before = on.previous_day().unwrap();
    for (zone, at) in [
        ("instance", format!("{before}T18:30:00Z")),
        ("Asia/Kolkata", format!("{before}T18:30:00Z")),
        ("UTC", format!("{on}T00:00:00Z")),
    ] {
        let body = json!({ "name": "dated", "expires_on": on.to_string(), "time_zone": zone });
        let (_, created) = key(&app, &owner, &project, body).await;
        assert_eq!(created["expires_at"], at, "{zone}");
    }
    let body = json!({ "name": "x", "expires_on": on.to_string(), "time_zone": "Asia/Tokyo" });
    let (param, message) = refused(body).await;
    assert_eq!(param, "time_zone");
    assert_eq!(
        message,
        "Use `UTC`, or `instance` for the instance's time zone, `Asia/Kolkata`."
    );

    let r = app
        .call(
            Method::PATCH,
            &format!("/orgs/{}/projects/{project}", owner.org_id),
            Some(json!({ "nmae": "renamed" })),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "nmae");
    s.cleanup().await;
}

#[tokio::test]
async fn platform_access_needs_its_right_and_a_recent_sign_in() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let project = common::first_project(&app, &owner).await;
    let base = format!("/orgs/{}/projects/{project}/keys", owner.org_id);
    let (dev, _) = common::join_first_project(
        &app,
        &owner,
        json!({ "email": "dev@example.com", "preset": "developer" }),
        "Dev",
    )
    .await;
    assert_eq!(
        app.post(&base, json!({ "name": "inf" }), Some(&dev))
            .await
            .status,
        StatusCode::CREATED
    );
    let r = app
        .post(
            &base,
            json!({ "name": "plat", "access": "platform" }),
            Some(&dev),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert!(
        r.body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("keys.platform_access.grant")
    );
    assert_eq!(
        app.post(
            &base,
            json!({ "name": "plat", "access": "both" }),
            Some(&owner.cookie)
        )
        .await
        .status,
        StatusCode::CREATED
    );
    app.clock.advance(time::Duration::minutes(16));
    let r = app
        .post(
            &base,
            json!({ "name": "late", "access": "platform" }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.error_type(), "recent_sign_in_required");
    s.cleanup().await;
}

#[tokio::test]
async fn keys_reach_only_what_their_kind_and_principal_allow() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let org = owner.org_id.clone();
    let project = common::first_project(&app, &owner).await;
    let other = app
        .post(
            &format!("/orgs/{org}/projects"),
            json!({ "name": "Other" }),
            Some(&owner.cookie),
        )
        .await
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (inference, _) = key(&app, &owner, &project, json!({ "name": "inf" })).await;
    let (platform, _) = key(
        &app,
        &owner,
        &project,
        json!({ "name": "plat", "access": "platform" }),
    )
    .await;

    let r = app
        .with_key(
            Method::GET,
            &format!("/orgs/{org}/projects/{project}"),
            None,
            &inference,
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert!(
        r.body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("no Platform API access")
    );
    let r = app
        .with_key(
            Method::GET,
            &format!("/orgs/{org}/projects/{project}/members"),
            None,
            &platform,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let created = app
        .with_key(
            Method::POST,
            &format!("/orgs/{org}/projects/{project}/service-accounts"),
            Some(json!({ "name": "by-key", "preset": "viewer" })),
            &platform,
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{:?}", created.body);
    assert_eq!(
        app.with_key(
            Method::GET,
            &format!("/orgs/{org}/projects/{other}"),
            None,
            &platform
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.with_key(
            Method::GET,
            &format!("/orgs/{org}/members"),
            None,
            &platform
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.with_key(Method::GET, "/me", None, &platform)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.with_key(Method::GET, "/instance/users", None, &platform)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    let log = app
        .get(
            &format!("/orgs/{org}/audit-log?action=service_account."),
            &owner.cookie,
        )
        .await;
    assert_eq!(log.body["data"][0]["actor"]["kind"], "api_key");

    let r = app
        .post(
            &format!("/orgs/{org}/platform-keys"),
            json!({ "name": "terraform" }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let org_key = r.body["secret"].as_str().unwrap().to_owned();
    assert!(org_key.starts_with("sk-kso-org-"));
    let r = app
        .with_key(
            Method::POST,
            &format!("/orgs/{org}/projects"),
            Some(json!({ "name": "By org key" })),
            &org_key,
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert_eq!(
        app.with_key(
            Method::GET,
            &format!("/orgs/{org}/projects/{other}/keys"),
            None,
            &org_key
        )
        .await
        .status,
        StatusCode::OK
    );
    assert_eq!(
        app.with_key(Method::DELETE, &format!("/orgs/{org}"), None, &org_key)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        app.with_key(
            Method::POST,
            &format!("/orgs/{org}/platform-keys"),
            Some(json!({ "name": "x" })),
            &org_key
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    let elsewhere = app
        .post(
            "/me/orgs",
            json!({ "name": "Elsewhere" }),
            Some(&owner.cookie),
        )
        .await
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        app.with_key(Method::GET, &format!("/orgs/{elsewhere}"), None, &org_key)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let mut tampered = platform.clone();
    tampered.pop();
    tampered.push(if platform.ends_with('a') { 'b' } else { 'a' });
    assert_eq!(
        app.with_key(
            Method::GET,
            &format!("/orgs/{org}/projects/{project}"),
            None,
            &tampered
        )
        .await
        .status,
        StatusCode::UNAUTHORIZED
    );
    s.cleanup().await;
}

#[tokio::test]
async fn disabled_keys_stop_on_every_instance_within_five_seconds() {
    let s = TestServices::start().await;
    let a = App::start(&s).await;
    let b = a.second_instance(&s).await;
    let owner = a.setup().await;
    let org = owner.org_id.clone();
    let project = common::first_project(&a, &owner).await;
    let (platform, created) = key(
        &a,
        &owner,
        &project,
        json!({ "name": "plat", "access": "platform" }),
    )
    .await;
    let path = format!("/orgs/{org}/projects/{project}");
    assert_eq!(
        b.with_key(Method::GET, &path, None, &platform).await.status,
        StatusCode::OK
    );
    let id = created["id"].as_str().unwrap();
    let r = a
        .post(
            &format!("/orgs/{org}/projects/{project}/keys/{id}/disable"),
            json!({}),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.body["state"], "disabled");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while b.with_key(Method::GET, &path, None, &platform).await.status != StatusCode::UNAUTHORIZED {
        assert!(
            tokio::time::Instant::now() < deadline,
            "instance B still accepts the disabled key"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let r = b.with_key(Method::GET, &path, None, &platform).await;
    assert!(
        r.body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("disabled")
    );
    a.post(
        &format!("/orgs/{org}/projects/{project}/keys/{id}/enable"),
        json!({}),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while b.with_key(Method::GET, &path, None, &platform).await.status != StatusCode::OK {
        assert!(
            tokio::time::Instant::now() < deadline,
            "instance B still refuses the enabled key"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    s.cleanup().await;
}

#[tokio::test]
async fn expired_archived_and_orphaned_keys_are_refused() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let org = owner.org_id.clone();
    let project = common::first_project(&app, &owner).await;
    let path = format!("/orgs/{org}/projects/{project}");
    let (short, _) = key(
        &app,
        &owner,
        &project,
        json!({ "name": "short", "access": "platform", "expires_in_days": 1 }),
    )
    .await;
    let (other, created) = key(
        &app,
        &owner,
        &project,
        json!({ "name": "other", "access": "platform" }),
    )
    .await;
    assert_eq!(
        app.with_key(Method::GET, &path, None, &short).await.status,
        StatusCode::OK
    );
    app.clock.advance(time::Duration::days(1));
    let r = app.with_key(Method::GET, &path, None, &short).await;
    assert!(
        r.body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("expired"),
        "{:?}",
        r.body
    );
    let listed = app
        .get(
            &format!("{path}/keys"),
            &app.post(
                "/auth/password",
                json!({ "email": "owner@example.com", "password": PASSWORD }),
                None,
            )
            .await
            .cookie()
            .unwrap(),
        )
        .await;
    assert!(
        listed.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|k| k["state"] == "expired"),
        "expired keys stay listed"
    );
    let fresh = app
        .post(
            "/auth/password",
            json!({ "email": "owner@example.com", "password": PASSWORD }),
            None,
        )
        .await
        .cookie()
        .unwrap();
    let id = created["id"].as_str().unwrap();
    app.post(
        &format!("{path}/keys/{id}/archive"),
        json!({}),
        Some(&fresh),
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(
        app.post(&format!("{path}/keys/{id}/enable"), json!({}), Some(&fresh))
            .await
            .status,
        StatusCode::CONFLICT
    );
    assert!(
        app.with_key(Method::GET, &path, None, &other).await.body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("archived")
    );
    let fresh_owner = Owner {
        cookie: fresh.clone(),
        ..owner
    };
    let (live, _) = key(
        &app,
        &fresh_owner,
        &project,
        json!({ "name": "live", "access": "platform" }),
    )
    .await;
    app.call(Method::DELETE, &format!("/orgs/{org}"), None, Some(&fresh))
        .await
        .expect_status(StatusCode::OK);
    let r = app.with_key(Method::GET, &path, None, &live).await;
    assert!(
        r.body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("scheduled for deletion"),
        "{:?}",
        r.body
    );
    s.cleanup().await;
}

#[tokio::test]
async fn users_manage_their_own_keys_and_get_expiry_warnings() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let project = common::first_project(&app, &owner).await;
    let (_, created) = key(
        &app,
        &owner,
        &project,
        json!({ "name": "soon", "expires_in_days": 7 }),
    )
    .await;
    let mine = app.get("/me/keys", &owner.cookie).await;
    assert_eq!(mine.body["data"].as_array().unwrap().len(), 1);
    let id = created["id"].as_str().unwrap();
    let r = app
        .post(
            &format!("/me/keys/{id}/disable"),
            json!({}),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.body["state"], "disabled");
    app.post(
        &format!("/me/keys/{id}/enable"),
        json!({}),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);

    app.call(
        Method::PATCH,
        "/instance/settings",
        Some(json!({ "timezone": "Asia/Tokyo" })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    let job = kaeso_server::jobs::all()
        .into_iter()
        .find(|j| j.name == "key_expiry_warnings")
        .unwrap();
    assert_eq!(
        kaeso_server::jobs::run_once(&app.state, job)
            .await
            .unwrap()
            .unwrap(),
        Ran::worked("sent 1 key expiry warnings")
    );
    assert_eq!(
        kaeso_server::jobs::run_once(&app.state, job)
            .await
            .unwrap()
            .unwrap(),
        Ran::idle("sent 0 key expiry warnings")
    );
    app.clock
        .advance(time::Duration::days(6) + time::Duration::hours(1));
    assert_eq!(
        kaeso_server::jobs::run_once(&app.state, job)
            .await
            .unwrap()
            .unwrap(),
        Ran::worked("sent 1 key expiry warnings")
    );
    app.wait_for_mail("owner@example.com", 2).await;
    assert_eq!(
        app.mail
            .to("owner@example.com")
            .iter()
            .filter(|m| m.kind.as_str() == "key_expiry_warning")
            .count(),
        2
    );
    // A key made for 7 days stops at the time it was made, so the warning says that time, on the
    // install's clock: Tokyo is nine hours ahead of UTC all year.
    let expires = time::OffsetDateTime::parse(
        created["expires_at"].as_str().unwrap(),
        &time::format_description::well_known::Rfc3339,
    )
    .unwrap()
    .to_offset(time::macros::offset!(+9));
    let stops = format!(
        "fail from {:02}:{:02} Asia/Tokyo that day.",
        expires.hour(),
        expires.minute()
    );
    assert!(
        app.mail
            .to("owner@example.com")
            .iter()
            .all(|m| m.kind.as_str() != "key_expiry_warning" || m.text.contains(&stops)),
        "{stops}"
    );
    let fresh = app
        .post(
            "/auth/password",
            json!({ "email": "owner@example.com", "password": PASSWORD }),
            None,
        )
        .await
        .cookie()
        .unwrap();
    app.call(
        Method::PUT,
        "/me/notifications",
        Some(json!({ "kinds": { "key_expiry": "off" } })),
        Some(&fresh),
    )
    .await
    .expect_status(StatusCode::OK);
    key(
        &app,
        &Owner {
            cookie: fresh.clone(),
            ..owner
        },
        &project,
        json!({ "name": "quiet", "expires_in_days": 1 }),
    )
    .await;
    assert_eq!(
        kaeso_server::jobs::run_once(&app.state, job)
            .await
            .unwrap()
            .unwrap(),
        Ran::idle("sent 0 key expiry warnings")
    );
    s.cleanup().await;
}

#[tokio::test]
async fn own_keys_follow_the_orgs_sign_in_requirements() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let project = common::first_project(&app, &owner).await;
    let (_, created) = key(&app, &owner, &project, json!({ "name": "bot" })).await;
    let id = created["id"].as_str().unwrap();
    let r = app
        .call(
            Method::PUT,
            &format!("/orgs/{}/security/require-2fa", owner.org_id),
            Some(json!({ "enabled": true })),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let password = app
        .post(
            "/auth/password",
            json!({ "email": "owner@example.com", "password": PASSWORD }),
            None,
        )
        .await
        .cookie()
        .unwrap();
    for action in ["disable", "enable", "archive"] {
        let r = app
            .post(
                &format!("/me/keys/{id}/{action}"),
                json!({}),
                Some(&password),
            )
            .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{action}: {:?}", r.body);
        assert!(
            r.body["error"]["message"]
                .as_str()
                .unwrap()
                .contains("two-factor"),
            "{:?}",
            r.body
        );
    }
    let r = app.get(&format!("/me/keys/{id}"), &password).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    let untouched: bool =
        sqlx::query_scalar("SELECT disabled_at IS NULL AND archived_at IS NULL FROM api_keys")
            .fetch_one(&app.state.pg)
            .await
            .unwrap();
    assert!(untouched);
    s.cleanup().await;
}

#[tokio::test]
async fn a_key_is_renamed_by_its_manager_or_owner_and_keeps_working() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let project = common::first_project(&app, &owner).await;
    let (secret, created) = key(&app, &owner, &project, json!({ "name": "test" })).await;
    let id = created["id"].as_str().unwrap();
    let path = format!("/orgs/{}/projects/{project}/keys/{id}", owner.org_id);
    let rename = |path: String, name: &'static str, cookie: String| {
        let app = &app;
        async move {
            app.call(
                Method::PATCH,
                &path,
                Some(json!({ "name": name })),
                Some(&cookie),
            )
            .await
        }
    };

    let r = rename(path.clone(), "support-bot", owner.cookie.clone()).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["name"], "support-bot");
    assert_eq!(
        app.get(&path, &owner.cookie).await.body["name"],
        "support-bot"
    );
    let models = common::v1::call_app(&app, "/v1/models", Some(&secret), false, None).await;
    assert_eq!(models.status, StatusCode::OK, "the secret keeps working");

    let audit = app
        .get(
            &format!("/orgs/{}/audit-log?action=key.rename", owner.org_id),
            &owner.cookie,
        )
        .await;
    let event = &audit.body["data"][0];
    assert_eq!(event["target_id"], id, "{event}");
    assert_eq!(
        (&event["before"]["name"], &event["after"]["name"]),
        (&json!("test"), &json!("support-bot")),
        "{event}"
    );

    let r = rename(format!("/me/keys/{id}"), "my bot", owner.cookie.clone()).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["name"], "my bot");
    let r = rename(path.clone(), "", owner.cookie.clone()).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "name");

    let (viewer, _) = common::join_first_project(
        &app,
        &owner,
        json!({ "email": "vic@example.com", "role": "member" }),
        "Vic",
    )
    .await;
    let r = rename(path.clone(), "mine now", viewer).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    assert_eq!(r.body["error"]["right"], "keys.all.manage");

    app.post(&format!("{path}/archive"), json!({}), Some(&owner.cookie))
        .await
        .expect_status(StatusCode::OK);
    let r = rename(path, "late", owner.cookie.clone()).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
}
