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

async fn grants(app: &App, owner: &Owner, group: &str, body: Value) -> common::Resp {
    app.call(
        Method::PUT,
        &format!("/orgs/{}/groups/{group}/grants", owner.org_id),
        Some(body),
        Some(&owner.cookie),
    )
    .await
}

/// The status of a model list with `key`: what an app with the key sees.
async fn models(app: &App, key: &str) -> StatusCode {
    app.raw(
        axum::http::Request::get("/v1/models")
            .header(axum::http::header::AUTHORIZATION, format!("Bearer {key}"))
            .body(axum::body::Body::empty())
            .unwrap(),
    )
    .await
    .status
}

async fn new_key(app: &App, owner: &Owner, project: &str, cookie: &str) -> String {
    let r = app
        .post(
            &format!("/orgs/{}/projects/{project}/keys", owner.org_id),
            json!({ "name": "laptop" }),
            Some(cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    r.body["secret"].as_str().unwrap().to_owned()
}

async fn project_member(app: &App, owner: &Owner, project: &str, user: &str) -> Option<Value> {
    let r = app
        .get(
            &format!("/orgs/{}/projects/{project}/members/{user}", owner.org_id),
            &owner.cookie,
        )
        .await;
    (r.status == StatusCode::OK).then_some(r.body)
}

#[tokio::test]
async fn a_scim_group_gives_its_project_until_its_member_leaves_it_or_it_goes() {
    let t = setup("add").await;
    let (app, owner, idp) = (&t.app, &t.owner, &t.idp);
    let scim = Scim {
        app,
        token: token(app, owner).await,
        org: owner.org_id.clone(),
    };
    let (ada_cookie, ada) = sign_in(app, idp, "ada@acme.example").await;
    let r = scim
        .call(
            Method::POST,
            "/Groups",
            Some(json!({ "displayName": "Platform-Team", "members": [{ "value": ada }] })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let scim_id = r.body["id"].as_str().unwrap().to_owned();
    let group = named(&groups(app, owner).await, "Platform-Team").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(project_member(app, owner, &t.mapped, &ada).await.is_none());

    let r = grants(
        app,
        owner,
        &group,
        json!({ "projects": [{ "project": t.mapped, "role": "developer" }] }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["grants"]["projects"][0]["role"], "developer");
    let m = project_member(app, owner, &t.mapped, &ada).await.unwrap();
    assert_eq!(m["own_role"], false);
    assert_eq!(m["grant"]["role"]["kind"], "groups");
    assert!(
        m["grant"]["group_rights"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r == "keys.own.create"),
        "{m:?}"
    );
    let rights = app
        .get(
            &format!("/orgs/{}/members/{ada}/rights", owner.org_id),
            &owner.cookie,
        )
        .await
        .body;
    let project = rights["projects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["project"]["id"] == t.mapped)
        .unwrap();
    let source = &project["rights"].as_array().unwrap()[0]["sources"][0];
    assert_eq!(source["kind"], "group");
    assert_eq!(source["group"]["name"], "Platform-Team");
    assert_eq!(source["role"]["id"], "developer");

    // Ada makes a key with what the group gives; the provider removes her from the group.
    let key = new_key(app, owner, &t.mapped, &ada_cookie).await;
    assert_eq!(models(app, &key).await, StatusCode::OK);
    let r = scim
        .call(
            Method::PATCH,
            &format!("/Groups/{scim_id}"),
            Some(json!({ "Operations": [{ "op": "remove", "path": format!("members[value eq \"{ada}\"]") }] })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert!(project_member(app, owner, &t.mapped, &ada).await.is_none());
    assert_eq!(
        models(app, &key).await,
        StatusCode::UNAUTHORIZED,
        "her key in the project is archived"
    );

    // Back in the group, then the group is deleted at the provider.
    scim.call(
        Method::PATCH,
        &format!("/Groups/{scim_id}"),
        Some(json!({ "Operations": [{ "op": "add", "path": "members", "value": [{ "value": ada }] }] })),
    )
    .await;
    let key = new_key(app, owner, &t.mapped, &ada_cookie).await;
    assert_eq!(models(app, &key).await, StatusCode::OK);
    let r = scim
        .call(Method::DELETE, &format!("/Groups/{scim_id}"), None)
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert!(project_member(app, owner, &t.mapped, &ada).await.is_none());
    assert_eq!(models(app, &key).await, StatusCode::UNAUTHORIZED);
    let actions = audit_actions(app, owner).await;
    assert!(
        actions.contains(&"project.member_remove".to_owned()),
        "{actions:?}"
    );
    t.s.cleanup().await;
}

#[tokio::test]
async fn a_group_role_adds_to_a_members_own_and_leaving_keeps_their_own() {
    let t = setup("add").await;
    let (app, owner, idp) = (&t.app, &t.owner, &t.idp);
    let (ada_cookie, ada) = sign_in(app, idp, "ada@acme.example").await;
    let base = format!("/orgs/{}/groups", owner.org_id);
    let group = app
        .post(
            &base,
            json!({ "name": "Release managers" }),
            Some(&owner.cookie),
        )
        .await
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    grants(
        app,
        owner,
        &group,
        json!({ "role": "billing", "projects": [{ "project": t.mapped, "role": "admin" }] }),
    )
    .await
    .expect_status(StatusCode::OK);
    app.post(
        &format!("/orgs/{}/projects/{}/members", owner.org_id, t.mapped),
        json!({ "user_id": ada, "role": "viewer" }),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::CREATED);
    app.call(
        Method::PUT,
        &format!("{base}/{group}/members/{ada}"),
        None,
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    let m = project_member(app, owner, &t.mapped, &ada).await.unwrap();
    assert_eq!(m["own_role"], true);
    assert_eq!(
        m["grant"]["role"]["id"], "viewer",
        "her own role stays hers"
    );
    let rights: Vec<&str> = m["grant"]["rights"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r.as_str().unwrap())
        .collect();
    assert!(
        rights.contains(&"project.members.rights.update"),
        "the group's admin rights add up: {rights:?}"
    );
    let session = app.get("/auth/session", &ada_cookie).await.body;
    let held: Vec<&str> = session["memberships"][0]["rights"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r.as_str().unwrap())
        .collect();
    assert!(
        held.contains(&"billing.manage"),
        "the group's org role adds up: {held:?}"
    );

    // Removing her own role keeps what the group gives; leaving the group keeps her own.
    let key = new_key(app, owner, &t.mapped, &ada_cookie).await;
    app.call(
        Method::DELETE,
        &format!("/orgs/{}/projects/{}/members/{ada}", owner.org_id, t.mapped),
        None,
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::NO_CONTENT);
    let m = project_member(app, owner, &t.mapped, &ada).await.unwrap();
    assert_eq!(m["own_role"], false);
    assert_eq!(
        models(app, &key).await,
        StatusCode::OK,
        "a group still gives her the project"
    );
    let r = app
        .call(
            Method::DELETE,
            &format!("/orgs/{}/projects/{}/members/{ada}", owner.org_id, t.mapped),
            None,
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    app.post(
        &format!("/orgs/{}/projects/{}/members", owner.org_id, t.mapped),
        json!({ "user_id": ada, "role": "developer" }),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::CREATED);
    app.call(
        Method::DELETE,
        &format!("{base}/{group}/members/{ada}"),
        None,
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    let m = project_member(app, owner, &t.mapped, &ada).await.unwrap();
    assert_eq!(m["grant"]["role"]["id"], "developer");
    assert_eq!(m["grant"]["group_rights"], json!([]));
    assert_eq!(
        models(app, &key).await,
        StatusCode::OK,
        "her own role still gives the project"
    );
    let session = app.get("/auth/session", &ada_cookie).await.body;
    let held: Vec<&str> = session["memberships"][0]["rights"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r.as_str().unwrap())
        .collect();
    assert!(!held.contains(&"billing.manage"), "{held:?}");
    t.s.cleanup().await;
}

#[tokio::test]
async fn a_sign_in_brings_what_its_groups_give_and_the_next_one_takes_it_back() {
    let t = setup("add").await;
    let (app, owner, idp) = (&t.app, &t.owner, &t.idp);
    let r = app
        .post(
            &format!("/orgs/{}/groups", owner.org_id),
            json!({ "name": "Data", "external_id": "data-team" }),
            Some(&owner.cookie),
        )
        .await;
    let group = r.body["id"].as_str().unwrap().to_owned();
    grants(
        app,
        owner,
        &group,
        json!({ "projects": [{ "project": t.by_hand, "role": "viewer" }] }),
    )
    .await
    .expect_status(StatusCode::OK);
    idp.set_groups("ada@acme.example", Some(&["data-team"]));
    let (_, ada) = sign_in(app, idp, "ada@acme.example").await;
    assert_eq!(
        project_member(app, owner, &t.by_hand, &ada).await.unwrap()["grant"]["role"]["kind"],
        "groups"
    );
    idp.set_groups("ada@acme.example", Some(&[]));
    sign_in(app, idp, "ada@acme.example").await;
    assert!(project_member(app, owner, &t.by_hand, &ada).await.is_none());
    t.s.cleanup().await;
}

#[tokio::test]
async fn groups_give_only_what_the_admin_could_give_and_only_the_organizations_projects() {
    let t = setup("add").await;
    let (app, owner, idp) = (&t.app, &t.owner, &t.idp);
    let (_, ada) = sign_in(app, idp, "ada@acme.example").await;
    let (grace_cookie, grace) = common::join(
        app,
        owner,
        json!({ "email": "grace@example.com", "role": "member" }),
        "Grace",
    )
    .await;
    // Grace may change member roles, but holds only a member's rights.
    app.call(
        Method::PATCH,
        &format!("/orgs/{}/members/{grace}", owner.org_id),
        Some(
            json!({ "role": "member", "rights_added": ["members.view", "members.rights.update"] }),
        ),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    let base = format!("/orgs/{}/groups", owner.org_id);
    let admins = app
        .post(&base, json!({ "name": "Admins" }), Some(&owner.cookie))
        .await
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    grants(app, owner, &admins, json!({ "role": "admin" }))
        .await
        .expect_status(StatusCode::OK);
    let mine = Owner {
        org_id: owner.org_id.clone(),
        cookie: grace_cookie.clone(),
        user_id: grace.clone(),
    };
    let r = app
        .call(
            Method::PUT,
            &format!("{base}/{admins}/members/{grace}"),
            None,
            Some(&grace_cookie),
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::FORBIDDEN,
        "no joining a group above her own rights: {:?}",
        r.body
    );
    let r = app
        .call(
            Method::PUT,
            &format!("{base}/{admins}/members/{ada}"),
            None,
            Some(&grace_cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    let r = app
        .call(
            Method::PATCH,
            &format!("{base}/{admins}"),
            Some(json!({ "name": "Grace's admins" })),
            Some(&grace_cookie),
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::FORBIDDEN,
        "no changing a group above her own rights: {:?}",
        r.body
    );
    let hers = app
        .post(&base, json!({ "name": "Mine" }), Some(&grace_cookie))
        .await
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let r = grants(app, &mine, &hers, json!({ "role": "admin" })).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    let r = grants(app, owner, &hers, json!({ "role": "owner" })).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);

    let other = app
        .post(
            "/me/orgs",
            json!({ "name": "Elsewhere" }),
            Some(&owner.cookie),
        )
        .await
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let theirs = common::create_project(app, &other, &owner.cookie, "Theirs").await;
    let r = grants(
        app,
        owner,
        &hers,
        json!({ "projects": [{ "project": theirs, "role": "viewer" }] }),
    )
    .await;
    assert_eq!(
        r.status,
        StatusCode::BAD_REQUEST,
        "another organization's project: {:?}",
        r.body
    );
    t.s.cleanup().await;
}

#[tokio::test]
async fn a_group_gives_a_role_only_as_it_stands_once_a_change_to_it_is_saved() {
    let t = setup("add").await;
    let (app, owner) = (&t.app, &t.owner);
    let org = &owner.org_id;
    let made = |path: &'static str, body: Value| async move {
        app.post(&format!("/orgs/{org}/{path}"), body, Some(&owner.cookie))
            .await
            .expect_status(StatusCode::CREATED)
            .body["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let reader = json!({ "scope": "org", "name": "Reader", "rights": ["org.view"] });
    let reader = made("roles", reader).await;
    let manager = json!({ "scope": "org", "name": "Roles", "rights": ["org.view", "members.view", "members.rights.update"] });
    let manager = made("roles", manager).await;
    let group = made("groups", json!({ "name": "Readers" })).await;
    let (cookie, user_id) = common::join(
        app,
        owner,
        json!({ "email": "grace@example.com", "role": manager }),
        "Grace",
    )
    .await;
    let grace = Owner {
        org_id: org.clone(),
        cookie,
        user_id,
    };

    let mut held = app.state.pg.begin().await.unwrap();
    kaeso_store::pg::groups::lock_org(&mut *held, common::uuid(org))
        .await
        .unwrap();
    sqlx::query("UPDATE org_roles SET rights = '{org.view,audit_log.view}' WHERE id = $1")
        .bind(common::uuid(&reader))
        .execute(&mut *held)
        .await
        .unwrap();
    let r = crate::roles::after_the_lock(
        app,
        held,
        grants(app, &grace, &group, json!({ "role": reader })),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    assert_eq!(
        r.body["error"]["message"],
        "You can't grant `audit_log.view`: you don't hold it yourself."
    );
    t.s.cleanup().await;
}

#[tokio::test]
async fn a_custom_role_a_group_gives_changes_for_its_members_and_cant_be_deleted() {
    let t = setup("add").await;
    let (app, owner, idp) = (&t.app, &t.owner, &t.idp);
    let (_, ada) = sign_in(app, idp, "ada@acme.example").await;
    let role = app
        .post(
            &format!("/orgs/{}/roles", owner.org_id),
            json!({ "name": "Log reader", "scope": "project", "rights": ["project.view"] }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let base = format!("/orgs/{}/groups", owner.org_id);
    let group = app
        .post(&base, json!({ "name": "Readers" }), Some(&owner.cookie))
        .await
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    app.call(
        Method::PUT,
        &format!("{base}/{group}/members/{ada}"),
        None,
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    grants(
        app,
        owner,
        &group,
        json!({ "projects": [{ "project": t.mapped, "role": role }] }),
    )
    .await
    .expect_status(StatusCode::OK);
    let rights = |m: Value| -> Vec<String> {
        m["grant"]["rights"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.as_str().unwrap().to_owned())
            .collect()
    };
    assert!(
        !rights(project_member(app, owner, &t.mapped, &ada).await.unwrap())
            .contains(&"logs.metadata.view".to_owned())
    );
    app.call(
        Method::PATCH,
        &format!("/orgs/{}/roles/{role}", owner.org_id),
        Some(json!({ "rights": ["project.view", "logs.metadata.view"] })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    assert!(
        rights(project_member(app, owner, &t.mapped, &ada).await.unwrap())
            .contains(&"logs.metadata.view".to_owned())
    );
    let r = app
        .call(
            Method::DELETE,
            &format!("/orgs/{}/roles/{role}", owner.org_id),
            None,
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    t.s.cleanup().await;
}

#[tokio::test]
async fn deactivating_or_removing_a_member_ends_what_groups_gave_and_archived_projects_stay_aside()
{
    let t = setup("add").await;
    let (app, owner, idp) = (&t.app, &t.owner, &t.idp);
    let scim = Scim {
        app,
        token: token(app, owner).await,
        org: owner.org_id.clone(),
    };
    let (ada_cookie, ada) = sign_in(app, idp, "ada@acme.example").await;
    let (_, bob) = sign_in(app, idp, "bob@acme.example").await;
    let base = format!("/orgs/{}/groups", owner.org_id);
    let checkout = app
        .post(&base, json!({ "name": "Checkout" }), Some(&owner.cookie))
        .await
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let archived = common::create_project(app, &owner.org_id, &owner.cookie, "Old").await;
    grants(
        app,
        owner,
        &checkout,
        json!({ "projects": [{ "project": t.mapped, "role": "developer" }, { "project": archived, "role": "viewer" }] }),
    )
    .await
    .expect_status(StatusCode::OK);
    for user in [&ada, &bob] {
        app.call(
            Method::PUT,
            &format!("{base}/{checkout}/members/{user}"),
            None,
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    }
    assert!(project_member(app, owner, &t.mapped, &bob).await.is_some());

    // An archived project leaves the group's grants as shown, and saving them keeps it aside.
    app.post(
        &format!("/orgs/{}/projects/{archived}/archive", owner.org_id),
        json!({}),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    let r = group(app, owner, &checkout).await;
    assert_eq!(
        r.body["grants"]["projects"].as_array().unwrap().len(),
        1,
        "{:?}",
        r.body
    );
    let r = grants(
        app,
        owner,
        &checkout,
        json!({ "projects": [{ "project": t.mapped, "role": "admin" }] }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["grants"]["projects"][0]["role"], "admin");
    assert!(
        project_member(app, owner, &archived, &ada).await.is_some(),
        "kept in the archived project"
    );

    // The identity provider deactivates Ada: what the group gave her ends, her key with it.
    let key = new_key(app, owner, &t.mapped, &ada_cookie).await;
    assert_eq!(models(app, &key).await, StatusCode::OK);
    let r = scim
        .call(
            Method::PATCH,
            &format!("/Users/{ada}"),
            Some(json!({
                "schemas": ["urn:ietf:params:scim:api:messages:2.0:PatchOp"],
                "Operations": [{ "op": "replace", "value": { "active": false } }]
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert!(project_member(app, owner, &t.mapped, &ada).await.is_none());
    assert_eq!(models(app, &key).await, StatusCode::UNAUTHORIZED);

    // Bob is removed from the organization: no project membership of his stays behind.
    app.call(
        Method::DELETE,
        &format!("/orgs/{}/members/{bob}", owner.org_id),
        None,
        Some(&owner.cookie),
    )
    .await;
    assert!(project_member(app, owner, &t.mapped, &bob).await.is_none());
    let r = group(app, owner, &checkout).await;
    assert!(!people(&r.body).contains(&bob), "{:?}", r.body);
    t.s.cleanup().await;
}

async fn catalogue_add(app: &App, owner: &Owner, project: &str, model: &str) -> String {
    let r = app
        .post(
            &format!("/orgs/{}/projects/{project}/models", owner.org_id),
            json!({ "provider": "openai", "model_id": model }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    r.body["id"].as_str().unwrap().to_owned()
}

/// The catalogue models `user` may use in `project`, as every request resolves them.
async fn usable(app: &App, project: &str, user: &str, entries: &[&str]) -> Vec<String> {
    let project = project.parse::<kaeso_core::id::ProjectId>().unwrap().uuid();
    let user = user.parse::<kaeso_core::id::UserId>().unwrap().uuid();
    let models = kaeso_server::services::catalogue::project_models(&app.state, project)
        .await
        .unwrap();
    let access = models.access(None, Some(user), None);
    entries
        .iter()
        .filter(|e| {
            access.allows(
                e.parse::<kaeso_core::id::CatalogueModelId>()
                    .unwrap()
                    .uuid(),
            )
        })
        .map(|e| (*e).to_owned())
        .collect()
}

#[tokio::test]
async fn groups_lists_of_models_narrow_only_members_they_alone_give_and_add_up() {
    let t = setup("add").await;
    let (app, owner, idp) = (&t.app, &t.owner, &t.idp);
    let (ada_cookie, ada) = sign_in(app, idp, "ada@acme.example").await;
    let (_, bob) = sign_in(app, idp, "bob@acme.example").await;
    let a = catalogue_add(app, owner, &t.mapped, "gpt-4o").await;
    let b = catalogue_add(app, owner, &t.mapped, "gpt-4o-mini").await;
    let c = catalogue_add(app, owner, &t.mapped, "gpt-4.1").await;
    let all = [a.as_str(), b.as_str(), c.as_str()];
    let base = format!("/orgs/{}/groups", owner.org_id);
    let mut made = Vec::new();
    for name in ["Contractors", "Reviewers"] {
        made.push(
            app.post(&base, json!({ "name": name }), Some(&owner.cookie))
                .await
                .body["id"]
                .as_str()
                .unwrap()
                .to_owned(),
        );
    }
    let (contractors, reviewers) = (made[0].clone(), made[1].clone());
    for (group, user) in [
        (&contractors, &ada),
        (&reviewers, &ada),
        (&contractors, &bob),
    ] {
        app.call(
            Method::PUT,
            &format!("{base}/{group}/members/{user}"),
            None,
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    }

    // A model outside the project's catalogue, or a list too long, is refused.
    let other = common::create_project(app, &owner.org_id, &owner.cookie, "Other").await;
    let foreign = catalogue_add(app, owner, &other, "gpt-4o").await;
    let r = grants(
        app,
        owner,
        &contractors,
        json!({ "projects": [{ "project": t.mapped, "role": "developer", "models": [a, foreign] }] }),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "projects");
    let many: Vec<String> = (0..1001).map(|_| a.clone()).collect();
    let r = grants(
        app,
        owner,
        &contractors,
        json!({ "projects": [{ "project": t.mapped, "role": "developer", "models": many }] }),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);

    let r = grants(
        app,
        owner,
        &contractors,
        json!({ "projects": [{ "project": t.mapped, "role": "developer", "models": [a, a] }] }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["grants"]["projects"][0]["models"], json!([a]));
    assert_eq!(
        usable(app, &t.mapped, &ada, &all).await,
        std::slice::from_ref(&a)
    );
    assert_eq!(
        usable(app, &t.mapped, &bob, &all).await,
        std::slice::from_ref(&a)
    );
    // Her keys reach no further than her groups' list.
    let r = app
        .post(
            &format!("/orgs/{}/projects/{}/keys", owner.org_id, t.mapped),
            json!({ "name": "wide", "models": [b] }),
            Some(&ada_cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "models");
    let m = app
        .get(
            &format!(
                "/orgs/{}/projects/{}/members/{ada}/models",
                owner.org_id, t.mapped
            ),
            &owner.cookie,
        )
        .await
        .body;
    assert_eq!(m["all"], true);
    assert_eq!(m["effective"], json!([a]), "{m:?}");

    // A second group's list adds to the first; a group listing none gives every model.
    grants(
        app,
        owner,
        &reviewers,
        json!({ "projects": [{ "project": t.mapped, "role": "viewer", "models": [b] }] }),
    )
    .await
    .expect_status(StatusCode::OK);
    let mut ada_models = usable(app, &t.mapped, &ada, &all).await;
    ada_models.sort();
    let mut both = vec![a.clone(), b.clone()];
    both.sort();
    assert_eq!(ada_models, both);
    assert_eq!(
        usable(app, &t.mapped, &bob, &all).await,
        std::slice::from_ref(&a)
    );
    grants(
        app,
        owner,
        &reviewers,
        json!({ "projects": [{ "project": t.mapped, "role": "viewer" }] }),
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(usable(app, &t.mapped, &ada, &all).await.len(), 3);

    // Her own model list narrows what the groups let her use.
    let own = format!(
        "/orgs/{}/projects/{}/members/{ada}/models",
        owner.org_id, t.mapped
    );
    app.call(
        Method::PATCH,
        &own,
        Some(json!({ "models": [a, c] })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    grants(
        app,
        owner,
        &reviewers,
        json!({ "projects": [{ "project": t.mapped, "role": "viewer", "models": [b, c] }] }),
    )
    .await
    .expect_status(StatusCode::OK);
    let mut ada_models = usable(app, &t.mapped, &ada, &all).await;
    ada_models.sort();
    let mut own_and_groups = vec![a.clone(), c.clone()];
    own_and_groups.sort();
    assert_eq!(ada_models, own_and_groups);

    // Leaving a group takes its list away at once.
    app.call(
        Method::DELETE,
        &format!("{base}/{reviewers}/members/{ada}"),
        None,
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(
        usable(app, &t.mapped, &ada, &all).await,
        std::slice::from_ref(&a)
    );

    // A role of his own reaches every model; the group's list doesn't narrow it.
    app.post(
        &format!("/orgs/{}/projects/{}/members", owner.org_id, t.mapped),
        json!({ "user_id": bob, "role": "viewer" }),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::CREATED);
    assert_eq!(usable(app, &t.mapped, &bob, &all).await.len(), 3);

    // A model removed from the catalogue leaves the group's list.
    app.call(
        Method::DELETE,
        &format!("/orgs/{}/projects/{}/models/{a}", owner.org_id, t.mapped),
        None,
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::NO_CONTENT);
    let r = group(app, owner, &contractors).await;
    assert_eq!(
        r.body["grants"]["projects"][0]["models"],
        json!([]),
        "{:?}",
        r.body
    );
    assert!(usable(app, &t.mapped, &ada, &all).await.is_empty());
    t.s.cleanup().await;
}
