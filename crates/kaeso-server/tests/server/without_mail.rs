#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use axum::http::{Method, StatusCode};
use kaeso_server::services::invites::{OperatorInvite, operator_link};
use kaeso_server::services::users::{OperatorPassword, operator_password_link};
use kaeso_testkit::services::TestServices;
use secrecy::ExposeSecret;
use serde_json::{Value, json};

use crate::common::{self, App};

#[tokio::test]
async fn an_install_that_sends_no_email_offers_and_promises_none() {
    let s = TestServices::start().await;
    let app = App::start_without_mail(&s).await;
    let owner = app.setup().await;

    let page = app.call(Method::GET, "/auth/methods", None, None).await;
    assert_eq!(
        (
            &page.body["sends_email"],
            &page.body["password"],
            &page.body["magic_link"],
            &page.body["sign_up"]
        ),
        (&json!(false), &json!(true), &json!(false), &json!(false)),
        "{:?}",
        page.body
    );
    let again = app.get("/me/sign-in-again", &owner.cookie).await;
    assert_eq!(
        (&again.body["password"], &again.body["magic_link"]),
        (&json!(true), &json!(false)),
        "{:?}",
        again.body
    );
    let mine = app.get("/me/notifications", &owner.cookie).await;
    assert_eq!(mine.body["sends_email"], false);

    for (path, instead) in [
        ("/auth/magic-link", "a sign-in link"),
        ("/auth/password-reset", "a link to set a new password"),
    ] {
        // The same for an address without an account, so the answer names none.
        for email in ["owner@example.com", "nobody@example.com"] {
            let refused = app.post(path, json!({ "email": email }), None).await;
            let message = format!("This install sends no email; ask its operator for {instead}.");
            assert_eq!(
                (refused.status, &refused.body["error"]["message"]),
                (StatusCode::FORBIDDEN, &json!(message)),
                "{path} {email}"
            );
        }
    }
    let changed = app
        .post(
            "/me/email",
            json!({ "email": "new@example.com" }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(changed.status, StatusCode::FORBIDDEN, "{:?}", changed.body);
    let tested = app
        .post(
            "/instance/settings/test-email",
            json!({}),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(tested.status, StatusCode::FORBIDDEN, "{:?}", tested.body);
    s.cleanup().await;
}

#[tokio::test]
async fn an_invitation_says_whether_its_address_was_told() {
    let s = TestServices::start().await;
    let mails = App::start(&s).await;
    let owner = mails.setup().await;
    let invites = format!("/orgs/{}/invites", owner.org_id);
    let quiet = App::start_without_mail(&s).await;
    for (app, sends) in [(&mails, true), (&quiet, false)] {
        let owner = &owner.cookie;
        let created = app
            .post(
                &invites,
                json!({ "email": format!("grace-{sends}@example.com"), "role": "member" }),
                Some(owner),
            )
            .await
            .expect_status(StatusCode::CREATED);
        assert_eq!(created.body["sends_email"], sends, "{:?}", created.body);
        let id = created.body["id"].as_str().unwrap();
        for (method, path) in [
            (Method::GET, format!("{invites}/{id}")),
            (Method::POST, format!("{invites}/{id}/resend")),
        ] {
            let one = app.call(method, &path, None, Some(owner)).await;
            assert_eq!(one.body["sends_email"], sends, "{path}: {:?}", one.body);
        }
        let to_install = app
            .post(
                "/instance/users/invites",
                json!({ "email": format!("lin-{sends}@example.com") }),
                Some(owner),
            )
            .await
            .expect_status(StatusCode::CREATED);
        assert_eq!(to_install.body["sends_email"], sends);
    }
    s.cleanup().await;
}

fn token_of(url: &str, page: &str) -> String {
    let start = format!("{}/{page}#token=", common::ORIGIN);
    url.strip_prefix(&start)
        .unwrap_or_else(|| panic!("{url} doesn't start with {start}"))
        .to_owned()
}

async fn invite_link(app: &App, email: &str, org: Option<&str>) -> String {
    match operator_link(&app.state, email, org).await.unwrap() {
        OperatorInvite::Link { url, .. } => token_of(url.expose_secret(), "invite"),
        _ => panic!("no link to the invitation of {email}"),
    }
}

/// The organization and the role the printed link names, `None` for an invitation to the install.
async fn joins(app: &App, email: &str, org: Option<&str>) -> Option<(String, String)> {
    match operator_link(&app.state, email, org).await.unwrap() {
        OperatorInvite::Link { joins, .. } => joins,
        _ => panic!("no link to the invitation of {email}"),
    }
}

async fn accept(app: &App, token: &str) -> StatusCode {
    app.post(
        "/auth/invites/accept",
        json!({ "token": token, "name": "Grace Hopper", "password": "correct horse battery" }),
        None,
    )
    .await
    .status
}

async fn audited(app: &App, action: &str) -> Vec<(Option<Value>, Option<uuid::Uuid>, String)> {
    sqlx::query_as(
        "SELECT after, org_id, actor_kind FROM audit_events WHERE action = $1 ORDER BY id",
    )
    .bind(action)
    .fetch_all(&app.state.pg)
    .await
    .unwrap()
}

#[tokio::test]
async fn the_server_prints_an_invitation_link_that_replaces_the_one_before_and_works_once() {
    let s = TestServices::start().await;
    let app = App::start_without_mail(&s).await;
    let owner = app.setup().await;
    app.post(
        &format!("/orgs/{}/invites", owner.org_id),
        json!({ "email": "grace@example.com", "role": "member" }),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::CREATED);

    let first = invite_link(&app, " Grace@Example.com ", None).await;
    let second = invite_link(&app, "grace@example.com", Some(&owner.org_id)).await;
    assert_eq!(
        accept(&app, &first).await,
        StatusCode::NOT_FOUND,
        "the link before is void"
    );
    assert_eq!(accept(&app, &second).await, StatusCode::OK);
    assert_eq!(
        accept(&app, &second).await,
        StatusCode::NOT_FOUND,
        "a link works once"
    );
    assert!(matches!(
        operator_link(&app.state, "grace@example.com", None)
            .await
            .unwrap(),
        OperatorInvite::NoInvite
    ));

    let entries = audited(&app, "invite.link").await;
    assert_eq!(entries.len(), 2);
    for (after, org, actor) in entries {
        // Exactly the address: neither the link nor its token may be readable here.
        assert_eq!(after, Some(json!({ "email": "grace@example.com" })));
        assert_eq!(org, Some(common::uuid(&owner.org_id)));
        assert_eq!(actor, "system");
    }
    s.cleanup().await;
}

#[tokio::test]
async fn the_printed_link_names_the_role_it_gives_even_when_an_old_invitation_works_again() {
    let s = TestServices::start().await;
    let app = App::start_without_mail(&s).await;
    let owner = app.setup().await;
    let invites = format!("/orgs/{}/invites", owner.org_id);
    let role = app
        .post(
            &format!("/orgs/{}/roles", owner.org_id),
            json!({ "name": "Bookkeeper", "scope": "org", "rights": ["org.view", "members.view"] }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    for (email, role) in [
        ("grace@example.com", "admin"),
        ("lin@example.com", role.as_str()),
    ] {
        app.post(
            &invites,
            json!({ "email": email, "role": role }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    }
    app.post(
        "/instance/users/invites",
        json!({ "email": "ada@example.org" }),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::CREATED);
    let named = |joins: Option<(String, String)>| joins.map(|(_, role)| role);
    app.clock.advance(time::Duration::days(29));
    assert_eq!(
        named(joins(&app, "grace@example.com", None).await).as_deref(),
        Some("Admin")
    );
    assert_eq!(
        named(joins(&app, "lin@example.com", None).await).as_deref(),
        Some("Bookkeeper")
    );

    let org = common::uuid(&owner.org_id);
    kaeso_store::pg::roles::delete(&app.state.pg, org, common::uuid(&role))
        .await
        .unwrap();
    let token = invite_link(&app, "lin@example.com", None).await;
    assert_eq!(
        named(joins(&app, "lin@example.com", None).await).as_deref(),
        Some("Member"),
        "the role is gone, so joining gives Member"
    );
    assert_eq!(accept(&app, &token).await, StatusCode::NOT_FOUND);
    let token = invite_link(&app, "lin@example.com", None).await;
    assert_eq!(accept(&app, &token).await, StatusCode::OK);
    let given: String = sqlx::query_scalar(
        "SELECT m.preset FROM org_memberships m JOIN users u ON u.id = m.user_id \
         WHERE m.org_id = $1 AND u.email = 'lin@example.com'",
    )
    .bind(org)
    .fetch_one(&app.state.pg)
    .await
    .unwrap();
    assert_eq!(given, "member");

    assert_eq!(joins(&app, "ada@example.org", None).await, None);
    s.cleanup().await;
}

#[tokio::test]
async fn the_server_asks_which_invitation_when_an_address_has_several() {
    let s = TestServices::start().await;
    // On an install with email too: one that never arrives is the same problem.
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let to_org = json!({ "email": "lin@example.com", "role": "member" });
    let to_install = json!({ "email": "lin@example.com" });
    for (path, body) in [
        (format!("/orgs/{}/invites", owner.org_id), to_org),
        ("/instance/users/invites".to_owned(), to_install),
    ] {
        app.post(&path, body, Some(&owner.cookie))
            .await
            .expect_status(StatusCode::CREATED);
    }
    let OperatorInvite::Several(choices) = operator_link(&app.state, "lin@example.com", None)
        .await
        .unwrap()
    else {
        panic!("one of two invitations was taken without asking");
    };
    let named: Vec<Option<String>> = choices
        .into_iter()
        .map(|c| c.map(|(id, _)| id.to_string()))
        .collect();
    assert_eq!(named.len(), 2);
    assert!(named.contains(&None) && named.contains(&Some(owner.org_id.clone())));

    let token = invite_link(&app, "lin@example.com", Some("none")).await;
    let offered = app
        .post("/auth/invites/lookup", json!({ "token": token }), None)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(offered.body["org"], Value::Null, "{:?}", offered.body);
    assert_eq!(audited(&app, "instance.invite_link").await.len(), 1);
    assert!(audited(&app, "invite.link").await.is_empty());
    assert!(matches!(
        operator_link(&app.state, "lin@example.com", Some("Northwind"))
            .await
            .unwrap(),
        OperatorInvite::NotAnOrg
    ));
    assert!(matches!(
        operator_link(&app.state, "nobody@example.com", None)
            .await
            .unwrap(),
        OperatorInvite::NoInvite
    ));

    app.clock.advance(time::Duration::days(29));
    let again = invite_link(&app, "lin@example.com", Some(&owner.org_id)).await;
    app.clock.advance(time::Duration::days(20));
    assert_eq!(
        accept(&app, &again).await,
        StatusCode::OK,
        "a new link to an expired invitation lasts as long as a new invitation"
    );
    s.cleanup().await;
}

#[tokio::test]
async fn the_server_prints_a_password_link_that_replaces_the_one_before_and_works_once() {
    let s = TestServices::start().await;
    let app = App::start_without_mail(&s).await;
    let owner = app.setup().await;
    let link = || async {
        match operator_password_link(&app.state, "Owner@Example.com")
            .await
            .unwrap()
        {
            OperatorPassword::Link(url) => token_of(url.expose_secret(), "auth/password-reset"),
            _ => panic!("no password link"),
        }
    };
    let set = |token: String, password: &'static str| {
        let app = &app;
        async move {
            app.post(
                "/auth/password-reset/verify",
                json!({ "token": token, "password": password }),
                None,
            )
            .await
            .status
        }
    };
    let first = link().await;
    let second = link().await;
    assert_eq!(
        set(first, "a new password, the first").await,
        StatusCode::UNAUTHORIZED,
        "the link before is void"
    );
    assert_eq!(
        set(second.clone(), "a new password, the second").await,
        StatusCode::OK
    );
    assert_eq!(
        set(second, "a new password, the third").await,
        StatusCode::UNAUTHORIZED,
        "a link works once"
    );
    app.post(
        "/auth/password",
        json!({ "email": "owner@example.com", "password": "a new password, the second" }),
        None,
    )
    .await
    .expect_status(StatusCode::OK);
    let old = app.get("/me", &owner.cookie).await;
    assert_eq!(old.status, StatusCode::UNAUTHORIZED, "old sessions end");

    let entries = audited(&app, "user.password_link").await;
    assert_eq!(entries.len(), 2);
    for (after, _, actor) in entries {
        assert_eq!((after, actor.as_str()), (None, "system"));
    }
    assert!(matches!(
        operator_password_link(&app.state, "nobody@example.com")
            .await
            .unwrap(),
        OperatorPassword::UnknownEmail
    ));

    let late = link().await;
    app.clock.advance(time::Duration::minutes(16));
    assert_eq!(
        set(late, "a new password, too late").await,
        StatusCode::UNAUTHORIZED,
        "it lasts as long as an emailed one"
    );
    s.cleanup().await;
}

#[tokio::test]
async fn no_password_link_is_printed_where_a_password_signs_nobody_in() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    common::manage_domain(&app, &owner.org_id, "example.com").await;
    sqlx::query("UPDATE organizations SET require_sso = true WHERE id = $1")
        .bind(common::uuid(&owner.org_id))
        .execute(&app.state.pg)
        .await
        .unwrap();
    assert!(matches!(
        operator_password_link(&app.state, "owner@example.com")
            .await
            .unwrap(),
        OperatorPassword::SsoOnly(_)
    ));
    s.cleanup().await;
}
