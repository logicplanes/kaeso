#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use axum::http::{Method, StatusCode};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use common::{App, Owner};
use kaeso_core::clock::Clock;
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const ENDED: &str = "This sign-in has expired or was already used; start again from the app.";

struct Pkce {
    verifier: String,
    challenge: String,
}

fn pkce() -> Pkce {
    let verifier = kaeso_crypto::random_token();
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    Pkce {
        verifier,
        challenge,
    }
}

async fn hand_off(app: &App, cookie: &str, pkce: &Pkce) -> common::Resp {
    app.post(
        "/auth/app-handoff",
        json!({ "code_challenge": pkce.challenge, "code_challenge_method": "S256" }),
        Some(cookie),
    )
    .await
}

async fn code(app: &App, cookie: &str, pkce: &Pkce) -> String {
    let r = hand_off(app, cookie, pkce)
        .await
        .expect_status(StatusCode::CREATED);
    r.body["code"].as_str().unwrap().to_owned()
}

async fn exchange(app: &App, code: &str, verifier: &str, cookie: Option<&str>) -> common::Resp {
    app.post(
        "/auth/app-handoff/exchange",
        json!({ "code": code, "code_verifier": verifier }),
        cookie,
    )
    .await
}

#[track_caller]
fn refused(r: &common::Resp) {
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(
        r.body,
        json!({ "error": { "type": "invalid_request", "message": ENDED } }),
        "every refusal reads the same"
    );
    assert!(r.cookie().is_none());
}

async fn browser_session(app: &App) -> String {
    app.post(
        "/auth/password",
        json!({ "email": "owner@example.com", "password": common::PASSWORD }),
        None,
    )
    .await
    .expect_status(StatusCode::OK)
    .cookie()
    .unwrap()
}

#[tokio::test]
async fn the_app_signs_in_once_as_the_person_who_confirmed_in_the_browser() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    app.setup().await;
    let browser = browser_session(&app).await;
    let pkce = pkce();

    let made = hand_off(&app, &browser, &pkce)
        .await
        .expect_status(StatusCode::CREATED);
    let code = made.body["code"].as_str().unwrap().to_owned();
    assert!(code.len() >= 43, "{code}");
    assert_eq!(
        made.body["expires_at"],
        json!(
            (app.clock.now() + time::Duration::seconds(60))
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap()
        )
    );

    let signed_in = exchange(&app, &code, &pkce.verifier, None)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(signed_in.body["status"], "signed_in");
    assert_eq!(signed_in.body["user"]["email"], "owner@example.com");
    let set_cookie = signed_in
        .headers
        .get_all(axum::http::header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find(|c| c.starts_with("__Host-kaeso_session="))
        .unwrap()
        .to_owned();
    assert!(
        set_cookie.contains("HttpOnly")
            && set_cookie.contains("Secure")
            && set_cookie.contains("SameSite=Lax")
            && set_cookie.contains("Path=/")
            && set_cookie.contains("Max-Age=2592000"),
        "{set_cookie}"
    );
    let in_app = signed_in.cookie().unwrap();
    assert_ne!(in_app, browser);
    let who = app
        .get("/auth/session", &in_app)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(who.body["user"]["email"], "owner@example.com");
    assert_eq!(who.body["session"]["method"], "password");
    assert_eq!(
        app.get("/auth/session", &browser).await.status,
        StatusCode::OK,
        "the browser stays signed in"
    );
    let listed = app.get("/auth/sessions", &in_app).await;
    let current: Vec<&Value> = listed.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["current"] == true)
        .map(|s| &s["id"])
        .collect();
    assert_eq!(
        current,
        [&signed_in.body["session"]["id"]],
        "the app's session is listed under Sessions: {:?}",
        listed.body
    );

    refused(&exchange(&app, &code, &pkce.verifier, None).await);
    s.cleanup().await;
}

