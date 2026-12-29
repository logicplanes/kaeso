#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use axum::http::{Method, StatusCode};
use common::{App, Owner, Resp};
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};

struct Env {
    app: App,
    owner: Owner,
    project: String,
    base: String,
    dev: String,
    dev_id: String,
}

async fn env(s: &TestServices) -> Env {
    env_with(s, &[]).await
}

async fn env_with(s: &TestServices, extra: &[(&str, &str)]) -> Env {
    let app = App::start_with(s, extra).await;
    let owner = app.setup().await;
    let project = common::first_project(&app, &owner).await;
    let (dev, dev_id) = common::join_first_project(
        &app,
        &owner,
        json!({ "email": "dev@example.com", "role": "developer" }),
        "Dev Patel",
    )
    .await;
    let base = format!("/orgs/{}/projects/{project}", owner.org_id);
    Env {
        app,
        owner,
        project,
        base,
        dev,
        dev_id,
    }
}

async fn sign_in(app: &App, email: &str) -> String {
    app.post(
        "/auth/password",
        json!({ "email": email, "password": common::PASSWORD }),
        None,
    )
    .await
    .expect_status(StatusCode::OK)
    .cookie()
    .unwrap()
}

impl Env {
    async fn direct(&self, user: &str, body: Value, cookie: &str) -> Resp {
        self.app
            .post(
                &format!("{}/members/{user}/keys", self.base),
                body,
                Some(cookie),
            )
            .await
    }

    async fn provision(&self, user: &str, body: Value, cookie: &str) -> Resp {
        self.app
            .post(
                &format!("{}/members/{user}/key-provisions", self.base),
                body,
                Some(cookie),
            )
            .await
    }

    async fn claim(&self, provision: &str, cookie: &str) -> Resp {
        self.app
            .post(
                &format!("{}/key-provisions/{provision}/claim", self.base),
                json!({}),
                Some(cookie),
            )
            .await
    }

    async fn audit(&self, action: &str) -> Value {
        self.app
            .get(
                &format!("/orgs/{}/audit-log?action={action}", self.owner.org_id),
                &self.owner.cookie,
            )
            .await
            .expect_status(StatusCode::OK)
            .body["data"]
            .clone()
    }

    async fn keys_of(&self, user: &str) -> Vec<Value> {
        self.app
            .get(
                &format!("{}/keys?user={user}", self.base),
                &self.owner.cookie,
            )
            .await
            .expect_status(StatusCode::OK)
            .body["data"]
            .as_array()
            .unwrap()
            .clone()
    }

    async fn model(&self, provider: &str, model: &str) -> String {
        self.app
            .post(
                &format!("{}/models", self.base),
                json!({ "provider": provider, "model_id": model }),
                Some(&self.owner.cookie),
            )
            .await
            .expect_status(StatusCode::CREATED)
            .body["id"]
            .as_str()
            .unwrap()
            .to_owned()
    }
}

#[tokio::test]
async fn an_admin_creates_a_key_that_is_its_members() {
    let s = TestServices::start().await;
    let e = env(&s).await;
    let r = e
        .direct(
            &e.dev_id,
            json!({ "name": "laptop", "expires_in_days": 30 }),
            &e.owner.cookie,
        )
        .await
        .expect_status(StatusCode::CREATED);
    let secret = r.body["secret"].as_str().unwrap().to_owned();
    assert!(secret.starts_with("sk-kso-"), "{secret}");
    assert_eq!(
        r.body["principal"],
        json!({ "kind": "user", "id": e.dev_id })
    );
    assert_eq!(
        r.body["created_by"],
        json!({ "kind": "user", "id": e.owner.user_id })
    );
    assert_eq!(
        (&r.body["access"], &r.body["tools"]),
        (&json!("inference"), &json!(false))
    );
    let id = r.body["id"].as_str().unwrap();

    let mine = e.app.get("/me/keys", &e.dev).await;
    assert_eq!(mine.body["data"][0]["id"], id, "{:?}", mine.body);
    assert!(!mine.body.to_string().contains(&secret));
    let owners = e.app.get("/me/keys", &e.owner.cookie).await;
    assert_eq!(owners.body["data"], json!([]), "the creator owns nothing");

    let events = e.audit("key.create_for_member").await;
    let event = &events[0];
    assert_eq!(event["target_id"], id, "{event}");
    assert_eq!(event["actor"]["id"], e.owner.user_id, "{event}");
    assert_eq!(event["after"]["recipient"], e.dev_id, "{event}");
    assert_eq!(event["after"]["provisioned_by"], e.owner.user_id, "{event}");
    assert_eq!(event["after"]["delivery"], "direct", "{event}");
    assert!(!events.to_string().contains(&secret));
    assert!(
        e.audit("key.create")
            .await
            .as_array()
            .unwrap()
            .iter()
            .all(|event| event["action"] != "key.create"),
        "not a self-created key"
    );

    let used = e
        .app
        .with_key(Method::GET, &format!("{}/keys", e.base), None, &secret)
        .await;
    assert_ne!(
        used.status,
        StatusCode::OK,
        "a member's key has no platform access"
    );
    s.cleanup().await;
}

