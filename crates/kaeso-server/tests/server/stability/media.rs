use axum::http::StatusCode;
use kaeso_server::model_api::hooks::{GaveUp, GenerationCall, Outcome, VideoCall};
use kaeso_server::services::usage::{Price, media_sums};
use serde_json::{Value, json};

use crate::common::kpmr_says;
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
    // Not while it may be this server's clock that is a day ahead.
    run_media_jobs(env).await;
    assert_eq!(ends(env).await.len(), 0, "nobody has said the time yet");
    let state = &env.app.state;
    let now = state.clock.now();
    kpmr_says(state, now - time::Duration::days(1));
    run_media_jobs(env).await;
    assert_eq!(ends(env).await.len(), 0, "KPMR says it is a day earlier");
    kpmr_says(state, now);
    run_media_jobs(env).await;
}

// Started in the Playground, whose answers carry `kaeso-cost` once the job has ended.
async fn start_in_playground(env: &Env, prompt: &str) -> String {
    let r = env
        .app
        .post(
            &format!("{}/playground/videos", project_path(env)),
            video(prompt, "8"),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body["id"].as_str().unwrap().to_owned()
}

async fn shown_in_playground(env: &Env, id: &str) -> (Value, Option<String>) {
    let r = env
        .app
        .get(
            &format!("{}/playground/videos/{id}", project_path(env)),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let cost = r
        .headers
        .get("kaeso-cost")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    (r.body, cost)
}

fn project_path(env: &Env) -> String {
    format!("/orgs/{}/projects/{}", env.owner.org_id, env.project)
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

// What a video Kaeso ended cost: nothing when its provider still made it, unknown when the
// provider couldn't be asked, as the Playground shows it.
#[tokio::test]
async fn a_video_kaeso_ends_costs_nothing_when_its_provider_still_ran_it_and_is_unknown_when_unasked()
 {
    let env = charged_env().await;
    at_noon(&env);
    let running = start_in_playground(&env, "A lake [mock:job=running]").await;
    let unasked = start_in_playground(&env, "A pond [mock:job=unanswered]").await;
    let started = create(&env, video("A river [mock:job=unanswered]", "8")).await;
    assert_eq!(started.status, StatusCode::OK, "{}", started.text());
    let id = started.json()["id"].as_str().unwrap().to_owned();
    a_day_later(&env).await;

    let (job, cost) = shown_in_playground(&env, &running).await;
    assert_eq!(
        (job["status"].as_str(), job["error"]["code"].as_str()),
        (Some("failed"), Some("expired")),
        "{job}"
    );
    assert_eq!(cost.as_deref(), Some("0"));
    let (job, cost) = shown_in_playground(&env, &unasked).await;
    assert_eq!(job["error"]["code"], "expired", "{job}");
    assert_eq!(cost.as_deref(), Some("unknown"));
    let shown = retrieve(&env, &id).await;
    assert_eq!(shown.json()["status"], "failed", "{}", shown.text());
    assert_eq!(shown.json()["error"]["code"], "expired");
    let ended = ends(&env).await;
    assert_eq!(ended.len(), 3, "{ended:?}");
    let unpriced: Vec<&Outcome> = ended
        .iter()
        .filter(|o| !kaeso_server::services::usage::cost_known(o))
        .collect();
    assert_eq!(unpriced.len(), 2, "{ended:?}");
    for end in unpriced {
        assert_eq!(end.video, Some(VideoCall::Expired(GaveUp::Unasked)));
        assert_eq!(media_sums(end, Price::of(end)).unpriced, 1);
    }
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
