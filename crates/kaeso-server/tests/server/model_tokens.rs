#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use kaeso_core::clock::Clock;
use kaeso_core::id::UserId;
use kaeso_store::pg::{members, sso_identities, users};
use kaeso_testkit::oidc::MockIdp;
use serde_json::{Value, json};

use crate::common::{
    Resp, uuid,
    v1::{self, Capture, Env},
};

const AUDIENCE: &str = "https://api.example.com/kaeso";

async fn setup(capture: Option<Arc<Capture>>) -> (Env, MockIdp, String) {
    let env = v1::env(capture, None).await;
    let idp = MockIdp::start("kaeso", "client-secret").await;
    crate::oidc::connect_org(
        &env.app,
        &env.owner.org_id,
        &idp,
        "acme.example",
        None,
        false,
    )
    .await;
    let path = format!(
        "/orgs/{}/projects/{}/identity-provider-tokens",
        env.owner.org_id, env.project
    );
    (env, idp, path)
}

async fn add_entry(env: &Env, path: &str) -> String {
    let reply = env
        .app
        .post(
            path,
            json!({ "name": "open-webui", "audience": AUDIENCE, "enabled": true }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(reply.status, StatusCode::CREATED, "{:?}", reply.body);
    assert!(reply.body.get("secret").is_none());
    reply.body["id"].as_str().unwrap().to_owned()
}

async fn member(env: &Env, idp: &MockIdp, subject: &str, role: &str) -> UserId {
    let db = &env.app.state.pg;
    let org = uuid(&env.owner.org_id);
    let id = UserId::new();
    users::insert(
        db,
        &users::NewUser {
            id: id.uuid(),
            email: &format!("{subject}@acme.example"),
            name: subject,
            password_hash: None,
            email_verified_at: Some(env.app.clock.now()),
            is_instance_admin: false,
        },
    )
    .await
    .unwrap();
    let grant = |preset: &str| members::Grant {
        preset: preset.to_owned(),
        ..Default::default()
    };
    members::insert_org(db, org, id.uuid(), &grant("member"))
        .await
        .unwrap();
    members::insert_project(db, uuid(&env.project), id.uuid(), &grant(role))
        .await
        .unwrap();
    sso_identities::link(
        db,
        org,
        id.uuid(),
        idp.issuer(),
        subject,
        env.app.clock.now(),
    )
    .await
    .unwrap();
    id
}

fn claims(env: &Env, idp: &MockIdp, sub: &str) -> Value {
    let now = env.app.clock.now().unix_timestamp();
    json!({ "iss": idp.issuer(), "sub": sub, "aud": [AUDIENCE], "exp": now + 900, "nbf": now })
}

async fn call(
    env: &Env,
    path: &str,
    project: Option<&str>,
    token: &str,
    body: Option<Value>,
) -> Resp {
    let mut request = if body.is_some() {
        Request::post(path)
    } else {
        Request::get(path)
    }
    .header(header::AUTHORIZATION, format!("Bearer {token}"));
    if let Some(project) = project {
        request = request.header("x-kaeso-project", project);
    }
    if body.is_some() {
        request = request.header(header::CONTENT_TYPE, "application/json");
    }
    env.app
        .raw(
            request
                .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
                .unwrap(),
        )
        .await
}

#[tokio::test]
async fn token_requests_share_an_entry_limit_and_retain_individual_members() {
    let (env, idp, path) = setup(Some(Arc::new(Capture::default()))).await;
    let entry = add_entry(&env, &path).await;
    let ada = member(&env, &idp, "ada", "developer").await;
    let eli = member(&env, &idp, "eli", "developer").await;
    let limits = format!("/orgs/{}/projects/{}/limits", env.owner.org_id, env.project);
    for spec in [
        json!({ "level": "member", "user": ada, "kind": "request_rate", "period": "minute", "amount": 1 }),
        json!({ "level": "key", "key": entry, "kind": "request_rate", "period": "minute", "amount": 2 }),
    ] {
        let reply = env.app.post(&limits, spec, Some(&env.owner.cookie)).await;
        assert_eq!(reply.status, StatusCode::CREATED, "{:?}", reply.body);
    }
    let chat = async |token: &str| {
        call(
            &env,
            "/v1/chat/completions",
            Some(&env.project),
            token,
            Some(v1::chat("gpt-4o", "Hello")),
        )
        .await
    };
    let ada_token = idp.signed_access_token(&claims(&env, &idp, "ada"), "test");
    let eli_token = idp.signed_access_token(&claims(&env, &idp, "eli"), "test");
    for (token, user) in [(&ada_token, ada), (&eli_token, eli)] {
        let reply = chat(token).await;
        assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
        let sent = env.mock.last().unwrap();
        assert_eq!(sent.json()["safety_identifier"], user.to_string());
        assert!(sent.headers.iter().all(|(_, v)| !v.contains(token)));
    }
    for token in [&ada_token, &eli_token] {
        assert_eq!(chat(token).await.status, StatusCode::TOO_MANY_REQUESTS);
    }
    let outcomes = env.outcomes().await;
    let successes: Vec<_> = outcomes
        .iter()
        .filter(|o| o.status == 200)
        .map(|o| o.caller.as_ref().unwrap())
        .collect();
    assert_eq!(
        successes.iter().map(|c| c.user_id).collect::<Vec<_>>(),
        [Some(ada.uuid()), Some(eli.uuid())]
    );
    assert!(successes.iter().all(|c| c.key_id == Some(uuid(&entry))));
    let listed = call(&env, "/v1/models", Some(&env.project), &ada_token, None).await;
    assert_eq!(listed.status, StatusCode::OK, "{:?}", listed.body);
    assert!(!listed.body["data"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn only_current_project_members_with_valid_access_tokens_can_call_models() {
    let (env, idp, path) = setup(None).await;
    let entry = add_entry(&env, &path).await;
    let ada = member(&env, &idp, "ada", "developer").await;
    member(&env, &idp, "lee", "viewer").await;
    let get = |claims: Value| idp.signed_access_token(&claims, "test");
    let valid = claims(&env, &idp, "ada");
    let token = get(valid.clone());
    let now = env.app.clock.now().unix_timestamp();
    for (claim, value) in [
        ("iss", json!("https://other.example.com")),
        ("aud", json!("https://other.example.com/api")),
        ("sub", json!("unlinked")),
        ("sub", json!("lee")),
        ("exp", json!(now - 31)),
        ("nbf", json!(now + 31)),
        ("token_use", json!("id")),
    ] {
        let mut bad = valid.clone();
        bad[claim] = value;
        let reply = call(&env, "/v1/models", Some(&env.project), &get(bad), None).await;
        assert_eq!(
            reply.status,
            StatusCode::UNAUTHORIZED,
            "{claim}: {:?}",
            reply.body
        );
    }
    for project in [None, Some("proj_unknown")] {
        assert_eq!(
            call(&env, "/v1/models", project, &token, None).await.status,
            StatusCode::UNAUTHORIZED
        );
    }
    let platform = call(
        &env,
        &format!("/platform/v1{path}"),
        Some(&env.project),
        &token,
        None,
    )
    .await;
    assert_eq!(platform.status, StatusCode::UNAUTHORIZED);
    let portal = call(
        &env,
        &format!("/mcp/{}", env.project),
        Some(&env.project),
        &token,
        Some(json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })),
    )
    .await;
    assert_eq!(portal.status, StatusCode::UNAUTHORIZED);

    let other = env
        .app
        .post(
            "/me/orgs",
            json!({ "name": "Other organization" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(other.status, StatusCode::CREATED, "{:?}", other.body);
    let other_org = other.body["id"].as_str().unwrap();
    let other_project =
        crate::common::create_project(&env.app, other_org, &env.owner.cookie, "Other").await;
    crate::oidc::connect_org(&env.app, other_org, &idp, "other.example", None, false).await;
    add_entry(
        &env,
        &format!("/orgs/{other_org}/projects/{other_project}/identity-provider-tokens"),
    )
    .await;
    let other = call(&env, "/v1/models", Some(&other_project), &token, None).await;
    assert_eq!(other.status, StatusCode::UNAUTHORIZED, "{:?}", other.body);

    let changed = env
        .app
        .call(
            Method::PATCH,
            &format!("{path}/{entry}"),
            Some(json!({ "enabled": false })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(changed.status, StatusCode::OK, "{:?}", changed.body);
    assert_eq!(
        call(&env, "/v1/models", Some(&env.project), &token, None)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    env.app
        .call(
            Method::PATCH,
            &format!("{path}/{entry}"),
            Some(json!({ "enabled": true })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(
        call(&env, "/v1/models", Some(&env.project), &token, None)
            .await
            .status,
        StatusCode::OK
    );
    members::delete_project(&env.app.state.pg, uuid(&env.project), ada.uuid())
        .await
        .unwrap();
    assert_eq!(
        call(&env, "/v1/models", Some(&env.project), &token, None)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn unknown_signing_keys_refresh_at_most_once_per_interval() {
    let (env, idp, path) = setup(None).await;
    add_entry(&env, &path).await;
    member(&env, &idp, "ada", "developer").await;
    let claims = claims(&env, &idp, "ada");
    let valid = idp.signed_access_token(&claims, "test");
    let unknown = idp.signed_access_token(&claims, "next");
    let get = async |token: &str| call(&env, "/v1/models", Some(&env.project), token, None).await;
    assert_eq!(get(&valid).await.status, StatusCode::OK);
    assert_eq!(idp.jwks_requests(), 1);
    env.app.clock.advance(time::Duration::minutes(1));
    for _ in 0..3 {
        assert_eq!(get(&unknown).await.status, StatusCode::UNAUTHORIZED);
    }
    assert_eq!(idp.jwks_requests(), 2);
    assert_eq!(get(&valid).await.status, StatusCode::OK);
    assert_eq!(idp.jwks_requests(), 2);
    idp.set_jwks_available(false);
    env.app.clock.advance(time::Duration::minutes(10));
    for _ in 0..2 {
        assert_eq!(get(&valid).await.status, StatusCode::SERVICE_UNAVAILABLE);
    }
    assert_eq!(idp.jwks_requests(), 3);
    idp.set_jwks_available(true);
    env.app.clock.advance(time::Duration::minutes(1));
    assert_eq!(get(&valid).await.status, StatusCode::OK);
    assert_eq!(idp.jwks_requests(), 4);
}

#[tokio::test]
async fn the_request_log_filters_by_the_token_entry_and_the_member() {
    let (env, idp, path) = setup(None).await;
    env.app
        .state
        .clickhouse
        .as_ref()
        .unwrap()
        .migrate(&env.app.state.pg)
        .await
        .unwrap();
    let entry = add_entry(&env, &path).await;
    let ada = member(&env, &idp, "ada", "developer").await;
    let eli = member(&env, &idp, "eli", "developer").await;
    let ada_token = idp.signed_access_token(&claims(&env, &idp, "ada"), "test");
    let eli_token = idp.signed_access_token(&claims(&env, &idp, "eli"), "test");
    for token in [&ada_token, &eli_token, &env.key] {
        let reply = call(
            &env,
            "/v1/chat/completions",
            Some(&env.project),
            token,
            Some(v1::chat("gpt-4o", "Hi")),
        )
        .await;
        assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    }
    env.app.state.in_flight.settled().await;
    kaeso_server::services::logs::flush_all(&env.app.state, std::time::Duration::from_secs(10))
        .await;
    let log = format!("/orgs/{}/projects/{}/logs", env.owner.org_id, env.project);
    let reply = env
        .app
        .get(
            &format!("{log}?identity_provider_tokens=true"),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    let rows = reply.body["data"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row["key_id"] == entry));
    let reply = env
        .app
        .get(
            &format!("{log}?identity_provider_tokens=true&user={ada}"),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    let rows = reply.body["data"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["principal_id"], ada.to_string());
    assert_ne!(rows[0]["principal_id"], eli.to_string());
}
