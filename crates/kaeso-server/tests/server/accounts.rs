#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use axum::http::{Method, StatusCode};
use common::{App, Owner};
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};

use common::PASSWORD;
const INVITATION_ONLY: &str =
    "Accounts on this install are by invitation only; ask an administrator to invite you.";
const NOT_ALLOWED: &str =
    "This email address can't create an account here; ask an administrator to invite you.";

async fn settings(app: &App, owner: &Owner, body: Value) -> common::Resp {
    app.call(
        Method::PATCH,
        "/instance/settings",
        Some(body),
        Some(&owner.cookie),
    )
    .await
}

async fn set(app: &App, owner: &Owner, body: Value) -> Value {
    let r = settings(app, owner, body).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body
}

async fn offers_sign_up(app: &App, email: &str) -> bool {
    let r = app
        .post("/auth/methods", json!({ "email": email }), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body["sign_up"].as_bool().unwrap()
}

async fn install_offers_sign_up(app: &App) -> bool {
    let r = app.call(Method::GET, "/auth/methods", None, None).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body["sign_up"].as_bool().unwrap()
}

async fn sign_up(app: &App, email: &str) -> (StatusCode, Option<String>) {
    let r = app
        .post("/auth/signup", json!({ "email": email }), None)
        .await;
    let message = r.body["error"]["message"].as_str().map(str::to_owned);
    (r.status, message)
}

async fn finish(app: &App, email: &str) -> common::Resp {
    let token = app.last_token(email);
    app.post(
        "/auth/signup/verify",
        json!({ "token": token, "name": "Ada", "password": PASSWORD }),
        None,
    )
    .await
}

async fn fresh_sign_in(app: &App, email: &str) -> String {
    let r = app
        .post(
            "/auth/password",
            json!({ "email": email, "password": PASSWORD }),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.cookie().unwrap()
}

#[tokio::test]
async fn invitation_only_is_the_default_and_refuses_every_sign_up() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let r = app.get("/instance/settings", &owner.cookie).await;
    assert_eq!(
        (
            r.body["account_creation"].as_str(),
            r.body["org_creation"].as_str(),
            r.body["allowed_domains"].as_array().map(Vec::len),
        ),
        (Some("invitation_only"), Some("instance_admins"), Some(0))
    );
    assert!(r.body["sign_in"].get("public_signup").is_none());
    assert!(!install_offers_sign_up(&app).await);
    assert!(!offers_sign_up(&app, "ada@example.com").await);
    assert!(!offers_sign_up(&app, "owner@example.com").await);
    assert_eq!(
        sign_up(&app, "ada@example.com").await,
        (StatusCode::FORBIDDEN, Some(INVITATION_ONLY.to_owned()))
    );
    assert_eq!(
        sign_up(&app, "owner@example.com").await,
        (StatusCode::FORBIDDEN, Some(INVITATION_ONLY.to_owned()))
    );
    assert!(app.mail.to("ada@example.com").is_empty());
    s.cleanup().await;
}

#[tokio::test]
async fn everyone_lets_any_address_create_an_account() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let after = set(&app, &owner, json!({ "account_creation": "everyone" })).await;
    assert_eq!(after["account_creation"], "everyone");
    assert!(install_offers_sign_up(&app).await);
    assert!(offers_sign_up(&app, "ada@anywhere.example").await);
    assert_eq!(
        sign_up(&app, "ada@anywhere.example").await,
        (StatusCode::OK, None)
    );
    app.wait_for_mail("ada@anywhere.example", 1).await;
    let r = finish(&app, "ada@anywhere.example").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["session"]["method"], "signup");
    let verified: bool = sqlx::query_scalar(
        "SELECT email_verified_at IS NOT NULL FROM users WHERE email = 'ada@anywhere.example'",
    )
    .fetch_one(&app.state.pg)
    .await
    .unwrap();
    assert!(verified);
    s.cleanup().await;
}

