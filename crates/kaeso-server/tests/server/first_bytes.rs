#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

//! A stream's first bytes go to the app before the task that goes on with the stream starts. What
//! the app reads, and what it pays when it leaves, is the same as when both start together.

use crate::common;

use std::io::{Read, Write};
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode, Version};
use common::v1::{Capture, ChargedCapture, Env, messages};
use http_body_util::BodyExt;
use kaeso_server::model_api::hooks::Outcome;
use kaeso_server::serve::{Connections, serve_until};
use kaeso_server::services::usage;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;
use tower::ServiceExt;

fn event(name: &str, data: serde_json::Value) -> String {
    let mut data = data;
    data["type"] = json!(name);
    format!("event: {name}\ndata: {data}\n\n")
}

fn start() -> String {
    event(
        "message_start",
        json!({ "message": {
            "id": "msg_1", "type": "message", "role": "assistant", "model": "claude-haiku-4-5",
            "content": [], "stop_reason": null, "stop_sequence": null,
            "usage": { "input_tokens": 9, "output_tokens": 1 },
        } }),
    ) + &event(
        "content_block_start",
        json!({ "index": 0, "content_block": { "type": "text", "text": "" } }),
    )
}

fn says(text: &str) -> String {
    event(
        "content_block_delta",
        json!({ "index": 0, "delta": { "type": "text_delta", "text": text } }),
    )
}

fn end() -> String {
    event("content_block_stop", json!({ "index": 0 }))
        + &event(
            "message_delta",
            json!({
                "delta": { "stop_reason": "end_turn", "stop_sequence": null },
                "usage": { "output_tokens": 7 },
            }),
        )
        + &event("message_stop", json!({}))
}