async fn session_like(
    app: &App,
    owner: &Owner,
    second_factor: bool,
    signed_in_at: time::OffsetDateTime,
    expires_at: time::OffsetDateTime,
) -> String {
    let token = kaeso_crypto::random_token();
    kaeso_store::pg::sessions::insert(
        &app.state.pg,
        &kaeso_store::pg::sessions::NewSession {
            id: uuid::Uuid::now_v7(),
            token_hash: &kaeso_core::secret::hash(&token),
            user_id: common::uuid(&owner.user_id),
            method: "magic_link",
            second_factor,
            oidc_org_id: None,
            signed_in_at,
            now: app.clock.now(),
            expires_at,
            ip: None,
            user_agent: None,
        },
    )
    .await
    .unwrap();
    token
}

#[tokio::test]
async fn the_apps_session_carries_the_browsers_sign_in_and_ends_no_later() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let now = app.clock.now();
    let signed_in_at = now - time::Duration::hours(2);
    let ends = now + time::Duration::days(3);
    let browser = session_like(&app, &owner, true, signed_in_at, ends).await;
    let pkce = pkce();
    let code = code(&app, &browser, &pkce).await;

    let session = exchange(&app, &code, &pkce.verifier, None)
        .await
        .expect_status(StatusCode::OK)
        .body["session"]
        .clone();
    let at = |t: time::OffsetDateTime| {
        json!(
            t.format(&time::format_description::well_known::Rfc3339)
                .unwrap()
        )
    };
    assert_eq!(session["method"], "magic_link");
    assert_eq!(session["second_factor"], true);
    assert_eq!(session["sso_org"], Value::Null);
    assert_eq!(session["signed_in_at"], at(signed_in_at));
    assert_eq!(session["expires_at"], at(ends));
    s.cleanup().await;
}

#[tokio::test]
async fn a_code_works_for_a_minute() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let pkce = pkce();

    let early = code(&app, &owner.cookie, &pkce).await;
    app.clock.advance(time::Duration::seconds(59));
    exchange(&app, &early, &pkce.verifier, None)
        .await
        .expect_status(StatusCode::OK);

    let late = code(&app, &owner.cookie, &pkce).await;
    app.clock.advance(time::Duration::seconds(60));
    refused(&exchange(&app, &late, &pkce.verifier, None).await);
    s.cleanup().await;
}

#[tokio::test]
async fn every_refusal_is_the_same_and_a_refused_code_is_used_up() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let pkce = pkce();

    let wrong = code(&app, &owner.cookie, &pkce).await;
    refused(&exchange(&app, &wrong, &self::pkce().verifier, None).await);
    refused(&exchange(&app, &wrong, &pkce.verifier, None).await);

    let short = code(&app, &owner.cookie, &pkce).await;
    refused(&exchange(&app, &short, "short", None).await);

    refused(&exchange(&app, &kaeso_crypto::random_token(), &pkce.verifier, None).await);

    let (grace_cookie, grace_id) = common::join(
        &app,
        &owner,
        json!({ "email": "grace@example.com", "role": "member" }),
        "Grace",
    )
    .await;
    let graces = code(&app, &grace_cookie, &pkce).await;
    app.post(
        &format!("/instance/users/{grace_id}/deactivate"),
        json!({}),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    refused(&exchange(&app, &graces, &pkce.verifier, None).await);

    let signed_out = browser_session(&app).await;
    let after_sign_out = code(&app, &signed_out, &pkce).await;
    app.post("/auth/logout", json!({}), Some(&signed_out))
        .await
        .expect_status(StatusCode::NO_CONTENT);
    refused(&exchange(&app, &after_sign_out, &pkce.verifier, None).await);
    s.cleanup().await;
}

#[tokio::test]
async fn the_app_replaces_the_session_it_had() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let earlier = browser_session(&app).await;
    let pkce = pkce();
    let code = code(&app, &owner.cookie, &pkce).await;

    let now = exchange(&app, &code, &pkce.verifier, Some(&earlier))
        .await
        .expect_status(StatusCode::OK)
        .cookie()
        .unwrap();
    assert_eq!(
        app.get("/auth/session", &earlier).await.status,
        StatusCode::UNAUTHORIZED
    );
    app.get("/auth/session", &now)
        .await
        .expect_status(StatusCode::OK);
    s.cleanup().await;
}