#[tokio::test]
async fn allowed_domains_decide_by_the_address_domain_alone() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let after = set(
        &app,
        &owner,
        json!({
            "account_creation": "allowed_domains",
            "allowed_domains": ["Example.COM", "*.corp.example", "BÜCHER.example", "example.com."],
        }),
    )
    .await;
    assert_eq!(
        after["allowed_domains"],
        json!(["*.corp.example", "example.com", "bücher.example"])
    );
    assert!(install_offers_sign_up(&app).await);
    for (email, allowed) in [
        ("ada@example.com", true),
        ("Ada@EXAMPLE.com", true),
        ("ada@eu.example.com", false),
        ("ada@badexample.com", false),
        ("ada@example.com.attacker.example", false),
        ("ada@eu.corp.example", true),
        ("ada@a.b.corp.example", true),
        ("ada@corp.example", false),
        ("ada@bücher.example", true),
        ("ada@BÜCHER.example", true),
        ("ada@xn--bcher-kva.example", true),
        ("ada@bucher.example", false),
    ] {
        assert_eq!(offers_sign_up(&app, email).await, allowed, "{email}");
    }
    let r = app
        .post(
            "/auth/methods",
            json!({ "email": "ada@other.example" }),
            None,
        )
        .await;
    assert!(!r.body.to_string().contains("corp.example"), "{:?}", r.body);

    assert_eq!(
        sign_up(&app, "ada@other.example").await,
        (StatusCode::FORBIDDEN, Some(NOT_ALLOWED.to_owned()))
    );
    assert_eq!(
        sign_up(&app, "grace@EU.corp.example").await,
        (StatusCode::OK, None)
    );
    app.wait_for_mail("grace@eu.corp.example", 1).await;
    let r = finish(&app, "grace@eu.corp.example").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["user"]["email"], "grace@eu.corp.example");
    assert_eq!(
        sign_up(&app, "ada@bücher.example").await,
        (StatusCode::OK, None)
    );
    s.cleanup().await;
}

#[tokio::test]
async fn a_sign_up_link_follows_the_setting_when_it_is_used() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    set(&app, &owner, json!({ "account_creation": "everyone" })).await;
    assert_eq!(
        sign_up(&app, "ada@example.com").await,
        (StatusCode::OK, None)
    );
    app.wait_for_mail("ada@example.com", 1).await;
    set(
        &app,
        &owner,
        json!({ "account_creation": "invitation_only" }),
    )
    .await;
    let r = finish(&app, "ada@example.com").await;
    assert_eq!(
        (r.status, r.body["error"]["message"].as_str()),
        (StatusCode::FORBIDDEN, Some(INVITATION_ONLY))
    );
    set(
        &app,
        &owner,
        json!({ "account_creation": "allowed_domains", "allowed_domains": ["example.com"] }),
    )
    .await;
    let r = finish(&app, "ada@example.com").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    s.cleanup().await;
}

