#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use axum::http::{Method, StatusCode};
use common::{App, Owner, Resp, clients};
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};

async fn made(app: &App, path: &str, body: Value, cookie: &str) -> String {
    let body = app
        .post(path, body, Some(cookie))
        .await
        .expect_status(StatusCode::CREATED)
        .body;
    ["", "key"]
        .iter()
        .find_map(|k| {
            if k.is_empty() {
                body["id"].as_str()
            } else {
                body[*k]["id"].as_str()
            }
        })
        .unwrap()
        .to_owned()
}

fn ids(r: &Resp) -> Vec<String> {
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let mut ids: Vec<String> = r.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| {
            x["user"]["id"]
                .as_str()
                .or(x["id"].as_str())
                .unwrap()
                .to_owned()
        })
        .collect();
    ids.sort();
    ids
}

fn sorted<const N: usize>(ids: [&String; N]) -> Vec<String> {
    let mut ids: Vec<String> = ids.into_iter().cloned().collect();
    ids.sort();
    ids
}

async fn rights(app: &App, owner: &Owner, project: &str, user: &str, change: Value) {
    let path = format!("/orgs/{}/projects/{project}/members/{user}", owner.org_id);
    app.call(Method::PATCH, &path, Some(change), Some(&owner.cookie))
        .await
        .expect_status(StatusCode::OK);
}

async fn second_org(app: &App, owner: &Owner) -> (String, String) {
    let org = made(
        app,
        "/me/orgs",
        json!({ "name": "Elsewhere" }),
        &owner.cookie,
    )
    .await;
    let project = common::create_project(app, &org, &owner.cookie, "Elsewhere").await;
    (org, project)
}

