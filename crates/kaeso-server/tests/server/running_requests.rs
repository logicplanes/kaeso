#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::collections::HashSet;
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::common::v1::{Env, env, hold_back_the_end, messages, open_stream, read_until};
use crate::common::{self, App, ORIGIN};
use kaeso_server::services::running::{MAX_WATCHERS, publish};

struct Events {
    body: Body,
    buf: String,
}

impl Events {
    async fn next(&mut self) -> Option<(String, Value)> {
        loop {
            if let Some(end) = self.buf.find("\n\n") {
                let frame: String = self.buf.drain(..end + 2).collect();
                let mut kind = None;
                let mut data = None;
                for line in frame.lines() {
                    if let Some(k) = line.strip_prefix("event: ") {
                        kind = Some(k.to_owned());
                    } else if let Some(d) = line.strip_prefix("data: ") {
                        data = Some(serde_json::from_str::<Value>(d).unwrap());
                    }
                }
                if let (Some(kind), Some(data)) = (kind, data) {
                    assert_eq!(data["kind"], kind.as_str());
                    return Some((kind, data));
                }
                continue;
            }
            let frame = tokio::time::timeout(Duration::from_secs(10), self.body.frame())
                .await
                .unwrap()?
                .unwrap();
            if let Ok(data) = frame.into_data() {
                self.buf.push_str(std::str::from_utf8(&data).unwrap());
            }
        }
    }

    async fn until(&mut self, mut found: impl FnMut(&Value) -> bool) -> Value {
        loop {
            let (_, event) = self.next().await.unwrap();
            if found(&event) {
                return event;
            }
        }
    }
}

fn running_path(env: &Env, query: &str) -> String {
    format!(
        "/platform/v1/orgs/{}/projects/{}/logs/running{query}",
        env.owner.org_id, env.project
    )
}

async fn open(app: &App, path: &str, cookie: &str) -> (StatusCode, axum::http::HeaderMap, Events) {
    let req = Request::builder()
        .uri(path)
        .header(header::COOKIE, format!("__Host-kaeso_session={cookie}"))
        .header(header::ORIGIN, ORIGIN)
        .body(Body::empty())
        .unwrap();
    let resp = app.router.clone().oneshot(req).await.unwrap();
    let (status, headers) = (resp.status(), resp.headers().clone());
    (
        status,
        headers,
        Events {
            body: resp.into_body(),
            buf: String::new(),
        },
    )
}

async fn watch(env: &Env, query: &str) -> Events {
    let (status, headers, mut events) =
        open(&env.app, &running_path(env, query), &env.owner.cookie).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers[header::CONTENT_TYPE],
        "text/event-stream; charset=utf-8"
    );
    assert_eq!(headers[header::CACHE_CONTROL], "no-cache");
    assert!(headers.get(header::CONTENT_ENCODING).is_none());
    let (kind, first) = events.next().await.unwrap();
    assert_eq!(kind, "snapshot");
    assert!(first["progress"].as_array().unwrap().is_empty());
    events
        .buf
        .insert_str(0, &format!("event: snapshot\ndata: {first}\n\n"));
    events
}

fn has(list: &Value, id: &str) -> Option<Value> {
    list.as_array()?.iter().find(|r| r["id"] == id).cloned()
}

fn streaming(mut body: Value) -> Value {
    body["stream"] = json!(true);
    body
}