#[tokio::test]
async fn invitations_create_accounts_under_every_setting() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let accept = async |email: &str| {
        app.wait_for_mail(email, 1).await;
        let token = app.last_token(email);
        app.post(
            "/auth/invites/accept",
            json!({ "token": token, "name": "Invited", "password": PASSWORD }),
            None,
        )
        .await
    };
    for (setting, email) in [
        (
            json!({ "account_creation": "invitation_only" }),
            "org@elsewhere.example",
        ),
        (
            json!({ "account_creation": "allowed_domains", "allowed_domains": ["example.com"] }),
            "org@other.example",
        ),
    ] {
        set(&app, &owner, setting).await;
        assert!(!offers_sign_up(&app, email).await);
        let r = app
            .post(
                &format!("/orgs/{}/invites", owner.org_id),
                json!({ "email": email, "preset": "member" }),
                Some(&owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
        let r = accept(email).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        assert_eq!(r.body["user"]["email"], email);
    }
    let r = app
        .post(
            "/instance/users/invites",
            json!({ "email": "solo@elsewhere.example" }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let r = accept("solo@elsewhere.example").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    s.cleanup().await;
}

#[tokio::test]
async fn org_creation_can_follow_the_allowed_domains() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    set(
        &app,
        &owner,
        json!({ "account_creation": "everyone", "org_creation": "allowed_domains", "allowed_domains": ["*.example.com"] }),
    )
    .await;
    let mut cookies = Vec::new();
    for email in ["ada@eu.example.com", "bob@elsewhere.example"] {
        assert_eq!(sign_up(&app, email).await, (StatusCode::OK, None));
        app.wait_for_mail(email, 1).await;
        let r = finish(&app, email).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        cookies.push(r.cookie().unwrap());
    }
    let can = async |cookie: &str| {
        app.get("/auth/session", cookie).await.body["can_create_orgs"]
            .as_bool()
            .unwrap()
    };
    assert!(can(&cookies[0]).await);
    assert!(!can(&cookies[1]).await);
    assert!(can(&owner.cookie).await);
    let r = app
        .post("/me/orgs", json!({ "name": "Ada's" }), Some(&cookies[0]))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let r = app
        .post("/me/orgs", json!({ "name": "Bob's" }), Some(&cookies[1]))
        .await;
    assert_eq!(
        (r.status, r.body["error"]["message"].as_str()),
        (
            StatusCode::FORBIDDEN,
            Some("Your email address can't create organizations here; ask an instance admin.")
        )
    );
    set(&app, &owner, json!({ "org_creation": "instance_admins" })).await;
    assert!(!can(&cookies[0]).await);
    let r = app
        .post("/me/orgs", json!({ "name": "Again" }), Some(&cookies[0]))
        .await;
    assert_eq!(
        r.body["error"]["message"],
        "Only instance admins can create organizations on this install."
    );
    s.cleanup().await;
}

#[tokio::test]
async fn the_allowed_domains_are_checked_before_they_are_kept() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let refused = async |body: Value| {
        let r = settings(&app, &owner, body).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
        (
            r.body["error"]["param"].as_str().map(str::to_owned),
            r.body["error"]["message"].as_str().unwrap().to_owned(),
        )
    };
    assert_eq!(
        refused(json!({ "account_creation": "allowed_domains" })).await,
        (
            Some("allowed_domains".into()),
            "Add at least one allowed domain to use it.".into()
        )
    );
    assert_eq!(
        refused(json!({ "org_creation": "allowed_domains", "allowed_domains": [] })).await,
        (
            Some("allowed_domains".into()),
            "Add at least one allowed domain to use it.".into()
        )
    );
    assert_eq!(
        refused(json!({ "allowed_domains": ["example.com", "https://example.org"] })).await,
        (
            Some("allowed_domains[1]".into()),
            "`https://example.org` isn't a domain; use example.com or *.example.com.".into()
        )
    );
    let many: Vec<String> = (0..101).map(|i| format!("d{i}.example")).collect();
    assert_eq!(
        refused(json!({ "allowed_domains": many })).await.1,
        "Allow at most 100 domains."
    );
    set(
        &app,
        &owner,
        json!({ "account_creation": "allowed_domains", "allowed_domains": ["example.com"] }),
    )
    .await;
    assert_eq!(
        refused(json!({ "allowed_domains": [] })).await.0,
        Some("allowed_domains".into())
    );
    let r = set(
        &app,
        &owner,
        json!({ "account_creation": "everyone", "allowed_domains": [] }),
    )
    .await;
    assert_eq!(r["allowed_domains"], json!([]));
    s.cleanup().await;
}

#[tokio::test]
async fn changes_need_a_recent_sign_in_and_are_audited() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let mut owner = app.setup().await;
    app.clock.advance(time::Duration::minutes(20));
    for body in [
        json!({ "account_creation": "everyone" }),
        json!({ "allowed_domains": ["example.com"] }),
        json!({ "org_creation": "everyone" }),
    ] {
        let r = settings(&app, &owner, body).await;
        assert_eq!(r.error_type(), "recent_sign_in_required", "{:?}", r.body);
    }
    set(&app, &owner, json!({ "org_deletion_grace_days": 9 })).await;

    owner.cookie = fresh_sign_in(&app, "owner@example.com").await;
    set(
        &app,
        &owner,
        json!({ "account_creation": "allowed_domains", "allowed_domains": ["bücher.example"], "org_creation": "allowed_domains" }),
    )
    .await;
    let log = app
        .get(
            "/instance/audit-log?action=instance.settings_update",
            &owner.cookie,
        )
        .await;
    assert_eq!(log.status, StatusCode::OK, "{:?}", log.body);
    let event = &log.body["data"][0];
    assert_eq!(event["action"], "instance.settings_update");
    assert_eq!(event["actor"]["kind"], "user");
    assert_eq!(event["before"]["account_creation"], "invitation_only");
    assert_eq!(event["before"]["org_creation"], "instance_admins");
    assert_eq!(event["before"]["allowed_domains"], json!([]));
    assert_eq!(event["after"]["account_creation"], "allowed_domains");
    assert_eq!(event["after"]["org_creation"], "allowed_domains");
    assert_eq!(event["after"]["allowed_domains"], json!(["bücher.example"]));
    let stored: Vec<String> = sqlx::query_scalar("SELECT allowed_domains FROM instance_settings")
        .fetch_one(&app.state.pg)
        .await
        .unwrap();
    assert_eq!(stored, ["xn--bcher-kva.example"]);
    s.cleanup().await;
}

