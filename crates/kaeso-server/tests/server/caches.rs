#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use common::v1::Env;
use futures::future::Either;
use kaeso_core::id::{OrgId, ProjectId};
use kaeso_core::limits::{Kind, Limit, Period, Subject};
use kaeso_server::cache::hex;
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};
use tokio::sync::{Notify, oneshot};

fn limit(amount: i64) -> Vec<Limit> {
    vec![Limit {
        id: uuid::Uuid::nil(),
        subject: Subject::Project(uuid::Uuid::nil()),
        kind: Kind::TokenBudget,
        scope: kaeso_core::limits::Scope::default(),
        period: Period::Day,
        rolling: None,
        resets: kaeso_core::limits::Resets::default(),
        measure: kaeso_core::limits::Measure::All,
        zone: None,
        zone_changed: None,
        amount: amount.into(),
        currency: None,
        hard: true,
        thresholds: Vec::new(),
        projects: Vec::new(),
        session: None,
        each: false,
        bound: None,
        bound_org: None,
    }]
}

async fn read(app: &common::App, key: &str, loaded: i64) -> i64 {
    let value = app
        .state
        .caches
        .project_limits
        .get_or_load(key, || async move { Ok::<_, ()>(Some(limit(loaded))) })
        .await
        .unwrap()
        .unwrap();
    value[0].amount.try_into().unwrap()
}

async fn handled_earlier_invalidations(instance: &common::App, from: &common::App, sentinel: &str) {
    // Valkey delivers invalidations in the order they were published: once `instance` drops a
    // sentinel that `from` published afterwards, it has handled every invalidation before it.
    assert_eq!(read(instance, sentinel, 1).await, 1);
    from.state.caches.project_limits.invalidate(sentinel).await;
    common::eventually("the sentinel invalidation", || async move {
        read(instance, sentinel, 2).await == 2
    })
    .await;
}

#[tokio::test]
async fn an_entry_loaded_before_an_invalidation_is_not_kept() {
    let s = TestServices::start().await;
    let app = common::App::start(&s).await;
    let other = app.second_instance(&s).await;
    let started = Arc::new(Notify::new());
    let (release, released) = oneshot::channel::<()>();
    let caches = &app.state.caches;
    let stale = caches.project_limits.get_or_load("race", {
        let started = started.clone();
        || async move {
            started.notify_one();
            released.await.unwrap();
            Ok::<_, ()>(Some(limit(1)))
        }
    });
    let revoke = async {
        started.notified().await;
        caches.project_limits.invalidate("race").await;
        release.send(()).unwrap();
    };
    let (stale, ()) = tokio::join!(stale, revoke);
    assert_eq!(stale.unwrap().unwrap()[0].amount, 1.into());
    handled_earlier_invalidations(&app, &other, "race-seen-here").await;
    handled_earlier_invalidations(&other, &app, "race-seen-there").await;
    assert_eq!(read(&app, "race", 2).await, 2, "this instance reloads");
    assert_eq!(
        read(&other, "race", 3).await,
        2,
        "the fresh entry is shared"
    );
}

#[tokio::test]
async fn shared_entries_need_this_installs_signature() {
    let s = TestServices::start().await;
    let app = common::App::start(&s).await;
    let other = app.second_instance(&s).await;
    assert_eq!(read(&app, "signed", 5).await, 5);
    assert_eq!(read(&other, "signed", 6).await, 5, "a signed entry is read");

    let forged = app.state.valkey.key("cache:plim3:forged");
    let json = serde_json::to_vec(&limit(1_000_000)).unwrap();
    let mut bytes = vec![0_u8; 32];
    bytes.extend_from_slice(&json);
    for value in [json.clone(), bytes] {
        let mut conn = app.state.valkey.conn();
        let _: () = redis::cmd("SET")
            .arg(&forged)
            .arg(value)
            .arg("PX")
            .arg(30_000)
            .query_async(&mut conn)
            .await
            .unwrap();
        assert_eq!(read(&other, "forged", 7).await, 7);
        other.state.caches.project_limits.invalidate("forged").await;
    }
}

// A project whose key two gateways answer from memory. What is taken away from it ends with the
// next request at the gateway the change is made at, and at the other one once it hears of it.
struct InUse {
    env: Env,
    other: common::App,
    base: String,
    key: String,
    key_id: String,
}

impl InUse {
    async fn start() -> InUse {
        let env = common::v1::env(None, None).await;
        let base = format!("/orgs/{}/projects/{}", env.owner.org_id, env.project);
        let other = env.second_gateway().await;
        let (key, key_id) = crate::limits::key_of(&env, "in use", json!({})).await;
        let started = InUse {
            env,
            other,
            base,
            key,
            key_id,
        };
        started.warm().await;
        started
    }

    async fn ask(&self, app: &common::App) -> StatusCode {
        let body = common::v1::chat("gpt-4o", "Hi");
        common::v1::call_app(
            app,
            "/v1/chat/completions",
            Some(&self.key),
            false,
            Some(body),
        )
        .await
        .status
    }

    // Asks until both gateways answer with what they found for the request before.
    async fn warm(&self) {
        for app in [&self.env.app, &self.other] {
            common::eventually("everything being found at once", || async {
                assert_eq!(self.ask(app).await, StatusCode::OK);
                self.found_at_once(app)
            })
            .await;
        }
    }

