#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::sync::Arc;

use axum::http::StatusCode;
use common::v1::{Capture, Env, call};
use kaeso_server::model_api::hooks::{Outcome, VideoCall};
use kaeso_server::services::{logs, usage};
use rust_decimal::Decimal;
use serde_json::{Value, json};

const OPENROUTER: (&str, &str, &str) = (
    "openrouter",
    "sk-or-v1-test-openrouter-credential-0004",
    "alibaba/wan-2.7",
);
// KPMR retired every Together AI video model on 2026-12-18, so the test adds its own.
const TOGETHER: (&str, &str, &str) = (
    "togetherai",
    "tgp_v1_test-credential-0003",
    "example/clip-1",
);
const XAI: (&str, &str, &str) = (
    "xai",
    "xai-test-credential-0000000000000000000000000000",
    "grok-imagine-video-1.5",
);

fn usd(s: &str) -> Decimal {
    s.parse().unwrap()
}

// A price for 1080p only, which a 720p clip doesn't match.
fn only_1080p() -> Value {
    json!({ "unit_prices": [{ "per": "second", "of": "output", "usd": "0.5", "resolution": "1080p" }] })
}

async fn env((provider, secret, model): (&str, &str, &str), extra: Value) -> Env {
    let env = common::v1::env(Some(Arc::new(Capture::default())), None).await;
    let org = &env.owner.org_id;
    let r = env
        .app
        .post(
            &format!("/orgs/{org}/credentials"),
            json!({ "provider": provider, "name": provider, "secret": secret }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{provider}: {:?}", r.body);
    let mut added = json!({ "provider": provider, "model_id": model });
    for (k, v) in extra.as_object().into_iter().flatten() {
        added[k] = v.clone();
    }
    let r = env
        .app
        .post(
            &format!("/orgs/{org}/projects/{}/models", env.project),
            added,
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{model}: {:?}", r.body);
    env
}

async fn finished(env: &Env, model: &str, seconds: &str) -> Outcome {
    finished_as(env, model, seconds, "A marble rolling").await
}

async fn finished_as(env: &Env, model: &str, seconds: &str, prompt: &str) -> Outcome {
    let r = call(
        env,
        "/v1/videos",
        Some(&env.key),
        false,
        Some(json!({ "model": model, "prompt": prompt, "seconds": seconds, "size": "1280x720" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let path = format!("/v1/videos/{}", r.json()["id"].as_str().unwrap());
    for _ in 0..2 {
        call(env, &path, Some(&env.key), false, None).await;
    }
    let done: Vec<Outcome> = env
        .outcomes()
        .await
        .into_iter()
        .filter(|o| o.video == Some(VideoCall::Completed))
        .collect();
    assert_eq!(done.len(), 1, "the job ended and was billed once");
    done.into_iter().next().unwrap()
}

fn billed(o: &Outcome) -> (Decimal, bool, &'static str) {
    (
        usage::costed(o).1,
        usage::cost_known(o),
        logs::cost_basis(o),
    )
}

#[tokio::test]
async fn openrouter_bills_its_usage_cost_when_no_catalogue_price_matches() {
    let env = env(OPENROUTER, json!({ "overrides": only_1080p() })).await;
    let o = finished(&env, OPENROUTER.2, "8").await;
    assert_eq!(
        billed(&o),
        (usd("0.5"), true, "source"),
        "OpenRouter's `usage.cost`"
    );
}

#[tokio::test]
async fn together_bills_its_outputs_cost_when_the_catalogue_has_no_price() {
    let env = env(
        TOGETHER,
        json!({
            "custom": true,
            "overrides": { "input_modalities": ["text"], "output_modalities": ["video"] }
        }),
    )
    .await;
    let o = finished(&env, TOGETHER.2, "8").await;
    assert_eq!(
        billed(&o),
        (usd("0.1"), true, "source"),
        "Together AI's `outputs.cost`"
    );
}

#[tokio::test]
async fn spacex_bills_its_cost_in_ticks_when_no_catalogue_price_matches() {
    let env = env(XAI, json!({ "overrides": only_1080p() })).await;
    let o = finished(&env, XAI.2, "8").await;
    assert_eq!(
        billed(&o),
        (usd("0.48"), true, "source"),
        "4,800,000,000 ticks of `usage.cost_in_usd_ticks` at 10^10 to the dollar"
    );
}

// SpaceX charges for a video it made and then withheld by its usage guidelines.
#[tokio::test]
async fn a_video_spacex_withholds_costs_what_a_finished_one_does() {
    let env = env(XAI, json!({})).await;
    let o = finished_as(&env, XAI.2, "8", "A marble [mock:job=withheld]").await;
    assert_eq!(
        billed(&o),
        (usd("0.84"), true, ""),
        "the 6 s SpaceX made at KPMR's $0.14 a second of 720p"
    );
    assert_eq!(o.error_kind.as_deref(), Some("content_filtered"));
}

#[tokio::test]
async fn a_catalogue_price_that_matches_wins_over_the_providers_cost() {
    let openrouter = env(OPENROUTER, json!({})).await;
    let o = finished(&openrouter, OPENROUTER.2, "8").await;
    assert_eq!(
        billed(&o),
        (usd("0.8"), true, ""),
        "8 s at KPMR's $0.10 a second, not OpenRouter's $0.50"
    );
    let spacex = env(XAI, json!({})).await;
    let o = finished(&spacex, XAI.2, "8").await;
    assert_eq!(
        billed(&o),
        (usd("0.84"), true, ""),
        "the 6 s SpaceX made at KPMR's $0.14 a second of 720p, not its $0.48"
    );
}

#[tokio::test]
async fn a_video_neither_the_catalogue_nor_its_provider_prices_has_an_unknown_cost() {
    let env = env(
        (
            "zai",
            "zai-test-credential.00000000000000000000",
            "cogvideox-3",
        ),
        json!({ "overrides": only_1080p() }),
    )
    .await;
    let o = finished(&env, "cogvideox-3", "10").await;
    assert_eq!(billed(&o), (Decimal::ZERO, false, ""));
}