#[tokio::test]
async fn only_holders_of_the_right_create_keys_for_others_and_only_within_bounds() {
    let s = TestServices::start().await;
    let e = env(&s).await;
    let (viewer, viewer_id) = common::join_first_project(
        &e.app,
        &e.owner,
        json!({ "email": "viewer@example.com", "role": "member" }),
        "Vi Ewer",
    )
    .await;
    let body = || json!({ "name": "laptop" });

    let r = e.direct(&e.owner.user_id, body(), &e.dev).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    assert!(
        r.body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("keys.all.create"),
        "{:?}",
        r.body
    );
    let r = e.provision(&e.owner.user_id, body(), &e.dev).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    assert_eq!(
        e.direct(&e.dev_id, body(), &viewer).await.status,
        StatusCode::FORBIDDEN
    );

    let r = e.direct(&e.owner.user_id, body(), &e.owner.cookie).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    let r = e.direct(&viewer_id, body(), &e.owner.cookie).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    assert!(
        r.body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("api.request"),
        "{:?}",
        r.body
    );
    let r = e
        .direct("user_00000000000000000000000000", body(), &e.owner.cookie)
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{:?}", r.body);
    assert_eq!(
        e.direct("dev@example.com", body(), &e.owner.cookie)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    for refused in [
        json!({ "name": "x", "access": "platform" }),
        json!({ "name": "x", "access": "both" }),
        json!({ "name": "x", "tools": true }),
        json!({ "name": "x", "created_by": e.dev_id }),
        json!({ "name": "x", "expires_in_days": 5 }),
        json!({ "name": "x", "allowed_networks": ["not-a-network"] }),
    ] {
        let r = e.direct(&e.dev_id, refused.clone(), &e.owner.cookie).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{refused}: {:?}", r.body);
        let r = e
            .provision(&e.dev_id, refused.clone(), &e.owner.cookie)
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{refused}: {:?}", r.body);
    }
    assert!(e.keys_of(&e.dev_id).await.is_empty());

    let globex = e
        .app
        .post(
            "/me/orgs",
            json!({ "name": "Globex" }),
            Some(&e.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let elsewhere = Owner {
        cookie: e.owner.cookie.clone(),
        user_id: e.owner.user_id.clone(),
        org_id: globex.body["id"].as_str().unwrap().to_owned(),
    };
    let (_, other) = common::join(
        &e.app,
        &elsewhere,
        json!({ "email": "out@example.com", "role": "developer" }),
        "Out Sider",
    )
    .await;
    let r = e.direct(&other, body(), &e.owner.cookie).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{:?}", r.body);

    let own = e
        .app
        .post(
            &format!("{}/keys", e.base),
            json!({ "name": "p", "access": "both" }),
            Some(&e.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let key = own.body["secret"].as_str().unwrap();
    for path in ["keys", "key-provisions"] {
        let r = e
            .app
            .with_key(
                Method::POST,
                &format!("{}/members/{}/{path}", e.base, e.dev_id),
                Some(body()),
                key,
            )
            .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{path}: {:?}", r.body);
    }

    e.app.clock.advance(time::Duration::minutes(16));
    let r = e.direct(&e.dev_id, body(), &e.owner.cookie).await;
    assert_eq!(r.error_type(), "recent_sign_in_required", "{:?}", r.body);
    e.provision(&e.dev_id, body(), &e.owner.cookie)
        .await
        .expect_status(StatusCode::CREATED);
    s.cleanup().await;
}

#[tokio::test]
async fn a_members_key_calls_only_what_both_people_may() {
    let s = TestServices::start().await;
    let e = env(&s).await;
    let a = e.model("openai", "gpt-5.2").await;
    let b = e.model("anthropic", "claude-haiku-4-5").await;
    e.app
        .call(
            Method::PATCH,
            &format!("{}/members/{}/models", e.base, e.dev_id),
            Some(json!({ "models": [a] })),
            Some(&e.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);

    let r = e
        .direct(
            &e.dev_id,
            json!({ "name": "wide", "models": [b] }),
            &e.owner.cookie,
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "models", "{:?}", r.body);

    let r = e
        .direct(&e.dev_id, json!({ "name": "all" }), &e.owner.cookie)
        .await
        .expect_status(StatusCode::CREATED);
    let models = format!("{}/keys/{}/models", e.base, r.body["id"].as_str().unwrap());
    let list = e
        .app
        .get(&models, &e.owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(
        (&list.body["all"], &list.body["models"]),
        (&json!(false), &json!([a])),
        "{:?}",
        list.body
    );

    e.app
        .call(
            Method::PATCH,
            &format!("{}/members/{}/models", e.base, e.dev_id),
            Some(json!({ "all": true })),
            Some(&e.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    let list = e.app.get(&models, &e.owner.cookie).await;
    assert_eq!(
        list.body["effective"],
        json!([a]),
        "wider member access leaves the key as it was"
    );

    let r = e
        .direct(
            &e.dev_id,
            json!({ "name": "capped", "limits": [{ "kind": "request_rate", "period": "minute", "amount": "5" }] }),
            &e.owner.cookie,
        )
        .await
        .expect_status(StatusCode::CREATED);
    let limits = e
        .app
        .get(&format!("{}/limits", e.base), &e.owner.cookie)
        .await;
    assert!(
        limits
            .body
            .to_string()
            .contains(r.body["id"].as_str().unwrap()),
        "{:?}",
        limits.body
    );
    s.cleanup().await;
}

// What a newer release asks of the key can't be left out of it, but the list still shows it.
#[tokio::test]
async fn a_key_provision_with_an_unknown_field_is_listed_and_not_claimed() {
    let s = TestServices::start().await;
    let e = env(&s).await;
    let made = e
        .provision(&e.dev_id, json!({ "name": "ci" }), &e.owner.cookie)
        .await
        .expect_status(StatusCode::CREATED);
    sqlx::query(r#"UPDATE key_provisions SET request = request || '{"tomorrow": 1}'"#)
        .execute(&e.app.state.pg)
        .await
        .unwrap();
    let list = e
        .app
        .get(&format!("{}/key-provisions", e.base), &e.owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(list.body["data"][0]["name"], "ci", "{:?}", list.body);
    let r = e.claim(made.body["id"].as_str().unwrap(), &e.dev).await;
    assert_eq!(r.status, StatusCode::INTERNAL_SERVER_ERROR, "{:?}", r.body);
    assert!(e.keys_of(&e.dev_id).await.is_empty());
}

#[tokio::test]
async fn a_provisioned_key_shows_its_secret_only_to_its_member_once() {
    let s = TestServices::start().await;
    let e = env(&s).await;
    let made = e
        .provision(
            &e.dev_id,
            json!({ "name": "ci", "expires_in_days": 30 }),
            &e.owner.cookie,
        )
        .await
        .expect_status(StatusCode::CREATED);
    assert!(made.body.get("secret").is_none(), "{:?}", made.body);
    assert_eq!(made.body["state"], "pending");
    assert_eq!(made.body["user"]["id"], e.dev_id);
    assert_eq!(made.body["provisioned_by"]["id"], e.owner.user_id);
    assert_eq!(made.body["key_expires_in_days"], 30);
    let id = made.body["id"].as_str().unwrap().to_owned();
    assert!(
        e.keys_of(&e.dev_id).await.is_empty(),
        "no key before the claim"
    );

    let waiting = e
        .app
        .get(&format!("{}/key-provisions", e.base), &e.owner.cookie)
        .await;
    assert_eq!(waiting.body["data"][0]["id"], id, "{:?}", waiting.body);
    let mine = e
        .app
        .get("/me/key-provisions", &e.dev)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(mine.body["data"][0]["id"], id, "{:?}", mine.body);
    assert_eq!(mine.body["data"][0]["project_name"], "Checkout");
    assert_eq!(
        e.app.get("/me/key-provisions", &e.owner.cookie).await.body["data"],
        json!([])
    );

    assert_eq!(
        e.claim(&id, &e.owner.cookie).await.status,
        StatusCode::NOT_FOUND
    );
    let key = e
        .claim(&id, &e.dev)
        .await
        .expect_status(StatusCode::CREATED);
    let secret = key.body["secret"].as_str().unwrap();
    assert!(secret.starts_with("sk-kso-"));
    assert_eq!(key.body["principal"]["id"], e.dev_id);
    assert_eq!(
        key.body["created_by"],
        json!({ "kind": "user", "id": e.owner.user_id })
    );
    let again = e.claim(&id, &e.dev).await;
    assert_eq!(again.status, StatusCode::CONFLICT, "{:?}", again.body);
    assert_eq!(e.keys_of(&e.dev_id).await.len(), 1);
    assert_eq!(
        e.app.get("/me/key-provisions", &e.dev).await.body["data"],
        json!([])
    );

    let open = e
        .app
        .get(&format!("{}/key-provisions", e.base), &e.owner.cookie)
        .await;
    assert_eq!(open.body["data"], json!([]), "{:?}", open.body);
    let closed = e
        .app
        .get(
            &format!("{}/key-provisions?include_closed=true", e.base),
            &e.owner.cookie,
        )
        .await;
    assert_eq!(
        closed.body["data"][0]["state"], "claimed",
        "{:?}",
        closed.body
    );
    assert_eq!(closed.body["data"][0]["key_id"], key.body["id"]);
    assert!(!closed.body.to_string().contains(secret));

    let created = e.audit("key_provision.create").await;
    assert_eq!(created[0]["target_id"], id, "{created}");
    assert_eq!(created[0]["actor"]["id"], e.owner.user_id, "{created}");
    let claimed = e.audit("key_provision.claim").await;
    assert_eq!(claimed[0]["target_id"], key.body["id"], "{claimed}");
    assert_eq!(claimed[0]["actor"]["id"], e.dev_id, "{claimed}");
    assert_eq!(claimed[0]["after"]["provision"], id, "{claimed}");
    assert_eq!(
        claimed[0]["after"]["provisioned_by"], e.owner.user_id,
        "{claimed}"
    );
    assert_eq!(claimed[0]["after"]["delivery"], "claim", "{claimed}");
    assert!(!format!("{created}{claimed}").contains(secret));
    s.cleanup().await;
}

#[tokio::test]
async fn a_revoked_or_lapsed_provision_or_one_whose_issuer_lost_the_right_gives_no_key() {
    let s = TestServices::start().await;
    let e = env(&s).await;
    let (admin, admin_id) = common::join_first_project(
        &e.app,
        &e.owner,
        json!({ "email": "admin@example.com", "role": "developer", "project_roles": [{ "project_id": e.project, "role": "admin" }] }),
        "Ada Admin",
    )
    .await;
    let new = |cookie: String| {
        let e = &e;
        async move {
            e.provision(&e.dev_id, json!({ "name": "ci" }), &cookie)
                .await
                .expect_status(StatusCode::CREATED)
                .body["id"]
                .as_str()
                .unwrap()
                .to_owned()
        }
    };

    let revoked = new(e.owner.cookie.clone()).await;
    let path = format!("{}/key-provisions/{revoked}/revoke", e.base);
    assert_eq!(
        e.app.post(&path, json!({}), Some(&e.dev)).await.status,
        StatusCode::FORBIDDEN
    );
    let r = e
        .app
        .post(&path, json!({}), Some(&e.owner.cookie))
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(r.body["state"], "revoked");
    assert_eq!(
        e.app
            .post(&path, json!({}), Some(&e.owner.cookie))
            .await
            .status,
        StatusCode::CONFLICT
    );
    assert_eq!(e.claim(&revoked, &e.dev).await.status, StatusCode::CONFLICT);
    assert_eq!(
        e.audit("key_provision.revoke").await[0]["target_id"],
        revoked
    );

    e.app
        .call(
            Method::PATCH,
            &format!("{}/members/{admin_id}", e.base),
            Some(json!({ "role": "admin", "rights_removed": ["api.request"] })),
            Some(&e.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    let r = e.direct(&e.dev_id, json!({ "name": "ci" }), &admin).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{:?}", r.body);
    assert!(
        r.body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("api.request"),
        "{:?}",
        r.body
    );
    assert!(e.keys_of(&e.dev_id).await.is_empty());

    let orphaned = new(admin.clone()).await;
    e.app
        .call(
            Method::PATCH,
            &format!("{}/members/{admin_id}", e.base),
            Some(json!({ "role": "developer" })),
            Some(&e.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    let r = e.claim(&orphaned, &e.dev).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    assert!(
        r.body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("no longer create keys"),
        "{:?}",
        r.body
    );

    let unusable = new(e.owner.cookie.clone()).await;
    e.app
        .call(
            Method::PATCH,
            &format!("{}/members/{}", e.base, e.dev_id),
            Some(json!({ "role": "developer", "rights_removed": ["api.request"] })),
            Some(&e.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    assert_ne!(e.claim(&unusable, &e.dev).await.status, StatusCode::CREATED);
    e.app
        .call(
            Method::PATCH,
            &format!("{}/members/{}", e.base, e.dev_id),
            Some(json!({ "role": "developer", "rights_removed": ["keys.own.create"] })),
            Some(&e.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);

    let lapsed = new(e.owner.cookie.clone()).await;
    e.app.clock.advance(time::Duration::days(7));
    let dev = sign_in(&e.app, "dev@example.com").await;
    assert_eq!(e.claim(&lapsed, &dev).await.status, StatusCode::CONFLICT);
    assert_eq!(
        e.app.get("/me/key-provisions", &dev).await.body["data"],
        json!([])
    );
    let cookie = sign_in(&e.app, "owner@example.com").await;
    let r = e
        .app
        .call(
            Method::POST,
            &format!("{}/key-provisions/{lapsed}/revoke", e.base),
            None,
            Some(&cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    let keys = format!("{}/keys?user={}", e.base, e.dev_id);
    assert_eq!(
        e.app.get(&keys, &cookie).await.body["data"],
        json!([]),
        "no refused claim left a key"
    );
    let fresh = e
        .provision(&e.dev_id, json!({ "name": "ci" }), &cookie)
        .await
        .expect_status(StatusCode::CREATED);
    e.claim(fresh.body["id"].as_str().unwrap(), &dev)
        .await
        .expect_status(StatusCode::CREATED);
    assert_eq!(
        e.app.get(&keys, &cookie).await.body["data"]
            .as_array()
            .unwrap()
            .len(),
        1,
        "a member without `keys.own.create` still claims"
    );
    s.cleanup().await;
}

#[tokio::test]
async fn two_claims_at_once_make_one_key() {
    let s = TestServices::start().await;
    let e = env_with(&s, &[common::RACING]).await;
    let id = e
        .provision(&e.dev_id, json!({ "name": "ci" }), &e.owner.cookie)
        .await
        .expect_status(StatusCode::CREATED)
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (a, b) = tokio::join!(e.claim(&id, &e.dev), e.claim(&id, &e.dev));
    let mut got = [a.status, b.status];
    got.sort();
    assert_eq!(got, [StatusCode::CREATED, StatusCode::CONFLICT]);
    assert_eq!(e.keys_of(&e.dev_id).await.len(), 1);
    s.cleanup().await;
}

#[tokio::test]
async fn a_claim_and_a_revoke_at_once_end_in_one_key_or_none() {
    let s = TestServices::start().await;
    let e = env_with(&s, &[common::RACING]).await;
    let mut keys = 0;
    for round in 0..8 {
        let id = e
            .provision(
                &e.dev_id,
                json!({ "name": format!("ci-{round}") }),
                &e.owner.cookie,
            )
            .await
            .expect_status(StatusCode::CREATED)
            .body["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let revoke = format!("{}/key-provisions/{id}/revoke", e.base);
        let claiming = e.claim(&id, &e.dev);
        let revoking = e.app.post(&revoke, json!({}), Some(&e.owner.cookie));
        let (claim, revoke) = if round % 2 == 0 {
            tokio::join!(claiming, revoking)
        } else {
            let (revoke, claim) = tokio::join!(revoking, claiming);
            (claim, revoke)
        };
        let listed = e
            .app
            .get(
                &format!(
                    "{}/key-provisions?include_closed=true&user={}&limit=100",
                    e.base, e.dev_id
                ),
                &e.owner.cookie,
            )
            .await
            .expect_status(StatusCode::OK);
        let provision = listed.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == id.as_str())
            .unwrap()
            .clone();
        let made = e.keys_of(&e.dev_id).await;
        match (claim.status, revoke.status) {
            (StatusCode::CREATED, StatusCode::CONFLICT) => {
                keys += 1;
                assert_eq!(provision["state"], "claimed", "{provision}");
                assert!(claim.body["id"].is_string(), "{:?}", claim.body);
                assert_eq!(provision["key_id"], claim.body["id"], "{provision}");
            }
            (StatusCode::CONFLICT, StatusCode::OK) => {
                assert_eq!(provision["state"], "revoked", "{provision}");
                assert_eq!(provision["key_id"], Value::Null, "{provision}");
            }
            other => panic!("round {round}: claim and revoke answered {other:?}"),
        }
        assert_eq!(made.len(), keys, "round {round}: {made:?}");
    }
    s.cleanup().await;
}

#[tokio::test]
async fn an_agent_provisions_but_never_holds_a_members_secret() {
    let s = TestServices::start().await;
    let e = env(&s).await;
    let rights = [
        "project.view",
        "project.members.view",
        "keys.all.view",
        "keys.all.create",
    ];
    let agent =
        common::clients::agent_with(&e.app, &e.owner.cookie, &e.owner.org_id, &rights).await;
    let direct = e
        .app
        .with_key(
            Method::POST,
            &format!("{}/members/{}/keys", e.base, e.dev_id),
            Some(json!({ "name": "ci" })),
            agent.access_token(),
        )
        .await;
    assert_eq!(direct.status, StatusCode::FORBIDDEN, "{:?}", direct.body);
    let made = e
        .app
        .with_key(
            Method::POST,
            &format!("{}/members/{}/key-provisions", e.base, e.dev_id),
            Some(json!({ "name": "ci" })),
            agent.access_token(),
        )
        .await
        .expect_status(StatusCode::CREATED);
    assert!(made.body.get("secret").is_none());
    let id = made.body["id"].as_str().unwrap();
    let claim = e
        .app
        .with_key(
            Method::POST,
            &format!("{}/key-provisions/{id}/claim", e.base),
            Some(json!({})),
            agent.access_token(),
        )
        .await;
    assert_eq!(claim.status, StatusCode::FORBIDDEN, "{:?}", claim.body);

    let dev_agent = common::clients::agent_with(
        &e.app,
        &e.dev,
        &e.owner.org_id,
        &["project.view", "api.request"],
    )
    .await;
    let claim = e
        .app
        .with_key(
            Method::POST,
            &format!("{}/key-provisions/{id}/claim", e.base),
            Some(json!({})),
            dev_agent.access_token(),
        )
        .await;
    assert_eq!(claim.status, StatusCode::FORBIDDEN, "{:?}", claim.body);
    e.claim(id, &e.dev).await.expect_status(StatusCode::CREATED);
    s.cleanup().await;
}
