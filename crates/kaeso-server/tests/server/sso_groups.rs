#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use common::{App, Owner};
use kaeso_core::clock::Clock;
use kaeso_core::id::OrgId;
use kaeso_store::pg::oidc;
use kaeso_testkit::oidc::MockIdp;
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};

pub(crate) async fn connect(app: &App, owner: &Owner, idp: &MockIdp) {
    let org: OrgId = owner.org_id.parse().unwrap();
    let sealed = kaeso_crypto::seal(
        &app.state.keyring,
        b"client-secret",
        &kaeso_server::platform::auth::oidc::secret_aad(org),
    )
    .unwrap();
    let mut conn = app.state.pg.acquire().await.unwrap();
    oidc::upsert(
        &mut conn,
        &oidc::Connection {
            org_id: org.uuid(),
            protocol: oidc::OIDC.to_owned(),
            issuer: idp.issuer().to_owned(),
            client_id: "kaeso".into(),
            secret_ciphertext: sealed.ciphertext,
            secret_nonce: sealed.nonce,
            wrapped_key: sealed.wrapped_key,
            key_id: sealed.key_id,
            domains: vec!["acme.example".into()],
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
    assert!(
        oidc::mark_verified(&mut *conn, org.uuid(), "acme.example", app.clock.now())
            .await
            .unwrap()
    );
    sqlx::query("UPDATE organizations SET sso_default_preset = 'member'")
        .execute(&app.state.pg)
        .await
        .unwrap();
}

/// Signs `email` in through the provider; the session's cookie and the user's id.
pub(crate) async fn sign_in(app: &App, idp: &MockIdp, email: &str) -> (String, String) {
    let r = app
        .post("/auth/oidc/start", json!({ "email": email }), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let url = r.body["authorization_url"].as_str().unwrap().to_owned();
    let binding = r.set_cookie("__Host-kaeso_oidc").unwrap();
    let auth = idp.authorize(&url, email, "Someone");
    let r = app
        .raw(
            Request::get(format!(
                "/platform/v1/auth/oidc/callback?code={}&state={}",
                auth.code, auth.state
            ))
            .header(header::COOKIE, format!("__Host-kaeso_oidc={binding}"))
            .body(Body::empty())
            .unwrap(),
        )
        .await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{:?}", r.headers);
    let cookie = r.cookie().unwrap();
    let who = app.get("/auth/session", &cookie).await;
    (cookie, who.body["user"]["id"].as_str().unwrap().to_owned())
}

pub(crate) async fn rules(app: &App, owner: &Owner, body: Value) -> common::Resp {
    app.call(
        Method::PUT,
        &format!("/orgs/{}/security/sso/groups", owner.org_id),
        Some(body),
        Some(&owner.cookie),
    )
    .await
}

async fn role(app: &App, owner: &Owner, user: &str) -> String {
    let r = app
        .get(
            &format!("/orgs/{}/members/{user}", owner.org_id),
            &owner.cookie,
        )
        .await;
    r.body["grant"]["role"]["id"].as_str().unwrap().to_owned()
}

async fn in_project(app: &App, owner: &Owner, project: &str, user: &str) -> Option<String> {
    let r = app
        .get(
            &format!("/orgs/{}/projects/{project}/members/{user}", owner.org_id),
            &owner.cookie,
        )
        .await;
    (r.status == StatusCode::OK).then(|| r.body["grant"]["role"]["id"].as_str().unwrap().to_owned())
}

pub(crate) struct Setup {
    pub(crate) s: TestServices,
    pub(crate) app: App,
    pub(crate) owner: Owner,
    pub(crate) idp: MockIdp,
    pub(crate) mapped: String,
    pub(crate) by_hand: String,
}

pub(crate) async fn setup(mode: &str) -> Setup {
    setup_with(mode, false).await
}

/// With `entra`, the mock provider counts as a Microsoft Entra ID cloud with its mock Graph.
async fn setup_with(mode: &str, entra: bool) -> Setup {
    let s = TestServices::start().await;
    let idp = MockIdp::start("kaeso", "client-secret").await;
    let accounts = entra.then(|| kaeso_server::services::provider_accounts::Endpoints {
        entra: vec![kaeso_server::auth::entra::Cloud {
            login: idp.issuer().to_owned(),
            graph: idp.graph(),
        }],
        ..Default::default()
    });
    let app = App::start_full(&s, &[], None, None, accounts).await;
    let owner = app.setup().await;
    connect(&app, &owner, &idp).await;
    let mapped = common::create_project(&app, &owner.org_id, &owner.cookie, "Checkout").await;
    let by_hand = common::create_project(&app, &owner.org_id, &owner.cookie, "Support").await;
    let r = rules(
        &app,
        &owner,
        json!({
            "claim": "groups",
            "scopes": ["groups"],
            "mode": mode,
            "rules": [
                { "group": "kaeso-admins", "role": "admin", "projects": [{ "project": mapped, "role": "developer" }] },
                { "group": "everyone", "role": "developer" }
            ]
        }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["rules"][0]["role"], "admin");
    assert_eq!(r.body["rules"][0]["projects"][0]["project"], mapped);
    Setup {
        s,
        app,
        owner,
        idp,
        mapped,
        by_hand,
    }
}

#[tokio::test]
async fn a_group_gives_its_role_and_project_and_keep_in_sync_takes_back_only_what_it_gave() {
    let t = setup("sync").await;
    let (app, owner, idp) = (&t.app, &t.owner, &t.idp);
    idp.set_groups("ada@acme.example", Some(&["kaeso-admins", "everyone"]));
    let (_, ada) = sign_in(app, idp, "ada@acme.example").await;
    assert_eq!(
        role(app, owner, &ada).await,
        "admin",
        "the first match sets the role"
    );
    assert_eq!(
        in_project(app, owner, &t.mapped, &ada).await.as_deref(),
        Some("developer")
    );

    // An admin adds her to another project by hand.
    let r = app
        .post(
            &format!("/orgs/{}/projects/{}/members", owner.org_id, t.by_hand),
            json!({ "user_id": ada, "role": "viewer" }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let groups = app
        .get(
            &format!("/orgs/{}/security/sso/groups", owner.org_id),
            &owner.cookie,
        )
        .await;
    assert_eq!(
        groups.body["your_last_groups"],
        Value::Null,
        "the owner never signed in through it"
    );

    idp.set_groups("ada@acme.example", Some(&["everyone"]));
    sign_in(app, idp, "ada@acme.example").await;
    assert_eq!(
        role(app, owner, &ada).await,
        "developer",
        "the next rule's role"
    );
    assert_eq!(
        in_project(app, owner, &t.mapped, &ada).await,
        None,
        "what the rule gave is gone"
    );
    assert_eq!(
        in_project(app, owner, &t.by_hand, &ada).await.as_deref(),
        Some("viewer"),
        "a hand-given membership stays"
    );

    idp.set_groups("ada@acme.example", Some(&[]));
    sign_in(app, idp, "ada@acme.example").await;
    assert_eq!(
        role(app, owner, &ada).await,
        "member",
        "no match: the default role"
    );

    let audit = app
        .get(&format!("/orgs/{}/audit-log", owner.org_id), &owner.cookie)
        .await;
    let actions: Vec<&str> = audit.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["action"].as_str())
        .collect();
    assert!(actions.contains(&"project.member_remove"), "{actions:?}");
    assert!(
        actions.contains(&"security.sso_groups_update"),
        "{actions:?}"
    );
    t.s.cleanup().await;
}

#[tokio::test]
async fn add_only_keeps_what_a_rule_gave_and_a_missing_claim_changes_nothing() {
    let t = setup("add").await;
    let (app, owner, idp) = (&t.app, &t.owner, &t.idp);
    idp.set_groups("bob@acme.example", Some(&["kaeso-admins"]));
    let (_, bob) = sign_in(app, idp, "bob@acme.example").await;
    assert_eq!(role(app, owner, &bob).await, "admin");
    idp.set_groups("bob@acme.example", Some(&[]));
    sign_in(app, idp, "bob@acme.example").await;
    assert_eq!(
        role(app, owner, &bob).await,
        "admin",
        "add only takes nothing away"
    );
    assert!(in_project(app, owner, &t.mapped, &bob).await.is_some());

    let t2 = rules(
        app,
        owner,
        json!({ "mode": "sync", "rules": [{ "group": "everyone", "role": "developer" }] }),
    )
    .await;
    assert_eq!(t2.status, StatusCode::OK, "{:?}", t2.body);
    idp.set_groups("bob@acme.example", None);
    sign_in(app, idp, "bob@acme.example").await;
    assert_eq!(
        role(app, owner, &bob).await,
        "admin",
        "a token without the claim changes nothing"
    );
    assert!(in_project(app, owner, &t.mapped, &bob).await.is_some());
    let r = app
        .get(
            &format!("/orgs/{}/security/sso/groups", owner.org_id),
            &owner.cookie,
        )
        .await;
    assert!(r.body["claim_missing_at"].is_string(), "{:?}", r.body);
    t.s.cleanup().await;
}

async fn last_groups(app: &App, owner: &Owner, cookie: &str) -> Value {
    app.get(
        &format!("/orgs/{}/security/sso/groups", owner.org_id),
        cookie,
    )
    .await
    .body
}

#[tokio::test]
async fn too_many_entra_groups_for_the_token_are_read_from_graph_and_a_refused_read_changes_nothing()
 {
    let t = setup_with("sync", true).await;
    let (app, owner, idp) = (&t.app, &t.owner, &t.idp);
    idp.set_groups_overage("dee@acme.example", &["g-1", "kaeso-admins", "g-3"]);
    let (cookie, dee) = sign_in(app, idp, "dee@acme.example").await;
    assert_eq!(role(app, owner, &dee).await, "admin");
    assert_eq!(
        in_project(app, owner, &t.mapped, &dee).await.as_deref(),
        Some("developer")
    );
    let read = last_groups(app, owner, &cookie).await;
    assert_eq!(
        read["your_last_groups"],
        json!(["g-1", "a-directory-role", "kaeso-admins", "g-3"]),
        "every page, groups and directory roles, as the token would list them"
    );
    assert_eq!(read["claim_missing_at"], Value::Null);

    idp.set_graph_refuses(true);
    sign_in(app, idp, "dee@acme.example").await;
    assert_eq!(
        role(app, owner, &dee).await,
        "admin",
        "a refused read keeps the role"
    );
    assert!(in_project(app, owner, &t.mapped, &dee).await.is_some());
    assert!(
        last_groups(app, owner, &owner.cookie).await["claim_missing_at"].is_string(),
        "and shows as a sign-in without the claim"
    );
    t.s.cleanup().await;
}

#[tokio::test]
async fn an_overage_from_a_provider_other_than_entra_changes_nothing() {
    let t = setup("sync").await;
    let (app, owner, idp) = (&t.app, &t.owner, &t.idp);
    idp.set_groups("eve@acme.example", Some(&["kaeso-admins"]));
    let (_, eve) = sign_in(app, idp, "eve@acme.example").await;
    assert_eq!(role(app, owner, &eve).await, "admin");
    idp.set_groups_overage("eve@acme.example", &["everyone"]);
    sign_in(app, idp, "eve@acme.example").await;
    assert_eq!(role(app, owner, &eve).await, "admin");
    assert!(in_project(app, owner, &t.mapped, &eve).await.is_some());
    assert!(last_groups(app, owner, &owner.cookie).await["claim_missing_at"].is_string());
    t.s.cleanup().await;
}

#[tokio::test]
async fn rules_can_match_app_roles_in_the_roles_claim() {
    let t = setup("sync").await;
    let (app, owner, idp) = (&t.app, &t.owner, &t.idp);
    let r = rules(
        app,
        owner,
        json!({ "claim": "roles", "mode": "sync", "rules": [{ "group": "Kaeso.Admin", "role": "admin" }] }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    idp.set_groups("fay@acme.example", Some(&["kaeso-admins"]));
    idp.set_claim("fay@acme.example", "roles", Some(&["Kaeso.Admin"]));
    let (_, fay) = sign_in(app, idp, "fay@acme.example").await;
    assert_eq!(role(app, owner, &fay).await, "admin");
    idp.set_claim("fay@acme.example", "roles", Some(&[]));
    sign_in(app, idp, "fay@acme.example").await;
    assert_eq!(
        role(app, owner, &fay).await,
        "member",
        "the role assignment is gone"
    );
    t.s.cleanup().await;
}

#[tokio::test]
async fn owners_are_untouched_and_rules_never_make_owners() {
    let t = setup("sync").await;
    let (app, owner, idp) = (&t.app, &t.owner, &t.idp);
    idp.set_groups("cy@acme.example", Some(&["everyone"]));
    let (_, cy) = sign_in(app, idp, "cy@acme.example").await;
    assert_eq!(role(app, owner, &cy).await, "developer");
    sqlx::query("UPDATE org_memberships SET preset = 'owner', from_sso_group = false WHERE user_id = (SELECT id FROM users WHERE email = 'cy@acme.example')")
        .execute(&app.state.pg)
        .await
        .unwrap();
    idp.set_groups("cy@acme.example", Some(&["kaeso-admins"]));
    let (cookie, _) = sign_in(app, idp, "cy@acme.example").await;
    assert_eq!(role(app, owner, &cy).await, "owner");
    let r = app
        .get(
            &format!("/orgs/{}/security/sso/groups", owner.org_id),
            &cookie,
        )
        .await;
    assert_eq!(r.body["your_last_groups"], json!(["kaeso-admins"]));

    for (body, param) in [
        (
            json!({ "rules": [{ "group": "x", "role": "owner" }] }),
            "rules",
        ),
        (
            json!({ "rules": [{ "group": "x" }, { "group": "x" }] }),
            "rules",
        ),
        (json!({ "mode": "sometimes" }), "mode"),
        (json!({ "claim": "has space" }), "claim"),
        (
            json!({ "rules": [{ "group": "x", "projects": [{ "project": "proj_00000000000000000000000000", "role": "viewer" }] }] }),
            "rules",
        ),
    ] {
        let r = rules(app, owner, body.clone()).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{body}: {:?}", r.body);
        assert_eq!(r.body["error"]["param"], param, "{body}");
    }
    t.s.cleanup().await;
}

#[tokio::test]
async fn choosing_who_fills_the_groups_needs_what_the_groups_give() {
    let t = setup("add").await;
    let (app, owner) = (&t.app, &t.owner);
    let org = &owner.org_id;
    let role = app
        .post(
            &format!("/orgs/{org}/roles"),
            json!({ "scope": "org", "name": "Sign-in", "rights": ["org.view", "security.sso.manage"] }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let member = |email: &'static str, role: String| async move {
        let (cookie, user_id) =
            common::join(app, owner, json!({ "email": email, "role": role }), email).await;
        Owner {
            org_id: org.clone(),
            cookie,
            user_id,
        }
    };
    let keeper = member(
        "keeper@example.com",
        role.body["id"].as_str().unwrap().to_owned(),
    )
    .await;
    let admin = member("admin@example.com", "admin".to_owned()).await;
    let other = MockIdp::start("kaeso", "client-secret").await;
    let provider = |who: &Owner, idp: &MockIdp| {
        let body = json!({
            "issuer": idp.issuer(),
            "client_id": "kaeso",
            "client_secret": "client-secret",
            "domains": ["acme.example"],
            "name": "Acme ID",
        });
        let cookie = who.cookie.clone();
        async move {
            let path = format!("/orgs/{org}/security/sso");
            app.call(Method::PUT, &path, Some(body), Some(&cookie))
                .await
        }
    };
    let token = |who: &Owner| {
        let cookie = who.cookie.clone();
        async move {
            let path = format!("/orgs/{org}/scim/token");
            app.post(&path, json!({}), Some(&cookie)).await
        }
    };
    let refused = |r: common::Resp, role: &str| {
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
        assert_eq!(
            r.body["error"]["message"],
            format!(
                "Groups give the role `{role}`, which has rights you don't hold; ask an owner."
            )
        );
    };

    provider(&keeper, &t.idp)
        .await
        .expect_status(StatusCode::OK);
    refused(provider(&keeper, &other).await, "Admin");
    refused(token(&keeper).await, "Admin");
    let claim = json!({ "claim": "roles", "rules": [] });
    refused(rules(app, &keeper, claim).await, "Admin");

    rules(app, owner, json!({ "rules": [] }))
        .await
        .expect_status(StatusCode::OK);
    let named = app
        .post(
            &format!("/orgs/{org}/groups"),
            json!({ "name": "Builders", "external_id": "builders" }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    app.call(
        Method::PUT,
        &format!(
            "/orgs/{org}/groups/{}/grants",
            named.body["id"].as_str().unwrap()
        ),
        Some(json!({ "projects": [{ "project": t.mapped, "role": "developer" }] })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    refused(provider(&keeper, &other).await, "Developer");
    refused(token(&keeper).await, "Developer");

    token(&admin).await.expect_status(StatusCode::CREATED);
    provider(&admin, &other).await.expect_status(StatusCode::OK);
    t.s.cleanup().await;
}

#[tokio::test]
async fn rules_need_a_connection() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let r = rules(&app, &owner, json!({ "rules": [] })).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(
        r.body["error"]["message"],
        "Connect an identity provider first; group rules apply to its sign-ins."
    );
    let r = app
        .get(
            &format!("/orgs/{}/security/sso/groups", owner.org_id),
            &owner.cookie,
        )
        .await;
    assert_eq!(r.body["claim"], "groups");
    assert_eq!(r.body["mode"], "add");
    s.cleanup().await;
}

#[tokio::test]
async fn a_deleted_custom_role_in_a_rule_gives_nothing_and_sign_ins_go_on() {
    let t = setup("sync").await;
    let (app, owner, idp) = (&t.app, &t.owner, &t.idp);
    let custom = app
        .post(
            &format!("/orgs/{}/roles", owner.org_id),
            json!({ "scope": "project", "name": "Reader", "rights": ["project.view"] }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let r = rules(
        app,
        owner,
        json!({ "mode": "sync", "rules": [
            { "group": "readers", "role": "developer", "projects": [
                { "project": t.mapped, "role": custom },
                { "project": t.by_hand, "role": "viewer" }
            ] },
            { "group": "everyone", "projects": [{ "project": t.mapped, "role": "developer" }] }
        ] }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);

    idp.set_groups("gus@acme.example", Some(&["everyone"]));
    let (_, gus) = sign_in(app, idp, "gus@acme.example").await;
    assert_eq!(
        in_project(app, owner, &t.mapped, &gus).await.as_deref(),
        Some("developer")
    );

    let r = app
        .call(
            Method::DELETE,
            &format!("/orgs/{}/roles/{custom}", owner.org_id),
            None,
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{:?}", r.body);

    idp.set_groups("gus@acme.example", Some(&["readers", "everyone"]));
    let (_, gus) = sign_in(app, idp, "gus@acme.example").await;
    assert_eq!(role(app, owner, &gus).await, "developer");
    assert_eq!(
        in_project(app, owner, &t.by_hand, &gus).await.as_deref(),
        Some("viewer")
    );
    assert_eq!(
        in_project(app, owner, &t.mapped, &gus).await,
        None,
        "the first rule for the project still decides, and its role is gone"
    );
}
