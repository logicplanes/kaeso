#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::v1::{Answer, Capture, Env};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

const SESSION: &str = "4e1f7a1c-2b3d-4c5e-8f9a-0b1c2d3e4f5a";
const OTHER: &str = "9a8b7c6d-5e4f-4a3b-8c2d-1e0f9a8b7c6d";

fn path(env: &Env, session: &str, what: &str) -> String {
    format!(
        "/orgs/{}/projects/{}/sessions/{session}/{what}",
        env.owner.org_id, env.project
    )
}

async fn stop(env: &Env, session: &str, body: Value) -> common::Resp {
    env.app
        .call(
            Method::POST,
            &path(env, session, "stop"),
            Some(body),
            Some(&env.owner.cookie),
        )
        .await
}

async fn resume(env: &Env, session: &str) -> common::Resp {
    env.app
        .call(
            Method::POST,
            &path(env, session, "resume"),
            Some(json!({})),
            Some(&env.owner.cookie),
        )
        .await
}

fn request(env: &Env, session: Option<&str>, text: &str, stream: bool) -> Request<Body> {
    let mut body = common::v1::messages("claude-haiku-4-5", text);
    if stream {
        body["stream"] = json!(true);
    }
    let mut req = Request::builder()
        .uri("/v1/messages")
        .method("POST")
        .header("x-api-key", &env.key)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json");
    if let Some(s) = session {
        req = req.header("x-claude-code-session-id", s);
    }
    req.body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap()
}

async fn hi(app: &common::App, env: &Env, session: Option<&str>) -> Answer {
    let resp = app
        .router
        .clone()
        .oneshot(request(env, session, "Hi", false))
        .await
        .unwrap();
    let status = resp.status();
    let headers = resp.headers().clone();
    let body = resp
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec();
    Answer {
        status,
        headers,
        body,
    }
}

const STOPPED: &str = "Session stopped: Owner stopped it; start a new session.";

#[tokio::test]
async fn a_stopped_session_is_refused_and_only_it() {
    let env = common::v1::env(None, None).await;
    assert_eq!(
        hi(&env.app, &env, Some(SESSION)).await.status,
        StatusCode::OK
    );
    let r = stop(&env, SESSION, json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["session_id"], SESSION);
    assert_eq!(r.body["action"], "stop");
    assert_eq!(r.body["by"], "person");
    assert_eq!(r.body["stopped_by"], "Owner");
    assert!(r.body["until"].is_string(), "{:?}", r.body);

    let refused = hi(&env.app, &env, Some(SESSION)).await;
    assert_eq!(
        refused.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{}",
        refused.text()
    );
    assert_eq!(refused.json()["error"]["message"], STOPPED);
    assert!(refused.header("retry-after").is_none());
    // Another session of the same key, and a request in no session, go on.
    assert_eq!(hi(&env.app, &env, Some(OTHER)).await.status, StatusCode::OK);
    assert_eq!(hi(&env.app, &env, None).await.status, StatusCode::OK);

    let held = env
        .app
        .get(
            &format!(
                "/orgs/{}/projects/{}/sessions/held",
                env.owner.org_id, env.project
            ),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(held.status, StatusCode::OK, "{:?}", held.body);
    let data = held.body["data"].as_array().unwrap();
    assert_eq!(data.len(), 1);
    assert_eq!(data[0]["session_id"], SESSION);

    let r = resume(&env, SESSION).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["resumed"], true);
    assert_eq!(
        hi(&env.app, &env, Some(SESSION)).await.status,
        StatusCode::OK
    );
    let again = resume(&env, SESSION).await;
    assert_eq!(again.status, StatusCode::NOT_FOUND, "{:?}", again.body);

    let audit = env
        .app
        .get(
            &format!("/orgs/{}/audit-log", env.owner.org_id),
            &env.owner.cookie,
        )
        .await;
    let actions: Vec<&str> = audit.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["action"].as_str())
        .filter(|a| a.starts_with("session."))
        .collect();
    assert_eq!(actions, ["session.resume", "session.stop"]);
}