#[tokio::test]
async fn an_upgraded_install_keeps_who_could_sign_up() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    app.setup().await;
    let stored = async |app: &App| -> Option<String> {
        sqlx::query_scalar("SELECT account_creation FROM instance_settings")
            .fetch_one(&app.state.pg)
            .await
            .unwrap()
    };
    let forget = async |app: &App| {
        sqlx::query("UPDATE instance_settings SET account_creation = NULL")
            .execute(&app.state.pg)
            .await
            .unwrap();
    };
    forget(&app).await;
    assert!(!install_offers_sign_up(&app).await);
    let open = App::start_with(&s, &[("KAESO_INSTANCE_ACCOUNT_CREATION", "everyone")]).await;
    assert_eq!(stored(&open).await.as_deref(), Some("everyone"));
    assert!(offers_sign_up(&open, "ada@example.com").await);
    let again = App::start(&s).await;
    assert_eq!(stored(&again).await.as_deref(), Some("everyone"));
    forget(&again).await;
    let plain = App::start(&s).await;
    assert_eq!(stored(&plain).await.as_deref(), Some("invitation_only"));
    s.cleanup().await;
}

async fn link_for(app: &App, kind: kaeso_store::pg::tokens::TokenKind, user: &str) -> String {
    use kaeso_core::clock::Clock;
    let token = format!("issued-before-the-switch-{}", kind.as_str());
    let user: kaeso_core::id::UserId = user.parse().unwrap();
    kaeso_store::pg::tokens::insert(
        &app.state.pg,
        kaeso_store::pg::tokens::NewToken {
            kind,
            hash: &kaeso_core::secret::hash(&token),
            user_id: Some(user.uuid()),
            email: Some("owner@example.com"),
            data: json!({}),
            expires_at: app.clock.now() + time::Duration::minutes(10),
        },
    )
    .await
    .unwrap();
    token
}

