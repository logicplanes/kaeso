#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use kaeso_testkit::oidc::MockIdp;
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};

use crate::common::{self, App, ORIGIN, Owner};
use crate::oidc::{connect_org, link_account};
use crate::scim::{Scim, token};

const ADA: &str = "ada@acme.example";
const MANAGED_NAME: &str =
    "Your organization manages this name; change it at its identity provider.";

async fn acme(s: &TestServices) -> (App, Owner, MockIdp) {
    let app = App::start(s).await;
    let owner = app.setup().await;
    let idp = MockIdp::start("kaeso", "client-secret").await;
    connect_org(&app, &owner.org_id, &idp, "acme.example", None, false).await;
    sqlx::query("UPDATE organizations SET sso_default_preset = 'member' WHERE id = $1")
        .bind(common::uuid(&owner.org_id))
        .execute(&app.state.pg)
        .await
        .unwrap();
    (app, owner, idp)
}

/// Signs in at the provider, which calls the person `name`; answers with the session.
async fn sign_in(app: &App, idp: &MockIdp, email: &str, name: &str) -> String {
    let started = app
        .post("/auth/oidc/start", json!({ "email": email }), None)
        .await
        .expect_status(StatusCode::OK);
    let binding = started.set_cookie("__Host-kaeso_oidc").unwrap();
    let url = started.body["authorization_url"].as_str().unwrap();
    let auth = idp.authorize(url, email, name);
    let back = auth.redirect_uri.as_deref().unwrap();
    let req = Request::get(format!(
        "{}?code={}&state={}",
        back.strip_prefix(ORIGIN).unwrap(),
        auth.code,
        auth.state
    ))
    .header(header::COOKIE, format!("__Host-kaeso_oidc={binding}"))
    .body(Body::empty())
    .unwrap();
    app.raw(req).await.cookie().unwrap()
}

/// The account's name and whether its organization supplies it.
async fn named(app: &App, cookie: &str) -> (String, bool) {
    let me = app.get("/me", cookie).await.expect_status(StatusCode::OK);
    (
        me.body["name"].as_str().unwrap().to_owned(),
        me.body["name_managed"] == true,
    )
}

async fn rename(app: &App, cookie: &str, name: &str) -> (StatusCode, Option<String>) {
    let r = app
        .call(
            Method::PATCH,
            "/me",
            Some(json!({ "name": name })),
            Some(cookie),
        )
        .await;
    let message = r.body["error"]["message"].as_str().map(str::to_owned);
    (r.status, message)
}

fn refused() -> (StatusCode, Option<String>) {
    (StatusCode::FORBIDDEN, Some(MANAGED_NAME.to_owned()))
}

const DONE: (StatusCode, Option<String>) = (StatusCode::OK, None);

fn supplied(name: &str) -> (String, bool) {
    (name.to_owned(), true)
}

fn chosen(name: &str) -> (String, bool) {
    (name.to_owned(), false)
}

