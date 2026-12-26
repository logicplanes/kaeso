use axum::http::{Method, StatusCode};
use kaeso_testkit::services::TestServices;
use serde_json::json;

use crate::common::App;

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

    for (path, email) in [
        ("/auth/magic-link", "owner@example.com"),
        ("/auth/password-reset", "owner@example.com"),
        // The same for an address without an account, so the answer names none.
        ("/auth/magic-link", "nobody@example.com"),
        ("/auth/password-reset", "nobody@example.com"),
    ] {
        let refused = app.post(path, json!({ "email": email }), None).await;
        assert_eq!(
            (refused.status, refused.body["error"]["message"].as_str()),
            (
                StatusCode::FORBIDDEN,
                Some("This install sends no email; ask its operator for a sign-in link.")
            ),
            "{path} {email}"
        );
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
