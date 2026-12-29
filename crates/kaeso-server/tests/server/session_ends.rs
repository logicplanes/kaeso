#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use axum::http::StatusCode;
use common::{App, Owner, PASSWORD, Resp, totp_code};
use kaeso_testkit::services::TestServices;
use serde_json::json;

const NEW: &str = "a brand new passphrase";

async fn password(app: &App) -> Resp {
    app.post(
        "/auth/password",
        json!({ "email": "owner@example.com", "password": PASSWORD }),
        None,
    )
    .await
}

async fn mailed_token(app: &App, path: &str) -> String {
    let seen = app.mail.to("owner@example.com").len();
    app.post(path, json!({ "email": "owner@example.com" }), None)
        .await
        .expect_status(StatusCode::OK);
    app.wait_for_token("owner@example.com", seen).await
}

async fn turn_on_two_factor(app: &App, owner: &Owner) -> String {
    let begun = app.post("/me/totp", json!({}), Some(&owner.cookie)).await;
    let secret = begun.body["secret"].as_str().unwrap().to_owned();
    app.post(
        "/me/totp/confirm",
        json!({ "code": totp_code(&secret, app) }),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    app.clock.advance(time::Duration::seconds(30));
    secret
}

/// A change to the owner's account that hasn't committed yet.
async fn changing(
    s: &TestServices,
    set: &'static str,
) -> sqlx::Transaction<'static, sqlx::Postgres> {
    let mut held = s.pg.begin().await.unwrap();
    sqlx::query(set).execute(&mut *held).await.unwrap();
    held
}

async fn live_sessions(s: &TestServices) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM sessions WHERE revoked_at IS NULL")
        .fetch_one(&s.pg)
        .await
        .unwrap()
}

async fn password_hash(s: &TestServices) -> String {
    sqlx::query_scalar("SELECT password_hash FROM users WHERE email = 'owner@example.com'")
        .fetch_one(&s.pg)
        .await
        .unwrap()
}

/// Lets `request` run into a lock and gives up on it there, as a client that hangs up does.
async fn abandoned_at_the_lock(
    s: &TestServices,
    held: sqlx::Transaction<'static, sqlx::Postgres>,
    request: impl Future<Output = Resp>,
) {
    {
        tokio::pin!(request);
        let early = tokio::select! {
            r = &mut request => Some(r.body),
            () = common::until_a_lock_is_awaited(&s.pg) => None,
        };
        assert!(early.is_none(), "the request did not wait: {early:?}");
    }
    held.rollback().await.unwrap();
}

#[tokio::test]
async fn a_new_password_is_stored_only_with_the_end_of_the_sessions() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let elsewhere = password(&app).await.cookie().unwrap();
    let token = mailed_token(&app, "/auth/password-reset").await;
    for (path, body, cookie, ended) in [
        (
            "/me/password",
            json!({ "current_password": PASSWORD, "new_password": NEW }),
            Some(owner.cookie.as_str()),
            &elsewhere,
        ),
        (
            "/auth/password-reset/verify",
            json!({ "token": token, "password": "yet another passphrase" }),
            None,
            &owner.cookie,
        ),
    ] {
        let before = password_hash(&s).await;
        let mut held = s.pg.begin().await.unwrap();
        sqlx::query("SELECT 1 FROM sessions FOR UPDATE")
            .execute(&mut *held)
            .await
            .unwrap();
        abandoned_at_the_lock(&s, held, app.post(path, body.clone(), cookie)).await;
        assert_eq!(
            password_hash(&s).await,
            before,
            "{path} left a new password and the old sessions"
        );
        if path == "/me/password" {
            // Only abandoned: once stored, it would end the link the reset needs.
            continue;
        }
        app.post(path, body, cookie)
            .await
            .expect_status(StatusCode::OK);
        assert_eq!(
            app.get("/auth/session", ended).await.status,
            StatusCode::UNAUTHORIZED
        );
    }
    s.cleanup().await;
}