#[tokio::test]
async fn the_identity_provider_names_a_managed_account() {
    let s = TestServices::start().await;
    let (app, owner, idp) = acme(&s).await;
    let ada = sign_in(&app, &idp, ADA, "Ada Lovelace").await;
    assert_eq!(named(&app, &ada).await, supplied("Ada Lovelace"));
    assert_eq!(rename(&app, &ada, "Grace Hopper").await, refused());
    assert_eq!(named(&app, &ada).await, supplied("Ada Lovelace"));
    app.call(
        Method::PATCH,
        "/me",
        Some(json!({ "name": "Ada Lovelace", "locale": "de" })),
        Some(&ada),
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(
        rename(&app, &ada, "Grace Hopper").await,
        refused(),
        "sending the name it has hands nothing back"
    );

    let ada = sign_in(&app, &idp, ADA, "Ada King").await;
    assert_eq!(named(&app, &ada).await, supplied("Ada King"));
    let log = app
        .get(
            &format!("/orgs/{}/audit-log?action=user.update", owner.org_id),
            &owner.cookie,
        )
        .await;
    assert_eq!(log.body["data"][0]["before"]["name"], "Ada Lovelace");
    assert_eq!(
        log.body["data"][0]["after"],
        json!({ "name": "Ada King", "by": "identity_provider" })
    );

    app.call(
        Method::DELETE,
        &format!("/me/sso-links/{}", owner.org_id),
        None,
        Some(&ada),
    )
    .await
    .expect_status(StatusCode::NO_CONTENT);
    app.post("/auth/magic-link", json!({ "email": ADA }), None)
        .await
        .expect_status(StatusCode::OK);
    app.wait_for_mail(ADA, 1).await;
    let unlinked = app
        .post(
            "/auth/magic-link/verify",
            json!({ "token": app.last_token(ADA) }),
            None,
        )
        .await
        .cookie()
        .unwrap();
    assert_eq!(
        rename(&app, &unlinked, "Grace Hopper").await,
        refused(),
        "without the link too"
    );
    s.cleanup().await;
}

#[tokio::test]
async fn a_name_chosen_earlier_gives_way_at_the_next_single_sign_on() {
    let s = TestServices::start().await;
    let (app, _, idp) = acme(&s).await;
    let ada = sign_in(&app, &idp, ADA, "Ada Lovelace").await;
    sqlx::query("UPDATE users SET name = 'Grace Hopper', name_org_id = NULL WHERE email = $1")
        .bind(ADA)
        .execute(&app.state.pg)
        .await
        .unwrap();
    assert_eq!(named(&app, &ada).await, chosen("Grace Hopper"));
    let ada = sign_in(&app, &idp, ADA, "Ada Lovelace").await;
    assert_eq!(named(&app, &ada).await, supplied("Ada Lovelace"));
    s.cleanup().await;
}

#[tokio::test]
async fn whoever_gets_no_name_from_the_provider_or_isnt_managed_chooses_one() {
    let s = TestServices::start().await;
    let (app, owner, idp) = acme(&s).await;
    let ada = sign_in(&app, &idp, ADA, ADA).await;
    assert_eq!(rename(&app, &ada, "Ada Lovelace").await, DONE);
    let ada = sign_in(&app, &idp, ADA, ADA).await;
    assert_eq!(
        named(&app, &ada).await,
        chosen("Ada Lovelace"),
        "an address in place of a name is none"
    );

    link_account(
        &app,
        &idp,
        &owner.cookie,
        &owner.org_id,
        "sub-owner@acme.example",
        "owner@acme.example",
    )
    .await;
    let guest = sign_in(&app, &idp, "owner@acme.example", "Somebody Else").await;
    let (name, managed) = named(&app, &guest).await;
    assert_ne!(name, "Somebody Else");
    assert!(!managed);
    assert_eq!(rename(&app, &guest, "The Owner").await, DONE);
    s.cleanup().await;
}

#[tokio::test]
async fn the_directory_names_an_account_before_single_sign_on_does() {
    let s = TestServices::start().await;
    let (app, owner, idp) = acme(&s).await;
    let ada = sign_in(&app, &idp, ADA, ADA).await;
    assert_eq!(rename(&app, &ada, "Grace Hopper").await, DONE);

    let scim = Scim {
        app: &app,
        token: token(&app, &owner).await,
        org: owner.org_id.clone(),
    };
    let me = app.get("/me", &ada).await.body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let push = async |method: Method, body: Value| {
        scim.call(method, &format!("/Users/{me}"), Some(body))
            .await
            .expect_status(StatusCode::OK)
    };
    let pushed = push(
        Method::PUT,
        json!({ "userName": ADA, "displayName": "Ada Lovelace", "active": true }),
    )
    .await;
    assert_eq!(pushed.body["displayName"], "Ada Lovelace");
    assert_eq!(named(&app, &ada).await, supplied("Ada Lovelace"));
    assert_eq!(rename(&app, &ada, "Grace Hopper").await, refused());

    let ada = sign_in(&app, &idp, ADA, "Lovelace, Ada").await;
    assert_eq!(named(&app, &ada).await, supplied("Ada Lovelace"));
    push(
        Method::PATCH,
        json!({
            "schemas": ["urn:ietf:params:scim:api:messages:2.0:PatchOp"],
            "Operations": [{ "op": "replace", "path": "active", "value": true }],
        }),
    )
    .await;
    assert_eq!(
        named(&app, &ada).await,
        supplied("Ada Lovelace"),
        "a change of something else says nothing of the name"
    );

    push(Method::PUT, json!({ "userName": ADA, "active": true })).await;
    assert_eq!(named(&app, &ada).await, chosen("Ada Lovelace"));
    push(
        Method::PUT,
        json!({ "userName": ADA, "displayName": ADA, "active": true }),
    )
    .await;
    assert_eq!(named(&app, &ada).await, chosen("Ada Lovelace"));
    let ada = sign_in(&app, &idp, ADA, "Lovelace, Ada").await;
    assert_eq!(named(&app, &ada).await, supplied("Lovelace, Ada"));
    s.cleanup().await;
}
