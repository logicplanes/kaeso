use axum::http::StatusCode;
use kaeso_server::model_api::hooks::{GaveUp, GenerationCall, Outcome, VideoCall};
use serde_json::{Value, json};

use crate::common::v1::Env;
use crate::images::{flows, start, with_elevenlabs};
use crate::videos::{at_noon, charged_env, create, retrieve, run_media_jobs};

fn video(prompt: &str, seconds: &str) -> Value {
    json!({ "model": "grok-imagine-video-1.5", "prompt": prompt, "seconds": seconds, "size": "1280x720" })
}

// A spend budget that never resets, so a hold still counts a day later.
async fn hard_budget(env: &Env, amount: &str) {
    let r = env
        .app
        .post(
            &format!(
                "/orgs/{}/projects/{}/limits",
                env.owner.org_id, env.project
            ),
            json!({ "level": "project", "kind": "spend_budget", "period": "total", "amount": amount }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
}

async fn ends(env: &Env) -> Vec<Outcome> {
    env.outcomes()
        .await
        .into_iter()
        .filter(|o| {
            matches!(o.video, Some(VideoCall::Completed | VideoCall::Expired(_)))
                || matches!(
                    o.generation,
                    Some(GenerationCall::Completed | GenerationCall::Expired(_))
                )
        })
        .collect()
}

async fn a_day_later(env: &Env) {
    env.app.clock.advance(time::Duration::minutes(2));
    run_media_jobs(env).await;
    env.app.clock.advance(time::Duration::days(1));
    run_media_jobs(env).await;
}

// A job whose provider never says it ended, or can't be asked, may not stay "running" forever:
// a day after it started Kaeso ends it, with what its provider billed, and lets go of its hold.
#[tokio::test]
async fn a_video_its_provider_never_finishes_ends_as_failed_a_day_later_and_lets_go_of_its_hold() {
    let env = charged_env().await;
    at_noon(&env);
    hard_budget(&env, "2.5").await;
    let started = create(&env, video("A lake [mock:job=running]", "8")).await;
    assert_eq!(started.status, StatusCode::OK, "{}", started.text());
    let id = started.json()["id"].as_str().unwrap().to_owned();
    assert_eq!(
        create(&env, video("A lake", "4")).await.status,
        StatusCode::TOO_MANY_REQUESTS,
        "the running video holds its dearest case"
    );
    a_day_later(&env).await;

    let shown = retrieve(&env, &id).await;
    assert_eq!(shown.json()["status"], "failed", "{}", shown.text());
    assert_eq!(shown.json()["error"]["code"], "expired");
    assert_eq!(
        shown
            .headers
            .get("kaeso-cost")
            .and_then(|v| v.to_str().ok()),
        Some("0"),
        "a job its provider never finished cost nothing"
    );
    let [end] = &ends(&env).await[..] else {
        panic!("one end: {:?}", ends(&env).await);
    };
    assert_eq!(end.video, Some(VideoCall::Expired(GaveUp::StillRunning)));
    assert_eq!(end.status, 504);
    assert_eq!(
        kaeso_server::services::logs::endpoint(end),
        "videos/expired"
    );
    assert!(kaeso_server::services::usage::cost_known(end));
    assert!(kaeso_server::services::usage::costed(end).1.is_zero());
    let after = create(&env, video("A lake", "4")).await;
    assert_eq!(
        after.status,
        StatusCode::OK,
        "its hold is let go: {}",
        after.text()
    );
    env.app.clock.advance(time::Duration::minutes(2));
    run_media_jobs(&env).await;
    assert_eq!(
        ends(&env)
            .await
            .iter()
            .filter(|o| matches!(o.video, Some(VideoCall::Expired(_))))
            .count(),
        1,
        "ended once"
    );
}

#[tokio::test]
async fn a_video_whose_provider_cannot_be_asked_ends_a_day_later_with_its_cost_unknown() {
    let env = charged_env().await;
    at_noon(&env);
    let started = create(&env, video("A lake [mock:job=unanswered]", "8")).await;
    assert_eq!(started.status, StatusCode::OK, "{}", started.text());
    let id = started.json()["id"].as_str().unwrap().to_owned();
    a_day_later(&env).await;

    let shown = retrieve(&env, &id).await;
    assert_eq!(shown.json()["status"], "failed", "{}", shown.text());
    assert_eq!(shown.json()["error"]["code"], "expired");
    assert_eq!(
        shown
            .headers
            .get("kaeso-cost")
            .and_then(|v| v.to_str().ok()),
        Some("unknown")
    );
    let [end] = &ends(&env).await[..] else {
        panic!("one end: {:?}", ends(&env).await);
    };
    assert_eq!(end.video, Some(VideoCall::Expired(GaveUp::Unasked)));
    assert!(!kaeso_server::services::usage::cost_known(end));
    assert_eq!(kaeso_server::services::usage::media_sums(end).unpriced, 1);
}

#[tokio::test]
async fn an_image_generation_elevenlabs_never_finishes_ends_as_failed_a_day_later() {
    let env = charged_env().await;
    with_elevenlabs(&env).await;
    at_noon(&env);
    let id = start(&env, "A lighthouse [mock:job=running]").await;
    a_day_later(&env).await;

    let r = flows(
        &env,
        "GET",
        &format!("/v1/flows/image/{id}"),
        &env.key,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.json()["status"], "failed");
    assert_eq!(r.json()["failure_reason"], "timeout");
    let [end] = &ends(&env).await[..] else {
        panic!("one end: {:?}", ends(&env).await);
    };
    assert_eq!(
        end.generation,
        Some(GenerationCall::Expired(GaveUp::StillRunning))
    );
    assert_eq!(
        kaeso_server::services::logs::endpoint(end),
        "flows/image/expired"
    );
    assert!(kaeso_server::services::usage::costed(end).1.is_zero());
}
