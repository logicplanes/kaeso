#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use crate::common;

use axum::http::{Method, StatusCode};
use common::{App, Owner};
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};

use crate::jobs::Captured;
use crate::scim::Scim;
use crate::sso_groups::{setup, sign_in};

/// A project in which a key has two limits, beside limits of others that must stay.
struct Case<'a> {
    app: &'a App,
    owner: &'a Owner,
    project: String,
    key: String,
    own: [String; 2],
    others: Vec<String>,
}

fn invite(email: &str) -> Value {
    json!({ "email": email, "role": "developer" })
}

async fn set(app: &App, owner: &Owner, project: &str, body: Value) -> String {
    let path = format!("/orgs/{}/projects/{project}/limits", owner.org_id);
    app.post(&path, body, Some(&owner.cookie))
        .await
        .expect_status(StatusCode::CREATED)
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn new_key(app: &App, org: &str, project: &str, cookie: &str) -> String {
    let path = format!("/orgs/{org}/projects/{project}/keys");
    app.post(&path, json!({ "name": "batch" }), Some(cookie))
        .await
        .expect_status(StatusCode::CREATED)
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

impl<'a> Case<'a> {
    async fn of(app: &'a App, owner: &'a Owner, project: &str, key: &str) -> Case<'a> {
        let own = [
            set(app, owner, project, json!({ "level": "key", "key": key, "kind": "token_budget", "period": "day", "amount": 80 })).await,
            set(app, owner, project, json!({ "level": "key", "key": key, "kind": "spend_budget", "period": "month", "amount": "20", "hard": false, "providers": ["openai"] })).await,
        ];
        let beside = new_key(app, &owner.org_id, project, &owner.cookie).await;
        let others = vec![
            set(app, owner, project, json!({ "level": "project", "kind": "token_budget", "period": "day", "amount": 900 })).await,
            set(app, owner, project, json!({ "level": "key", "key": beside, "kind": "token_budget", "period": "day", "amount": 80 })).await,
        ];
        let case = Case {
            app,
            owner,
            project: project.to_owned(),
            key: key.to_owned(),
            own,
            others,
        };
        assert_eq!(case.kept(&case.own).await, 2);
        case
    }

    async fn kept(&self, ids: &[String]) -> i64 {
        let ids: Vec<uuid::Uuid> = ids.iter().map(|id| common::uuid(id)).collect();
        sqlx::query_scalar("SELECT count(*) FROM limits WHERE id = ANY($1)")
            .bind(ids)
            .fetch_one(&self.app.state.pg)
            .await
            .unwrap()
    }

    async fn went(&self) -> Vec<Value> {
        let r = self
            .app
            .get(
                &format!("/orgs/{}/audit-log?limit=100", self.owner.org_id),
                &self.owner.cookie,
            )
            .await
            .expect_status(StatusCode::OK);
        r.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["action"] == "limit.delete")
            .cloned()
            .collect()
    }

    /// The key's limits are gone, each is in the audit log with what it was, and no other
    /// limit went. `by` is the kind and the id of who archived the key.
    async fn only_the_keys_limits_went(&self, by: (&str, Option<&str>)) {
        assert_eq!(self.kept(&self.own).await, 0, "the key's own limits go");
        assert_eq!(self.kept(&self.others).await, self.others.len() as i64);
        let went = self.went().await;
        assert_eq!(went.len(), 2, "{went:#?}");
        for (id, what, hard, providers) in [
            (
                &self.own[0],
                "daily token budget of 80 tokens",
                true,
                json!([]),
            ),
            (
                &self.own[1],
                "monthly spend budget of 20 USD",
                false,
                json!(["openai"]),
            ),
        ] {
            let e = went.iter().find(|e| e["target_id"] == **id).unwrap();
            assert_eq!(e["target_kind"], "limit");
            assert_eq!(e["org_id"], self.owner.org_id);
            assert_eq!(e["project_id"], self.project);
            assert_eq!(e["before"]["subject"], self.key);
            let said = e["before"]["description"].as_str().unwrap();
            assert!(said.contains(what), "{said}");
            assert_eq!(e["before"]["hard"], hard);
            assert_eq!(e["before"]["scope"]["providers"], providers);
            assert_eq!(e["actor"]["kind"], by.0);
            assert_eq!(e["actor"]["id"].as_str(), by.1);
        }
    }

    fn path(&self) -> String {
        format!("/orgs/{}/projects/{}", self.owner.org_id, self.project)
    }

    async fn archive(&self, path: &str, cookie: &str) {
        self.app
            .post(&format!("{path}/archive"), json!({}), Some(cookie))
            .await
            .expect_status(StatusCode::OK);
    }

    async fn delete(&self, path: &str, cookie: &str) {
        self.app
            .call(Method::DELETE, path, None, Some(cookie))
            .await
            .expect_status(StatusCode::NO_CONTENT);
    }
}

