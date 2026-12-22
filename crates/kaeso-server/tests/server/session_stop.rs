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
    let env = with_request_log().await;
    assert_eq!(
        hi(&env.app, &env, Some(SESSION)).await.status,
        StatusCode::OK
    );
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
    let after = hi(&env.app, &env, Some(SESSION)).await;
    assert_eq!(after.status, StatusCode::OK, "{}", after.text());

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
    let env = with_request_log().await;
    let second = env.second_gateway().await;
    assert_eq!(
        hi(&second, &env, Some(SESSION)).await.status,
        StatusCode::OK
    );
    logged(&second).await;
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

async fn logged(app: &common::App) {
    app.state.in_flight.settled().await;
    kaeso_server::services::logs::flush_all(&app.state, Duration::from_secs(10)).await;
}

async fn with_request_log() -> Env {
    let env = common::v1::env(None, None).await;
    env.app
        .state
        .clickhouse
        .as_ref()
        .unwrap()
        .migrate(&env.app.state.pg)
        .await
        .unwrap();
    env
}

/// A Claude Code request of `session` that a source reports: Claude Code called Anthropic itself.
async fn reported(env: &Env, session: &str) {
    let r = env
        .app
        .post(
            &format!(
                "/orgs/{}/projects/{}/sources",
                env.owner.org_id, env.project
            ),
            json!({ "kind": "claude_code", "name": "laptop" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let key = r.body["key"].as_str().unwrap().to_owned();
    let at = env.app.state.clock.now().unix_timestamp_nanos().to_string();
    let attribute = |k: &str, v: &str| json!({ "key": k, "value": { "stringValue": v } });
    let body = json!({ "resourceLogs": [{
        "resource": { "attributes": [attribute("service.name", "claude-code")] },
        "scopeLogs": [{ "scope": { "name": "com.anthropic.claude_code.events" }, "logRecords": [{
            "timeUnixNano": at,
            "attributes": [
                attribute("event.name", "api_request"),
                attribute("session.id", session),
                attribute("model", "claude-haiku-4-5"),
                attribute("request_id", "req_reported_1"),
                attribute("duration_ms", "800"),
                attribute("input_tokens", "100"),
                attribute("output_tokens", "20"),
            ],
        }] }],
    }]});
    let req = Request::builder()
        .method(Method::POST)
        .uri("/ingest/otlp/v1/logs")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {key}"))
        .body(Body::from(body.to_string()))
        .unwrap();
    let (status, _, answer) = env.app.raw_bytes(req).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&answer)
    );
    logged(&env.app).await;
    let r = env
        .app
        .get(
            &format!(
                "/orgs/{}/projects/{}/logs?source=observed&client_session={session}",
                env.owner.org_id, env.project
            ),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(
        r.body["data"].as_array().map(Vec::len),
        Some(1),
        "{:?}",
        r.body
    );
}

async fn audited(env: &Env) -> Vec<String> {
    let r = env
        .app
        .get(
            &format!("/orgs/{}/audit-log", env.owner.org_id),
            &env.owner.cookie,
        )
        .await;
    r.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["action"].as_str())
        .filter(|a| a.starts_with("session."))
        .map(str::to_owned)
        .collect()
}

const NOT_CARRIED: &str = "No request of this session goes through Kaeso, so it can't stop it.";

#[tokio::test]
async fn a_session_a_source_only_reports_is_refused_a_stop_until_a_request_goes_through_kaeso() {
    let env = with_request_log().await;
    reported(&env, SESSION).await;

    for session in [SESSION, OTHER] {
        let r = stop(&env, session, json!({})).await;
        assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
        assert_eq!(r.body["error"]["type"], "session_not_carried");
        assert_eq!(r.body["error"]["message"], NOT_CARRIED);
        assert_eq!(r.body["error"]["param"], "session");
    }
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
    assert_eq!(held.body["data"], json!([]), "no hold was stored");
    assert!(
        audited(&env).await.is_empty(),
        "a refused stop isn't audited"
    );

    // The session's agent now sends its requests through Kaeso: the same id can be stopped.
    assert_eq!(
        hi(&env.app, &env, Some(SESSION)).await.status,
        StatusCode::OK
    );
    let r = stop(&env, SESSION, json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        hi(&env.app, &env, Some(SESSION)).await.status,
        StatusCode::TOO_MANY_REQUESTS
    );
}

#[tokio::test]
async fn a_stop_finds_a_sessions_request_another_gateway_logged() {
    let env = with_request_log().await;
    let second = env.second_gateway().await;
    let r = stop(&env, SESSION, json!({})).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    assert_eq!(
        hi(&second, &env, Some(SESSION)).await.status,
        StatusCode::OK
    );
    logged(&second).await;
    // Not running on this gateway, and no console watches the other's: only the log knows.
    let r = stop(&env, SESSION, json!({ "minutes": 15 })).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(audited(&env).await, ["session.stop"]);
}

#[tokio::test]
async fn a_stop_looks_back_thirty_days_for_a_request_through_kaeso() {
    let env = with_request_log().await;
    assert_eq!(
        hi(&env.app, &env, Some(SESSION)).await.status,
        StatusCode::OK
    );
    logged(&env.app).await;
    env.app.clock.advance(time::Duration::days(31));
    // The owner's console session ended with the 31 days.
    let cookie = env
        .app
        .post(
            "/auth/password",
            json!({ "email": "owner@example.com", "password": common::PASSWORD }),
            None,
        )
        .await
        .expect_status(StatusCode::OK)
        .cookie()
        .unwrap();
    let r = env
        .app
        .call(
            Method::POST,
            &path(&env, SESSION, "stop"),
            Some(json!({})),
            Some(&cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    assert_eq!(r.body["error"]["type"], "session_not_carried");
}

#[tokio::test]
async fn an_install_without_request_logs_keeps_stopping_sessions_by_id() {
    let env = common::v1::env(None, Some(&[("KAESO_CLICKHOUSE_URL", "")])).await;
    let r = stop(&env, SESSION, json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        hi(&env.app, &env, Some(SESSION)).await.status,
        StatusCode::TOO_MANY_REQUESTS
    );
}

#[tokio::test]
async fn a_session_whose_first_request_just_ended_can_be_stopped_before_its_log_is_written() {
    let env = with_request_log().await;
    assert_eq!(
        hi(&env.app, &env, Some(SESSION)).await.status,
        StatusCode::OK
    );
    env.app.state.in_flight.settled().await;
    assert!(
        !env.app.state.logs.is_empty(),
        "the request's log entry still waits to be written"
    );
    let r = stop(&env, SESSION, json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
}

#[tokio::test]
async fn the_log_records_a_stopped_sessions_refused_requests_as_session_stopped() {
    let env = common::v1::env(Some(Arc::new(Capture::default())), None).await;
    assert_eq!(
        hi(&env.app, &env, Some(SESSION)).await.status,
        StatusCode::OK
    );
    let r = stop(&env, SESSION, json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        hi(&env.app, &env, Some(SESSION)).await.status,
        StatusCode::TOO_MANY_REQUESTS
    );
    let outcomes = env.outcomes().await;
    let refused: Vec<_> = outcomes.iter().filter(|o| o.status == 429).collect();
    assert_eq!(refused.len(), 1, "{outcomes:?}");
    assert_eq!(refused[0].error_kind.as_deref(), Some("session_stopped"));
    assert_eq!(refused[0].error_message.as_deref(), Some(STOPPED));
}

// A gateway reads a stop again whenever it hears of it, also late, after the stop ended: it
// must judge the end by its own clock, as a request does, and not end a request that came after.
#[tokio::test]
async fn a_stop_heard_of_after_it_ended_leaves_a_later_request_of_the_session_alone() {
    let env = with_request_log().await;
    let second = env.second_gateway().await;
    for session in [SESSION, OTHER] {
        assert_eq!(
            hi(&env.app, &env, Some(session)).await.status,
            StatusCode::OK
        );
    }
    let r = stop(&env, SESSION, json!({ "minutes": 30 })).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    env.app.clock.advance(time::Duration::minutes(31));

    let mut gate = env.mock.gate();
    let send = |session: &'static str, text: String| {
        let router = second.router.clone();
        let req = request(&env, Some(session), &text, false);
        // Spawned, so both requests are under way before either answer is read.
        tokio::spawn(async move {
            let resp = router.oneshot(req).await.unwrap();
            let status = resp.status();
            let body = resp.into_body().collect().await.unwrap().to_bytes();
            (status, String::from_utf8_lossy(&body).into_owned())
        })
    };
    let later = send(SESSION, format!("Hi {}", gate.marker()));
    let other = send(OTHER, format!("Hi {}", gate.marker()));
    tokio::time::timeout(Duration::from_secs(20), gate.wait_for(2))
        .await
        .expect("both requests reach the provider");

    // The ended stop's news arrives again, then a stop of the other session: the second gateway
    // reads them in order, so once the other session's request ends, it has read the first one too.
    let project = common::uuid(&env.project);
    let ended = kaeso_core::limits::SessionKey::in_project(project, SESSION);
    env.app
        .state
        .valkey
        .publish_invalidation(&format!("astop:{}", ended.as_str()))
        .await
        .unwrap();
    let r = stop(&env, OTHER, json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let (status, body) = tokio::time::timeout(Duration::from_secs(20), other)
        .await
        .expect("the stop ends the other session's request")
        .unwrap();
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");

    gate.open();
    let (status, body) = later.await.unwrap();
    assert_eq!(status, StatusCode::OK, "{body}");
}

fn in_project(env: &Env, session: &str) -> kaeso_core::limits::SessionKey {
    kaeso_core::limits::SessionKey::in_project(common::uuid(&env.project), session)
}

// A Valkey that takes connections and never answers, as while one fails over.
async fn silent_valkey() -> (kaeso_store::valkey::Valkey, tokio::net::TcpListener) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("redis://{}", listener.local_addr().unwrap());
    let valkey = kaeso_store::valkey::Valkey::new(&url.into(), "kaeso-test:", None).unwrap();
    (valkey, listener)
}

#[tokio::test]
async fn a_stop_holds_when_valkey_does_not_answer_the_gateway_reading_it_again() {
    let env = with_request_log().await;
    assert_eq!(
        hi(&env.app, &env, Some(SESSION)).await.status,
        StatusCode::OK
    );
    let r = stop(&env, SESSION, json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let (silent, _listener) = silent_valkey().await;
    let state = &env.app.state;
    let key = in_project(&env, SESSION);
    state
        .caches
        .stops
        .reload(&silent, key.as_str(), &*state.clock)
        .await;
    let refused = hi(&env.app, &env, Some(SESSION)).await;
    assert_eq!(refused.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(refused.json()["error"]["message"], STOPPED);
}

#[tokio::test]
async fn a_stop_a_gateway_could_not_read_reaches_it_soon_after() {
    use kaeso_server::services::agent_protection::{Hold, Why, spawn_reload};
    let env = common::v1::env(None, None).await;
    let state = &env.app.state;
    let project = common::uuid(&env.project);
    // Stored without a word to the gateways, as when its news comes while Valkey doesn't answer.
    let store = async |session: &str| {
        let hold = Hold {
            org: project,
            project,
            session: session.to_owned(),
            action: kaeso_core::agent_protection::Action::Stop,
            until: None,
            says_until: false,
            delay: 0,
            why: Why::Person {
                user: project,
                name: "Owner".to_owned(),
            },
            at: 0,
        };
        let _: i64 = redis::cmd("HSET")
            .arg(state.valkey.key("astop"))
            .arg(in_project(&env, session).as_str())
            .arg(serde_json::to_string(&hold).unwrap())
            .query_async(&mut state.valkey.conn())
            .await
            .unwrap();
    };
    let knows = async |session: &str, within: Duration| {
        let key = in_project(&env, session);
        tokio::time::timeout(within, async {
            while state.caches.stops.get(&key, 0).is_none() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .is_ok()
    };
    store(OTHER).await;
    let shutdown = tokio_util::sync::CancellationToken::new();
    let _end = shutdown.clone().drop_guard();
    spawn_reload(state.clone(), shutdown);
    assert!(knows(OTHER, Duration::from_secs(10)).await);

    // The next regular read is 15 seconds after that one.
    store(SESSION).await;
    let (silent, _listener) = silent_valkey().await;
    state
        .caches
        .stops
        .reload(&silent, in_project(&env, SESSION).as_str(), &*state.clock)
        .await;
    assert!(knows(SESSION, Duration::from_secs(8)).await);
    let refused = hi(&env.app, &env, Some(SESSION)).await;
    assert_eq!(refused.status, StatusCode::TOO_MANY_REQUESTS);

    // A read of all stops that fails is made up for as soon.
    store("a third session").await;
    state.caches.stops.reload_all(&silent, &*state.clock).await;
    assert!(knows("a third session", Duration::from_secs(5)).await);
}

#[tokio::test]
async fn a_request_a_stop_ended_names_the_stop_also_when_it_is_over_by_then() {
    let env = common::v1::env(Some(Arc::new(Capture::default())), None).await;
    let mut gate = env.mock.gate();
    let waiting = request(&env, Some(SESSION), &format!("Hi {}", gate.marker()), false);
    let waiting = tokio::spawn(env.app.router.clone().oneshot(waiting));
    tokio::time::timeout(Duration::from_secs(20), gate.wait_for(1))
        .await
        .expect("the request reaches the provider");
    let steps = env.mock.gate();
    steps.step();
    let streaming = request(
        &env,
        Some(SESSION),
        &format!("Hi {}", steps.steps_marker()),
        true,
    );
    let resp = env.app.router.clone().oneshot(streaming).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let mut stream = resp.into_body();
    common::v1::read_until(&mut stream, "event: message_start").await;

    // The stop's time runs out in the very step that ends the requests, before either replies.
    let mut stopping = std::pin::pin!(stop(&env, SESSION, json!({ "minutes": 1 })));
    let mut over = false;
    let r = std::future::poll_fn(|cx| {
        let polled = stopping.as_mut().poll(cx);
        if !over && !env.app.state.caches.stops.is_empty() {
            env.app.clock.advance(time::Duration::minutes(2));
            over = true;
        }
        polled
    })
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert!(over);

    let names_it = "Session stopped: Owner stopped it; it goes on at ";
    let resp = waiting.await.unwrap().unwrap();
    let status = resp.status();
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    let body = String::from_utf8_lossy(&body);
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert!(body.contains(names_it), "{body}");
    let rest = stream.collect().await.unwrap().to_bytes();
    let rest = String::from_utf8_lossy(&rest);
    assert!(rest.contains("event: error"), "{rest}");
    assert!(rest.contains(names_it), "{rest}");
    gate.open();
    steps.finish();

    let outcomes = env.outcomes().await;
    let ended = outcomes
        .iter()
        .filter(|o| o.status == 429 && o.error_kind.as_deref() == Some("session_stopped"))
        .count();
    assert_eq!(ended, 2, "{outcomes:?}");
}

#[tokio::test]
async fn a_request_a_stop_ended_names_the_stop_also_when_it_is_lifted_by_then() {
    let env = common::v1::env(None, None).await;
    let mut gate = env.mock.gate();
    let text = format!("Hi {}", gate.marker());
    let mut waiting = std::pin::pin!(env.app.router.clone().oneshot(request(
        &env,
        Some(SESSION),
        &text,
        false
    )));
    tokio::select! {
        resp = &mut waiting => panic!("answered early: {resp:?}"),
        () = gate.wait_for(1) => {}
    }
    // Nothing runs the request until the session was stopped and goes on again.
    let r = stop(&env, SESSION, json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let r = resume(&env, SESSION).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let resp = waiting.await.unwrap();
    let status = resp.status();
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    let body = String::from_utf8_lossy(&body);
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
    assert!(body.contains(STOPPED), "{body}");
    gate.open();
}

#[tokio::test]
async fn a_stop_holds_when_a_read_begun_before_it_comes_back_after_it() {
    let env = common::v1::env(None, None).await;
    let state = &env.app.state;
    let mut reading = Box::pin(state.caches.stops.reload_all(&state.valkey, &*state.clock));
    // Sends the read, which Valkey then answers before it knows of the stop.
    assert!(futures::poll!(&mut reading).is_pending());
    let r = stop(&env, SESSION, json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    reading.await;
    assert!(
        state
            .caches
            .stops
            .get(&in_project(&env, SESSION), 0)
            .is_some()
    );
}

#[tokio::test]
async fn the_log_names_the_stop_that_ended_a_request_whose_app_left_before_the_reply() {
    let env = common::v1::env(Some(Arc::new(Capture::default())), None).await;
    let mut gate = env.mock.gate();
    let text = format!("Hi {}", gate.marker());
    let mut waiting = Box::pin(env.app.router.clone().oneshot(request(
        &env,
        Some(SESSION),
        &text,
        false,
    )));
    tokio::select! {
        resp = &mut waiting => panic!("answered early: {resp:?}"),
        () = gate.wait_for(1) => {}
    }
    let r = stop(&env, SESSION, json!({})).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    drop(waiting);
    gate.open();
    let outcomes = env.outcomes().await;
    let ended = outcomes.first().expect("the request is logged");
    assert_eq!(ended.status, 429);
    assert_eq!(ended.error_kind.as_deref(), Some("session_stopped"));
    assert_eq!(ended.error_message.as_deref(), Some(STOPPED));
}
