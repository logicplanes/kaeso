//! What a provider key's row says of a key its provider refuses, and what noting it costs.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use axum::http::{Method, StatusCode};
use common::statements::Statements;
use common::v1::{Env, OPENAI_SECRET, call, chat};
use futures::StreamExt;
use kaeso_core::clock::Clock;
use serde_json::{Value, json};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

const KEY: &str = "provider_credentials";

struct Key {
    env: Env,
    id: String,
}

#[derive(Debug, PartialEq, Eq)]
struct Noted {
    refused_at: Option<OffsetDateTime>,
    revision: i64,
    updated_at: OffsetDateTime,
}

impl Key {
    async fn new() -> Key {
        Key::with(&[]).await
    }

    async fn with(extra: &[(&str, &str)]) -> Key {
        let env = common::v1::env(None, Some(extra)).await;
        let r = env
            .app
            .get(
                &format!("/orgs/{}/credentials", env.owner.org_id),
                &env.owner.cookie,
            )
            .await;
        let id = r.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["provider"] == "openai")
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let key = Key { env, id };
        assert_eq!(key.ask("").await, StatusCode::OK);
        common::eventually("the key's use is recorded", || async {
            !key.view().await["last_used_at"].is_null()
        })
        .await;
        key
    }

    async fn ask(&self, with: &str) -> StatusCode {
        let body = chat("gpt-4o", &format!("Hi {with}"));
        call(
            &self.env,
            "/v1/chat/completions",
            Some(&self.env.key),
            false,
            Some(body),
        )
        .await
        .status
    }

    async fn fail(&self, fixture: &str) {
        assert_ne!(
            self.ask(&format!("[mock:key-fail={OPENAI_SECRET} {fixture}]"))
                .await,
            StatusCode::OK,
            "{fixture}"
        );
        self.env.app.state.in_flight.settled().await;
    }

    async fn refuse(&self) {
        self.fail("invalid-api-key-401").await;
        self.until(true).await;
    }

    async fn view(&self) -> Value {
        self.env
            .app
            .get(
                &format!("/orgs/{}/credentials/{}", self.env.owner.org_id, self.id),
                &self.env.owner.cookie,
            )
            .await
            .expect_status(StatusCode::OK)
            .body
    }

    async fn until(&self, refused: bool) {
        common::eventually("the key's row says so", || async {
            self.noted().await.refused_at.is_some() == refused
        })
        .await;
    }

    async fn noted(&self) -> Noted {
        let (refused_at, revision, updated_at) = sqlx::query_as(
            "SELECT refused_at, revision, updated_at FROM provider_credentials WHERE provider = 'openai'",
        )
        .fetch_one(&self.env.app.state.pg)
        .await
        .unwrap();
        Noted {
            refused_at,
            revision,
            updated_at,
        }
    }

    async fn post(&self, what: &str, body: Value) -> Value {
        self.env
            .app
            .call(
                Method::POST,
                &format!(
                    "/orgs/{}/credentials/{}/{what}",
                    self.env.owner.org_id, self.id
                ),
                Some(body),
                Some(&self.env.owner.cookie),
            )
            .await
            .expect_status(StatusCode::OK)
            .body
    }
}

#[tokio::test]
async fn a_refused_key_says_since_when_until_a_request_succeeds_a_minute_later() {
    let key = Key::new().await;
    let before = key.noted().await;
    assert_eq!(key.view().await["refused_at"], Value::Null);

    let at = key.env.app.clock.now();
    key.refuse().await;
    let noted = key.noted().await;
    assert_eq!(
        noted.refused_at.unwrap().unix_timestamp(),
        at.unix_timestamp()
    );
    assert_eq!(
        (noted.revision, noted.updated_at),
        (before.revision, before.updated_at),
        "the key itself stays as it was"
    );
    assert!(key.view().await["refused_at"].is_string());

    key.env.app.clock.advance(Duration::seconds(30));
    key.fail("invalid-api-key-401").await;
    assert_eq!(key.ask("").await, StatusCode::OK);
    key.env.app.state.in_flight.settled().await;
    assert_eq!(
        key.noted().await,
        noted,
        "neither a second refusal nor an early success"
    );

    key.env.app.clock.advance(Duration::seconds(30));
    assert_eq!(key.ask("").await, StatusCode::OK);
    key.until(false).await;
    assert_eq!(key.noted().await, before);
    assert_eq!(key.view().await["refused_at"], Value::Null);
}