#[tokio::test]
async fn switched_off_sign_in_methods_stay_off_for_every_link() {
    let s = TestServices::start().await;
    let app = App::start_with(
        &s,
        &[
            ("KAESO_AUTH_MAGIC_LINK", "false"),
            ("KAESO_AUTH_PASSWORD", "false"),
        ],
    )
    .await;
    let owner = app.setup().await;
    set(&app, &owner, json!({ "account_creation": "everyone" })).await;
    assert_eq!(
        sign_up(&app, "owner@example.com").await,
        (StatusCode::OK, None)
    );
    let links: i64 =
        sqlx::query_scalar("SELECT count(*) FROM sign_in_tokens WHERE kind = 'magic_link'")
            .fetch_one(&app.state.pg)
            .await
            .unwrap();
    assert_eq!(links, 0);
    let magic = link_for(
        &app,
        kaeso_store::pg::tokens::TokenKind::MagicLink,
        &owner.user_id,
    )
    .await;
    let r = app
        .post("/auth/magic-link/verify", json!({ "token": magic }), None)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    assert_eq!(
        r.body["error"]["message"],
        "Sign-in links are turned off on this install."
    );
    let reset = link_for(
        &app,
        kaeso_store::pg::tokens::TokenKind::PasswordReset,
        &owner.user_id,
    )
    .await;
    let r = app
        .post(
            "/auth/password-reset/verify",
            json!({ "token": reset, "password": "a brand new passphrase" }),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    assert_eq!(
        r.body["error"]["message"],
        "Password sign-in is turned off on this install."
    );
    s.cleanup().await;
}

// Enough for a deletion to wait on a second connection, which one alone would only refuse.
const TWO_CONNECTIONS: (&str, &str) = ("KAESO_POSTGRES_POOL_SIZE", "2");

/// Deletes an account, and fails within seconds when the deletion waits for itself.
async fn delete(app: &App, path: &str, cookie: &str) {
    let deleted = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        app.call(Method::DELETE, path, None, Some(cookie)),
    )
    .await;
    assert!(deleted.is_ok(), "the deletion waits for itself");
    deleted.unwrap().expect_status(StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn a_pending_email_change_or_a_portal_sign_in_never_stops_an_account_from_being_deleted() {
    let s = TestServices::start().await;
    let app = App::start_with(&s, &[TWO_CONNECTIONS]).await;
    let owner = app.setup().await;
    let project = common::first_project(&app, &owner).await;
    for (email, by_themselves) in [("ada@example.com", true), ("bob@example.com", false)] {
        let (cookie, id) = common::join(
            &app,
            &owner,
            json!({ "email": email, "role": "member" }),
            "Ada",
        )
        .await;
        app.post(
            "/me/email",
            json!({ "email": format!("new-{email}") }),
            Some(&cookie),
        )
        .await
        .expect_status(StatusCode::OK);
        sqlx::query(
            "WITH c AS (INSERT INTO agent_clients (id, name, redirect_uris, created_at) \
                        VALUES (gen_random_uuid(), 'Client', '{http://127.0.0.1/}', now()) RETURNING id) \
             INSERT INTO portal_grants (id, user_id, org_id, project_id, client_id, redirect_uri, created_at) \
             SELECT gen_random_uuid(), $1, $2, $3, c.id, 'http://127.0.0.1/', now() FROM c",
        )
        .bind(common::uuid(&id))
        .bind(common::uuid(&owner.org_id))
        .bind(common::uuid(&project))
        .execute(&app.state.pg)
        .await
        .unwrap();
        let instance = format!("/instance/users/{id}");
        let (path, by) = if by_themselves {
            ("/me", &cookie)
        } else {
            (instance.as_str(), &owner.cookie)
        };
        delete(&app, path, by).await;
        assert_eq!(
            app.get("/auth/session", &cookie).await.status,
            StatusCode::UNAUTHORIZED
        );
    }
    s.cleanup().await;
}

/// What goes with an account. Its row stays without a name, so nothing cascades from it: each of
/// these goes with the membership or is deleted.
const GOES: [&str; 15] = [
    "announcement_seen.user_id",
    "limits.user_id",
    "notification_digest.user_id",
    "notification_mutes.user_id",
    "notification_settings.user_id",
    "notifications_sent.user_id",
    "org_group_members.user_id",
    "org_memberships.user_id",
    "portal_grants.user_id",
    "project_memberships.user_id",
    "scim_users.user_id",
    "sign_in_tokens.user_id",
    "sso_identities.user_id",
    "user_recovery_codes.user_id",
    "user_totp.user_id",
];

/// What stays on purpose: records that have ended, and who made something that is still there.
const STAYS: [&str; 19] = [
    "agents.user_id",
    "api_keys.user_id",
    "dataset_items.created_by",
    "datasets.created_by",
    "invites.accepted_by",
    "invites.invited_by",
    "key_provisions.issued_by",
    "key_provisions.user_id",
    "org_roles.created_by",
    "prompt_labels.updated_by",
    "prompts.created_by",
    "service_accounts.created_by",
    "sessions.user_id",
    "shared_links.created_by",
    "shared_links.member_id",
    "shared_links.revoked_by",
    "sources.created_by",
    "sources.user_id",
    "update_jobs.started_by",
];

async fn rows_of(app: &App, column: &str, user: uuid::Uuid) -> i64 {
    let (table, name) = column.split_once('.').unwrap();
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT count(*) FROM {table} WHERE {name} = $1"
    )))
    .bind(user)
    .fetch_one(&app.state.pg)
    .await
    .unwrap()
}