#[tokio::test]
async fn a_console_sees_a_stream_run_count_its_output_and_end_with_its_status() {
    let env = env(None, None).await;
    let mut events = watch(&env, "").await;
    let (_, first) = events.next().await.unwrap();
    assert_eq!(
        (
            first["total"].as_u64(),
            first["running"].as_array().unwrap().len()
        ),
        (Some(0), 0)
    );

    let gate = hold_back_the_end(&env, "anthropic_messages", "text-simple");
    let text = format!("Hi {}", gate.steps_marker());
    let (id, mut body) = open_stream(
        &env,
        "/v1/messages",
        true,
        &streaming(messages("claude-haiku-4-5", &text)),
    )
    .await;
    let started = events.until(|e| has(&e["running"], &id).is_some()).await;
    let r = has(&started["running"], &id).unwrap();
    assert_eq!(r["model"], "claude-haiku-4-5");
    assert_eq!(r["provider"], "anthropic");
    assert_eq!(r["endpoint"], "messages");
    assert_eq!(r["ingress_dialect"], "anthropic_messages");
    assert_eq!(r["stream"], true);
    assert_eq!(r["source"], "api");
    assert_eq!(r["principal_kind"], "user");
    assert!(r["key_id"].as_str().unwrap().starts_with("key_"));
    assert!(r["input_tokens"].as_u64().unwrap() > 0);
    assert_eq!(started["total"], 1);
    assert!(r.get("content").is_none() && r.get("messages").is_none());

    // The stream may have written its first output before the console's next tick.
    if r["output_tokens"] == 0 {
        events
            .until(|e| {
                let tokens = has(&e["running"], &id)
                    .or_else(|| has(&e["progress"], &id))
                    .and_then(|r| r["output_tokens"].as_u64());
                tokens.is_some_and(|t| t > 0)
            })
            .await;
    }
    let streamed = env.app.state.running.project(
        common::uuid(&env.owner.org_id),
        common::uuid(&env.project),
        Instant::now(),
    );
    assert_eq!(streamed.len(), 1);
    assert_eq!(
        streamed[0].phase,
        kaeso_server::services::running::Phase::Streaming
    );
    assert!(streamed[0].first_output_ms.is_some());

    gate.finish();
    read_until(&mut body, "event: message_stop").await;
    while body.frame().await.is_some() {}
    let ended = events.until(|e| has(&e["ended"], &id).is_some()).await;
    let end = has(&ended["ended"], &id).unwrap();
    assert_eq!(end["status"], 200);
    assert!(end["duration_ms"].as_u64().is_some());
    assert_eq!(ended["total"], 0);
    assert!(env.app.state.running.is_empty());
}

#[tokio::test]
async fn a_request_the_app_leaves_ends_as_left() {
    let env = env(None, None).await;
    let mut events = watch(&env, "").await;
    let gate = env.mock.gate();
    gate.step();
    let text = format!("Hi {}", gate.steps_marker());
    let (id, mut body) = open_stream(
        &env,
        "/v1/messages",
        true,
        &streaming(messages("claude-haiku-4-5", &text)),
    )
    .await;
    events.until(|e| has(&e["running"], &id).is_some()).await;
    read_until(&mut body, "event: message_start").await;
    drop(body);
    let ended = events.until(|e| has(&e["ended"], &id).is_some()).await;
    assert_eq!(has(&ended["ended"], &id).unwrap()["status"], 499);
    assert!(env.app.state.running.is_empty());
    gate.finish();
}

#[tokio::test]
async fn a_request_that_ran_between_two_events_is_still_told_with_its_status() {
    let env = env(None, None).await;
    let mut events = watch(&env, "").await;
    let refused = common::v1::call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("no-such-model", "Hi")),
    )
    .await;
    assert_eq!(refused.status, StatusCode::NOT_FOUND);
    let id = refused.header("kaeso-request-id").unwrap().to_owned();
    let ended = events.until(|e| has(&e["ended"], &id).is_some()).await;
    assert_eq!(has(&ended["ended"], &id).unwrap()["status"], 404);

    let answered = common::v1::call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("claude-haiku-4-5", "Hi")),
    )
    .await;
    assert_eq!(answered.status, StatusCode::OK);
    let id = answered.header("kaeso-request-id").unwrap().to_owned();
    let ended = events.until(|e| has(&e["ended"], &id).is_some()).await;
    assert_eq!(has(&ended["ended"], &id).unwrap()["status"], 200);
}

#[tokio::test]
async fn the_request_logs_filters_and_rights_apply() {
    let env = env(None, None).await;
    let gate = hold_back_the_end(&env, "anthropic_messages", "text-simple");
    let text = format!("Hi {}", gate.steps_marker());
    let (id, body) = open_stream(
        &env,
        "/v1/messages",
        true,
        &streaming(messages("claude-haiku-4-5", &text)),
    )
    .await;

    for (query, shown) in [
        ("?model=claude-haiku-4-5&provider=anthropic", 1),
        ("?endpoint=messages&stream=true&source=api", 1),
        ("?model=gpt-4o", 0),
        ("?status=200", 0),
        ("?failed=true", 0),
        ("?stream=false", 0),
    ] {
        let mut events = watch(&env, query).await;
        let (_, first) = events.next().await.unwrap();
        assert_eq!(first["total"], shown, "{query}");
        assert_eq!(
            has(&first["running"], &id).is_some(),
            shown == 1,
            "{query}: {first}"
        );
    }
    let (status, _, _) = open(
        &env.app,
        &running_path(&env, "?model=gpt-4o&provider=not+a+provider"),
        &env.owner.cookie,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "the request log's own checks apply"
    );

    let (outsider, _) = common::join(
        &env.app,
        &env.owner,
        json!({ "email": "lin@example.com", "role": "member", "project_roles": [] }),
        "Lin",
    )
    .await;
    let logs = env
        .app
        .get(
            &format!("/orgs/{}/projects/{}/logs", env.owner.org_id, env.project),
            &outsider,
        )
        .await;
    assert!(logs.status.is_client_error(), "{:?}", logs.body);
    let (status, _, _) = open(&env.app, &running_path(&env, ""), &outsider).await;
    assert_eq!(
        status, logs.status,
        "running requests have the request log's rights"
    );

    let (viewer, _) = common::join_first_project(
        &env.app,
        &env.owner,
        json!({ "email": "ada@example.com", "role": "member" }),
        "Ada",
    )
    .await;
    let mine = env
        .app
        .get(
            &format!(
                "/orgs/{}/projects/{}/my-rights",
                env.owner.org_id, env.project
            ),
            &viewer,
        )
        .await;
    let reads_logs = mine.body["rights"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["right"] == "logs.metadata.view");
    let (status, _, _) = open(&env.app, &running_path(&env, ""), &viewer).await;
    assert_eq!(status == StatusCode::OK, reads_logs, "{status}");

    drop(body);
    gate.finish();
}