#[tokio::test]
async fn only_an_answer_that_calls_the_key_wrong_counts() {
    let key = Key::new().await;
    for fixture in [
        "unsupported-region-403",
        "insufficient-quota-429",
        "rate-limit-tokens-429",
        "overloaded-503",
        "context-length-exceeded-400",
    ] {
        key.fail(fixture).await;
    }
    // Anything noted by one of them would stand before this.
    let at = key.env.app.clock.now() + Duration::seconds(5);
    key.env.app.clock.advance(Duration::seconds(5));
    key.refuse().await;
    assert_eq!(
        key.noted().await.refused_at.unwrap().unix_timestamp(),
        at.unix_timestamp()
    );
}

/// Counts what is sent about provider keys while it lives.
struct Counted {
    statements: Statements,
    _second: tracing::Dispatch,
    _counted: tracing::subscriber::DefaultGuard,
}

impl Counted {
    async fn from_now(key: &Key) -> Counted {
        use tracing_subscriber::layer::SubscriberExt;

        let statements = Statements::about(&[KEY]);
        // With a single subscriber, a test on another thread could switch sqlx's events off for
        // every thread; a second one keeps them on.
        let second = tracing::Dispatch::new(tracing_subscriber::registry());
        let counted = tracing::subscriber::set_default(
            tracing_subscriber::registry().with(statements.clone()),
        );
        let counted = Counted {
            statements,
            _second: second,
            _counted: counted,
        };
        // The key's last use, which its row already shows, may not have been noted yet.
        counted.sent(key).await;
        counted
    }

    async fn sent(&self, key: &Key) -> Vec<String> {
        let state = &key.env.app.state;
        state.in_flight.settled().await;
        self.statements.taken(&state.pg).await
    }
}

#[tokio::test]
async fn a_thousand_refusals_write_once() {
    let key = Key::with(&[common::RACING]).await;
    let counted = Counted::from_now(&key).await;
    let refusal = format!("[mock:key-fail={OPENAI_SECRET} invalid-api-key-401]");
    let refused = futures::stream::iter(0..1000)
        .map(|_| key.ask(&refusal))
        .buffer_unordered(50)
        .filter(|s| std::future::ready(*s == StatusCode::BAD_GATEWAY))
        .count()
        .await;
    assert_eq!(refused, 1000);
    // On a slow machine the cache reads the key again meanwhile and notes its use once more.
    let sent = counted.sent(&key).await;
    let writes = sent.iter().filter(|s| s.contains("SET refused_at"));
    assert_eq!(writes.count(), 1, "{sent:#?}");
    key.until(true).await;
}

#[tokio::test]
async fn a_refusal_is_one_write_and_no_request_asks_more_than_before() {
    let key = Key::new().await;
    let counted = Counted::from_now(&key).await;
    let nothing = Vec::<String>::new();
    assert_eq!(key.ask("").await, StatusCode::OK);
    assert_eq!(counted.sent(&key).await, nothing, "a key that works");

    // The key in the cache stays: nothing told the gateways to load it again.
    let refused_and_asked = async || {
        key.fail("invalid-api-key-401").await;
        assert_eq!(key.ask("").await, StatusCode::OK);
        counted.sent(&key).await
    };
    let sent = refused_and_asked().await;
    assert!(
        sent.len() == 1 && sent[0].contains("SET refused_at"),
        "{sent:#?}"
    );
    assert_eq!(refused_and_asked().await, nothing, "a refused key");
}

#[tokio::test]
async fn replacing_or_testing_the_key_says_so_at_once() {
    let key = Key::new().await;
    key.refuse().await;
    assert_eq!(key.post("check", json!({})).await["result"], "ok");
    assert_eq!(key.noted().await.refused_at, None, "a test it passes");

    let replace = |secret: &'static str| key.post("replace", json!({ "secret": secret }));
    let old = key.noted().await;
    replace("sk-[mock:models=list-refuses-key]-0004").await;
    assert_eq!(key.post("check", json!({})).await["result"], "refused");
    assert!(key.view().await["refused_at"].is_string(), "one it fails");
    assert_eq!(key.post("check", json!({})).await["result"], "refused");

    let r = replace("sk-test-another-key-00005555").await;
    assert_eq!(r["refused_at"], Value::Null);
    let new = key.noted().await;
    assert_eq!(new.refused_at, None);

    // The answer to a request the old key sent comes in after the replacement.
    let pg = &key.env.app.state.pg;
    let id: Uuid =
        sqlx::query_scalar("SELECT id FROM provider_credentials WHERE provider = 'openai'")
            .fetch_one(pg)
            .await
            .unwrap();
    let now = key.env.app.clock.now();
    assert!(
        !kaeso_store::pg::credentials::refused(pg, id, old.revision, now)
            .await
            .unwrap()
    );
    assert_eq!(key.noted().await, new);
}