#[tokio::test]
async fn a_deleted_account_leaves_nothing_of_the_person_behind() {
    let s = TestServices::start().await;
    let app = App::start_with(&s, &[TWO_CONNECTIONS]).await;
    let owner = app.setup().await;
    let references: Vec<String> = sqlx::query_scalar(
        "SELECT c.conrelid::regclass::text || '.' || a.attname FROM pg_constraint c \
         JOIN pg_attribute a ON a.attrelid = c.conrelid AND a.attnum = ANY (c.conkey) \
         WHERE c.contype = 'f' AND c.confrelid = 'users'::regclass ORDER BY 1",
    )
    .fetch_all(&app.state.pg)
    .await
    .unwrap();
    let mut decided: Vec<&str> = GOES.into_iter().chain(STAYS).collect();
    decided.sort_unstable();
    assert_eq!(
        references, decided,
        "decide what deleting an account does with a new reference to it"
    );

    let project = common::first_project(&app, &owner).await;
    let (cookie, ada) = common::join_first_project(
        &app,
        &owner,
        json!({ "email": "ada@example.com", "role": "developer" }),
        "Ada",
    )
    .await;
    app.post(
        &format!("/orgs/{}/projects/{project}/limits", owner.org_id),
        json!({ "level": "member", "user": ada, "kind": "spend_budget", "period": "month", "amount": "5" }),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::CREATED);
    let id = common::uuid(&ada);
    let sql = "INSERT INTO user_totp (user_id, secret_ciphertext, secret_nonce, wrapped_key, key_id) VALUES (ADA, '', '', '', 'k1'); \
         INSERT INTO user_recovery_codes (id, user_id, code_hash) VALUES (gen_random_uuid(), ADA, 'x'); \
         INSERT INTO sign_in_tokens (id, kind, token_hash, user_id, data, expires_at) VALUES (gen_random_uuid(), 'magic_link', 'x', ADA, '{}', now() + interval '1 hour'); \
         INSERT INTO sso_identities (org_id, user_id) VALUES (ORG, ADA); \
         INSERT INTO scim_users (org_id, user_id, external_id, active, created_at, updated_at) VALUES (ORG, ADA, 'ext-ada', true, now(), now()); \
         INSERT INTO org_groups (id, org_id, display_name, source, created_at, updated_at) VALUES (ORG, ORG, 'Pushed', 'scim', now(), now()); \
         INSERT INTO org_group_members (org_id, group_id, user_id, added_at) VALUES (ORG, ORG, ADA, now()); \
         INSERT INTO notification_settings (user_id, kind, delivery) VALUES (ADA, 'key_expiry', 'daily'); \
         INSERT INTO notification_mutes (user_id, org_id) VALUES (ADA, ORG); \
         INSERT INTO notification_digest (id, user_id, kind, org_id, payload) VALUES (gen_random_uuid(), ADA, 'key_expiry', ORG, '{}'); \
         INSERT INTO notifications_sent (user_id, kind, subject, sent_on) VALUES (ADA, 'key_expiry', 'key', current_date); \
         INSERT INTO announcements (id, ends_at, withdrawn) VALUES (ORG, now() + interval '1 day', true); \
         INSERT INTO announcement_seen (user_id, announcement_id) VALUES (ADA, ORG); \
         INSERT INTO agent_clients (id, name, redirect_uris, created_at) VALUES (ORG, 'Client', '{http://127.0.0.1/}', now()); \
         INSERT INTO portal_grants (id, user_id, org_id, project_id, client_id, redirect_uri, created_at) VALUES (gen_random_uuid(), ADA, ORG, PROJECT, ORG, 'http://127.0.0.1/', now()); \
         INSERT INTO key_provisions (id, org_id, project_id, user_id, issued_by, name, request, created_at, expires_at) \
         VALUES (gen_random_uuid(), ORG, PROJECT, ADA, OWNER, 'for Ada', '{}', now(), now() + interval '7 days'), \
                (gen_random_uuid(), ORG, PROJECT, OWNER, ADA, 'from Ada', '{}', now(), now() + interval '7 days');"
        .replace("ADA", &format!("'{id}'::uuid"))
        .replace("ORG", &format!("'{}'::uuid", common::uuid(&owner.org_id)))
        .replace("PROJECT", &format!("'{}'::uuid", common::uuid(&project)))
        .replace("OWNER", &format!("'{}'::uuid", common::uuid(&owner.user_id)));
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
        .execute(&app.state.pg)
        .await
        .unwrap();
    for column in GOES {
        assert!(rows_of(&app, column, id).await > 0, "{column} has no row");
    }

    delete(&app, "/me", &cookie).await;
    for column in GOES {
        assert_eq!(rows_of(&app, column, id).await, 0, "{column}");
    }
    let waiting: i64 =
        sqlx::query_scalar("SELECT count(*) FROM key_provisions WHERE revoked_at IS NULL")
            .fetch_one(&app.state.pg)
            .await
            .unwrap();
    assert_eq!(waiting, 0, "nobody can claim these keys any more");
    let live: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM sessions WHERE user_id = $1 AND revoked_at IS NULL) \
              + (SELECT count(*) FROM agents WHERE user_id = $1 AND revoked_at IS NULL) \
              + (SELECT count(*) FROM api_keys WHERE user_id = $1 AND archived_at IS NULL)",
    )
    .bind(id)
    .fetch_one(&app.state.pg)
    .await
    .unwrap();
    assert_eq!(live, 0, "what stays has ended");
    s.cleanup().await;
}