#[tokio::test]
async fn making_a_code_needs_a_full_console_session() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let pkce = pkce();
    let body = json!({ "code_challenge": pkce.challenge, "code_challenge_method": "S256" });

    let anonymous = app.post("/auth/app-handoff", body.clone(), None).await;
    assert_eq!(
        anonymous.status,
        StatusCode::UNAUTHORIZED,
        "{:?}",
        anonymous.body
    );

    let elsewhere = app
        .call_with(
            Method::POST,
            "/auth/app-handoff",
            Some(body.clone()),
            Some(&owner.cookie),
            Some("https://evil.example"),
        )
        .await;
    assert_eq!(
        elsewhere.status,
        StatusCode::FORBIDDEN,
        "{:?}",
        elsewhere.body
    );

    let token = kaeso_crypto::random_token();
    let now = app.clock.now();
    kaeso_store::pg::sessions::insert(
        &app.state.pg,
        &kaeso_store::pg::sessions::NewSession {
            id: uuid::Uuid::now_v7(),
            token_hash: &kaeso_core::secret::hash(&token),
            user_id: common::uuid(&owner.user_id),
            method: "oidc",
            second_factor: false,
            oidc_org_id: Some(common::uuid(&owner.org_id)),
            signed_in_at: now,
            now,
            expires_at: now + time::Duration::days(7),
            ip: None,
            user_agent: None,
        },
    )
    .await
    .unwrap();
    let guest_sso = app
        .post("/auth/app-handoff", body.clone(), Some(&token))
        .await;
    assert_eq!(
        guest_sso.status,
        StatusCode::FORBIDDEN,
        "{:?}",
        guest_sso.body
    );
    assert_eq!(guest_sso.error_type(), "other_sign_in_required");

    for (bad, param) in [
        (
            json!({ "code_challenge": "too-short", "code_challenge_method": "S256" }),
            "code_challenge",
        ),
        (
            json!({ "code_challenge": pkce.challenge, "code_challenge_method": "plain" }),
            "code_challenge_method",
        ),
    ] {
        let r = app
            .post("/auth/app-handoff", bad, Some(&owner.cookie))
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
        assert_eq!(r.body["error"]["param"], param, "{:?}", r.body);
    }
    s.cleanup().await;
}

#[tokio::test]
async fn codes_and_exchanges_are_rate_limited() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let pkce = pkce();
    for _ in 0..10 {
        code(&app, &owner.cookie, &pkce).await;
    }
    let limited = hand_off(&app, &owner.cookie, &pkce).await;
    assert_eq!(
        limited.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{:?}",
        limited.body
    );
    assert_eq!(
        limited.body["error"]["message"],
        "Too many app sign-ins; try again in 15 minutes."
    );
    assert!(limited.headers.contains_key("retry-after"));

    for _ in 0..50 {
        refused(&exchange(&app, &kaeso_crypto::random_token(), &pkce.verifier, None).await);
    }
    let throttled = exchange(&app, &kaeso_crypto::random_token(), &pkce.verifier, None).await;
    assert_eq!(
        throttled.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{:?}",
        throttled.body
    );
    assert_eq!(throttled.error_type(), "rate_limited");
    s.cleanup().await;
}

#[tokio::test]
async fn sign_in_pages_learn_that_the_install_hands_sign_ins_to_the_app() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    app.setup().await;
    let page = app.call(Method::GET, "/auth/methods", None, None).await;
    assert_eq!(page.body["app_handoff"], true, "{:?}", page.body);
    let address = app
        .post("/auth/methods", json!({ "email": "ada@example.com" }), None)
        .await;
    assert_eq!(address.body["app_handoff"], true, "{:?}", address.body);
    s.cleanup().await;
}
