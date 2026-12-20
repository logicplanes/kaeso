#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;
use crate::scim::{Scim, token};
use crate::sso_groups::{setup, sign_in};

use axum::http::{Method, StatusCode};
use common::{App, Owner};
use serde_json::{Value, json};

async fn groups(app: &App, owner: &Owner) -> Vec<Value> {
    let r = app
        .get(&format!("/orgs/{}/groups", owner.org_id), &owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    r.body["data"].as_array().unwrap().clone()
}

fn named<'a>(list: &'a [Value], name: &str) -> Option<&'a Value> {
    list.iter().find(|g| g["name"] == name)
}

async fn group(app: &App, owner: &Owner, id: &str) -> common::Resp {
    app.get(
        &format!("/orgs/{}/groups/{id}", owner.org_id),
        &owner.cookie,
    )
    .await
}

fn people(detail: &Value) -> Vec<String> {
    detail["people"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["user"].as_str().unwrap().to_owned())
        .collect()
}

async fn audit_actions(app: &App, owner: &Owner) -> Vec<String> {
    let r = app
        .get(&format!("/orgs/{}/audit-log", owner.org_id), &owner.cookie)
        .await;
    r.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["action"].as_str().map(str::to_owned))
        .collect()
}

#[tokio::test]
async fn a_sign_in_sets_the_groups_its_claim_names_and_a_missing_claim_changes_nothing() {
    let t = setup("add").await;
    let (app, owner, idp) = (&t.app, &t.owner, &t.idp);
    idp.set_groups(
        "ada@acme.example",
        Some(&["6f1c2a8e-entra-object-id", " Platform-Team ", "平台团队"]),
    );
    let (_, ada) = sign_in(app, idp, "ada@acme.example").await;
    let list = groups(app, owner).await;
    assert_eq!(list.len(), 3, "{list:?}");
    for name in ["6f1c2a8e-entra-object-id", "Platform-Team", "平台团队"] {
        let g = named(&list, name).unwrap();
        assert_eq!(g["source"], "sso");
        assert_eq!(
            g["external_id"], name,
            "the claim's value is the group's id"
        );
        assert_eq!(g["members"], 1);
        assert!(g["synced_at"].is_string());
    }
    let platform = named(&list, "Platform-Team").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let detail = group(app, owner, &platform).await.body;
    assert_eq!(people(&detail), std::slice::from_ref(&ada));
    assert_eq!(detail["people"][0]["member"], true);

    idp.set_groups("ada@acme.example", Some(&["平台团队"]));
    sign_in(app, idp, "ada@acme.example").await;
    let list = groups(app, owner).await;
    assert_eq!(list.len(), 3, "a group stays when its last member leaves");
    assert_eq!(named(&list, "Platform-Team").unwrap()["members"], 0);
    assert_eq!(named(&list, "平台团队").unwrap()["members"], 1);

    idp.set_groups("ada@acme.example", None);
    sign_in(app, idp, "ada@acme.example").await;
    assert_eq!(
        named(&groups(app, owner).await, "平台团队").unwrap()["members"],
        1,
        "a token without the claim changes nothing"
    );

    let mine = app
        .get(
            &format!("/orgs/{}/groups?member={ada}", owner.org_id),
            &owner.cookie,
        )
        .await
        .body;
    assert_eq!(mine["data"].as_array().unwrap().len(), 1);
    assert_eq!(mine["data"][0]["name"], "平台团队");
    let actions = audit_actions(app, owner).await;
    assert!(
        actions.contains(&"group.member_add".to_owned()),
        "{actions:?}"
    );
    assert!(
        actions.contains(&"group.member_remove".to_owned()),
        "{actions:?}"
    );
    t.s.cleanup().await;
}

