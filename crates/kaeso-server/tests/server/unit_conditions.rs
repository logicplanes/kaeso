#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use axum::http::StatusCode;
use common::v1::{Capture, Env, call};
use kaeso_server::model_api::hooks::{Outcome, VideoCall};
use rust_decimal::Decimal;
use serde_json::{Value, json};

const VERCEL_SECRET: &str = "vck_test-vercel-credential-0007";
const GOOGLE_SECRET: &str = "AIzaSyTestGoogleUnitPricesCredential0000";
const RECRAFT: &str = "recraft/recraft-v3";
const OMNI: &str = "gemini-omni-1.2-flash";

fn usd(s: &str) -> Decimal {
    s.parse().unwrap()
}

async fn env() -> Env {
    let env = common::v1::env(Some(std::sync::Arc::new(Capture::default())), None).await;
    let org = &env.owner.org_id;
    for (provider, secret) in [("vercel", VERCEL_SECRET), ("google", GOOGLE_SECRET)] {
        let r = env
            .app
            .post(
                &format!("/orgs/{org}/credentials"),
                json!({ "provider": provider, "name": provider, "secret": secret }),
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{provider}: {:?}", r.body);
    }
    for (provider, model, overrides) in [
        (
            "vercel",
            RECRAFT,
            json!({ "unit_prices": [
                { "per": "image", "of": "output", "usd": "0.04" },
                { "per": "image", "of": "output", "usd": "0.08", "style": "vector_illustration" },
            ] }),
        ),
        (
            "google",
            OMNI,
            json!({
                "input_price": "1.5",
                "output_price": "9",
                "unit_prices": [
                    { "per": "million_video_tokens", "of": "output", "usd": "12", "input_video": false },
                    { "per": "million_video_tokens", "of": "output", "usd": "4.3", "input_video": true },
                ],
            }),
        ),
    ] {
        let r = env
            .app
            .post(
                &format!("/orgs/{org}/projects/{}/models", env.project),
                json!({ "provider": provider, "model_id": model, "overrides": overrides }),
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{model}: {:?}", r.body);
    }
    env
}

async fn last(env: &Env) -> Outcome {
    env.outcomes().await.into_iter().last().unwrap()
}

async fn logged(env: &Env, o: &Outcome) -> Value {
    let state = &env.app.state;
    state
        .clickhouse
        .as_ref()
        .unwrap()
        .migrate(&state.pg)
        .await
        .unwrap();
    kaeso_server::services::logs::record(state, o).await;
    kaeso_server::services::logs::flush_all(state, std::time::Duration::from_secs(10)).await;
    let r = env
        .app
        .get(
            &format!(
                "/orgs/{}/projects/{}/logs/{}",
                env.owner.org_id, env.project, o.request_id
            ),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body
}

#[tokio::test]
async fn a_recraft_style_named_in_vercels_provider_options_costs_its_own_price() {
    let env = env().await;
    let draw = |options: Value| {
        let mut body = json!({ "model": RECRAFT, "prompt": "A fox in flat colours" });
        if !options.is_null() {
            body["providerOptions"] = options;
        }
        body
    };
    let vector = json!({ "recraft": { "style": "vector_illustration" } });
    let r = call(
        &env,
        "/v1/images/generations",
        Some(&env.key),
        false,
        Some(draw(vector.clone())),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let sent = env.mock.last().unwrap();
    assert_eq!(sent.path, "/v1/images/generations");
    assert_eq!(
        sent.json()["providerOptions"],
        vector,
        "Vercel gets the style as the app sent it"
    );
    let o = last(&env).await;
    let media = o.media.clone().unwrap();
    assert_eq!(media.style.as_deref(), Some("vector_illustration"));
    assert!(media.output_images > 0);
    let images = Decimal::from(media.output_images);
    let cost = kaeso_server::services::usage::costed(&o).1;
    assert_eq!(cost, images * usd("0.08"));
    let log = logged(&env, &o).await;
    assert_eq!(log["media"]["detail"], "vector_illustration");
    assert_eq!(
        (log["cost"].as_str().map(usd), &log["cost_known"]),
        (Some(cost), &json!(true)),
        "the request log shows the cost that was billed"
    );

    let r = call(
        &env,
        "/v1/images/generations",
        Some(&env.key),
        false,
        Some(draw(Value::Null)),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let o = last(&env).await;
    assert_eq!(o.media.clone().unwrap().style, None);
    assert_eq!(
        kaeso_server::services::usage::costed(&o).1,
        images * usd("0.04")
    );
}

#[tokio::test]
async fn a_video_priced_by_its_tokens_is_billed_by_the_tokens_its_provider_reports() {
    let env = env().await;
    let r = call(
        &env,
        "/v1/videos",
        Some(&env.key),
        false,
        Some(json!({ "model": OMNI, "prompt": "A marble rolling", "seconds": "8", "size": "1280x720" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let id = r.json()["id"].as_str().unwrap().to_owned();
    let path = format!("/v1/videos/{id}");
    for _ in 0..2 {
        call(&env, &path, Some(&env.key), false, None).await;
    }
    let done: Vec<Outcome> = env
        .outcomes()
        .await
        .into_iter()
        .filter(|o| o.video == Some(VideoCall::Completed))
        .collect();
    assert_eq!(done.len(), 1, "the job ended and was billed once");
    let o = &done[0];
    let media = o.media.clone().unwrap();
    assert_eq!((media.video_tokens, media.input_video), (28_832, false));
    let usage = o.usage.as_ref().unwrap();
    assert_eq!(
        (usage.output_tokens, usage.reasoning_tokens),
        (29_285, Some(453))
    );
    assert_eq!(
        kaeso_server::services::usage::costed(o).1,
        usd("0.3501"),
        "(28,832 video tokens × $12 + 453 thinking tokens × $9 + 26 input tokens × $1.50) / 1M \
         = (345,984 + 4,077 + 39) / 1M"
    );
    assert!(kaeso_server::services::usage::cost_known(o));
}