// A provider that streams `pieces`, each with a write of its own. `held` keeps the connection open
// after them, and the number it answers with counts the connections the gateway has closed since.
async fn provider(pieces: Vec<String>, held: bool) -> (String, watch::Receiver<u32>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (closed, closes) = watch::channel(0);
    let (pieces, closed) = (Arc::new(pieces), Arc::new(closed));
    tokio::spawn(async move {
        while let Ok((mut conn, _)) = listener.accept().await {
            let (pieces, closed) = (pieces.clone(), closed.clone());
            tokio::spawn(async move {
                conn.set_nodelay(true).unwrap();
                let mut read = vec![0; 64 * 1024];
                let mut got = 0;
                while !read[..got].ends_with(b"}") {
                    got += conn.read(&mut read[got..]).await.unwrap();
                }
                conn.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n")
                    .await
                    .unwrap();
                for piece in pieces.iter() {
                    if conn.write_all(piece.as_bytes()).await.is_err() {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
                if held {
                    while conn.read(&mut read).await.is_ok_and(|n| n > 0) {}
                    closed.send_modify(|n| *n += 1);
                }
            });
        }
    });
    (url, closes)
}

async fn env(provider: &str) -> Env {
    env_with(provider, &[]).await
}

async fn env_with(provider: &str, extra: &[(&str, &str)]) -> Env {
    let capture = Arc::new(Capture::default());
    let sink = Arc::new(ChargedCapture(capture.clone()));
    let settings = [&[("KAESO_PROVIDERS_ANTHROPIC_BASE_URL", provider)], extra].concat();
    let mut env = common::v1::env_sunk(sink, Some(&settings)).await;
    env.capture = capture;
    env
}

fn body() -> Vec<u8> {
    let mut body = messages("claude-haiku-4-5", "Hi");
    body["stream"] = json!(true);
    serde_json::to_vec(&body).unwrap()
}

// Over HTTP/2 the rest of a stream starts together with its first bytes, as it always did.
async fn ask(env: &Env, version: Version) -> Body {
    let request = Request::builder()
        .uri("/v1/messages")
        .method("POST")
        .version(version)
        .header("x-api-key", &env.key)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json")
        .body(Body::from(body()))
        .unwrap();
    let reply = env.app.router.clone().oneshot(request).await.unwrap();
    assert_eq!(reply.status(), StatusCode::OK);
    reply.into_body()
}

async fn last(env: &Env) -> Outcome {
    env.outcomes().await.pop().unwrap()
}

#[tokio::test]
async fn an_app_that_leaves_with_the_first_bytes_pays_as_before_and_the_provider_stops() {
    let (url, mut closes) = provider(vec![start() + &says("Hello there")], true).await;
    let env = env(&url).await;
    let mut left = 0;
    for frames in [0, 1] {
        let mut charges = Vec::new();
        for version in [Version::HTTP_2, Version::HTTP_11] {
            let what = format!("{version:?}, left after {frames}");
            let mut reply = ask(&env, version).await;
            for _ in 0..frames {
                assert!(reply.frame().await.unwrap().unwrap().is_data(), "{what}");
            }
            drop(reply);
            left += 1;
            tokio::time::timeout(Duration::from_secs(10), closes.wait_for(|n| *n == left))
                .await
                .unwrap_or_else(|_| unreachable!("{what}: the provider still streams"))
                .unwrap();
            let o = last(&env).await;
            assert_eq!((o.status, o.cancelled), (499, true), "{what}");
            let u = o.usage.as_ref().unwrap();
            assert!(u.input_tokens > 0 && u.output_tokens > 0, "{what}");
            charges.push((
                usage::costed(&o).1,
                u.input_tokens,
                u.output_tokens,
                o.usage_estimated,
            ));
        }
        assert_eq!(charges[0], charges[1], "left after {frames}");
    }
}

struct Served {
    addr: std::net::SocketAddr,
    shutdown: CancellationToken,
    server: tokio::task::JoinHandle<std::io::Result<()>>,
}

impl Served {
    async fn start(env: &Env) -> Served {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let shutdown = CancellationToken::new();
        let limits = Connections {
            header_read_timeout: Duration::from_secs(30),
            idle_timeout: Duration::from_secs(600),
            max: 8,
            metered: false,
        };
        let server = tokio::spawn(serve_until(
            listener,
            env.app.router.clone(),
            shutdown.clone(),
            Duration::from_secs(10),
            limits,
            CancellationToken::new(),
        ));
        Served {
            addr,
            shutdown,
            server,
        }
    }

    async fn stop(self) {
        self.shutdown.cancel();
        self.server.await.unwrap().unwrap();
    }

    // Sends one request over a connection of its own.
    fn send(&self, env: &Env) -> std::net::TcpStream {
        let head = format!(
            "POST /v1/messages HTTP/1.1\r\nhost: kaeso.test\r\nx-api-key: {}\r\n\
             anthropic-version: 2023-06-01\r\ncontent-type: application/json\r\n\
             connection: close\r\ncontent-length: {}\r\n\r\n",
            env.key,
            body().len()
        );
        let mut conn = std::net::TcpStream::connect(self.addr).unwrap();
        conn.set_read_timeout(Some(Duration::from_secs(20)))
            .unwrap();
        conn.write_all(head.as_bytes()).unwrap();
        conn.write_all(&body()).unwrap();
        conn
    }
}

// The reply to one request, read `step` bytes at a time.
async fn read_slowly(env: &Env, step: usize) -> String {
    let served = Served::start(env).await;
    let mut conn = served.send(env);
    let raw = tokio::task::spawn_blocking(move || {
        std::thread::sleep(Duration::from_millis(200));
        let (mut raw, mut part) = (Vec::new(), vec![0; step]);
        loop {
            let n = conn.read(&mut part).unwrap();
            if n == 0 {
                return raw;
            }
            raw.extend_from_slice(&part[..n]);
            if raw.len() % (step * 64) < n {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    })
    .await
    .unwrap();
    served.stop().await;
    unchunked(&raw)
}

#[tokio::test]
async fn a_connection_that_closes_or_never_reads_ends_the_stream_and_its_provider() {
    let (url, closes) = provider(vec![start() + &says("Hello there")], true).await;
    let env = env_with(&url, &[("KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT", "1s")]).await;
    let served = Served::start(&env).await;
    let ended = |n: u32| {
        let mut closes = closes.clone();
        async move {
            tokio::time::timeout(Duration::from_secs(10), closes.wait_for(|c| *c == n))
                .await
                .expect("the provider still streams")
                .unwrap();
        }
    };

    let mut conn = served.send(&env);
    tokio::task::spawn_blocking(move || conn.read(&mut [0; 16]).unwrap())
        .await
        .unwrap();
    ended(1).await;
    let o = last(&env).await;
    assert_eq!((o.status, o.cancelled), (499, true), "closed");
    assert!(usage::costed(&o).1 > rust_decimal::Decimal::ZERO, "closed");

    let conn = served.send(&env);
    ended(2).await;
    let o = last(&env).await;
    assert!(o.status >= 500 && !o.cancelled, "never read: {}", o.status);
    drop(conn);
    served.stop().await;
}

#[tokio::test]
async fn a_gateway_that_stops_waits_for_a_stream_whose_rest_has_not_started() {
    let (url, _closes) = provider(vec![start() + &says("Hello there")], true).await;
    let env = env(&url).await;
    let reply = ask(&env, Version::HTTP_11).await;
    let in_flight = &env.app.state.in_flight;
    assert!(in_flight.end(Duration::from_millis(100)).await > 0);
    drop(reply);
    assert_eq!(in_flight.end(Duration::from_secs(10)).await, 0);
    let o = last(&env).await;
    assert!(usage::costed(&o).1 > rust_decimal::Decimal::ZERO);
}

fn unchunked(raw: &[u8]) -> String {
    let at = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
    let head = std::str::from_utf8(&raw[..at]).unwrap();
    assert!(head.starts_with("HTTP/1.1 200 OK"), "{head}");
    let (mut rest, mut text) = (&raw[at..], Vec::new());
    loop {
        let line = rest.windows(2).position(|w| w == b"\r\n").unwrap();
        let size = std::str::from_utf8(&rest[..line]).unwrap();
        let size = usize::from_str_radix(size, 16).unwrap();
        rest = &rest[line + 2..];
        if size == 0 {
            assert_eq!(rest, b"\r\n", "nothing follows the last chunk");
            return String::from_utf8(text).unwrap();
        }
        text.extend_from_slice(&rest[..size]);
        rest = &rest[size + 2..];
    }
}

#[tokio::test]
async fn an_app_reads_the_same_bytes_in_the_same_order_however_slowly_it_reads() {
    let long: Vec<String> = (0..200)
        .map(|n| says(&format!("{n} {}", "x".repeat(16 * 1024))))
        .collect();
    let all_at_once = vec![start() + &says("Hello there") + &end()];
    let many = [vec![start()], long, vec![end()]].concat();
    let long_first = vec![
        start() + &says(&"y".repeat(600 * 1024)),
        says("Hello there"),
        end(),
    ];
    for (what, pieces, step) in [
        ("first and last event in one piece", all_at_once, 7),
        ("many", many, 4096),
        ("a long first event", long_first, 1024),
    ] {
        let sent = pieces.concat();
        let (url, _) = provider(pieces, false).await;
        let env = env(&url).await;
        let before = ask(&env, Version::HTTP_2).await.collect().await.unwrap();
        let before = String::from_utf8(before.to_bytes().to_vec()).unwrap();
        let charged = last(&env).await;
        let now = read_slowly(&env, step).await;
        assert!(
            now == before,
            "{what}: {} bytes, {}",
            now.len(),
            before.len()
        );
        assert_eq!(
            now.matches("event: ").count(),
            sent.matches("event: ").count()
        );
        let o = last(&env).await;
        assert_eq!((o.status, o.cancelled), (200, false), "{what}");
        assert_eq!(o.usage, charged.usage, "{what}");
        assert_eq!(usage::costed(&o).1, usage::costed(&charged).1, "{what}");
    }
}