#[tokio::test]
async fn a_stop_for_some_minutes_ends_by_itself() {
    let env = common::v1::env(None, None).await;
    let r = stop(&env, SESSION, json!({ "minutes": 30 })).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert!(r.body["until"].is_string());
    let refused = hi(&env.app, &env, Some(SESSION)).await;
    assert_eq!(refused.status, StatusCode::TOO_MANY_REQUESTS);
    let message = refused.json()["error"]["message"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        message.starts_with("Session stopped: Owner stopped it; it goes on at "),
        "{message}"
    );
    assert!(message.ends_with(", or start a new session."), "{message}");
    env.app.clock.advance(time::Duration::minutes(31));
    assert_eq!(
        hi(&env.app, &env, Some(SESSION)).await.status,
        StatusCode::OK
    );

    for (body, param) in [
        (json!({ "minutes": 0 }), "minutes"),
        (json!({ "minutes": 10_081 }), "minutes"),
    ] {
        let r = stop(&env, SESSION, body).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
        assert_eq!(r.body["error"]["param"], param);
    }
    let long = "x".repeat(129);
    let r = stop(&env, &long, json!({})).await;
    assert_eq!(r.body["error"]["param"], "session", "{:?}", r.body);
}

#[tokio::test]
async fn a_stop_ends_the_sessions_waiting_request_with_its_refusal() {
    let env = common::v1::env(Some(Arc::new(Capture::default())), None).await;
    let mut gate = env.mock.gate();
    let text = format!("Hi {}", gate.marker());
    let waiting = async {
        let resp = env
            .app
            .router
            .clone()
            .oneshot(request(&env, Some(SESSION), &text, false))
            .await
            .unwrap();
        let status = resp.status();
        let body = resp.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice::<Value>(&body).unwrap())
    };
    let other_text = format!("Hi {}", gate.marker());
    let other = async {
        env.app
            .router
            .clone()
            .oneshot(request(&env, Some(OTHER), &other_text, false))
            .await
            .unwrap()
            .status()
    };
    let stopping = async {
        gate.wait_for(2).await;
        let r = stop(&env, SESSION, json!({})).await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        // The other session's request still waits for its reply, then gets it.
        tokio::time::sleep(Duration::from_millis(50)).await;
        gate.open();
    };
    let ((status, body), other, ()) = tokio::join!(waiting, other, stopping);
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert_eq!(body["error"]["message"], STOPPED);
    assert_eq!(other, StatusCode::OK);

    let outcomes = env.outcomes().await;
    let ended = outcomes
        .iter()
        .find(|o| o.status == 429 && o.error_kind.as_deref() == Some("session_stopped"));
    assert!(ended.is_some(), "{outcomes:?}");
}

#[tokio::test]
async fn a_stop_ends_the_sessions_stream_with_the_formats_error_event() {
    let env = common::v1::env(None, None).await;
    let gate = env.mock.gate();
    gate.step();
    let text = format!("Hi {}", gate.steps_marker());
    let resp = env
        .app
        .router
        .clone()
        .oneshot(request(&env, Some(SESSION), &text, true))
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let mut body = resp.into_body();
    common::v1::read_until(&mut body, "event: message_start").await;
    let r = stop(&env, SESSION, json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let mut rest = String::new();
    while let Some(frame) = body.frame().await {
        if let Ok(data) = frame.unwrap().into_data() {
            rest.push_str(&String::from_utf8_lossy(&data));
        }
    }
    assert!(rest.contains("event: error"), "{rest}");
    assert!(rest.contains(STOPPED), "{rest}");
    assert!(!rest.contains("message_stop"), "{rest}");
    gate.finish();
}

#[tokio::test]
async fn a_stop_reaches_every_gateway() {
    let env = common::v1::env(None, None).await;
    let second = env.second_gateway().await;
    assert_eq!(
        hi(&second, &env, Some(SESSION)).await.status,
        StatusCode::OK
    );
    let r = stop(&env, SESSION, json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let mut refused = false;
    for _ in 0..200 {
        if hi(&second, &env, Some(SESSION)).await.status == StatusCode::TOO_MANY_REQUESTS {
            refused = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(refused, "the second gateway never heard of the stop");
    assert_eq!(hi(&second, &env, Some(OTHER)).await.status, StatusCode::OK);
    let r = resume(&env, SESSION).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let mut went_on = false;
    for _ in 0..200 {
        if hi(&second, &env, Some(SESSION)).await.status == StatusCode::OK {
            went_on = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(went_on, "the second gateway never heard of the resume");
}
