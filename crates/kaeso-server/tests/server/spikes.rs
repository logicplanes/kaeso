#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use common::v1::Env;
use rust_decimal::Decimal;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

const OWNER: &str = "owner@example.com";

// A whole hour a little ahead of now: the keys and projects a test makes are made now, so they
// are less than a day old at it.
fn soon() -> OffsetDateTime {
    let now = OffsetDateTime::now_utc().unix_timestamp();
    OffsetDateTime::from_unix_timestamp((now / 3600 + 3) * 3600).unwrap()
}

#[derive(Clone, Copy)]
enum By {
    Key,
    Nobody,
}

struct Usage<'a> {
    env: &'a Env,
    key: Uuid,
}

impl Usage<'_> {
    async fn of(env: &Env) -> Usage<'_> {
        let key: Uuid = sqlx::query_scalar("SELECT id FROM api_keys WHERE project_id = $1 LIMIT 1")
            .bind(common::uuid(&env.project))
            .fetch_one(&env.app.state.pg)
            .await
            .unwrap();
        Usage { env, key }
    }

    /// One quarter hour's usage, by the owner's key or by nobody in particular.
    async fn quarter(&self, at: OffsetDateTime, by: By, requests: i64, cost: &str) {
        let (user, key) = match by {
            By::Key => (Some(common::uuid(&self.env.owner.user_id)), Some(self.key)),
            By::Nobody => (None, None),
        };
        sqlx::query(
            "INSERT INTO usage_quarter_hours (quarter, org_id, project_id, user_id, api_key_id, \
               model_id, provider, requests, errors, input_tokens, output_tokens, cost) \
             VALUES ($1, $2, $3, $4, $5, 'claude-haiku-4-5', 'anthropic', $6, 0, $7, 0, $8)",
        )
        .bind(at)
        .bind(common::uuid(&self.env.owner.org_id))
        .bind(common::uuid(&self.env.project))
        .bind(user)
        .bind(key)
        .bind(requests)
        .bind(requests * 10)
        .bind(cost.parse::<Decimal>().unwrap())
        .execute(&self.env.app.state.pg)
        .await
        .unwrap();
    }

    /// The same usage in each quarter of `hours` hours from `from`.
    async fn hours(&self, from: OffsetDateTime, hours: i64, by: By, requests: i64, cost: &str) {
        for q in 0..hours * 4 {
            self.quarter(from + Duration::minutes(15 * q), by, requests, cost)
                .await;
        }
    }
}

async fn spikes(env: &Env) -> Vec<String> {
    kaeso_server::services::spikes::run(&env.app.state)
        .await
        .unwrap();
    env.app.state.mailer.flush().await;
    env.app
        .mail
        .to(OWNER)
        .into_iter()
        .map(|m| m.subject)
        .filter(|s| s.contains("spiked"))
        .collect()
}

#[tokio::test]
async fn a_key_spending_far_above_its_usual_hour_alerts_once_per_spike() {
    let env = common::v1::env(None, None).await;
    let usage = Usage::of(&env).await;
    let hour = soon();
    env.app.clock.set(hour + Duration::minutes(67));
    // A week of 100 requests and 1 USD an hour, then an hour of 2,000 requests and 20 USD.
    usage
        .hours(hour - Duration::days(7), 24 * 7, By::Key, 25, "0.25")
        .await;
    usage.hours(hour, 1, By::Key, 500, "5").await;

    let sent = spikes(&env).await;
    // The key alone: its project's and organization's spike is the same one.
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(sent[0].contains("Key "), "{sent:?}");
    assert!(sent[0].contains("20× the usual spend"), "{sent:?}");
    assert_eq!(spikes(&env).await.len(), 1, "the same hour again");

    // It goes on for another quarter: the same spike.
    usage
        .quarter(hour + Duration::hours(1), By::Key, 500, "5")
        .await;
    env.app.clock.advance(Duration::minutes(15));
    assert_eq!(spikes(&env).await.len(), 1);

    // Two quiet hours later, a new one.
    env.app
        .clock
        .set(hour + Duration::hours(4) + Duration::minutes(7));
    usage
        .hours(hour + Duration::hours(3), 1, By::Key, 500, "5")
        .await;
    assert_eq!(spikes(&env).await.len(), 2);
}

#[tokio::test]
async fn a_spike_spread_over_a_project_alerts_the_project_alone() {
    let env = common::v1::env(None, None).await;
    let usage = Usage::of(&env).await;
    let hour = soon();
    env.app.clock.set(hour + Duration::minutes(67));
    usage
        .hours(hour - Duration::days(7), 24 * 7, By::Nobody, 25, "0.25")
        .await;
    usage.hours(hour, 1, By::Nobody, 500, "5").await;
    let sent = spikes(&env).await;
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(!sent[0].contains("Key "), "{sent:?}");
}

#[tokio::test]
async fn a_new_key_and_small_numbers_never_spike() {
    let env = common::v1::env(None, None).await;
    let usage = Usage::of(&env).await;
    let hour = soon();
    env.app.clock.set(hour + Duration::minutes(67));
    // No day of past: a new key's first busy hour.
    usage
        .hours(hour - Duration::hours(5), 5, By::Key, 1, "0.01")
        .await;
    usage.hours(hour, 1, By::Key, 500, "5").await;
    assert_eq!(spikes(&env).await, Vec::<String>::new());

    // A week of next to nothing, then 50 times as much, still under every floor.
    let env = common::v1::env(None, None).await;
    let usage = Usage::of(&env).await;
    env.app.clock.set(hour + Duration::minutes(67));
    usage
        .hours(hour - Duration::days(7), 24 * 7, By::Key, 1, "0.001")
        .await;
    usage.hours(hour, 1, By::Key, 50, "0.05").await;
    assert_eq!(spikes(&env).await, Vec::<String>::new());
}

#[tokio::test]
async fn an_old_key_quiet_all_week_spikes_from_nothing() {
    let env = common::v1::env(None, None).await;
    let usage = Usage::of(&env).await;
    let hour = soon();
    env.app.clock.set(hour + Duration::minutes(67));
    for update in [
        "UPDATE api_keys SET created_at = now() - interval '30 days'",
        "UPDATE projects SET created_at = now() - interval '30 days'",
        "UPDATE organizations SET created_at = now() - interval '30 days'",
    ] {
        sqlx::query(update)
            .execute(&env.app.state.pg)
            .await
            .unwrap();
    }
    usage.hours(hour, 1, By::Key, 500, "5").await;
    let sent = spikes(&env).await;
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(sent[0].contains("spend in a quiet hour"), "{sent:?}");
}