    fn found_at_once(&self, app: &common::App) -> bool {
        let org: OrgId = self.env.owner.org_id.parse().unwrap();
        let project: ProjectId = self.env.project.parse().unwrap();
        let hash = kaeso_core::secret::hash(&self.key);
        let Some(key) = app.state.caches.api_keys.recent(&hex(&hash)) else {
            return false;
        };
        let reads = &app.state.reads;
        let provider_key = |member| reads.credential(org, project, "openai", member);
        matches!(reads.project_key(&hash, None), Either::Left(_))
            && matches!(reads.models(project.uuid()), Either::Left(_))
            && matches!(reads.project_limits(project.uuid()), Either::Left(_))
            && [None, key.user_id]
                .map(provider_key)
                .iter()
                .any(|k| matches!(k, Either::Left(_)))
    }

    async fn change(&self, method: Method, path: &str, body: Option<Value>) -> Value {
        let cookie = Some(self.env.owner.cookie.as_str());
        let r = self.env.app.call(method, path, body, cookie).await;
        assert!(r.status.is_success(), "{path}: {:?}", r.body);
        r.body
    }

    async fn id_of(&self, path: &str, field: &str, value: &str) -> String {
        let all = self.env.app.get(path, &self.env.owner.cookie).await;
        let found = all.body["data"].as_array().unwrap().iter();
        let mut found = found.filter(|e| e[field] == value);
        found.next().unwrap()["id"].as_str().unwrap().to_owned()
    }

    async fn answers(&self, expect: StatusCode) {
        assert_eq!(self.ask(&self.env.app).await, expect, "here, at once");
        common::eventually("the other gateway hearing of it", || async {
            self.ask(&self.other).await == expect
        })
        .await;
    }
}

#[tokio::test]
async fn a_key_in_use_stops_with_the_request_after_it_is_disabled_or_archived() {
    let used = InUse::start().await;
    let key = format!("{}/keys/{}", used.base, used.key_id);
    used.change(Method::POST, &format!("{key}/disable"), Some(json!({})))
        .await;
    used.answers(StatusCode::UNAUTHORIZED).await;
    used.change(Method::POST, &format!("{key}/enable"), Some(json!({})))
        .await;
    used.answers(StatusCode::OK).await;
    used.warm().await;
    used.change(Method::POST, &format!("{key}/archive"), Some(json!({})))
        .await;
    used.answers(StatusCode::UNAUTHORIZED).await;
}

#[tokio::test]
async fn a_key_in_use_expires_on_time() {
    let used = InUse::start().await;
    let in_a_day = json!({ "name": "short", "expires_in_days": 1 });
    let (key, key_id) = crate::limits::key_of(&used.env, "short", in_a_day).await;
    let used = InUse {
        key,
        key_id,
        ..used
    };
    used.warm().await;
    used.env.app.clock.advance(time::Duration::days(1));
    assert_eq!(used.ask(&used.env.app).await, StatusCode::UNAUTHORIZED);
    assert_eq!(used.ask(&used.other).await, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_limit_made_or_lowered_counts_the_next_request_of_a_key_in_use() {
    let used = InUse::start().await;
    let limits = format!("{}/limits", used.base);
    let rate =
        json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": 2 });
    let limit = used.change(Method::POST, &limits, Some(rate)).await;
    assert_eq!(used.ask(&used.env.app).await, StatusCode::OK, "the first");
    assert_eq!(used.ask(&used.env.app).await, StatusCode::OK, "the second");
    used.answers(StatusCode::TOO_MANY_REQUESTS).await;
    let limit = format!("{limits}/{}", limit["id"].as_str().unwrap());
    used.change(Method::PATCH, &limit, Some(json!({ "amount": 1_000 })))
        .await;
    used.answers(StatusCode::OK).await;
    used.warm().await;
    used.change(Method::PATCH, &limit, Some(json!({ "amount": 1 })))
        .await;
    used.answers(StatusCode::TOO_MANY_REQUESTS).await;
}

#[tokio::test]
async fn a_model_taken_from_the_project_is_gone_for_a_key_in_use() {
    let used = InUse::start().await;
    let models = format!("{}/models", used.base);
    let model = used.id_of(&models, "model_id", "gpt-4o").await;
    used.change(Method::DELETE, &format!("{models}/{model}"), None)
        .await;
    used.answers(StatusCode::NOT_FOUND).await;
}

#[tokio::test]
async fn a_deleted_provider_key_is_not_sent_again() {
    let used = InUse::start().await;
    let keys = format!("/orgs/{}/credentials", used.env.owner.org_id);
    let key = used.id_of(&keys, "provider", "openai").await;
    used.change(Method::DELETE, &format!("{keys}/{key}"), None)
        .await;
    let sent = used.env.mock.received().len();
    let refused = used.ask(&used.env.app).await;
    assert!(!refused.is_success(), "{refused}");
    assert_eq!(used.env.mock.received().len(), sent, "nothing was sent");
    used.answers(refused).await;
}

#[tokio::test]
async fn an_archived_project_stops_its_key_in_use() {
    let used = InUse::start().await;
    used.change(
        Method::POST,
        &format!("{}/archive", used.base),
        Some(json!({})),
    )
    .await;
    used.answers(StatusCode::UNAUTHORIZED).await;
}

#[tokio::test]
async fn networks_set_for_the_project_hold_for_the_next_request_of_a_key_in_use() {
    let used = InUse::start().await;
    let networks = json!({ "allowed_networks": ["203.0.113.0/24"] });
    let path = format!("{}/allowed-networks", used.base);
    used.change(Method::PUT, &path, Some(networks)).await;
    used.answers(StatusCode::FORBIDDEN).await;
}