#[tokio::test]
async fn a_console_on_another_gateway_sees_the_request() {
    let env = env(None, None).await;
    let other = env.second_gateway().await;
    let gate = hold_back_the_end(&env, "anthropic_messages", "text-simple");
    let text = format!("Hi {}", gate.steps_marker());
    let (id, mut body) = open_stream(
        &env,
        "/v1/messages",
        true,
        &streaming(messages("claude-haiku-4-5", &text)),
    )
    .await;
    assert!(
        other.state.running.is_empty(),
        "the request runs on the first gateway"
    );
    let state = &env.app.state;
    let share = |published: HashSet<_>| async move {
        let mut published = published;
        publish::publish_once(
            &state.valkey,
            &state.running,
            &mut published,
            state.clock.now(),
            Instant::now(),
        )
        .await
        .unwrap();
        published
    };
    let mut published = share(HashSet::new()).await;
    assert!(
        published.is_empty(),
        "nobody watches the project; nothing is written"
    );

    let (status, _, mut events) = open(&other, &running_path(&env, ""), &env.owner.cookie).await;
    assert_eq!(status, StatusCode::OK);
    events.next().await.unwrap();
    let mut seen = None;
    for _ in 0..40 {
        published = share(published).await;
        if let Ok(Some((_, e))) =
            tokio::time::timeout(Duration::from_millis(300), events.next()).await
            && let Some(r) = has(&e["running"], &id)
        {
            seen = Some(r);
            break;
        }
    }
    let r = seen.expect("the other gateway's console sees the request");
    assert_eq!(r["model"], "claude-haiku-4-5");
    assert_eq!(published.len(), 1);

    gate.finish();
    read_until(&mut body, "event: message_stop").await;
    while body.frame().await.is_some() {}
    let mut status = None;
    for _ in 0..40 {
        published = share(published).await;
        if let Ok(Some((_, e))) =
            tokio::time::timeout(Duration::from_millis(300), events.next()).await
            && let Some(end) = has(&e["ended"], &id)
        {
            status = Some(end["status"].clone());
            break;
        }
    }
    assert_eq!(status, Some(json!(200)));
}

#[tokio::test]
async fn the_stream_ends_when_the_gateway_shuts_down() {
    let env = env(None, None).await;
    let mut events = watch(&env, "").await;
    events.next().await.unwrap();
    env.app.state.running.closing().cancel();
    assert!(events.next().await.is_none());
}

#[tokio::test]
async fn a_gateway_streams_to_a_limited_number_of_consoles_at_once() {
    let env = env(None, None).await;
    let held: Vec<_> = (0..MAX_WATCHERS)
        .map(|_| env.app.state.running.watch().unwrap())
        .collect();
    let refused = env
        .app
        .get(
            &format!(
                "/orgs/{}/projects/{}/logs/running",
                env.owner.org_id, env.project
            ),
            &env.owner.cookie,
        )
        .await
        .expect_status(StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(refused.error_type(), "rate_limited");
    assert_eq!(refused.headers[header::RETRY_AFTER], "60");
    drop(held);
    let events = watch(&env, "").await;
    drop(events);
    let back: Vec<_> = (0..MAX_WATCHERS)
        .map(|_| env.app.state.running.watch())
        .collect();
    assert!(
        back.iter().all(Option::is_some),
        "a closed stream gives its place back"
    );
}