#[tokio::test]
async fn scim_takes_over_the_group_a_sign_in_named_by_its_id_or_its_name() {
    let t = setup("add").await;
    let (app, owner, idp) = (&t.app, &t.owner, &t.idp);
    idp.set_groups("ada@acme.example", Some(&["6f1c2a8e", "Engineering"]));
    let (_, ada) = sign_in(app, idp, "ada@acme.example").await;
    let before = groups(app, owner).await;
    let by_id = named(&before, "6f1c2a8e").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let by_name = named(&before, "Engineering").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let scim = Scim {
        app,
        token: token(app, owner).await,
        org: owner.org_id.clone(),
    };

    // Entra ID sends the group's object id as `externalId`, the value its tokens carry.
    let r = scim
        .call(
            Method::POST,
            "/Groups",
            Some(json!({
                "schemas": ["urn:ietf:params:scim:schemas:core:2.0:Group"],
                "displayName": "Platform-Team",
                "externalId": "6f1c2a8e",
                "members": [{ "value": ada }]
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let list = groups(app, owner).await;
    let platform = named(&list, "Platform-Team").unwrap();
    assert_eq!(platform["id"], by_id, "the same group, not a second one");
    assert_eq!(platform["source"], "scim");
    assert_eq!(platform["external_id"], "6f1c2a8e");
    assert!(named(&list, "6f1c2a8e").is_none());

    // Okta pushes no `externalId` and names groups in its claim: the name matches.
    let r = scim
        .call(
            Method::POST,
            "/Groups",
            Some(json!({ "displayName": "Engineering", "members": [] })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let list = groups(app, owner).await;
    let engineering = named(&list, "Engineering").unwrap();
    assert_eq!(engineering["id"], by_name);
    assert_eq!(engineering["source"], "scim");
    assert_eq!(
        engineering["members"], 0,
        "SCIM sets the members of its groups"
    );
    assert_eq!(list.len(), 2);

    // Sign-ins no longer set the members of a group SCIM manages, nor make it twice.
    sign_in(app, idp, "ada@acme.example").await;
    let list = groups(app, owner).await;
    assert_eq!(list.len(), 2, "{list:?}");
    assert_eq!(named(&list, "Engineering").unwrap()["members"], 0);
    assert_eq!(named(&list, "Platform-Team").unwrap()["members"], 1);

    // The console can't change or delete what SCIM manages.
    let path = format!("/orgs/{}/groups/{by_id}", owner.org_id);
    let r = app
        .call(
            Method::PATCH,
            &path,
            Some(json!({ "name": "Mine" })),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    let r = app
        .call(Method::DELETE, &path, None, Some(&owner.cookie))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);

    // Deleting it in the identity provider deletes it; the next sign-in names it afresh.
    let scim_id = uuid_of(&by_id);
    let r = scim
        .call(Method::DELETE, &format!("/Groups/{scim_id}"), None)
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(
        group(app, owner, &by_id).await.status,
        StatusCode::NOT_FOUND
    );
    sign_in(app, idp, "ada@acme.example").await;
    let list = groups(app, owner).await;
    let again = named(&list, "6f1c2a8e").unwrap();
    assert_eq!(again["source"], "sso");
    assert_ne!(again["id"], by_id);
    let actions = audit_actions(app, owner).await;
    for action in ["group.update", "group.delete", "group.member_add"] {
        assert!(
            actions.contains(&action.to_owned()),
            "{action}: {actions:?}"
        );
    }
    t.s.cleanup().await;
}

/// The id SCIM uses for a group: its UUID, which providers keep from earlier releases.
fn uuid_of(group: &str) -> String {
    group
        .parse::<kaeso_core::id::GroupId>()
        .unwrap()
        .uuid()
        .to_string()
}

#[tokio::test]
async fn scim_leaves_out_people_the_organization_doesnt_know() {
    let t = setup("add").await;
    let (app, owner) = (&t.app, &t.owner);
    let other = app
        .post(
            "/me/orgs",
            json!({ "name": "Elsewhere" }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let elsewhere = Owner {
        org_id: other,
        cookie: owner.cookie.clone(),
        user_id: owner.user_id.clone(),
    };
    let (_, stranger) = common::join(
        app,
        &elsewhere,
        json!({ "email": "stranger@example.com", "role": "member" }),
        "Stranger",
    )
    .await;
    let scim = Scim {
        app,
        token: token(app, owner).await,
        org: owner.org_id.clone(),
    };
    let r = scim
        .call(
            Method::POST,
            "/Groups",
            Some(json!({ "displayName": "Mixed", "members": [{ "value": stranger }, { "value": owner.user_id }] })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert_eq!(r.body["members"], json!([{ "value": owner.user_id }]));
    t.s.cleanup().await;
}

#[tokio::test]
async fn groups_made_in_kaeso_take_members_by_hand_and_lose_them_with_the_membership() {
    let t = setup("add").await;
    let (app, owner, idp) = (&t.app, &t.owner, &t.idp);
    let (_, ada) = sign_in(app, idp, "ada@acme.example").await;
    let base = format!("/orgs/{}/groups", owner.org_id);
    let name = "Plattform- und Infrastrukturteam für die Zahlungsabwicklung 平台与基础设施团队";
    let r = app
        .post(
            &base,
            json!({ "name": format!("  {name} ") }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    assert_eq!(r.body["name"], name);
    assert_eq!(r.body["source"], "manual");
    assert_eq!(r.body["external_id"], Value::Null);
    let manual = r.body["id"].as_str().unwrap().to_owned();
    assert!(manual.starts_with("grp_"));

    let member = |user: &str| format!("{base}/{manual}/members/{user}");
    let r = app
        .call(Method::PUT, &member(&ada), None, Some(&owner.cookie))
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(people(&r.body), std::slice::from_ref(&ada));
    let r = app
        .call(
            Method::PUT,
            &member(&owner.user_id),
            None,
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(r.body["members"], 2);
    let r = app
        .call(
            Method::PUT,
            &member("usr_01k7a3f8m2xq4v9c5r6t8w0yz1"),
            None,
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "only members join a group");

    let r = app
        .call(
            Method::PATCH,
            &format!("{base}/{manual}"),
            Some(json!({ "external_id": "abc" })),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    let r = app
        .call(
            Method::PATCH,
            &format!("{base}/{manual}"),
            Some(json!({ "name": "Platform" })),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(r.body["name"], "Platform");

    // A group for an identity provider id takes its members from sign-ins.
    let r = app
        .post(
            &base,
            json!({ "name": "Data", "external_id": "data-team" }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    assert_eq!(r.body["source"], "sso");
    let data = r.body["id"].as_str().unwrap().to_owned();
    let r = app
        .call(
            Method::PUT,
            &format!("{base}/{data}/members/{ada}"),
            None,
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    let r = app
        .post(
            &base,
            json!({ "name": "Data again", "external_id": "data-team" }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    idp.set_groups("ada@acme.example", Some(&["data-team"]));
    sign_in(app, idp, "ada@acme.example").await;
    let detail = group(app, owner, &data).await.body;
    assert_eq!(people(&detail), std::slice::from_ref(&ada));
    assert_eq!(detail["name"], "Data", "the name chosen in Kaeso stays");

    // Leaving the organization leaves its groups.
    app.call(
        Method::DELETE,
        &format!("/orgs/{}/members/{ada}", owner.org_id),
        None,
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::NO_CONTENT);
    assert_eq!(
        people(&group(app, owner, &manual).await.body),
        std::slice::from_ref(&owner.user_id)
    );
    assert!(people(&group(app, owner, &data).await.body).is_empty());

    app.call(
        Method::DELETE,
        &member(&owner.user_id),
        None,
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    let r = app
        .call(
            Method::DELETE,
            &member(&owner.user_id),
            None,
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    app.call(
        Method::DELETE,
        &format!("{base}/{manual}"),
        None,
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::NO_CONTENT);
    assert_eq!(
        group(app, owner, &manual).await.status,
        StatusCode::NOT_FOUND
    );
    let actions = audit_actions(app, owner).await;
    for action in [
        "group.create",
        "group.update",
        "group.delete",
        "group.member_add",
        "group.member_remove",
    ] {
        assert!(
            actions.contains(&action.to_owned()),
            "{action}: {actions:?}"
        );
    }
    t.s.cleanup().await;
}

#[tokio::test]
async fn a_scim_group_renamed_at_the_provider_is_still_the_group_its_claim_names() {
    let t = setup("add").await;
    let (app, owner, idp) = (&t.app, &t.owner, &t.idp);
    idp.set_groups("ada@acme.example", Some(&["Engineering"]));
    let (_, ada) = sign_in(app, idp, "ada@acme.example").await;
    let actions = audit_actions(app, owner).await;
    assert!(actions.contains(&"group.create".to_owned()), "{actions:?}");
    let scim = Scim {
        app,
        token: token(app, owner).await,
        org: owner.org_id.clone(),
    };
    // Okta pushes the group by name with an `externalId` of its own, then renames it.
    let r = scim
        .call(
            Method::POST,
            "/Groups",
            Some(json!({ "displayName": "Engineering", "externalId": "00g1okta", "members": [{ "value": ada }] })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let id = r.body["id"].as_str().unwrap().to_owned();
    let r = scim
        .call(
            Method::PATCH,
            &format!("/Groups/{id}"),
            Some(json!({ "Operations": [{ "op": "replace", "path": "displayName", "value": "Platform" }] })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    idp.set_groups("ada@acme.example", Some(&["Platform"]));
    sign_in(app, idp, "ada@acme.example").await;
    let list = groups(app, owner).await;
    assert_eq!(list.len(), 1, "no second group for the new name: {list:?}");
    assert_eq!(list[0]["external_id"], "00g1okta");
    assert_eq!(list[0]["source"], "scim");
    t.s.cleanup().await;
}

#[tokio::test]
async fn scim_takes_a_deleted_user_out_of_its_groups_and_ignores_values_it_cant_read() {
    let t = setup("add").await;
    let (app, owner) = (&t.app, &t.owner);
    let scim = Scim {
        app,
        token: token(app, owner).await,
        org: owner.org_id.clone(),
    };
    let mut ids = Vec::new();
    for (email, external) in [("bob@acme.example", "b"), ("cy@acme.example", "c")] {
        let r = scim
            .call(
                Method::POST,
                "/Users",
                Some(json!({ "userName": email, "externalId": external })),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
        ids.push(r.body["id"].as_str().unwrap().to_owned());
    }
    let r = scim
        .call(
            Method::POST,
            "/Groups",
            Some(json!({ "displayName": "Support", "members": [{ "value": ids[0] }, { "value": ids[1] }] })),
        )
        .await;
    let group = r.body["id"].as_str().unwrap().to_owned();
    let r = scim
        .call(
            Method::PATCH,
            &format!("/Groups/{group}"),
            Some(json!({ "Operations": [{ "op": "remove", "path": "members", "value": [{ "value": "not-a-user" }] }] })),
        )
        .await;
    assert_eq!(
        r.body["members"].as_array().unwrap().len(),
        2,
        "{:?}",
        r.body
    );
    let r = scim
        .call(Method::DELETE, &format!("/Users/{}", ids[0]), None)
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = scim
        .call(Method::GET, &format!("/Groups/{group}"), None)
        .await;
    assert_eq!(r.body["members"], json!([{ "value": ids[1] }]));
    t.s.cleanup().await;
}
