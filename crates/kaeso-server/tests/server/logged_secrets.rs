#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::io;
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use common::App;
use kaeso_core::clock::Clock;
use kaeso_core::id::OrgId;
use kaeso_testkit::grok::{Fault as GrokFault, MockGrok};
use kaeso_testkit::oauth::{Fault, MockOAuth, Reply};
use kaeso_testkit::oidc::MockIdp;
use kaeso_testkit::services::TestServices;
use secrecy::ExposeSecret;
use serde_json::json;

#[derive(Clone, Default)]
pub(crate) struct Captured(Arc<Mutex<Vec<u8>>>);

impl Captured {
    pub(crate) fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }
}

impl io::Write for Captured {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Captured {
    type Writer = Captured;

    fn make_writer(&'a self) -> Captured {
        self.clone()
    }
}

async fn connect(app: &App, org: &str, idp: &MockIdp) {
    let org: OrgId = org.parse().unwrap();
    let sealed = kaeso_crypto::seal(
        &app.state.keyring,
        b"client-secret",
        &kaeso_server::platform::auth::oidc::secret_aad(org),
    )
    .unwrap();
    let mut conn = app.state.pg.acquire().await.unwrap();
    kaeso_store::pg::oidc::upsert(
        &mut conn,
        &kaeso_store::pg::oidc::Connection {
            org_id: org.uuid(),
            protocol: kaeso_store::pg::oidc::OIDC.to_owned(),
            issuer: idp.issuer().to_owned(),
            client_id: "kaeso".into(),
            secret_ciphertext: sealed.ciphertext,
            secret_nonce: sealed.nonce,
            wrapped_key: sealed.wrapped_key,
            key_id: sealed.key_id,
            domains: vec!["example.com".into()],
            verified_domains: Vec::new(),
            verification_token: "token".into(),
            display_name: None,
            auto_redirect: false,
            require_email_verified: true,
            confirms_sign_in: None,
            own_redirect: false,
        },
    )
    .await
    .unwrap();
    kaeso_store::pg::oidc::mark_verified(&mut *conn, org.uuid(), "example.com", app.clock.now())
        .await
        .unwrap();
}

async fn callback(app: &App, code: &str, state: &str, binding: &str) -> common::Resp {
    app.raw(
        Request::get(format!(
            "/platform/v1/auth/oidc/callback?code={code}&state={state}"
        ))
        .header(header::COOKIE, format!("__Host-kaeso_oidc={binding}"))
        .body(Body::empty())
        .unwrap(),
    )
    .await
}

#[tokio::test]
async fn setup_links_and_sign_in_secrets_never_reach_the_log() {
    let logs = Captured::default();
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(logs.clone())
        .finish();
    let _logging = tracing::subscriber::set_default(subscriber);
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let mut secrets = Vec::new();

    kaeso_server::setup::announce(&app.state).await;
    let pending = logs.text();
    assert!(
        pending.contains(
            "Kaeso is not set up yet; run `kaeso-instance setup-link` where the gateway runs to print the one-time setup link."
        ),
        "{pending}"
    );
    assert!(!pending.contains("#token="), "{pending}");

    let url = kaeso_server::setup::issue_link(&app.state)
        .await
        .unwrap()
        .unwrap();
    let token = url.split("#token=").nth(1).unwrap().to_owned();
    secrets.push(token.clone());
    let r = app
        .post(
            "/auth/setup",
            json!({ "token": token, "email": "owner@example.com", "name": "Owner", "password": common::PASSWORD, "org_name": "Acme" }),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    secrets.push(r.cookie().unwrap());
    let org = app.get("/auth/session", &r.cookie().unwrap()).await.body["memberships"][0]["org_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let owner = r.cookie().unwrap();
    let announced = logs.text().matches("Kaeso is not set up yet").count();
    kaeso_server::setup::announce(&app.state).await;
    assert_eq!(
        logs.text().matches("Kaeso is not set up yet").count(),
        announced,
        "a set-up install announces nothing"
    );

    let idp = MockIdp::start("kaeso", "client-secret").await;
    connect(&app, &org, &idp).await;
    let start = app
        .post(
            "/auth/oidc/start",
            json!({ "email": "ada@example.com" }),
            None,
        )
        .await;
    let binding = start.set_cookie("__Host-kaeso_oidc").unwrap();
    let auth = idp.authorize(
        start.body["authorization_url"].as_str().unwrap(),
        "ada@example.com",
        "Ada",
    );
    secrets.extend([binding.clone(), auth.code.clone(), auth.state.clone()]);
    let refused = callback(&app, &auth.code, &auth.state, "another-browser").await;
    assert!(
        refused.headers[header::LOCATION]
            .to_str()
            .unwrap()
            .contains("sso_error=")
    );
    let failed = callback(&app, "not-a-code", &auth.state, &binding).await;
    assert_eq!(failed.status, StatusCode::SEE_OTHER);
    assert!(logs.text().contains("SSO sign-in failed"));

    let kaeso_server::services::users::OperatorSignIn::Link(link) =
        kaeso_server::services::users::operator_sign_in_link(&app.state, "owner@example.com")
            .await
            .unwrap()
    else {
        panic!("no sign-in link");
    };
    secrets.push(
        link.expose_secret()
            .split("#token=")
            .nth(1)
            .unwrap()
            .to_owned(),
    );

    app.post(
        &format!("/orgs/{org}/invites"),
        json!({ "email": "grace@example.com", "role": "member" }),
        Some(&owner),
    )
    .await
    .expect_status(StatusCode::CREATED);
    let kaeso_server::services::invites::OperatorInvite::Link { url: invited, .. } =
        kaeso_server::services::invites::operator_link(&app.state, "grace@example.com", None)
            .await
            .unwrap()
    else {
        panic!("no invitation link");
    };
    let kaeso_server::services::users::OperatorPassword::Link(password) =
        kaeso_server::services::users::operator_password_link(&app.state, "owner@example.com")
            .await
            .unwrap()
    else {
        panic!("no password link");
    };
    secrets.extend([invited, password].map(|url| {
        url.expose_secret()
            .split("#token=")
            .nth(1)
            .unwrap()
            .to_owned()
    }));

    let links = format!("/orgs/{org}/shared-links");
    let made = app
        .post(
            &links,
            json!({ "kind": "analytics", "expires_in_days": 7 }),
            Some(&owner),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let id = made.body["link"]["id"].as_str().unwrap();
    let copied = app
        .post(&format!("{links}/{id}/copy"), json!({}), Some(&owner))
        .await;
    let renewed = app
        .post(&format!("{links}/{id}/renew"), json!({}), Some(&owner))
        .await;
    assert_eq!(copied.body["url"], made.body["url"]);
    for r in [&made, &renewed] {
        let (_, token) = r.body["url"].as_str().unwrap().rsplit_once('/').unwrap();
        app.get(&format!("/share/{token}"), &owner).await;
        secrets.push(token.to_owned());
    }

    let logged = logs.text();
    assert!(!logged.is_empty());
    for secret in &secrets {
        assert!(!logged.contains(secret.as_str()), "{secret} is in the log");
    }
    s.cleanup().await;
}

#[tokio::test]
async fn account_tokens_never_reach_the_log_the_audit_trail_or_clickhouse() {
    let logs = Captured::default();
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(logs.clone())
        .finish();
    let _logging = tracing::subscriber::set_default(subscriber);
    let s = TestServices::start().await;
    let oauth = MockOAuth::start().await;
    let app = App::start_signing_in(&s, &oauth).await;
    app.state
        .clickhouse
        .as_ref()
        .unwrap()
        .migrate(&app.state.pg)
        .await
        .unwrap();
    let owner = app.setup().await;
    let mut secrets = Vec::new();

    let (attempt, url) = common::begin_sign_in(&app, &owner, "Plan").await;
    let (verifier,): (String,) = sqlx::query_as(
        "SELECT data->>'pkce_verifier' FROM sign_in_tokens WHERE kind = 'provider_oauth'",
    )
    .fetch_one(&app.state.pg)
    .await
    .unwrap();
    let back = oauth.approve(&url, "sub-ada", "ada@example.com");
    let code = url::Url::parse(&back)
        .unwrap()
        .query_pairs()
        .find(|(k, _)| k == "code")
        .unwrap()
        .1
        .into_owned();
    secrets.extend([verifier, code, back.clone()]);
    let refused =
        common::finish_sign_in(&app, &owner, &attempt, &format!("{back}&code=again")).await;
    assert_eq!(refused.status, StatusCode::BAD_REQUEST);
    let created = common::finish_sign_in(&app, &owner, &attempt, &back)
        .await
        .expect_status(StatusCode::CREATED);
    let id = created.body["id"].as_str().unwrap().to_owned();

    let project = app
        .get(&format!("/orgs/{}/projects", owner.org_id), &owner.cookie)
        .await
        .body["data"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let base = format!("/orgs/{}/projects/{project}", owner.org_id);
    app.post(
        &format!("{base}/models"),
        json!({ "provider": "openai", "model_id": "gpt-4o" }),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::CREATED);
    let key = app
        .post(
            &format!("{base}/keys"),
            json!({ "name": "app" }),
            Some(&owner.cookie),
        )
        .await
        .body["secret"]
        .as_str()
        .unwrap()
        .to_owned();
    let ask = |key: String| {
        let app = &app;
        async move {
            common::v1::call_app(
                app,
                "/v1/chat/completions",
                Some(&key),
                false,
                Some(common::v1::chat("openai/gpt-4o", "Hi")),
            )
            .await
        }
    };
    assert_eq!(ask(key.clone()).await.status, StatusCode::OK);
    // What names a conversation at OpenAI: the turn state, sealed or not, and the session Kaeso
    // derives for it.
    oauth.hand_out_turn_state("turn-state-of-ada");
    let mut sealed: Option<String> = None;
    for _ in 0..2 {
        let mut headers = vec![
            ("user-agent", "codex-tui/0.180.0 (Debian 13.0.0; x86_64)"),
            ("session-id", "01a2904e-510f-7c40-ae42-2273cb9fdbbd"),
        ];
        if let Some(state) = &sealed {
            headers.push(("x-codex-turn-state", state));
        }
        let body = json!({ "model": "openai/gpt-4o", "input": "Hi", "stream": true });
        let r = common::v1::call_app_as(
            &app,
            "/v1/responses",
            Some(&key),
            false,
            &headers,
            Some(body),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        let state = r.header("x-codex-turn-state").unwrap().to_owned();
        secrets.push(state.clone());
        sealed = Some(state);
    }
    let sent = oauth.received().pop().unwrap();
    for name in ["session-id", "x-codex-turn-state"] {
        secrets.push(sent.header(name).unwrap().to_owned());
    }
    assert_eq!(secrets.last().unwrap(), "turn-state-of-ada");
    oauth.reply_with(Reply::UsageLimit);
    assert_eq!(ask(key.clone()).await.status, StatusCode::TOO_MANY_REQUESTS);
    // Refused and renewed, then the new token is refused as well.
    oauth.end_access_tokens();
    assert_eq!(ask(key.clone()).await.status, StatusCode::TOO_MANY_REQUESTS);
    oauth.end_access_tokens();
    assert_eq!(ask(key.clone()).await.status, StatusCode::BAD_GATEWAY);
    app.clock.advance(time::Duration::minutes(56));
    oauth.set_fault(Fault::SignedOut);
    assert_eq!(ask(key.clone()).await.status, StatusCode::BAD_GATEWAY);
    oauth.set_fault(Fault::None);
    app.call(
        Method::DELETE,
        &format!("/orgs/{}/credentials/{id}", owner.org_id),
        None,
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::NO_CONTENT);
    assert_eq!(oauth.revoked().len(), 1);

    app.state.in_flight.settled().await;
    kaeso_server::services::logs::flush_all(&app.state, std::time::Duration::from_secs(10)).await;
    let listed = app.get(&format!("{base}/logs"), &owner.cookie).await;
    assert_eq!(
        listed.body["data"].as_array().unwrap().len(),
        7,
        "{:?}",
        listed.body
    );
    let audit = app
        .get(&format!("/orgs/{}/audit-log", owner.org_id), &owner.cookie)
        .await;
    let mut opened = String::new();
    for log in listed.body["data"].as_array().unwrap() {
        let id = log["id"].as_str().unwrap();
        let r = app.get(&format!("{base}/logs/{id}"), &owner.cookie).await;
        opened.push_str(&r.expect_status(StatusCode::OK).body.to_string());
    }
    assert!(opened.contains("How can I assist you"), "{opened}");
    secrets.extend(oauth.issued());
    assert!(secrets.len() >= 6);
    let logged = logs.text();
    assert!(logged.contains("renewed an account's access token the provider refused"));
    assert!(logged.contains("the provider refused the project's provider key"));
    assert!(logged.contains("the provider ended an account's session"));
    for secret in &secrets {
        assert!(!logged.contains(secret.as_str()), "{secret} is in the log");
        assert!(!opened.contains(secret.as_str()), "{secret} in {opened}");
        for body in [&created.body, &listed.body, &audit.body] {
            assert!(
                !body.to_string().contains(secret.as_str()),
                "{secret} in {body}"
            );
        }
    }
    s.cleanup().await;
}

#[tokio::test]
async fn grok_device_codes_and_tokens_never_reach_the_log_the_audit_trail_or_clickhouse() {
    let logs = Captured::default();
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(logs.clone())
        .finish();
    let _logging = tracing::subscriber::set_default(subscriber);
    let s = TestServices::start().await;
    let grok = MockGrok::start().await;
    let app = App::start_with_grok(&s, &grok).await;
    app.state
        .clickhouse
        .as_ref()
        .unwrap()
        .migrate(&app.state.pg)
        .await
        .unwrap();
    let owner = app.setup().await;

    let declined = common::begin_grok(&app, &owner, "Declined").await;
    grok.deny(&declined.user_code);
    app.clock.advance(time::Duration::seconds(5));
    common::poll_grok(&app, &owner, &declined.attempt)
        .await
        .expect_status(StatusCode::BAD_REQUEST);
    let mut device_codes = grok.device_codes();
    let started = common::begin_grok(&app, &owner, "Grok").await;
    device_codes.extend(grok.device_codes());
    grok.approve(&started.user_code, "sub-ada", "ada@example.com");
    app.clock.advance(time::Duration::seconds(5));
    let created = common::poll_grok(&app, &owner, &started.attempt)
        .await
        .expect_status(StatusCode::CREATED)
        .body;
    let id = created["id"].as_str().unwrap().to_owned();

    let project = app
        .get(&format!("/orgs/{}/projects", owner.org_id), &owner.cookie)
        .await
        .body["data"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let base = format!("/orgs/{}/projects/{project}", owner.org_id);
    app.post(
        &format!("{base}/models"),
        json!({ "provider": "xai", "model_id": "grok-4.3" }),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::CREATED);
    let key = app
        .post(
            &format!("{base}/keys"),
            json!({ "name": "app" }),
            Some(&owner.cookie),
        )
        .await
        .body["secret"]
        .as_str()
        .unwrap()
        .to_owned();
    let ask = || {
        let (app, key) = (&app, key.clone());
        async move {
            common::v1::call_app(
                app,
                "/v1/chat/completions",
                Some(&key),
                false,
                Some(common::v1::chat("xai/grok-4.3", "Hi")),
            )
            .await
        }
    };
    assert_eq!(ask().await.status, StatusCode::OK);
    app.clock.advance(time::Duration::minutes(29));
    assert_eq!(ask().await.status, StatusCode::OK);
    assert_eq!(grok.refreshes(), 1);
    // Refused and renewed, then the new token is refused as well.
    grok.end_access_tokens();
    assert_eq!(ask().await.status, StatusCode::OK);
    grok.end_access_tokens();
    assert_eq!(ask().await.status, StatusCode::BAD_GATEWAY);
    app.clock.advance(time::Duration::minutes(29));
    grok.set_fault(GrokFault::NoApiAccess);
    assert_eq!(ask().await.status, StatusCode::BAD_GATEWAY);
    grok.set_fault(GrokFault::None);
    app.call(
        Method::DELETE,
        &format!("/orgs/{}/credentials/{id}", owner.org_id),
        None,
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::NO_CONTENT);
    assert_eq!(grok.revoked().len(), 1);

    app.state.in_flight.settled().await;
    kaeso_server::services::logs::flush_all(&app.state, std::time::Duration::from_secs(10)).await;
    let listed = app.get(&format!("{base}/logs"), &owner.cookie).await;
    assert_eq!(
        listed.body["data"].as_array().unwrap().len(),
        5,
        "{:?}",
        listed.body
    );
    let audit = app
        .get(&format!("/orgs/{}/audit-log", owner.org_id), &owner.cookie)
        .await;
    let mut secrets = grok.issued();
    secrets.extend(device_codes);
    assert!(secrets.len() >= 8, "{}", secrets.len());
    let logged = logs.text();
    assert!(logged.contains("renewed an account's access token the provider refused"));
    assert!(logged.contains("the provider refused the project's provider key"));
    assert!(logged.contains("the provider refused an account's plan"));
    for secret in &secrets {
        assert!(!logged.contains(secret.as_str()), "{secret} is in the log");
        for body in [&created, &listed.body, &audit.body] {
            assert!(
                !body.to_string().contains(secret.as_str()),
                "{secret} in {body}"
            );
        }
    }
    s.cleanup().await;
}

#[tokio::test]
async fn mcp_sign_in_secrets_and_tokens_never_reach_the_log() {
    use kaeso_server::services::mcp_connections;
    use kaeso_store::pg::mcp_servers::{self, NewServer};
    use kaeso_testkit::mcp::{MockMcp, OAuth, Options};

    let logs = Captured::default();
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(logs.clone())
        .finish();
    let _logging = tracing::subscriber::set_default(subscriber);
    let s = TestServices::start().await;
    let mock = MockMcp::start(Options {
        oauth: Some(OAuth {
            cimd: false,
            confidential: true,
            expires_in: 120,
            ..OAuth::default()
        }),
        ..Options::default()
    })
    .await;
    let app = App::start_with(&s, &[("KAESO_MCP_SERVERS_ALLOWED_NETWORKS", "127.0.0.0/8")]).await;
    let owner = app.setup().await;
    let org = common::uuid(&owner.org_id);
    let add = |handle: &'static str, auth: &'static str| NewServer {
        id: uuid::Uuid::now_v7(),
        org_id: org,
        handle,
        name: "X",
        url: "",
        auth_method: auth,
        credential_mode: "shared",
        oauth_registration: (auth == "oauth").then_some("cimd"),
        scopes: &[],
        auto_approve_tool_changes: false,
        created_by_kind: "system",
        created_by_id: None,
    };
    let url = mock.url();
    let oauth = NewServer {
        url: &url,
        ..add("x", "oauth")
    };
    mcp_servers::insert(&app.state.pg, &oauth).await.unwrap();
    let row = mcp_servers::get(&app.state.pg, org, oauth.id)
        .await
        .unwrap()
        .unwrap();

    let begun = mcp_connections::begin(&app.state, &row, None, common::uuid(&owner.user_id), None)
        .await
        .unwrap();
    let (verifier,): (String,) =
        sqlx::query_as("SELECT data->>'verifier' FROM sign_in_tokens WHERE kind = 'mcp_oauth'")
            .fetch_one(&app.state.pg)
            .await
            .unwrap();
    let back = mock.authorize(&begun.url);
    let back_url = url::Url::parse(&back).unwrap();
    let code = back_url
        .query_pairs()
        .find(|(k, _)| k == "code")
        .unwrap()
        .1
        .into_owned();
    let state = back_url
        .query_pairs()
        .find(|(k, _)| k == "state")
        .unwrap()
        .1
        .into_owned();
    let r = app
        .raw(
            Request::builder()
                .uri(format!("{}?{}", back_url.path(), back_url.query().unwrap()))
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(r.status, StatusCode::SEE_OTHER);
    let waits = url::Url::parse(r.headers[header::LOCATION].to_str().unwrap()).unwrap();
    let answer = waits.fragment().unwrap();
    let waiting_state = url::form_urlencoded::parse(answer.as_bytes())
        .find(|(k, _)| k == "state")
        .unwrap()
        .1
        .into_owned();
    assert_ne!(waiting_state, state);
    let r = app
        .raw(
            Request::builder()
                .uri(format!("{}?{answer}", back_url.path()))
                .header(
                    header::COOKIE,
                    format!("__Host-kaeso_session={}", owner.cookie),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(r.status, StatusCode::SEE_OTHER);
    let row = mcp_servers::get(&app.state.pg, org, oauth.id)
        .await
        .unwrap()
        .unwrap();
    app.clock.advance(time::Duration::seconds(61));
    mcp_connections::credential(&app.state, &row, None)
        .await
        .unwrap();
    mock.revoke_refresh_tokens();
    app.clock.advance(time::Duration::seconds(121));
    assert!(
        mcp_connections::credential(&app.state, &row, None)
            .await
            .is_err()
    );

    let header = add("h", "header");
    let header = NewServer {
        url: &url,
        ..header
    };
    mcp_servers::insert(&app.state.pg, &header).await.unwrap();
    let header_row = mcp_servers::get(&app.state.pg, org, header.id)
        .await
        .unwrap()
        .unwrap();
    let header_secret = "hdr-secret-value-7781";
    mcp_connections::set_header(
        &app.state,
        &header_row,
        None,
        "X-Api-Key",
        &secrecy::SecretString::from(header_secret),
    )
    .await
    .unwrap();
    mcp_connections::credential(&app.state, &header_row, None)
        .await
        .unwrap();
    let api_secret = "api-hdr-secret-4410";
    let header_body = json!({ "name": "X-Api-Key", "value": api_secret });
    let r = app
        .post(
            &format!("/orgs/{}/mcp-servers/probe", owner.org_id),
            json!({ "url": url, "header": header_body }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let r = app
        .post(
            &format!(
                "/orgs/{}/mcp-servers/{}/connection",
                owner.org_id,
                kaeso_core::id::McpServerId::from_uuid(header.id)
            ),
            json!({ "header": header_body }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);

    let client = mock.registered_clients().pop().unwrap();
    let secrets = [
        verifier,
        code,
        state,
        waiting_state,
        format!("secret-{client}"),
        "at-1".to_owned(),
        "at-2".to_owned(),
        "rt-1".to_owned(),
        "rt-2".to_owned(),
        header_secret.to_owned(),
        api_secret.to_owned(),
    ];
    let logged = logs.text();
    assert!(logged.contains("an MCP server ended a connection's sign-in"));
    for secret in &secrets {
        assert!(
            !logged.contains(&format!("\"{secret}\"")) && !logged.contains(&format!("={secret}")),
            "{secret} is in the log"
        );
    }
    s.cleanup().await;
}

#[tokio::test]
async fn aws_secret_keys_and_session_tokens_never_reach_the_log() {
    let logs = Captured::default();
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(logs.clone())
        .finish();
    let _logging = tracing::subscriber::set_default(subscriber);
    let env = common::v1::env(None, None).await;
    let secret = "wJalrXUtnFEMI/K7MDENG/bPxRfiCYLOGGEDKEY";
    let token = "IQoJb3JpZ2luX2VjLOGGEDSESSIONTOKEN";
    let key = json!({ "access_key_id": "AKIAIOSFODNN7LOGGED", "secret_access_key": secret, "session_token": token });
    env.app
        .post(
            &format!("/orgs/{}/credentials", env.owner.org_id),
            json!({ "provider": "amazon-bedrock", "name": "Bedrock", "auth_method": "aws_access_key", "secret": key.to_string(), "location": "eu-central-1" }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    env.app
        .post(
            &format!("/orgs/{}/projects/{}/models", env.owner.org_id, env.project),
            json!({ "provider": "amazon-bedrock", "model_id": "deepseek.v3.2" }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    for prompt in [
        "Hello [mock:fixture=recorded-response-format-text]",
        "Hello [mock:error=../providers/amazon-bedrock/errors/built-unrecognized-client]",
    ] {
        common::v1::call(
            &env,
            "/v1/chat/completions",
            Some(&env.key),
            false,
            Some(common::v1::chat("deepseek.v3.2", prompt)),
        )
        .await;
    }
    let text = logs.text();
    assert!(
        text.contains("refused the project's provider key"),
        "the refusal is logged"
    );
    for s in [secret, token] {
        assert!(!text.contains(s), "{s} reached the log");
    }
}

#[tokio::test]
async fn entra_id_client_secrets_and_tokens_never_reach_the_log() {
    let logs = Captured::default();
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(logs.clone())
        .finish();
    let _logging = tracing::subscriber::set_default(subscriber);
    let env = common::v1::env_with_google_token(None).await;
    let mut secrets = Vec::new();
    for (name, secret) in [
        ("Signs in", "A1bC2dE3fH4iJ5kL6mN7oP8qR9sT0uLOGGED"),
        ("Refused", "refused-LOGGEDSECRET"),
    ] {
        secrets.push(secret);
        let principal = json!({ "tenant_id": "aaaabbbb-0000-cccc-1111-dddd2222eeee", "client_id": "00001111-aaaa-2222-bbbb-3333cccc4444", "client_secret": secret });
        let r = env
            .app
            .post(
                &format!("/orgs/{}/credentials", env.owner.org_id),
                json!({ "provider": "azure", "name": name, "auth_method": "azure_service_principal", "secret": principal.to_string(), "endpoint": "https://example.openai.azure.com", "make_default": true }),
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
        env.app
            .post(
                &format!("/orgs/{}/projects/{}/models", env.owner.org_id, env.project),
                json!({ "provider": "azure", "model_id": "gpt-5" }),
                Some(&env.owner.cookie),
            )
            .await;
        common::v1::call(
            &env,
            "/v1/chat/completions",
            Some(&env.key),
            false,
            Some(common::v1::chat(
                "gpt-5",
                "Hello [mock:fixture=recorded-response-format-text]",
            )),
        )
        .await;
    }
    let text = logs.text();
    assert!(
        text.contains("provider_credentials"),
        "the test's own log is captured"
    );
    for s in secrets {
        assert!(!text.contains(s), "{s} reached the log");
    }
    assert!(
        !text.contains(kaeso_testkit::mock_provider::AZURE_TOKEN_PREFIX),
        "an access token reached the log"
    );
}

#[tokio::test]
async fn what_signs_in_to_a_mirror_reaches_neither_the_log_nor_the_console() {
    let logs = Captured::default();
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(logs.clone())
        .finish();
    let _logging = tracing::subscriber::set_default(subscriber);
    let s = TestServices::start().await;
    let app = App::start_with(
        &s,
        &[
            (
                "KAESO_KPMR_URL",
                "http://mirror:password-LOGGEDSECRET@127.0.0.1:1/kpmr/1f2e3d4c5b6a-LOGGEDSECRET/v1/catalogue?token=query-LOGGEDSECRET",
            ),
            ("KAESO_KPMR_SYNC", "true"),
            ("KAESO_UPDATES_CHECK", "true"),
            ("KAESO_USAGE_REPORT", "true"),
            (
                "KAESO_EXCHANGE_RATES_URL",
                "http://mirror:password-LOGGEDSECRET@127.0.0.1:1/rates/1f2e3d4c5b6a-LOGGEDSECRET/",
            ),
            (
                "KAESO_UPDATES_RELEASES_URL",
                "https://mirror:password-LOGGEDSECRET@127.0.0.1:1/v1/releases.json?token=query-LOGGEDSECRET",
            ),
        ],
    )
    .await;
    let owner = app.setup().await;
    let failed = kaeso_server::services::kpmr::sync(&app.state)
        .await
        .unwrap_err()
        .to_string();
    assert!(
        failed.contains("http://127.0.0.1:1/kpmr/…"),
        "the address still says where: {failed}"
    );
    kaeso_server::services::exchange_rates::sync(&app.state)
        .await
        .unwrap();
    kaeso_server::services::usage_report::announce(&app.state).await;

    let system = app.get("/instance/system", &owner.cookie).await;
    assert_eq!(
        system.body["model_data"]["url"],
        "http://127.0.0.1:1/kpmr/…"
    );
    let settings = app.get("/instance/settings", &owner.cookie).await;
    let rates = settings.body["exchange_rates"]["error"].as_str();
    assert!(
        rates.is_some_and(|e| e.contains("http://127.0.0.1:1/rates/…")),
        "{rates:?}"
    );
    let report = app.get("/instance/usage-report", &owner.cookie).await;
    assert_eq!(
        report.body["destination"], "https://127.0.0.1:1/v1/reports",
        "{:?}",
        report.body
    );
    for body in [&system.body, &settings.body, &report.body] {
        assert!(!body.to_string().contains("LOGGEDSECRET"), "{body}");
    }
    let text = logs.text();
    assert!(text.contains("KPMR sync failed"), "the sync is logged");
    assert!(
        text.contains("cannot fetch the ECB reference rates"),
        "the rates are logged"
    );
    assert!(
        text.contains("Kaeso sends an anonymous usage report")
            && text.contains("https://127.0.0.1:1/v1/reports"),
        "the usage report says where it goes"
    );
    assert!(!text.contains("LOGGEDSECRET"));
}