async fn me(app: &App, cookie: &str) -> String {
    app.get("/me", cookie).await.body["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[tokio::test]
async fn a_key_archived_by_hand_takes_its_limits_along() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let project = common::first_project(&app, &owner).await;
    let key = new_key(&app, &owner.org_id, &project, &owner.cookie).await;
    let case = Case::of(&app, &owner, &project, &key).await;
    let listed = format!("{}/limits?key={key}", case.path());
    assert_eq!(
        app.get(&listed, &owner.cookie).await.body["data"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    case.archive(&format!("{}/keys/{key}", case.path()), &owner.cookie)
        .await;
    let id = me(&app, &owner.cookie).await;
    case.only_the_keys_limits_went(("user", Some(&id))).await;
    assert_eq!(
        app.get(&listed, &owner.cookie).await.body["data"],
        json!([])
    );
    s.cleanup().await;
}

#[tokio::test]
async fn a_member_who_archives_their_own_key_leaves_no_limit_of_it() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let (ada, id) =
        common::join_first_project(&app, &owner, invite("ada@acme.example"), "Ada").await;
    let project = common::first_project(&app, &owner).await;
    let key = new_key(&app, &owner.org_id, &project, &ada).await;
    let case = Case::of(&app, &owner, &project, &key).await;
    case.archive(&format!("/me/keys/{key}"), &ada).await;
    case.only_the_keys_limits_went(("user", Some(&id))).await;
    s.cleanup().await;
}

#[tokio::test]
async fn a_projects_keys_take_their_limits_along_and_its_own_stay() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let project = common::first_project(&app, &owner).await;
    let key = new_key(&app, &owner.org_id, &project, &owner.cookie).await;
    let mut case = Case::of(&app, &owner, &project, &key).await;
    case.archive(&case.path(), &owner.cookie).await;
    let beside = [case.others.pop().unwrap()];
    assert_eq!(case.kept(&beside).await, 0, "every key of it is archived");
    assert_eq!(case.kept(&case.own).await, 0);
    assert_eq!(case.kept(&case.others).await, 1, "the project's own limit");
    assert_eq!(case.went().await.len(), 3);
    s.cleanup().await;
}

#[tokio::test]
async fn a_service_accounts_keys_take_their_limits_along_and_its_own_stay() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let project = common::first_project(&app, &owner).await;
    let base = format!("/orgs/{}/projects/{project}/service-accounts", owner.org_id);
    let account = app
        .post(
            &base,
            json!({ "name": "worker", "preset": "developer" }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let account_path = format!("{base}/{account}");
    let key = app
        .post(
            &format!("{account_path}/keys"),
            json!({ "name": "worker" }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut case = Case::of(&app, &owner, &project, &key).await;
    case.others.push(
        set(&app, &owner, &project, json!({ "level": "member", "service_account": account, "kind": "token_budget", "period": "day", "amount": 80 })).await,
    );
    case.archive(&account_path, &owner.cookie).await;
    let id = me(&app, &owner.cookie).await;
    case.only_the_keys_limits_went(("user", Some(&id))).await;
    s.cleanup().await;
}

/// A member with a key that has limits, taken out by `way`; `themselves` when they did it.
async fn taken_out(themselves: bool, way: impl Fn(&Case<'_>, &str) -> String) {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let (ada, id) =
        common::join_first_project(&app, &owner, invite("ada@acme.example"), "Ada").await;
    let project = common::first_project(&app, &owner).await;
    let key = new_key(&app, &owner.org_id, &project, &ada).await;
    let case = Case::of(&app, &owner, &project, &key).await;
    let admin = me(&app, &owner.cookie).await;
    let (cookie, by) = if themselves {
        (&ada, &id)
    } else {
        (&owner.cookie, &admin)
    };
    case.delete(&way(&case, &id), cookie).await;
    case.only_the_keys_limits_went(("user", Some(by))).await;
    s.cleanup().await;
}

#[tokio::test]
async fn a_member_removed_from_a_project_leaves_no_limit_of_their_keys() {
    taken_out(false, |c, id| format!("{}/members/{id}", c.path())).await;
}

#[tokio::test]
async fn a_member_removed_from_the_organization_leaves_no_limit_of_their_keys() {
    taken_out(false, |c, id| {
        format!("/orgs/{}/members/{id}", c.owner.org_id)
    })
    .await;
}

#[tokio::test]
async fn a_member_who_leaves_the_organization_leaves_no_limit_of_their_keys() {
    taken_out(true, |c, _| format!("/me/memberships/{}", c.owner.org_id)).await;
}

#[tokio::test]
async fn a_person_who_deletes_their_account_leaves_no_limit_of_their_keys() {
    taken_out(true, |_, _| "/me".to_owned()).await;
}

#[tokio::test]
async fn an_account_an_instance_admin_deletes_leaves_no_limit_of_its_keys() {
    taken_out(false, |_, id| format!("/instance/users/{id}")).await;
}

async fn ended_by_the_identity_provider(way: &str) {
    let t = setup("sync").await;
    let (app, owner, idp) = (&t.app, &t.owner, &t.idp);
    let email = "ada@acme.example";
    if way != "group" {
        idp.set_groups(email, Some(&["kaeso-admins"]));
    }
    let (ada, id) = sign_in(app, idp, email).await;
    let scim = Scim {
        app,
        token: crate::scim::token(app, owner).await,
        org: owner.org_id.clone(),
    };
    let mut group = String::new();
    if way == "group" {
        group = scim
            .call(
                Method::POST,
                "/Groups",
                Some(json!({ "displayName": "Platform-Team", "members": [{ "value": id }] })),
            )
            .await
            .expect_status(StatusCode::CREATED)
            .body["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let groups = format!("/orgs/{}/groups", owner.org_id);
        let listed = app.get(&groups, &owner.cookie).await.body;
        let named = listed["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["name"] == "Platform-Team")
            .unwrap();
        crate::groups::grants(
            app,
            owner,
            named["id"].as_str().unwrap(),
            json!({ "projects": [{ "project": t.mapped, "role": "developer" }] }),
        )
        .await
        .expect_status(StatusCode::OK);
    }
    let key = new_key(app, &owner.org_id, &t.mapped, &ada).await;
    let case = Case::of(app, owner, &t.mapped, &key).await;
    match way {
        "rule" => {
            idp.set_groups(email, Some(&[]));
            sign_in(app, idp, email).await;
        }
        "group" => {
            scim.call(Method::DELETE, &format!("/Groups/{group}"), None)
                .await
                .expect_status(StatusCode::NO_CONTENT);
        }
        _ => {
            scim.call(Method::DELETE, &format!("/Users/{id}"), None)
                .await
                .expect_status(StatusCode::NO_CONTENT);
        }
    }
    case.only_the_keys_limits_went(("system", None)).await;
    t.s.cleanup().await;
}

#[tokio::test]
async fn a_membership_a_sign_in_ends_leaves_no_limit_of_its_keys() {
    ended_by_the_identity_provider("rule").await;
}

#[tokio::test]
async fn a_membership_a_group_ends_leaves_no_limit_of_its_keys() {
    ended_by_the_identity_provider("group").await;
}

#[tokio::test]
async fn a_membership_scim_ends_leaves_no_limit_of_its_keys() {
    ended_by_the_identity_provider("deprovisioned").await;
}

#[tokio::test]
async fn an_archived_token_entry_takes_its_limits_along() {
    let (env, _idp, path) = crate::model_tokens::setup(None).await;
    let entry = crate::model_tokens::add_entry(&env, &path).await;
    let case = Case::of(&env.app, &env.owner, &env.project, &entry).await;
    case.delete(&format!("{path}/{entry}"), &env.owner.cookie)
        .await;
    let id = me(&env.app, &env.owner.cookie).await;
    case.only_the_keys_limits_went(("user", Some(&id))).await;
    env.services.cleanup().await;
}

#[tokio::test]
async fn archiving_a_rotated_key_leaves_the_limits_of_the_key_that_replaced_it() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let project = common::first_project(&app, &owner).await;
    let key = new_key(&app, &owner.org_id, &project, &owner.cookie).await;
    let case = Case::of(&app, &owner, &project, &key).await;
    let path = format!("{}/keys/{key}", case.path());
    let new = app
        .post(
            &format!("{path}/rotate"),
            json!({ "expires_in_days": 30, "grace_hours": 1 }),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED)
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    case.archive(&path, &owner.cookie).await;
    let left = app
        .get(&format!("{}/limits?key={new}", case.path()), &owner.cookie)
        .await;
    assert_eq!(left.body["data"].as_array().unwrap().len(), 2);
    s.cleanup().await;
}

#[tokio::test]
async fn a_limit_changed_while_its_key_is_archived_goes_as_it_was_changed() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let project = common::first_project(&app, &owner).await;
    let key = new_key(&app, &owner.org_id, &project, &owner.cookie).await;
    let case = Case::of(&app, &owner, &project, &key).await;
    let path = format!("{}/keys/{key}/archive", case.path());

    let mut change = s.pg.begin().await.unwrap();
    kaeso_store::pg::limits::lock_project(&mut *change, common::uuid(&project))
        .await
        .unwrap();
    sqlx::query("UPDATE limits SET amount = 60 WHERE id = $1")
        .bind(common::uuid(&case.own[0]))
        .execute(&mut *change)
        .await
        .unwrap();
    let archive = app.post(&path, json!({}), Some(&owner.cookie));
    common::once_it_waits(&s, change, archive)
        .await
        .expect_status(StatusCode::OK);
    let went = case.went().await;
    let e = went
        .iter()
        .find(|e| e["target_id"] == *case.own[0])
        .unwrap();
    assert_eq!(
        e["before"]["description"],
        "daily token budget of 60 tokens"
    );
    assert_eq!(case.kept(&case.own).await, 0);
    s.cleanup().await;
}

async fn clean_up(app: &App) -> kaeso_server::jobs::Ran {
    let job = kaeso_server::jobs::all()
        .into_iter()
        .find(|j| j.name == "cleanup")
        .unwrap();
    kaeso_server::jobs::run_once(&app.state, job)
        .await
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn limits_an_earlier_gateway_leaves_behind_go_with_the_next_cleanup() {
    let s = TestServices::start().await;
    let app = App::start(&s).await;
    let owner = app.setup().await;
    let project = common::first_project(&app, &owner).await;
    let key = new_key(&app, &owner.org_id, &project, &owner.cookie).await;
    let case = Case::of(&app, &owner, &project, &key).await;
    clean_up(&app).await;
    assert_eq!(case.kept(&case.own).await, 2, "the key still works");

    // As a gateway of an earlier release archives a key.
    sqlx::query("UPDATE api_keys SET archived_at = now(), updated_at = now() WHERE id = $1")
        .bind(common::uuid(&key))
        .execute(&app.state.pg)
        .await
        .unwrap();
    let ran = clean_up(&app).await;
    assert!(!ran.idle);
    assert!(
        ran.summary.contains("2 limits of archived keys"),
        "{}",
        ran.summary
    );
    case.only_the_keys_limits_went(("system", None)).await;
    let ran = clean_up(&app).await;
    assert!(
        ran.summary.contains("0 limits of archived keys"),
        "{}",
        ran.summary
    );
    s.cleanup().await;
}

// The request holds a reservation on the key's budget and crosses its alert threshold when it ends.
#[tokio::test]
async fn a_request_that_runs_while_its_keys_limits_go_ends_without_a_warning() {
    let env = common::v1::env(None, None).await;
    let key: String = {
        let keys = env
            .app
            .get(
                &format!("/orgs/{}/projects/{}/keys", env.owner.org_id, env.project),
                &env.owner.cookie,
            )
            .await;
        keys.body["data"][0]["id"].as_str().unwrap().to_owned()
    };
    set(&env.app, &env.owner, &env.project, json!({ "level": "key", "key": key, "kind": "token_budget", "period": "day", "amount": 2000, "alert_thresholds": [1] })).await;
    set(&env.app, &env.owner, &env.project, json!({ "level": "key", "key": key, "kind": "token_budget", "period": "day", "rolling": 7, "amount": 2000, "alert_thresholds": [1] })).await;
    let project_budget = set(
        &env.app,
        &env.owner,
        &env.project,
        json!({ "level": "project", "kind": "token_budget", "period": "day", "amount": 5000 }),
    )
    .await;

    let logs = Captured::default();
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_max_level(tracing::Level::WARN)
        .with_writer(logs.clone())
        .finish();
    let _second = tracing::Dispatch::new(tracing_subscriber::registry());
    let _logging = tracing::subscriber::set_default(subscriber);

    let gate = env.mock.gate();
    for _ in 0..4 {
        gate.step();
    }
    let text = format!("[mock:fixture=text-simple] {}", gate.steps_marker());
    let mut body = common::v1::messages("claude-haiku-4-5", &text);
    body["stream"] = json!(true);
    body["max_tokens"] = json!(100);
    let (_, mut stream) = common::v1::open_stream(&env, "/v1/messages", true, &body).await;
    common::v1::read_until(&mut stream, "content_block_delta").await;

    // As another gateway does it, so this one's cache still holds the limit when the request ends.
    for change in [
        "UPDATE api_keys SET archived_at = now() WHERE id = $1",
        "DELETE FROM limits WHERE api_key_id = $1",
    ] {
        sqlx::query(change)
            .bind(common::uuid(&key))
            .execute(&env.app.state.pg)
            .await
            .unwrap();
    }

    gate.finish();
    let rest = common::v1::read_until(&mut stream, "message_stop").await;
    assert!(!rest.contains("\"error\""), "{rest}");
    drop(stream);
    crate::limits::used(&env, &project_budget, "28").await;
    kaeso_server::services::usage::flush(&env.app.state)
        .await
        .unwrap();
    let said = logs.text();
    assert!(!said.contains("alert") && !said.contains("limit"), "{said}");
    env.services.cleanup().await;
}

// Two statements that archive keys would be two places to remember their limits in.
#[test]
fn one_statement_per_kind_of_holder_archives_keys_and_all_are_in_one_place() {
    fn sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for name in ["kaeso-server/src", "kaeso-store/src", "kaeso-instance/src"] {
        sources(&crates.join(name), &mut files);
    }
    let mut found: Vec<String> = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        for statement in text.split("UPDATE api_keys").skip(1) {
            let set = statement.split("WHERE").next().unwrap();
            if set.contains("archived_at =") {
                found.push(file.file_name().unwrap().to_string_lossy().into_owned());
            }
        }
    }
    assert!(!found.is_empty());
    assert!(
        found.iter().all(|f| f == "key_lifecycle.rs"),
        "archive keys through `key_lifecycle::archive`, which takes their limits along: {found:?}"
    );
}
