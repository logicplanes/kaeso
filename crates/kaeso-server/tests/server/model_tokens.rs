#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Method, Request, StatusCode, header};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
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

pub(crate) async fn setup(capture: Option<Arc<Capture>>) -> (Env, MockIdp, String) {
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

pub(crate) async fn add_entry(env: &Env, path: &str) -> String {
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
    linked(env, idp, subject, "member", Some(role)).await
}

// An account linked to the IdP's `subject`, with an org grant and, when given, a project grant.
async fn linked(
    env: &Env,
    idp: &MockIdp,
    subject: &str,
    org_role: &str,
    project_role: Option<&str>,
) -> UserId {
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
    members::insert_org(db, org, id.uuid(), &grant(org_role))
        .await
        .unwrap();
    if let Some(role) = project_role {
        members::insert_project(db, uuid(&env.project), id.uuid(), &grant(role))
            .await
            .unwrap();
    }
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
    assert_eq!(
        call(&env, "/v1/models", Some("proj_unknown"), &token, None)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    // The one project whose entry takes the token's issuer and audience needs no header.
    assert_eq!(
        call(&env, "/v1/models", None, &token, None).await.status,
        StatusCode::OK
    );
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
    let ada = claims(&env, &idp, "ada");
    let valid = idp.signed_access_token(&ada, "test");
    let unknown = idp.signed_access_token(&ada, "next");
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
    // An identity provider that can't be reached for a while doesn't stop chats: the keys it
    // served within the hour still verify, and Kaeso asks again at most once a minute.
    idp.set_jwks_available(false);
    env.app.clock.advance(time::Duration::minutes(10));
    for _ in 0..2 {
        assert_eq!(get(&valid).await.status, StatusCode::OK);
    }
    assert_eq!(idp.jwks_requests(), 3);
    assert_eq!(get(&unknown).await.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(idp.jwks_requests(), 3);
    // An hour after the last answer, the old keys no longer verify a token, however fresh.
    env.app.clock.advance(time::Duration::minutes(51));
    let fresh = || idp.signed_access_token(&claims(&env, &idp, "ada"), "test");
    assert_eq!(get(&fresh()).await.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(idp.jwks_requests(), 4);
    idp.set_jwks_available(true);
    env.app.clock.advance(time::Duration::minutes(1));
    assert_eq!(get(&fresh()).await.status, StatusCode::OK);
    assert_eq!(idp.jwks_requests(), 5);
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

// A token whose header and claims are these, signed as `alg` says, or not at all.
fn forged(header: &Value, claims: &Value, signature: &[u8]) -> String {
    format!(
        "{}.{}.{}",
        URL_SAFE_NO_PAD.encode(header.to_string()),
        URL_SAFE_NO_PAD.encode(claims.to_string()),
        URL_SAFE_NO_PAD.encode(signature)
    )
}

#[tokio::test]
async fn forged_tampered_and_id_tokens_are_refused() {
    let (env, idp, path) = setup(None).await;
    add_entry(&env, &path).await;
    member(&env, &idp, "ada", "developer").await;
    member(&env, &idp, "eli", "developer").await;
    let valid = claims(&env, &idp, "ada");
    let models =
        async |token: &str| call(&env, "/v1/models", Some(&env.project), token, None).await;
    assert_eq!(
        models(&idp.signed_access_token(&valid, "test"))
            .await
            .status,
        StatusCode::OK
    );

    // The IdP's own public key, as an attacker would read it from the JWKS, used as an HMAC secret.
    let discovery: Value =
        reqwest::get(format!("{}/.well-known/openid-configuration", idp.issuer()))
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
    let jwks = reqwest::get(discovery["jwks_uri"].as_str().unwrap())
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    let hs256 = |claims: &Value| {
        let header = json!({ "typ": "at+jwt", "alg": "HS256", "kid": "test" });
        let input = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(header.to_string()),
            URL_SAFE_NO_PAD.encode(claims.to_string())
        );
        let key = aws_lc_rs::hmac::Key::new(aws_lc_rs::hmac::HMAC_SHA256, jwks.as_bytes());
        let tag = aws_lc_rs::hmac::sign(&key, input.as_bytes());
        format!("{input}.{}", URL_SAFE_NO_PAD.encode(tag.as_ref()))
    };
    let unsigned = forged(
        &json!({ "typ": "at+jwt", "alg": "none", "kid": "test" }),
        &valid,
        b"",
    );
    // Ada's valid token with Eli put in as its subject: the signature no longer fits.
    let tampered = {
        let token = idp.signed_access_token(&valid, "test");
        let mut parts: Vec<&str> = token.split('.').collect();
        let mut eli = valid.clone();
        eli["sub"] = json!("eli");
        let claims = URL_SAFE_NO_PAD.encode(eli.to_string());
        parts[1] = &claims;
        parts.join(".")
    };
    let mut id_token = valid.clone();
    id_token["nonce"] = json!("n-0S6_WzA2Mj");
    let mut no_kid = idp.signed_access_token(&valid, "test");
    no_kid = {
        let parts: Vec<&str> = no_kid.split('.').collect();
        let header = URL_SAFE_NO_PAD.encode(json!({ "typ": "at+jwt", "alg": "RS256" }).to_string());
        format!("{header}.{}.{}", parts[1], parts[2])
    };
    for (case, token) in [
        ("alg none", unsigned),
        ("HS256 with the public key", hs256(&valid)),
        ("tampered subject", tampered),
        ("an ID token", idp.signed_access_token(&id_token, "test")),
        ("no key id", no_kid),
        ("not a token", "a.b.c".to_owned()),
    ] {
        let reply = models(&token).await;
        assert_eq!(
            reply.status,
            StatusCode::UNAUTHORIZED,
            "{case}: {:?}",
            reply.body
        );
        assert_eq!(
            reply.body["error"]["message"], "The identity provider token or project is invalid.",
            "{case}"
        );
    }
}

#[tokio::test]
async fn a_token_calls_every_format_a_key_calls_from_every_header_coding_tools_use() {
    let (env, idp, path) = setup(Some(Arc::new(Capture::default()))).await;
    add_entry(&env, &path).await;
    let ada = member(&env, &idp, "ada", "developer").await;
    let models = format!("/orgs/{}/projects/{}/models", env.owner.org_id, env.project);
    for model in ["text-embedding-3-small", "gpt-image-2"] {
        let reply = env
            .app
            .post(
                &models,
                json!({ "provider": "openai", "model_id": model }),
                Some(&env.owner.cookie),
            )
            .await;
        assert!(
            reply.status == StatusCode::CREATED || reply.status == StatusCode::CONFLICT,
            "{model}: {:?}",
            reply.body
        );
    }
    let token = idp.signed_access_token(&claims(&env, &idp, "ada"), "test");
    let post = async |path: &str, body: Value| {
        call(&env, path, Some(&env.project), &token, Some(body)).await
    };

    let reply = post(
        "/v1/embeddings",
        json!({ "model": "text-embedding-3-small", "input": "Hello" }),
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    assert_eq!(env.mock.last().unwrap().json()["user"], ada.to_string());

    let reply = post(
        "/v1/images/generations",
        json!({ "model": "gpt-image-2", "prompt": "A lighthouse" }),
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);

    // Open WebUI's Responses mode leaves `store` out and sends the whole conversation.
    let reply = post(
        "/v1/responses",
        json!({ "model": "gpt-4o", "input": "Hello" }),
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    let sent = env.mock.last().unwrap();
    if sent.path.ends_with("/responses") {
        assert_eq!(sent.json()["store"], false);
    }
    // Coding tools speak Anthropic Messages and Gemini; Claude Code's key helper sends the token
    // in `x-api-key` and `authorization` both, Gemini CLI in `x-goog-api-key`.
    let messages = json!({ "model": "gpt-4o", "max_tokens": 16, "messages": [{ "role": "user", "content": "Hi" }] });
    for path in ["/v1/messages", "/v1/messages/count_tokens"] {
        let reply = env
            .app
            .raw(
                Request::post(path)
                    .header("x-api-key", &token)
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .header("anthropic-version", "2023-06-01")
                    .header("x-kaeso-project", &env.project)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(messages.to_string()))
                    .unwrap(),
            )
            .await;
        assert_eq!(reply.status, StatusCode::OK, "{path}: {:?}", reply.body);
    }
    let gemini = env
        .app
        .raw(
            Request::post("/v1beta/models/gpt-4o:generateContent")
                .header("x-goog-api-key", &token)
                .header("x-kaeso-project", &env.project)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "contents": [{ "role": "user", "parts": [{ "text": "Hi" }] }] })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await;
    assert_eq!(gemini.status, StatusCode::OK, "{:?}", gemini.body);

    let outcomes = env.outcomes().await;
    let ok: Vec<_> = outcomes.iter().filter(|o| o.status == 200).collect();
    // Embeddings, images, Responses, Messages and Gemini; a token count records one only where a
    // provider was asked.
    assert!(ok.len() >= 5, "{}", ok.len());
    assert!(
        ok.iter()
            .all(|o| o.caller.as_ref().unwrap().user_id == Some(ada.uuid()))
    );

    // Stored objects answer as they do for a key of the project: a response nobody stored is not
    // found, and the project's batches list.
    let stored = call(
        &env,
        "/v1/responses/resp_123",
        Some(&env.project),
        &token,
        None,
    )
    .await;
    assert_eq!(stored.status, StatusCode::NOT_FOUND, "{:?}", stored.body);
    let batches = call(&env, "/v1/batches", Some(&env.project), &token, None).await;
    assert_eq!(batches.status, StatusCode::OK, "{:?}", batches.body);

    // Two headers that name different credentials are no token.
    let mixed = env
        .app
        .raw(
            Request::get("/v1/models")
                .header(
                    "x-api-key",
                    "sk-kso-000000000000000000000000000000000000000000000000",
                )
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .header("x-kaeso-project", &env.project)
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(mixed.status, StatusCode::UNAUTHORIZED, "{:?}", mixed.body);

    let models_with = async |headers: &[(&str, String)]| {
        let mut req = Request::get("/v1/models").header("x-kaeso-project", &env.project);
        for (name, value) in headers {
            req = req.header(*name, value);
        }
        env.app.raw(req.body(Body::empty()).unwrap()).await.status
    };
    // A token alone in `x-api-key` or `x-goog-api-key`, as the Anthropic SDK and Gemini CLI send it.
    assert_eq!(
        models_with(&[("x-api-key", token.clone())]).await,
        StatusCode::OK
    );
    assert_eq!(
        models_with(&[("x-goog-api-key", token.clone())]).await,
        StatusCode::OK
    );
    // A project key in `x-api-key` beside a token is the key, as `x-api-key` wins for keys.
    assert_eq!(
        models_with(&[
            ("x-api-key", env.key.clone()),
            ("authorization", format!("Bearer {token}"))
        ])
        .await,
        StatusCode::OK
    );
    // The same header twice, or two different tokens, is refused.
    let other = idp.signed_access_token(&claims(&env, &idp, "bob"), "test");
    assert_eq!(
        models_with(&[
            ("x-api-key", token.clone()),
            ("authorization", format!("Bearer {other}"))
        ])
        .await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        models_with(&[("x-api-key", token.clone()), ("x-api-key", token.clone())]).await,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn org_wide_roles_count_and_a_changed_or_missing_sign_in_stops_tokens() {
    let (env, idp, path) = setup(None).await;
    add_entry(&env, &path).await;
    // An owner reaches every project without being added to it, with tokens as with keys.
    linked(&env, &idp, "olu", "owner", None).await;
    linked(&env, &idp, "max", "member", None).await;
    let ada = member(&env, &idp, "ada", "developer").await;
    let models = async |subject: &str| {
        let token = idp.signed_access_token(&claims(&env, &idp, subject), "test");
        call(&env, "/v1/models", Some(&env.project), &token, None).await
    };
    assert_eq!(models("olu").await.status, StatusCode::OK);
    let reply = models("max").await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED, "{:?}", reply.body);
    assert_eq!(
        reply.body["error"]["message"],
        "Sign in to Kaeso through SSO and ask a project admin for model access."
    );

    // A deactivated account is refused at once.
    users::set_state(&env.app.state.pg, ada.uuid(), "deactivated")
        .await
        .unwrap();
    assert_eq!(models("ada").await.status, StatusCode::UNAUTHORIZED);
    users::set_state(&env.app.state.pg, ada.uuid(), "active")
        .await
        .unwrap();
    assert_eq!(models("ada").await.status, StatusCode::OK);

    // Entries trust the issuer they were added for: once the organization connects another
    // issuer, they accept no tokens and the list says which issuer is connected now.
    sqlx::query("UPDATE org_oidc SET issuer = 'https://id.example.com/other' WHERE org_id = $1")
        .bind(uuid(&env.owner.org_id))
        .execute(&env.app.state.pg)
        .await
        .unwrap();
    assert_eq!(models("ada").await.status, StatusCode::UNAUTHORIZED);
    let list = env.app.get(&path, &env.owner.cookie).await;
    assert_eq!(list.status, StatusCode::OK, "{:?}", list.body);
    assert_eq!(list.body["issuer"], "https://id.example.com/other");
    assert_eq!(list.body["items"][0]["issuer"], idp.issuer());
}

// Microsoft Entra ID gives an access token the subject Kaeso's sign-in knows only for an API
// exposed on the app registration Kaeso signs in with, so its audience is the SSO client's ID.
#[tokio::test]
async fn an_entry_for_the_sso_client_takes_access_tokens_and_never_sign_in_id_tokens() {
    let (env, idp, path) = setup(None).await;
    let reply = env
        .app
        .post(
            &path,
            json!({ "name": "entra", "audience": "kaeso", "enabled": true }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(reply.status, StatusCode::CREATED, "{:?}", reply.body);
    member(&env, &idp, "ada", "developer").await;
    let models =
        async |token: &str| call(&env, "/v1/models", Some(&env.project), token, None).await;
    let now = env.app.clock.now().unix_timestamp();
    let base = json!({ "iss": idp.issuer(), "sub": "ada", "aud": "kaeso", "exp": now + 900, "nbf": now, "iat": now });
    let mut access = base.clone();
    access["scp"] = json!("access_as_user");
    let jwt = |claims: &Value| {
        idp.signed(
            &json!({ "typ": "JWT", "alg": "RS256", "kid": "test" }),
            claims,
        )
    };
    let reply = models(&jwt(&access)).await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    // ID tokens as Kaeso's sign-in receives them: with a nonce or a code hash, even beside a
    // scope, or with neither and no scope.
    let mut with_nonce = access.clone();
    with_nonce["nonce"] = json!("n-0S6_WzA2Mj");
    let mut with_hash = access.clone();
    with_hash["at_hash"] = json!("77QmUPtjPfzWtF2AnpK9RQ");
    let mut keycloak = base.clone();
    keycloak["typ"] = json!("ID");
    keycloak["scope"] = json!("openid email");
    for (case, claims) in [
        ("nonce", with_nonce),
        ("at_hash", with_hash),
        ("plain", base.clone()),
        ("typ ID", keycloak),
    ] {
        let reply = models(&jwt(&claims)).await;
        assert_eq!(
            reply.status,
            StatusCode::UNAUTHORIZED,
            "{case}: {:?}",
            reply.body
        );
    }
}

#[tokio::test]
async fn entries_need_the_keys_right_a_console_session_and_a_unique_audience() {
    let (env, idp, path) = setup(None).await;
    let entry = add_entry(&env, &path).await;
    let again = env
        .app
        .post(
            &path,
            json!({ "name": "second", "audience": AUDIENCE, "enabled": true }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(again.status, StatusCode::BAD_REQUEST, "{:?}", again.body);
    assert_eq!(again.body["error"]["param"], "audience");
    // A key with platform access, even the owner's, can read entries but never change them.
    let keys = format!("/orgs/{}/projects/{}/keys", env.owner.org_id, env.project);
    let created = env
        .app
        .post(
            &keys,
            json!({ "name": "automation", "access": "both" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{:?}", created.body);
    let key = created.body["secret"].as_str().unwrap().to_owned();
    let with_key = call(&env, &format!("/platform/v1{path}"), None, &key, None).await;
    assert_eq!(with_key.status, StatusCode::OK, "{:?}", with_key.body);
    let request = Request::post(format!("/platform/v1{path}"))
        .header(header::AUTHORIZATION, format!("Bearer {key}"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({ "name": "by-key", "audience": "https://other.example.com", "enabled": true })
                .to_string(),
        ))
        .unwrap();
    let by_key = env.app.raw(request).await;
    assert_eq!(by_key.status, StatusCode::FORBIDDEN, "{:?}", by_key.body);
    // The audit log keeps each change, and archiving keeps the entry listed.
    let archived = env
        .app
        .call(
            Method::DELETE,
            &format!("{path}/{entry}"),
            None,
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(
        archived.status,
        StatusCode::NO_CONTENT,
        "{:?}",
        archived.body
    );
    member(&env, &idp, "ada", "developer").await;
    let token = idp.signed_access_token(&claims(&env, &idp, "ada"), "test");
    assert_eq!(
        call(&env, "/v1/models", Some(&env.project), &token, None)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    let list = env.app.get(&path, &env.owner.cookie).await;
    assert!(list.body["items"][0]["archived_at"].is_string());
    for action in ["model_token.create", "model_token.archive"] {
        let audit = env
            .app
            .get(
                &format!("/orgs/{}/audit-log?action={action}", env.owner.org_id),
                &env.owner.cookie,
            )
            .await;
        let event = &audit.body["data"][0];
        assert_eq!(event["action"], action, "{:?}", audit.body);
        assert_eq!(event["target_id"], entry, "{action}");
    }
}

#[tokio::test]
async fn an_entry_with_client_apps_takes_only_their_tokens() {
    let (env, idp, path) = setup(None).await;
    let created = env
        .app
        .post(
            &path,
            json!({
                "name": "open-webui",
                "audience": AUDIENCE,
                "clients": [" open-webui ", "notebooks", "open-webui"],
                "enabled": true
            }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{:?}", created.body);
    assert_eq!(created.body["clients"], json!(["open-webui", "notebooks"]));
    let entry = created.body["id"].as_str().unwrap().to_owned();
    member(&env, &idp, "ada", "developer").await;
    let models = async |extra: Value| {
        let mut claims = claims(&env, &idp, "ada");
        for (name, value) in extra.as_object().unwrap() {
            claims[name] = value.clone();
        }
        let token = idp.signed_access_token(&claims, "test");
        call(&env, "/v1/models", Some(&env.project), &token, None).await
    };
    for listed in [
        json!({ "azp": "open-webui" }),
        json!({ "appid": "notebooks" }),
        json!({ "client_id": "open-webui" }),
        json!({ "cid": "notebooks" }),
        json!({ "azp": "open-webui", "client_id": "open-webui" }),
    ] {
        let reply = models(listed.clone()).await;
        assert_eq!(reply.status, StatusCode::OK, "{listed}: {:?}", reply.body);
    }
    for other in [
        json!({}),
        json!({ "azp": "another-app" }),
        json!({ "azp": "open-webui", "client_id": "another-app" }),
        json!({ "azp": ["open-webui"] }),
    ] {
        let reply = models(other.clone()).await;
        assert_eq!(
            reply.status,
            StatusCode::UNAUTHORIZED,
            "{other}: {:?}",
            reply.body
        );
        assert_eq!(
            reply.body["error"]["message"],
            "This app may not use identity provider tokens here; ask a project admin to add its client ID.",
            "{other}"
        );
    }
    // A token nobody signed learns nothing about the entry's apps.
    let unsigned = forged(
        &json!({ "alg": "RS256", "kid": "test", "typ": "JWT" }),
        &claims(&env, &idp, "ada"),
        b"not a signature",
    );
    let reply = call(&env, "/v1/models", Some(&env.project), &unsigned, None).await;
    assert_eq!(
        reply.body["error"]["message"],
        "The identity provider token or project is invalid."
    );

    let change = async |body: Value| {
        env.app
            .call(
                Method::PATCH,
                &format!("{path}/{entry}"),
                Some(body),
                Some(&env.owner.cookie),
            )
            .await
    };
    let renamed = change(json!({ "name": "chat" })).await;
    assert_eq!(renamed.body["clients"], json!(["open-webui", "notebooks"]));
    for (wrong, message) in [
        (
            json!(["", "open-webui"]),
            "Every entry of `clients` must be a client ID of 1 to 255 visible characters.",
        ),
        (
            json!(["open\nwebui"]),
            "Every entry of `clients` must be a client ID of 1 to 255 visible characters.",
        ),
        (
            json!(["a".repeat(256)]),
            "Every entry of `clients` must be a client ID of 1 to 255 visible characters.",
        ),
        (
            json!((0..21).map(|n| format!("app-{n}")).collect::<Vec<_>>()),
            "`clients` takes at most 20 client IDs.",
        ),
    ] {
        let refused = change(json!({ "clients": wrong })).await;
        assert_eq!(
            refused.status,
            StatusCode::BAD_REQUEST,
            "{:?}",
            refused.body
        );
        assert_eq!(refused.body["error"]["param"], "clients");
        assert_eq!(refused.body["error"]["message"], message);
    }
    assert_eq!(
        models(json!({ "azp": "another-app" })).await.status,
        StatusCode::UNAUTHORIZED
    );
    let opened = change(json!({ "clients": [] })).await;
    assert_eq!(opened.status, StatusCode::OK, "{:?}", opened.body);
    assert_eq!(opened.body["clients"], json!([]));
    for any in [json!({}), json!({ "azp": "another-app" })] {
        assert_eq!(models(any).await.status, StatusCode::OK);
    }
    let audit = env
        .app
        .get(
            &format!(
                "/orgs/{}/audit-log?action=model_token.update",
                env.owner.org_id
            ),
            &env.owner.cookie,
        )
        .await;
    let event = &audit.body["data"][0];
    assert_eq!(
        event["before"]["clients"],
        json!(["open-webui", "notebooks"])
    );
    assert_eq!(event["after"]["clients"], json!([]));
}

#[tokio::test]
async fn an_entry_with_networks_takes_tokens_only_from_them() {
    let (env, idp, path) = setup(None).await;
    let org = format!("/orgs/{}", env.owner.org_id);
    let created = env
        .app
        .post(
            &path,
            json!({
                "name": "open-webui",
                "audience": AUDIENCE,
                "allowed_networks": ["203.0.113.7", "2001:db8::/48", "203.0.113.7/32"],
                "enabled": true
            }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{:?}", created.body);
    assert_eq!(
        created.body["allowed_networks"],
        json!(["203.0.113.7/32", "2001:db8::/48"])
    );
    let entry = created.body["id"].as_str().unwrap().to_owned();
    member(&env, &idp, "ada", "developer").await;
    let ada = idp.signed_access_token(&claims(&env, &idp, "ada"), "test");
    let from = async |peer: &str, token: &str| {
        let mut request = Request::get("/v1/models")
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .header("x-kaeso-project", &env.project)
            .body(Body::empty())
            .unwrap();
        let peer = SocketAddr::new(peer.parse::<IpAddr>().unwrap(), 40000);
        request.extensions_mut().insert(ConnectInfo(peer));
        env.app.raw(request).await
    };
    for inside in ["203.0.113.7", "2001:db8::1"] {
        let reply = from(inside, &ada).await;
        assert_eq!(reply.status, StatusCode::OK, "{inside}: {:?}", reply.body);
    }
    let outside = from("198.51.100.9", &ada).await;
    assert_eq!(outside.status, StatusCode::FORBIDDEN, "{:?}", outside.body);
    assert_eq!(
        outside.body["error"]["message"],
        "This API key is not allowed from `198.51.100.9`; ask an admin to add it."
    );
    // Only a member's valid token learns that the address is the reason.
    let unsigned = forged(
        &json!({ "alg": "RS256", "kid": "test", "typ": "JWT" }),
        &claims(&env, &idp, "ada"),
        b"not a signature",
    );
    let reply = from("198.51.100.9", &unsigned).await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        reply.body["error"]["message"],
        "The identity provider token or project is invalid."
    );

    let change = async |body: Value| {
        env.app
            .call(
                Method::PATCH,
                &format!("{path}/{entry}"),
                Some(body),
                Some(&env.owner.cookie),
            )
            .await
    };
    let renamed = change(json!({ "name": "chat" })).await;
    assert_eq!(
        renamed.body["allowed_networks"],
        json!(["203.0.113.7/32", "2001:db8::/48"])
    );
    for (wrong, message) in [
        (
            json!(["not-a-network"]),
            "Every entry of `allowed_networks` must be a network such as `203.0.113.0/24`.",
        ),
        (
            json!(
                (0..51)
                    .map(|n| format!("203.0.113.{n}"))
                    .collect::<Vec<_>>()
            ),
            "`allowed_networks` takes at most 50 networks.",
        ),
    ] {
        let refused = change(json!({ "allowed_networks": wrong })).await;
        assert_eq!(
            refused.status,
            StatusCode::BAD_REQUEST,
            "{:?}",
            refused.body
        );
        assert_eq!(refused.body["error"]["param"], "allowed_networks");
        assert_eq!(refused.body["error"]["message"], message);
    }
    let moved = change(json!({ "allowed_networks": ["198.51.100.0/24"] })).await;
    assert_eq!(moved.status, StatusCode::OK, "{:?}", moved.body);
    assert_eq!(from("198.51.100.9", &ada).await.status, StatusCode::OK);
    assert_eq!(
        from("203.0.113.7", &ada).await.status,
        StatusCode::FORBIDDEN
    );
    let audit = env
        .app
        .get(
            &format!("{org}/audit-log?action=model_token.update"),
            &env.owner.cookie,
        )
        .await;
    let event = &audit.body["data"][0];
    assert_eq!(
        event["before"]["allowed_networks"],
        json!(["203.0.113.7/32", "2001:db8::/48"])
    );
    assert_eq!(
        event["after"]["allowed_networks"],
        json!(["198.51.100.0/24"])
    );

    let opened = change(json!({ "allowed_networks": [] })).await;
    assert_eq!(opened.body["allowed_networks"], json!([]));
    assert_eq!(from("203.0.113.7", &ada).await.status, StatusCode::OK);

    // The entry's list narrows the project's and never reaches outside it.
    let project = env
        .app
        .call(
            Method::PUT,
            &format!("{org}/projects/{}/allowed-networks", env.project),
            Some(json!({ "allowed_networks": ["203.0.113.0/24"] })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(project.status, StatusCode::OK, "{:?}", project.body);
    let beyond = change(json!({ "allowed_networks": ["198.51.100.0/24"] })).await;
    assert_eq!(beyond.status, StatusCode::BAD_REQUEST, "{:?}", beyond.body);
    assert_eq!(
        beyond.body["error"]["message"],
        "`198.51.100.0/24` is outside the project's allowed networks."
    );
    let within = change(json!({ "allowed_networks": ["203.0.113.7"] })).await;
    assert_eq!(within.status, StatusCode::OK, "{:?}", within.body);
    assert_eq!(from("203.0.113.7", &ada).await.status, StatusCode::OK);
    assert_eq!(
        from("203.0.113.8", &ada).await.status,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn an_audience_every_app_holds_needs_client_apps() {
    let (env, idp, path) = setup(None).await;
    const SHARED: &str =
        "Tokens for every app hold this audience; use one of Kaeso's own or list the client apps.";
    let issuer = idp.issuer().to_owned();
    let add = async |audience: &str, clients: Value| {
        env.app
            .post(
                &path,
                json!({ "name": "open-webui", "audience": audience, "clients": clients, "enabled": true }),
                Some(&env.owner.cookie),
            )
            .await
    };
    for shared in [
        "account".to_owned(),
        "api://default".to_owned(),
        issuer.clone(),
        format!("{issuer}/"),
        issuer.to_uppercase(),
    ] {
        let refused = add(&shared, json!([])).await;
        assert_eq!(
            refused.status,
            StatusCode::BAD_REQUEST,
            "{shared}: {:?}",
            refused.body
        );
        assert_eq!(refused.body["error"]["param"], "audience", "{shared}");
        assert_eq!(refused.body["error"]["message"], SHARED, "{shared}");
    }
    let created = add("account", json!(["open-webui"])).await;
    assert_eq!(created.status, StatusCode::CREATED, "{:?}", created.body);
    let entry = created.body["id"].as_str().unwrap().to_owned();
    let change = async |body: Value| {
        env.app
            .call(
                Method::PATCH,
                &format!("{path}/{entry}"),
                Some(body),
                Some(&env.owner.cookie),
            )
            .await
    };
    let opened = change(json!({ "clients": [] })).await;
    assert_eq!(opened.status, StatusCode::BAD_REQUEST, "{:?}", opened.body);
    assert_eq!(opened.body["error"]["message"], SHARED);
    let own = change(json!({ "audience": AUDIENCE, "clients": [] })).await;
    assert_eq!(own.status, StatusCode::OK, "{:?}", own.body);
    let back = change(json!({ "audience": "account" })).await;
    assert_eq!(back.status, StatusCode::BAD_REQUEST, "{:?}", back.body);
    assert_eq!(back.body["error"]["message"], SHARED);

    // An entry from before the check keeps working and can still be renamed and disabled.
    sqlx::query("UPDATE api_keys SET oidc_audience = 'account' WHERE id = $1")
        .bind(uuid(&entry))
        .execute(&env.app.state.pg)
        .await
        .unwrap();
    member(&env, &idp, "ada", "developer").await;
    let mut account = claims(&env, &idp, "ada");
    account["aud"] = json!("account");
    let token = idp.signed_access_token(&account, "test");
    let reply = call(&env, "/v1/models", Some(&env.project), &token, None).await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);
    let renamed = change(json!({ "name": "chat", "enabled": false })).await;
    assert_eq!(renamed.status, StatusCode::OK, "{:?}", renamed.body);
    assert_eq!(renamed.body["audience"], "account");
}

#[tokio::test]
async fn tokens_nobody_signed_count_against_the_address_and_members_or_expired_tokens_never_do() {
    let env = v1::env(None, Some(&[("KAESO_KEY_FAILURES_PER_ADDRESS", "3")])).await;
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
    let entry = add_entry(&env, &path).await;
    member(&env, &idp, "ada", "developer").await;
    linked(&env, &idp, "bo", "member", None).await;
    let get = async |token: &str| call(&env, "/v1/models", Some(&env.project), token, None).await;
    let now = env.app.clock.now().unix_timestamp();
    let expired = idp.signed_access_token(
        &json!({ "iss": idp.issuer(), "sub": "ada", "aud": [AUDIENCE], "exp": now - 60, "nbf": now - 960 }),
        "test",
    );
    let bo = idp.signed_access_token(&claims(&env, &idp, "bo"), "test");
    let narrowed = env
        .app
        .call(
            Method::PATCH,
            &format!("{path}/{entry}"),
            Some(json!({ "clients": ["open-webui"] })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(narrowed.status, StatusCode::OK, "{:?}", narrowed.body);
    let mut for_open_webui = claims(&env, &idp, "ada");
    for_open_webui["azp"] = json!("open-webui");
    let mut for_another_app = for_open_webui.clone();
    for_another_app["azp"] = json!("another-app");
    let another_app = idp.signed_access_token(&for_another_app, "test");
    // Open WebUI sends every member's token from one address: a member without access, an
    // expired token or another app behind the same address never blocks the others.
    for _ in 0..4 {
        for token in [&bo, &expired, &another_app] {
            assert_eq!(get(token).await.status, StatusCode::UNAUTHORIZED);
        }
    }
    let ada = idp.signed_access_token(&for_open_webui, "test");
    assert_eq!(get(&ada).await.status, StatusCode::OK);
    let unsigned = forged(
        &json!({ "alg": "RS256", "kid": "test", "typ": "JWT" }),
        &for_open_webui,
        b"not a signature",
    );
    for _ in 0..3 {
        assert_eq!(get(&unsigned).await.status, StatusCode::UNAUTHORIZED);
    }
    let blocked = get(&unsigned).await;
    assert_eq!(
        blocked.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{:?}",
        blocked.body
    );
    assert_eq!(get(&ada).await.status, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn a_token_two_projects_take_needs_the_project_named() {
    let (env, idp, path) = setup(None).await;
    add_entry(&env, &path).await;
    member(&env, &idp, "ada", "developer").await;
    let other =
        crate::common::create_project(&env.app, &env.owner.org_id, &env.owner.cookie, "Support")
            .await;
    add_entry(
        &env,
        &format!(
            "/orgs/{}/projects/{other}/identity-provider-tokens",
            env.owner.org_id
        ),
    )
    .await;
    let token = idp.signed_access_token(&claims(&env, &idp, "ada"), "test");
    assert_eq!(
        call(&env, "/v1/models", None, &token, None).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        call(&env, "/v1/models", Some(&env.project), &token, None)
            .await
            .status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn a_token_without_a_project_header_uses_the_one_project_that_takes_it() {
    let (env, idp, path) = setup(None).await;
    add_entry(&env, &path).await;
    let ada = member(&env, &idp, "ada", "developer").await;
    let token = idp.signed_access_token(&claims(&env, &idp, "ada"), "test");
    let reply = call(&env, "/v1/models", None, &token, None).await;
    assert_eq!(reply.status, StatusCode::OK, "{:?}", reply.body);

    // A second project takes the same tokens: the request has to name one.
    let second =
        common::create_project(&env.app, &env.owner.org_id, &env.owner.cookie, "Second").await;
    members::insert_project(
        &env.app.state.pg,
        uuid(&second),
        ada.uuid(),
        &members::Grant {
            preset: "developer".to_owned(),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    add_entry(
        &env,
        &format!(
            "/orgs/{}/projects/{second}/identity-provider-tokens",
            env.owner.org_id
        ),
    )
    .await;
    let reply = call(&env, "/v1/models", None, &token, None).await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED, "{:?}", reply.body);
    assert_eq!(
        reply.body["error"]["message"],
        "Several projects take this token; name one in `x-kaeso-project`."
    );
    for project in [&env.project, &second] {
        let reply = call(&env, "/v1/models", Some(project), &token, None).await;
        assert_eq!(reply.status, StatusCode::OK, "{project}: {:?}", reply.body);
    }

    // Someone the organization doesn't know through that issuer infers nothing.
    let stranger = idp.signed_access_token(&claims(&env, &idp, "mallory"), "test");
    let reply = call(&env, "/v1/models", None, &stranger, None).await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED, "{:?}", reply.body);
    assert_eq!(
        reply.body["error"]["message"],
        "The identity provider token or project is invalid."
    );
}