#[tokio::test]
async fn a_sign_in_that_checked_a_password_replaced_meanwhile_is_refused() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    app.setup().await;
    let before = live_sessions(&s).await;
    let held = changing(&s, "UPDATE users SET password_hash = 'replaced'").await;
    let r = common::once_it_waits(&s, held, password(&app)).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{:?}", r.body);
    assert_eq!(live_sessions(&s).await, before);
    s.cleanup().await;
}

#[tokio::test]
async fn no_way_to_sign_in_outlives_an_account_deactivated_meanwhile() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    const OFF: &str = "UPDATE users SET state = 'deactivated'";
    const ON: &str = "UPDATE users SET state = 'active'";
    let before = live_sessions(&s).await;

    let link = mailed_token(&app, "/auth/magic-link").await;
    let held = changing(&s, OFF).await;
    let verify = app.post("/auth/magic-link/verify", json!({ "token": link }), None);
    let r = common::once_it_waits(&s, held, verify).await;
    assert!(r.status.is_client_error(), "{:?}", r.body);
    changing(&s, ON).await.commit().await.unwrap();

    let secret = turn_on_two_factor(&app, &owner).await;
    let challenge = password(&app).await.expect_status(StatusCode::ACCEPTED);
    let held = changing(&s, OFF).await;
    let second = app.post(
        "/auth/totp",
        json!({
            "challenge": challenge.body["challenge"],
            "code": totp_code(&secret, &app),
        }),
        None,
    );
    let r = common::once_it_waits(&s, held, second).await;
    assert!(r.status.is_client_error(), "{:?}", r.body);
    assert_eq!(live_sessions(&s).await, before);
    s.cleanup().await;
}

#[tokio::test]
async fn two_factor_is_on_only_with_its_recovery_codes() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let begun = app.post("/me/totp", json!({}), Some(&owner.cookie)).await;
    let secret = begun.body["secret"].as_str().unwrap().to_owned();
    let confirm = || {
        app.post(
            "/me/totp/confirm",
            json!({ "code": totp_code(&secret, &app) }),
            Some(&owner.cookie),
        )
    };
    let held = changing(
        &s,
        "LOCK TABLE user_recovery_codes IN ACCESS EXCLUSIVE MODE",
    )
    .await;
    abandoned_at_the_lock(&s, held, confirm()).await;
    let on: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM user_totp WHERE enabled_at IS NOT NULL)")
            .fetch_one(&s.pg)
            .await
            .unwrap();
    assert!(!on, "two-factor is on, and nobody ever saw a recovery code");
    let done = confirm().await.expect_status(StatusCode::OK);
    assert_eq!(done.body["recovery_codes"].as_array().unwrap().len(), 10);
    s.cleanup().await;
}

#[tokio::test]
async fn nobody_is_told_of_a_change_to_their_account_that_was_not_stored() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let (ada, id) = common::join(
        &app,
        &owner,
        json!({ "email": "ada@example.com", "role": "member" }),
        "Ada",
    )
    .await;
    for (path, kind) in [
        ("deactivate", "account_deactivated"),
        ("reset-2fa", "two_factor_reset"),
    ] {
        let change = format!("/instance/users/{id}/{path}");
        let request = || app.post(&change, json!({}), Some(&owner.cookie));
        let told = || {
            app.mail
                .to("ada@example.com")
                .iter()
                .filter(|m| m.kind.as_str() == kind)
                .count()
        };
        let held = changing(&s, "LOCK TABLE audit_events IN EXCLUSIVE MODE").await;
        abandoned_at_the_lock(&s, held, request()).await;
        app.state.mailer.flush().await;
        assert_eq!(told(), 0, "{path}: an email about nothing");
        assert_eq!(
            app.get("/auth/session", &ada).await.status,
            StatusCode::OK,
            "{path}: signed out by nothing"
        );
        if path == "deactivate" {
            continue;
        }
        let r = request().await;
        assert!(r.status.is_success(), "{:?}", r.body);
        app.state.mailer.flush().await;
        assert_eq!(told(), 1);
    }
    s.cleanup().await;
}
