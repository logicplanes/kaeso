#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

// The only test in its binary: the allocator counts every thread of the process.

#[path = "server/common/mod.rs"]
mod common;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use peak_alloc::PeakAlloc;
use serde_json::json;
use tower::ServiceExt;

#[global_allocator]
static ALLOC: PeakAlloc = PeakAlloc;

// Room for the event itself, read and written.
const MOST: usize = 1024;

// How long the provider takes from accepting a request to its first event.
const FIRST_EVENT_AFTER: Duration = Duration::from_millis(60);

const HEAD: &str = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n\
event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"id\":\"msg_1\",\"type\":\"message\",\"role\":\"assistant\",\"model\":\"claude-haiku-4-5\",\"content\":[],\"stop_reason\":null,\"stop_sequence\":null,\"usage\":{\"input_tokens\":1,\"output_tokens\":1}}}\n\n";
const FIRST: &str = "event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n";
const REST: &str = "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"Hi\"}}\n\n\
event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":0}\n\n\
event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\",\"stop_sequence\":null},\"usage\":{\"output_tokens\":2}}\n\n\
event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n";

// A provider that accepts a request at once and sends each further part when the test says so,
// or closes the connection for an empty one.
// Its thread reserves no memory after the first request.
fn provider() -> (String, mpsc::SyncSender<&'static str>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (say, said) = mpsc::sync_channel::<&'static str>(4);
    std::thread::spawn(move || {
        let mut read = vec![0; 64 * 1024];
        for conn in listener.incoming() {
            let mut conn = conn.unwrap();
            conn.set_nodelay(true).unwrap();
            let mut got = 0;
            while !read[..got].ends_with(b"}") {
                got += conn.read(&mut read[got..]).unwrap();
            }
            conn.write_all(HEAD.as_bytes()).unwrap();
            for part in said.iter().take(2).take_while(|part| !part.is_empty()) {
                conn.write_all(part.as_bytes()).unwrap();
            }
        }
    });
    (url, say)
}

fn request(env: &common::v1::Env, path: &str) -> Request<Body> {
    let body = json!({
        "model": "claude-haiku-4-5",
        "max_tokens": 64,
        "stream": true,
        "messages": [{ "role": "user", "content": "Hi" }],
    });
    Request::builder()
        .uri(path)
        .method("POST")
        .header("content-type", "application/json")
        .header("anthropic-version", "2023-06-01")
        .header("authorization", format!("Bearer {}", env.key))
        .body(Body::from(body.to_string()))
        .unwrap()
}

// The milliseconds of all its times together.
fn server_timing(reply: &axum::response::Response) -> f64 {
    let header = reply.headers()["server-timing"].to_str().unwrap();
    assert!(header.contains("upstream;dur="), "{header}");
    header
        .split(',')
        .map(|t| t.split_once(";dur=").unwrap().1.parse::<f64>().unwrap())
        .sum()
}

#[tokio::test]
async fn a_streamed_reply_is_set_up_before_its_first_event_comes() {
    let (url, say) = provider();
    let env = common::v1::env(None, Some(&[("KAESO_PROVIDERS_ANTHROPIC_BASE_URL", &url)])).await;
    let settings = format!(
        "/orgs/{}/projects/{}/logs/settings",
        env.owner.org_id, env.project
    );
    for (name, path, content) in [
        ("passed on as it comes", "/v1/messages", false),
        ("read for the log", "/v1/messages", true),
        ("in another format", "/v1/chat/completions", false),
    ] {
        let r = env
            .app
            .call(
                Method::PATCH,
                &settings,
                Some(json!({ "content_logging": content })),
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        // Work beside the request, such as a cache that loads for the first time, only ever adds.
        let (mut least, mut tasks_more, mut told) = (usize::MAX, usize::MAX, f64::MAX);
        for _ in 0..5 {
            let mut reply = Box::pin(env.app.router.clone().oneshot(request(&env, path)));
            let early = tokio::time::timeout(FIRST_EVENT_AFTER, &mut reply).await;
            assert!(
                early.is_err(),
                "{name}: the reply waits for the first output"
            );
            let tasks = tokio::runtime::Handle::current().metrics();
            let running = tasks.num_alive_tasks();
            let before = ALLOC.current_usage();
            ALLOC.reset_peak_usage();
            say.send(FIRST).unwrap();
            let reply = reply.await.unwrap();
            assert_eq!(reply.status(), StatusCode::OK);
            told = told.min(server_timing(&reply));
            let mut body = reply.into_body();
            let first = body.frame().await.unwrap().unwrap();
            least = least.min(ALLOC.peak_usage().saturating_sub(before));
            assert!(first.is_data());
            tasks_more = tasks_more.min(tasks.num_alive_tasks().saturating_sub(running));
            say.send(REST).unwrap();
            body.collect().await.unwrap();
            env.app.state.in_flight.settled().await;
        }
        // Reading an event takes more room than all that used to be set up after it.
        if path == "/v1/messages" && !content {
            assert!(
                least <= MOST,
                "{least} bytes between the first event and the first bytes to the app"
            );
        }
        assert_eq!(
            tasks_more, 0,
            "{name}: the first bytes wait for no other task to start"
        );
        assert!(
            told < FIRST_EVENT_AFTER.as_secs_f64() * 1000.0,
            "{name}: the provider's time ends when it accepts the request, as in the log, not with its first event: {told} ms"
        );
    }
    // What was set up for a reply that never came changes nothing in how it ends.
    for (path, ends) in [
        ("/v1/messages", "event: error"),
        ("/v1/chat/completions", "\"type\":\"server_error\""),
    ] {
        say.send("").unwrap();
        let reply = env
            .app
            .router
            .clone()
            .oneshot(request(&env, path))
            .await
            .unwrap();
        assert_eq!(reply.status(), StatusCode::OK, "{path}");
        assert_eq!(reply.headers()["kaeso-model"], "claude-haiku-4-5", "{path}");
        let text = reply.into_body().collect().await.unwrap().to_bytes();
        let text = std::str::from_utf8(&text).unwrap();
        assert_eq!(text.matches("msg_1").count(), 1, "{path}: {text}");
        assert!(text.contains(ends), "{path}: {text}");
        assert!(
            text.contains("the stream ended before `message_stop`"),
            "{path}: {text}"
        );
    }
}
