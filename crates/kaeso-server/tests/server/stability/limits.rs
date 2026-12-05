use axum::http::StatusCode;
use futures::StreamExt;
use futures::stream::FuturesUnordered;
use serde_json::json;

use super::{env, settle, settle_app};
use crate::common::v1::{Answer, call_app, messages};

fn tally(answers: &[Answer]) -> (usize, usize) {
    let ok = answers
        .iter()
        .filter(|a| a.status == StatusCode::OK)
        .count();
    let busy = answers
        .iter()
        .filter(|a| a.status == StatusCode::TOO_MANY_REQUESTS)
        .count();
    (ok, busy)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_burst_across_two_gateways_admits_exactly_the_request_rate() {
    let env = env(&[]).await;
    let other = env.second_gateway().await;
    crate::limits::limit(
        &env,
        json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": 5 }),
    )
    .await;
    let body = messages("claude-haiku-4-5", "Hi");
    let answers: Vec<Answer> = (0..30)
        .map(|n| {
            let app = if n % 2 == 0 { &env.app } else { &other };
            call_app(
                app,
                "/v1/messages",
                Some(&env.key),
                true,
                Some(body.clone()),
            )
        })
        .collect::<FuturesUnordered<_>>()
        .collect()
        .await;
    assert_eq!(tally(&answers), (5, 25));
    settle(&env).await;
    settle_app(&other).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_token_budget_under_a_burst_across_two_gateways_is_never_overspent() {
    let env = env(&[]).await;
    let other = env.second_gateway().await;
    let body = crate::limits::capped("Hi", crate::limits::MOCK_OUTPUT_TOKENS);
    let amount = 3 * crate::limits::TOKENS;
    let lim = crate::limits::limit(
        &env,
        json!({ "level": "project", "kind": "token_budget", "period": "month", "amount": amount }),
    )
    .await;
    let answers: Vec<Answer> = (0..24)
        .map(|n| {
            let app = if n % 2 == 0 { &env.app } else { &other };
            call_app(
                app,
                "/v1/messages",
                Some(&env.key),
                true,
                Some(body.clone()),
            )
        })
        .collect::<FuturesUnordered<_>>()
        .collect()
        .await;
    let (ok, busy) = tally(&answers);
    assert!(ok >= 1 && ok + busy == 24, "{ok} admitted, {busy} refused");
    settle(&env).await;
    settle_app(&other).await;
    let used = env
        .app
        .get(
            &format!(
                "{}/limits/{}",
                crate::limits::base(&env),
                lim["id"].as_str().unwrap()
            ),
            &env.owner.cookie,
        )
        .await
        .body["used"]
        .as_str()
        .unwrap()
        .parse::<i64>()
        .unwrap();
    assert!(used <= amount, "used {used} of {amount}");
    assert_eq!(
        used,
        i64::try_from(ok).unwrap() * crate::limits::TOKENS,
        "every admitted request is counted once"
    );
}