#[tokio::test]
async fn an_organizations_service_accounts_are_named_only_where_the_caller_may_see_them_now() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let org = owner.org_id.clone();
    let open = common::first_project(&app, &owner).await;
    let closed = common::create_project(&app, &org, &owner.cookie, "Closed").await;
    let (other_org, elsewhere) = second_org(&app, &owner).await;
    let account = async |org: &str, project: &str, name: &str| {
        let path = format!("/orgs/{org}/projects/{project}/service-accounts");
        made(
            &app,
            &path,
            json!({ "name": name, "role": "viewer" }),
            &owner.cookie,
        )
        .await
    };
    let here = account(&org, &open, "here").await;
    let old = account(&org, &open, "old").await;
    let hidden = account(&org, &closed, "hidden").await;
    let foreign = account(&other_org, &elsewhere, "foreign").await;
    app.post(
        &format!("/orgs/{org}/projects/{open}/service-accounts/{old}/archive"),
        json!({}),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    let (grace, grace_id) = common::join(
        &app,
        &owner,
        json!({ "email": "grace@example.com", "role": "member", "project_roles": [
            { "project_id": open, "role": "admin" }, { "project_id": closed, "role": "admin" } ] }),
        "Grace Hopper",
    )
    .await;
    let without = json!({ "role": "viewer", "rights_added": [], "rights_removed": ["service_accounts.view"] });
    rights(&app, &owner, &closed, &grace_id, without.clone()).await;

    let base = format!("/orgs/{org}/service-accounts");
    let all = format!("{base}?ids={here},{old},{hidden},{foreign}");
    let archived = format!("{all}&include_archived=true");

    let r = app.get(&all, &owner.cookie).await;
    assert_eq!(ids(&r), sorted([&here, &hidden]));
    let row = r.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == here.as_str())
        .unwrap();
    assert_eq!(
        (&row["name"], &row["project_id"]),
        (&json!("here"), &json!(open))
    );
    assert_eq!(
        ids(&app.get(&archived, &owner.cookie).await),
        sorted([&here, &old, &hidden])
    );

    assert_eq!(ids(&app.get(&all, &grace).await), sorted([&here]));
    assert_eq!(
        ids(&app.get(&archived, &grace).await),
        sorted([&here, &old])
    );
    rights(&app, &owner, &open, &grace_id, without).await;
    assert_eq!(ids(&app.get(&archived, &grace).await), sorted([]));

    let in_other = format!("/orgs/{other_org}/service-accounts?ids={here},{foreign}");
    assert_eq!(
        ids(&app.get(&in_other, &owner.cookie).await),
        sorted([&foreign])
    );
    assert_eq!(
        app.get(&in_other, &grace).await.status,
        StatusCode::NOT_FOUND
    );

    let key = app
        .post(
            &format!("/orgs/{org}/projects/{open}/keys"),
            json!({ "name": "script", "access": "platform" }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body["secret"]
        .as_str()
        .unwrap()
        .to_owned();
    let r = app.with_key(Method::GET, &all, None, &key).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    let platform = app
        .post(
            &format!("/orgs/{org}/platform-keys"),
            json!({ "name": "automation" }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body["secret"]
        .as_str()
        .unwrap()
        .to_owned();
    let r = app.with_key(Method::GET, &all, None, &platform).await;
    assert_eq!(ids(&r), sorted([&here, &hidden]), "a platform key");
    let agent = clients::agent(&app, &owner.cookie, &org).await;
    let r = app
        .with_key(Method::GET, &all, None, agent.access_token())
        .await;
    assert_eq!(ids(&r), sorted([]), "an agent without the right");
    let allowed = clients::agent_with(
        &app,
        &owner.cookie,
        &org,
        &["project.view", "service_accounts.view"],
    )
    .await;
    let r = app
        .with_key(Method::GET, &all, None, allowed.access_token())
        .await;
    assert_eq!(ids(&r), sorted([&here, &hidden]), "an agent with it");
    let networks = format!("/orgs/{org}/projects/{closed}/allowed-networks");
    app.call(
        Method::PUT,
        &networks,
        Some(json!({ "allowed_networks": ["192.0.2.0/24"] })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    let r = app
        .with_key(Method::GET, &all, None, allowed.access_token())
        .await;
    assert_eq!(
        ids(&r),
        sorted([&here]),
        "an agent outside a project's networks"
    );

    for (query, message) in [
        ("", "`ids` is required."),
        (
            "?ids=",
            "`ids` must be 1 to 100 ids starting with `svc_`, separated by commas.",
        ),
        (
            "?ids=svc_nope",
            "`ids` must be 1 to 100 ids starting with `svc_`, separated by commas.",
        ),
    ] {
        let r = app.get(&format!("{base}{query}"), &owner.cookie).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{query}: {:?}", r.body);
        assert_eq!(r.body["error"]["message"], message, "{query}");
        assert_eq!(r.body["error"]["param"], "ids", "{query}");
    }
    s.cleanup().await;
}

// For each list: what it answers to a person with fewer rights, with and without the ids of
// everything there is, in this project, another one and another organization.
#[tokio::test]
async fn naming_ids_never_widens_a_list() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let org = owner.org_id.clone();
    let project = common::first_project(&app, &owner).await;
    let next = common::create_project(&app, &org, &owner.cookie, "Next door").await;
    let (other_org, elsewhere) = second_org(&app, &owner).await;
    let (grace, grace_id) = common::join(
        &app,
        &owner,
        json!({ "email": "grace@example.com", "role": "member", "project_roles": [{ "project_id": project, "role": "viewer" }] }),
        "Grace Hopper",
    )
    .await;
    let (_, ada_id) = common::join(
        &app,
        &owner,
        json!({ "email": "ada@example.com", "role": "member", "project_roles": [{ "project_id": next, "role": "viewer" }] }),
        "Ada Lovelace",
    )
    .await;
    let mut keys = Vec::new();
    let mut accounts = Vec::new();
    for (org, project) in [(&org, &project), (&org, &next), (&other_org, &elsewhere)] {
        let base = format!("/orgs/{org}/projects/{project}");
        for name in ["first", "second", "archived"] {
            let key = made(
                &app,
                &format!("{base}/keys"),
                json!({ "name": name }),
                &owner.cookie,
            )
            .await;
            let account = made(
                &app,
                &format!("{base}/service-accounts"),
                json!({ "name": name, "role": "viewer" }),
                &owner.cookie,
            )
            .await;
            if name == "archived" {
                for path in [
                    format!("{base}/keys/{key}/archive"),
                    format!("{base}/service-accounts/{account}/archive"),
                ] {
                    app.post(&path, json!({}), Some(&owner.cookie))
                        .await
                        .expect_status(StatusCode::OK);
                }
            }
            keys.push(key);
            accounts.push(account);
        }
    }
    let people = [owner.user_id.clone(), grace_id.clone(), ada_id.clone()];
    let base = format!("/orgs/{org}/projects/{project}");
    let lists = [
        (format!("{base}/keys"), keys.join(","), "keys.all.view"),
        (
            format!("{base}/service-accounts"),
            accounts.join(","),
            "service_accounts.view",
        ),
        (
            format!("{base}/members"),
            people.join(","),
            "project.members.view",
        ),
    ];
    for (path, everything, right) in &lists {
        let added = json!({ "role": "viewer", "rights_added": [right], "rights_removed": [] });
        rights(&app, &owner, &project, &grace_id, added).await;
        for flag in ["", "&include_archived=true"] {
            if !flag.is_empty() && path.ends_with("/members") {
                continue;
            }
            let whole = ids(&app.get(&format!("{path}?limit=100{flag}"), &grace).await);
            let named = ids(&app
                .get(&format!("{path}?ids={everything}{flag}"), &grace)
                .await);
            assert!(!whole.is_empty(), "{path}");
            assert_eq!(whole, named, "{path} {flag}");
        }
        let removed = json!({ "role": "viewer", "rights_added": [], "rights_removed": [right] });
        rights(&app, &owner, &project, &grace_id, removed).await;
        let r = app.get(&format!("{path}?ids={everything}"), &grace).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{path}: {:?}", r.body);
    }

    let members = format!("/orgs/{org}/members");
    let everyone = people.join(",");
    let whole = ids(&app
        .get(&format!("{members}?limit=100"), &owner.cookie)
        .await);
    assert_eq!(
        whole,
        ids(&app
            .get(&format!("{members}?ids={everyone}"), &owner.cookie)
            .await)
    );
    let there = format!("/orgs/{other_org}/members?ids={everyone}");
    assert_eq!(
        ids(&app.get(&there, &owner.cookie).await),
        sorted([&owner.user_id])
    );
    let as_grace = app.get(&format!("{members}?limit=100"), &grace).await;
    let named = app.get(&format!("{members}?ids={everyone}"), &grace).await;
    assert_eq!(ids(&as_grace), ids(&named));
    app.call(
        Method::PATCH,
        &format!("{members}/{grace_id}"),
        Some(json!({ "role": "member", "rights_added": [], "rights_removed": ["members.view"] })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    let refused = app.get(&format!("{members}?ids={everyone}"), &grace).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN, "{:?}", refused.body);

    // The other filters, the cursor and the limit still count.
    let two = format!("{base}/keys?ids={},{}", keys[0], keys[1]);
    let page = app.get(&format!("{two}&limit=1"), &owner.cookie).await;
    assert_eq!(ids(&page), sorted([&keys[0]]));
    assert_eq!(page.body["has_more"], true);
    let next = page.body["next_cursor"].as_str().unwrap();
    assert_eq!(
        ids(&app.get(&format!("{two}&after={next}"), &owner.cookie).await),
        sorted([&keys[1]])
    );
    assert_eq!(
        ids(&app
            .get(&format!("{two}&user={ada_id}"), &owner.cookie)
            .await),
        sorted([])
    );
    let guests = format!("{members}?ids={everyone}&role=owner");
    assert_eq!(
        ids(&app.get(&guests, &owner.cookie).await),
        sorted([&owner.user_id])
    );
    s.cleanup().await;
}

#[tokio::test]
async fn a_list_of_100_ids_is_one_page() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let project = common::first_project(&app, &owner).await;
    let path = format!("/orgs/{}/projects/{project}/service-accounts", owner.org_id);
    let mut named = Vec::new();
    for i in 0..100 {
        named.push(
            made(
                &app,
                &path,
                json!({ "name": format!("job {i}"), "role": "viewer" }),
                &owner.cookie,
            )
            .await,
        );
    }
    let r = app
        .get(&format!("{path}?ids={}", named.join(",")), &owner.cookie)
        .await;
    assert_eq!(ids(&r).len(), 100);
    assert_eq!(r.body["has_more"], false);
    let r = app
        .get(
            &format!(
                "/orgs/{}/service-accounts?ids={}",
                owner.org_id,
                named.join(",")
            ),
            &owner.cookie,
        )
        .await;
    assert_eq!((ids(&r).len(), &r.body["has_more"]), (100, &json!(false)));
    assert_eq!(ids(&app.get(&path, &owner.cookie).await).len(), 20);
    s.cleanup().await;
}

#[tokio::test]
async fn keys_are_found_by_a_part_of_their_name_or_of_what_they_show() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let project = common::first_project(&app, &owner).await;
    let path = format!("/orgs/{}/projects/{project}/keys", owner.org_id);
    let mut keys = Vec::new();
    for name in ["Checkout web", "50%_off", "nightly", "Checkout old"] {
        let made = app
            .post(&path, json!({ "name": name }), Some(&owner.cookie))
            .await
            .expect_status(StatusCode::CREATED);
        keys.push((
            made.body["id"].as_str().unwrap().to_owned(),
            made.body["redacted"].as_str().unwrap().to_owned(),
            made.body["secret"].as_str().unwrap().to_owned(),
        ));
    }
    let old = &keys[3].0;
    app.post(
        &format!("{path}/{old}/archive"),
        json!({}),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    let search = async |query: &str| {
        let query: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
        app.get(&format!("{path}?search={query}"), &owner.cookie)
            .await
    };
    let id = |i: usize| &keys[i].0;
    assert_eq!(ids(&search("CHECKOUT").await), sorted([id(0)]));
    assert_eq!(ids(&search("%_").await), sorted([id(1)]));
    assert_eq!(ids(&search("no such key").await), sorted([]));
    let (start, end) = keys[2].1.split_once('…').unwrap();
    // Every key starts with these, typed in part or whole.
    for start in ["sk-k", "sk-kso", "SK-KSO-"] {
        assert_eq!(
            ids(&search(start).await),
            sorted([id(0), id(1), id(2)]),
            "{start}"
        );
    }
    let elsewhere = common::create_project(&app, &owner.org_id, &owner.cookie, "Next door").await;
    let next_door = format!("/orgs/{}/projects/{elsewhere}/keys", owner.org_id);
    made(
        &app,
        &next_door,
        json!({ "name": "checkout next door" }),
        &owner.cookie,
    )
    .await;
    assert_eq!(ids(&search("checkout").await), sorted([id(0)]));
    for shown in [start, end, keys[2].1.as_str()] {
        assert!(ids(&search(shown).await).contains(id(2)), "{shown}");
    }
    // A longer piece of the secret finds nothing, so a search can't be used to guess one.
    let longer: String = keys[2].2.chars().take(start.chars().count() + 1).collect();
    assert_eq!(ids(&search(&longer).await), sorted([]));

    let both = format!("{path}?search=checkout&include_archived=true");
    assert_eq!(
        ids(&app.get(&both, &owner.cookie).await),
        sorted([id(0), id(3)])
    );
    let named = format!("{both}&ids={},{}", id(0), id(1));
    assert_eq!(ids(&app.get(&named, &owner.cookie).await), sorted([id(0)]));
    for wrong in [String::new(), "x".repeat(101)] {
        let r = search(&wrong).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
        assert_eq!(
            r.body["error"]["message"],
            "`search` must be 1 to 100 characters."
        );
    }
    assert_eq!(
        app.get(&format!("{path}?search=a%00b"), &owner.cookie)
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    s.cleanup().await;
}
