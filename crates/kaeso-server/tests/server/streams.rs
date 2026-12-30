#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use crate::common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use common::v1::{
    Answer, Capture, Env, call, chat, hold_back_the_end, messages, open_stream, read_until,
};
use kaeso_codecs::{EncodeCtx, dispatch};
use kaeso_kpp::{DialectId, RequestKind, StreamMode};
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

fn keepalive_of(dialect: DialectId) -> String {
    let ctx = EncodeCtx::new(RequestKind::Generate, StreamMode::on(false));
    let mut encoder = dispatch::stream_encoder(dialect, &ctx).unwrap();
    String::from_utf8(encoder.keepalive()).unwrap()
}

async fn env(extra: &[(&str, &str)]) -> Env {
    common::v1::env(Some(Arc::new(Capture::default())), Some(extra)).await
}

fn streaming(mut body: Value) -> Value {
    body["stream"] = json!(true);
    body
}

fn cases(text: &str) -> [(&'static str, bool, Value, String); 3] {
    [
        (
            "/v1/chat/completions",
            false,
            streaming(chat("claude-haiku-4-5", text)),
            keepalive_of(DialectId::OpenAiChat),
        ),
        (
            "/v1/responses",
            false,
            json!({ "model": "claude-haiku-4-5", "input": text, "stream": true }),
            keepalive_of(DialectId::OpenAiResponses),
        ),
        (
            "/v1/messages",
            true,
            streaming(messages("gpt-4o", text)),
            keepalive_of(DialectId::AnthropicMessages),
        ),
    ]
}

async fn send(env: &Env, path: &str, anthropic: bool, body: Value) -> Answer {
    call(env, path, Some(&env.key), anthropic, Some(body)).await
}

#[tokio::test]
async fn keepalives_flow_while_the_provider_is_quiet_and_leave_the_stream_intact() {
    let env = env(&[("KAESO_STREAMS_KEEPALIVE_INTERVAL", "1s")]).await;
    let quiet = cases("Hi [mock:silence=2300]");
    let loud = cases("Hi");
    let runs = quiet.iter().zip(loud.iter()).map(|(q, l)| {
        let env = &env;
        async move {
            let (a, b) = tokio::join!(
                send(env, q.0, q.1, q.2.clone()),
                send(env, l.0, l.1, l.2.clone())
            );
            (q.0, q.3.clone(), a, b)
        }
    });
    for (path, keepalive, quiet, loud) in futures::future::join_all(runs).await {
        assert_eq!(quiet.status, 200, "{path}: {}", quiet.text());
        assert!(!keepalive.is_empty(), "{path}");
        // An OpenAI keepalive is a comment line that the next event's blank line ends.
        let split = |text: &str| -> (usize, String) {
            (
                text.matches(&keepalive).count(),
                text.replace(&keepalive, ""),
            )
        };
        let (quiet_n, quiet_rest) = split(&quiet.text());
        let (loud_n, loud_rest) = split(&loud.text());
        assert!(quiet_n > loud_n, "{path}: {}", quiet.text());
        assert_eq!(quiet_rest, loud_rest, "{path}");
    }
}

#[tokio::test]
async fn events_the_apps_format_leaves_out_do_not_count_as_writes() {
    let env = env(&[("KAESO_STREAMS_KEEPALIVE_INTERVAL", "1s")]).await;
    let body = streaming(chat(
        "claude-haiku-4-5",
        "Think [mock:fixture=thinking-enabled-budget] [mock:slow=200]",
    ));
    let r = send(&env, "/v1/chat/completions", false, body).await;
    assert_eq!(r.status, 200, "{}", r.text());
    let text = r.text();
    let keepalive = keepalive_of(DialectId::OpenAiChat);
    let frames: Vec<&str> = text.split_inclusive("\n\n").collect();
    let answer = frames
        .iter()
        .position(|f| f.contains("\"content\":\"") && !f.contains("\"content\":\"\""))
        .unwrap();
    let before: usize = frames[..=answer]
        .iter()
        .map(|f| f.matches(&keepalive).count())
        .sum();
    assert!(before >= 2, "{text}");
    assert!(text.trim_end().ends_with("data: [DONE]"), "{text}");
    let id = r.header("kaeso-request-id").unwrap().to_owned();
    let o = outcome(&env, |o| o.request_id.to_string() == id).await;
    assert!(o.stream_progress.unwrap().keepalives >= 1);
}

#[tokio::test]
async fn keepalives_can_be_turned_off() {
    let env = env(&[("KAESO_STREAMS_KEEPALIVE_INTERVAL", "0s")]).await;
    let [(path, anthropic, body, keepalive), ..] = cases("Hi [mock:silence=1500]");
    let [(_, _, loud, _), ..] = cases("Hi");
    let loud = send(&env, path, anthropic, loud).await;
    let r = send(&env, path, anthropic, body).await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert_eq!(r.text(), loud.text(), "the silence earned no keepalive");
    let written = r.text().matches(&keepalive).count();
    let id = r.header("kaeso-request-id").unwrap().to_owned();
    let o = outcome(&env, |o| o.request_id.to_string() == id).await;
    assert_eq!(
        o.stream_progress.unwrap().keepalives as usize,
        written,
        "{}",
        r.text()
    );
    assert!(
        r.text().trim_end().ends_with("data: [DONE]"),
        "{}",
        r.text()
    );
}

#[tokio::test]
async fn headers_and_keepalives_reach_a_waiting_chat_app_at_once() {
    let env = env(&[("KAESO_STREAMS_KEEPALIVE_INTERVAL", "1s")]).await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let shutdown = CancellationToken::new();
    tokio::spawn(kaeso_server::serve::serve_until(
        listener,
        env.app.router.clone(),
        shutdown.clone(),
        Duration::from_secs(1),
        kaeso_server::serve::Connections {
            header_read_timeout: Duration::from_secs(30),
            idle_timeout: Duration::from_secs(30),
            max: 4096,
            metered: true,
        },
        CancellationToken::new(),
    ));
    let started = Instant::now();
    let mut resp = reqwest::Client::new()
        .post(format!("http://{addr}/v1/chat/completions"))
        .bearer_auth(&env.key)
        .json(&streaming(chat(
            "claude-haiku-4-5",
            "Hi [mock:silence=4000]",
        )))
        .send()
        .await
        .unwrap();
    // The reply starts once the provider sends output, or when the first keepalive is due.
    let headers_after = started.elapsed();
    assert_eq!(resp.status(), 200);
    assert!(
        headers_after < Duration::from_millis(1500),
        "headers took {headers_after:?}"
    );
    let keepalive = keepalive_of(DialectId::OpenAiChat);
    let mut seen = String::new();
    let mut keepalive_at = Vec::new();
    while let Some(chunk) = resp.chunk().await.unwrap() {
        let text = String::from_utf8_lossy(&chunk).into_owned();
        if text.contains(&keepalive) && !seen.contains("Hello") {
            keepalive_at.push(started.elapsed());
        }
        seen.push_str(&text);
    }
    assert!(
        seen.starts_with("data: {") && seen.contains("\"role\":\"assistant\""),
        "{seen}"
    );
    assert!(keepalive_at.len() >= 2, "{keepalive_at:?}: {seen}");
    assert!(
        keepalive_at[0] < Duration::from_millis(2500),
        "the first keepalive took {:?}",
        keepalive_at[0]
    );
    assert!(seen.trim_end().ends_with("data: [DONE]"), "{seen}");
    shutdown.cancel();
}

async fn outcome(
    env: &Env,
    matches: impl Fn(&kaeso_server::model_api::hooks::Outcome) -> bool,
) -> kaeso_server::model_api::hooks::Outcome {
    for _ in 0..300 {
        if let Some(o) = env.capture.all().into_iter().rev().find(|o| matches(o)) {
            return o;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("no matching outcome in {:#?}", env.capture.all());
}

#[tokio::test]
async fn a_stream_error_stops_the_provider_request() {
    let env = env(&[]).await;
    let gate = env.mock.gate();
    let marker = format!(
        "Hi [mock:fixture=error-overloaded-mid-stream] {}",
        gate.steps_marker()
    );
    for _ in 0..7 {
        gate.step();
    }
    let r = send(
        &env,
        "/v1/messages",
        true,
        streaming(messages("claude-haiku-4-5", &marker)),
    )
    .await;
    assert_eq!(r.status, 200);
    assert!(r.text().contains("overloaded_error"), "{}", r.text());
    env.mock.wait_for_dropped_streams(1).await;
    assert_eq!(env.mock.stream_counts(), (1, 0, 1));
}

#[tokio::test]
async fn streams_that_fail_after_their_headers_are_recorded_as_failures() {
    let env = env(&[("KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT", "1s")]).await;
    let cases = [
        (
            "[mock:fixture=error-overloaded-mid-stream]",
            "overloaded",
            None,
        ),
        ("[mock:cut]", "stream_interrupted", Some(502)),
        ("[mock:stall]", "timeout", Some(504)),
    ];
    for (marker, kind, status) in cases {
        let body = streaming(chat("claude-haiku-4-5", &format!("Hi {marker}")));
        let r = send(&env, "/v1/chat/completions", false, body).await;
        assert_eq!(r.status, 200, "{marker}");
        assert!(r.text().contains("\"error\""), "{marker}: {}", r.text());
        assert!(!r.text().contains("[DONE]"), "{marker}: {}", r.text());
        let id = r.header("kaeso-request-id").unwrap().to_owned();
        let o = outcome(&env, |o| o.request_id.to_string() == id).await;
        assert_eq!(o.error_kind.as_deref(), Some(kind), "{marker}");
        assert!(o.status >= 500, "{marker}: {}", o.status);
        if let Some(s) = status {
            assert_eq!(o.status, s, "{marker}");
        }
        assert!(!o.cancelled);
        let p = o.stream_progress.unwrap();
        assert!(p.events > 0 && p.bytes > 0, "{marker}: {p:?}");
        assert!(p.first_byte.is_some(), "{marker}");
        assert_eq!(p.bytes, r.body.len() as u64, "{marker}");
    }
    let r = send(
        &env,
        "/v1/chat/completions",
        false,
        streaming(chat("claude-haiku-4-5", "Hi")),
    )
    .await;
    let id = r.header("kaeso-request-id").unwrap().to_owned();
    let o = outcome(&env, |o| o.request_id.to_string() == id).await;
    assert_eq!(o.status, 200);
    assert!(o.error_kind.is_none());
    assert_eq!(o.stream_progress.unwrap().bytes, r.body.len() as u64);
}

async fn disconnect_after_first_text(env: &Env, model: &str) -> String {
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let body = streaming(messages(model, "Tell me a story [mock:slow]"));
    let req = Request::builder()
        .uri("/v1/messages")
        .method("POST")
        .header("x-api-key", &env.key)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), 200);
    let id = resp
        .headers()
        .get("kaeso-request-id")
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let mut body = resp.into_body();
    let mut seen = String::new();
    while !seen.contains("text_delta") {
        let frame = body.frame().await.unwrap().unwrap();
        if let Ok(data) = frame.into_data() {
            seen.push_str(&String::from_utf8_lossy(&data));
        }
    }
    drop(body);
    id
}

#[tokio::test]
async fn disconnects_are_charged_an_estimate() {
    let env = env(&[]).await;
    let id = disconnect_after_first_text(&env, "claude-haiku-4-5").await;
    let o = outcome(&env, |o| o.request_id.to_string() == id).await;
    assert_eq!((o.status, o.cancelled), (499, true));
    assert_eq!(o.error_kind.as_deref(), Some("client_disconnected"));
    assert!(o.usage_estimated);
    let u = o.usage.clone().unwrap();
    assert_eq!(u.input_tokens, 10);
    assert!((3..18).contains(&u.output_tokens), "{u:?}");
    assert!(
        env.mock
            .received()
            .iter()
            .all(|r| r.path != "/v1/messages/count_tokens"),
        "no count needed"
    );
    for _ in 0..200 {
        if env.mock.stream_counts().2 >= 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(
        env.mock.stream_counts().2 >= 1,
        "{:?}",
        env.mock.stream_counts()
    );

    let id = disconnect_after_first_text(&env, "gpt-4o").await;
    let o = outcome(&env, |o| o.request_id.to_string() == id).await;
    assert_eq!(o.status, 499);
    assert!(o.usage_estimated);
    let u = o.usage.clone().unwrap();
    assert_eq!(u.input_tokens, 11, "{u:?}");
    assert!(u.output_tokens >= 1, "{u:?}");
    let count = env
        .mock
        .received()
        .into_iter()
        .find(|r| r.path == "/v1/responses/input_tokens")
        .expect("the input was counted");
    let generate = env
        .mock
        .received()
        .into_iter()
        .find(|r| r.path == "/v1/responses")
        .unwrap();
    assert_eq!(count.json()["input"], generate.json()["input"]);
    assert_eq!(count.json()["model"], "gpt-4o");
    assert!(count.json().get("stream").is_none(), "{}", count.json());

    let r = send(
        &env,
        "/v1/chat/completions",
        false,
        streaming(chat("claude-haiku-4-5", "Hi [mock:cut]")),
    )
    .await;
    let id = r.header("kaeso-request-id").unwrap().to_owned();
    let o = outcome(&env, |o| o.request_id.to_string() == id).await;
    assert_eq!(o.error_kind.as_deref(), Some("stream_interrupted"));
    assert!(o.usage_estimated);
    assert_eq!(o.usage.unwrap().input_tokens, 10);

    let r = send(
        &env,
        "/v1/chat/completions",
        false,
        streaming(chat("claude-haiku-4-5", "Hi")),
    )
    .await;
    let id = r.header("kaeso-request-id").unwrap().to_owned();
    let o = outcome(&env, |o| o.request_id.to_string() == id).await;
    assert!(!o.usage_estimated);
    let u = o.usage.unwrap();
    assert_eq!((u.input_tokens, u.output_tokens), (10, 18));
}

#[tokio::test]
async fn requests_open_at_shutdown_answer_and_are_recorded() {
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let env = env(&[]).await;
    let mut gate = env.mock.gate();
    let held = send(
        &env,
        "/v1/messages",
        true,
        messages("claude-haiku-4-5", &format!("Hi {}", gate.marker())),
    );
    let stream = async {
        let body = streaming(chat(
            "claude-haiku-4-5",
            "Hi [mock:fixture=thinking-long-tool-loop] [mock:slow=200]",
        ));
        // Holds the reply without asking for more, as only a connection over HTTP/2 does.
        let req = Request::builder()
            .uri("/v1/chat/completions")
            .version(axum::http::Version::HTTP_2)
            .method("POST")
            .header("authorization", format!("Bearer {}", env.key))
            .header("content-type", "application/json")
            .body(Body::from(serde_json::to_vec(&body).unwrap()))
            .unwrap();
        let resp = env.app.router.clone().oneshot(req).await.unwrap();
        assert_eq!(resp.status(), 200);
        let id = resp.headers()["kaeso-request-id"]
            .to_str()
            .unwrap()
            .to_owned();
        let mut body = resp.into_body();
        let mut text = Vec::new();
        let first = body.frame().await.unwrap().unwrap().into_data().unwrap();
        text.extend_from_slice(&first);
        gate.wait_for(1).await;
        let open = env.app.state.in_flight.end(Duration::from_secs(5)).await;
        while let Some(frame) = body.frame().await {
            if let Ok(data) = frame.unwrap().into_data() {
                text.extend_from_slice(&data);
            }
        }
        (id, String::from_utf8(text).unwrap(), open)
    };
    let (h, (stream_id, text, open)) = tokio::join!(held, stream);
    assert_eq!(open, 0);
    assert!(text.contains("restarting"), "{text}");
    assert!(!text.contains("[DONE]"), "{text}");
    assert_eq!(h.status, 503, "{}", h.text());
    assert!(h.text().contains("restarting"), "{}", h.text());
    let held_id = h.header("kaeso-request-id").unwrap().to_owned();
    for (id, streamed) in [(stream_id, true), (held_id, false)] {
        let o = outcome(&env, |o| o.request_id.to_string() == id).await;
        assert_eq!(o.error_kind.as_deref(), Some("shutdown"));
        assert_eq!(o.status, 503);
        if streamed {
            assert!(o.usage_estimated);
            assert!(o.stream_progress.unwrap().bytes > 0);
        }
    }
}

async fn set_content_logging(env: &Env, on: bool) {
    let r = env
        .app
        .call(
            axum::http::Method::PATCH,
            &format!(
                "/orgs/{}/projects/{}/logs/settings",
                env.owner.org_id, env.project
            ),
            Some(json!({ "content_logging": on })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.body["effective_content_logging"], on, "{:?}", r.body);
}

#[tokio::test]
async fn without_content_logging_a_stream_keeps_only_what_usage_needs() {
    let env = env(&[]).await;
    for on in [false, true] {
        set_content_logging(&env, on).await;
        let before = env.capture.all().len();
        let body = streaming(messages("claude-haiku-4-5", "kept or not"));
        let r = call(&env, "/v1/messages", Some(&env.key), true, Some(body)).await;
        assert_eq!(r.status, 200, "{}", r.text());
        assert!(r.text().contains("message_stop"));
        common::eventually("the stream is recorded", || {
            let recorded = env.capture.all().len();
            async move { recorded > before }
        })
        .await;
        let o = env.capture.all().pop().unwrap();
        assert!(o.stream);
        let reply = o.reply.as_ref().unwrap();
        assert!(o.usage.as_ref().unwrap().output_tokens > 0);
        assert!(!reply.model.is_empty());
        assert_eq!(o.request_body.is_some(), on);
        assert_eq!(!reply.blocks.is_empty(), on);
    }
}

#[tokio::test]
async fn streams_end_at_the_installs_limits() {
    for (setting, value, text) in [
        (
            "KAESO_STREAMS_MAX_BYTES",
            "300",
            "Hi [mock:fixture=thinking-long-tool-loop]",
        ),
        ("KAESO_STREAMS_MAX_DURATION", "1s", "Hi [mock:stall]"),
        (
            "KAESO_BODY_LIMITS_IN_FLIGHT",
            "32KiB",
            "Hi [mock:fixture=thinking-long-tool-loop]",
        ),
    ] {
        let env = env(&[(setting, value)]).await;
        let r = send(
            &env,
            "/v1/messages",
            true,
            streaming(messages("claude-haiku-4-5", text)),
        )
        .await;
        assert_eq!(r.status, 200);
        let text = r.text();
        assert!(
            text.contains("The reply reached this install's limit for a stream; Kaeso ended it."),
            "{setting}: {text}"
        );
        assert!(!text.contains("message_stop"), "{setting}: {text}");
        let id = r.header("kaeso-request-id").unwrap().to_owned();
        let o = outcome(&env, |o| o.request_id.to_string() == id).await;
        assert_eq!(o.error_kind.as_deref(), Some("stream_limit"), "{setting}");
        assert_eq!(o.status, 502);
        assert!(o.usage_estimated, "{setting}");
    }
}

#[tokio::test]
async fn an_app_that_stops_reading_ends_its_stream() {
    use http_body_util::BodyExt;
    let env = env(&[("KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT", "1s")]).await;
    let body = streaming(messages(
        "claude-haiku-4-5",
        "Hi [mock:fixture=thinking-long-tool-loop] [mock:slow=10]",
    ));
    let (id, mut body) = open_stream(&env, "/v1/messages", true, &body).await;
    assert!(body.frame().await.unwrap().unwrap().is_data());
    let o = outcome(&env, |o| o.request_id.to_string() == id).await;
    assert!(o.cancelled);
    assert_eq!(o.status, 499);
    assert_eq!(o.error_kind.as_deref(), Some("client_stalled"));
    assert_eq!(
        o.error_message.as_deref(),
        Some("The app stopped reading the stream for too long; Kaeso ended it.")
    );
    drop(body);
}

// An app on a real socket that reads the start of its reply and then nothing, on a small receive
// buffer, while the provider writes 4 KiB of text every millisecond without end.
#[cfg(target_os = "linux")]
async fn stall(addr: std::net::SocketAddr, key: &str) -> (tokio::net::TcpStream, String) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let body = serde_json::to_vec(&streaming(chat(
        "gpt-4o",
        "Hi [mock:gen=4000] [mock:tps=4000] [mock:endless] [mock:delta=4096]",
    )))
    .unwrap();
    let socket = tokio::net::TcpSocket::new_v4().unwrap();
    socket.set_recv_buffer_size(8 * 1024).unwrap();
    let mut conn = socket.connect(addr).await.unwrap();
    let head = format!(
        "POST /v1/chat/completions HTTP/1.1\r\nHost: kaeso.test\r\nAuthorization: Bearer {key}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    conn.write_all(head.as_bytes()).await.unwrap();
    conn.write_all(&body).await.unwrap();
    let mut start = Vec::new();
    let mut buf = [0u8; 1024];
    while !String::from_utf8_lossy(&start).contains("data: ") {
        let n = conn.read(&mut buf).await.unwrap();
        assert!(n > 0, "{}", String::from_utf8_lossy(&start));
        start.extend_from_slice(&buf[..n]);
    }
    let start = String::from_utf8_lossy(&start).into_owned();
    let id = start
        .lines()
        .find_map(|l| l.strip_prefix("kaeso-request-id: "))
        .unwrap_or_else(|| panic!("{start}"))
        .trim()
        .to_owned();
    (conn, id)
}

// Without a limit on unsent bytes, the system's send buffer still takes megabytes.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn apps_that_stop_reading_hold_little_and_leave_the_answers_memory_to_others() {
    // Room for 2 MiB of a provider's bytes. Each socket's send buffer alone grows past that, so
    // streams that read on until it is full end at the limit instead of as stalled.
    let env = env(&[
        ("KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT", "2s"),
        ("KAESO_BODY_LIMITS_IN_FLIGHT", "8MiB"),
    ])
    .await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let shutdown = CancellationToken::new();
    tokio::spawn(kaeso_server::serve::serve_until(
        listener,
        env.app.router.clone(),
        shutdown.clone(),
        Duration::from_secs(1),
        kaeso_server::serve::Connections {
            header_read_timeout: Duration::from_secs(10),
            idle_timeout: Duration::from_secs(10),
            max: 64,
            metered: false,
        },
        CancellationToken::new(),
    ));
    let mut stalled = Vec::new();
    for _ in 0..2 {
        stalled.push(stall(addr, &env.key).await);
    }
    let r = send(
        &env,
        "/v1/chat/completions",
        false,
        streaming(chat("gpt-4o", "Hi [mock:gen=400] [mock:tps=400]")),
    )
    .await;
    assert_eq!(r.status, 200);
    assert!(r.text().contains("data: [DONE]"), "{}", r.text());
    for (_, id) in &stalled {
        common::eventually("the stalled stream to end", || {
            let ended = env
                .capture
                .all()
                .iter()
                .any(|o| o.request_id.to_string() == *id);
            async move { ended }
        })
        .await;
        let o = outcome(&env, |o| o.request_id.to_string() == *id).await;
        assert_eq!(o.error_kind.as_deref(), Some("client_stalled"), "{o:?}");
        assert_eq!(o.status, 499);
    }
    drop(stalled);
    shutdown.cancel();
}

const APPS: [(&str, bool, &str); 3] = [
    ("/v1/chat/completions", false, "data: [DONE]"),
    ("/v1/responses", false, "event: response.completed"),
    ("/v1/messages", true, "event: message_stop"),
];

const PROVIDERS: [(&str, &str, &str, u64, u64); 3] = [
    (
        "claude-haiku-4-5",
        "anthropic_messages",
        "text-simple",
        10,
        18,
    ),
    ("gpt-4o", "openai_responses", "text-basic-stream", 37, 11),
    (
        "groq/openai/gpt-oss-20b",
        "openai_chat",
        "stream-include-usage",
        19,
        10,
    ),
];

async fn env_with_groq(extra: &[(&str, &str)]) -> Env {
    let env = env(extra).await;
    let org = &env.owner.org_id;
    let r = env
        .app
        .post(
            &format!("/orgs/{org}/credentials"),
            json!({ "provider": "groq", "name": "groq", "secret": "gsk_test-groq-credential-0003" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert!(r.status.is_success(), "{:?}", r.body);
    let r = env
        .app
        .post(
            &format!("/orgs/{org}/projects/{}/models", env.project),
            json!({ "provider": "groq", "model_id": "openai/gpt-oss-20b" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert!(r.status.is_success(), "{:?}", r.body);
    env
}

fn asking(path: &str, model: &str, text: &str) -> Value {
    match path {
        "/v1/chat/completions" => streaming(chat(model, text)),
        "/v1/responses" => json!({ "model": model, "input": text, "stream": true }),
        _ => streaming(messages(model, text)),
    }
}

#[tokio::test]
async fn an_app_that_closes_right_after_the_last_event_got_a_finished_reply() {
    let env = env_with_groq(&[]).await;
    for (path, anthropic, last) in APPS {
        for (model, dialect, fixture, input, output) in PROVIDERS {
            let case = format!("{path} to {model}");
            let gate = hold_back_the_end(&env, dialect, fixture);
            let text = format!("Hi {}", gate.steps_marker());
            let (id, mut body) =
                open_stream(&env, path, anthropic, &asking(path, model, &text)).await;
            read_until(&mut body, last).await;
            drop(body);
            let o = outcome(&env, |o| o.request_id.to_string() == id).await;
            assert_eq!(o.status, 200, "{case}: {:?}", o.error_kind);
            assert!(!o.cancelled, "{case}");
            assert_eq!(o.error_kind, None, "{case}");
            assert!(!o.usage_estimated, "{case}");
            let u = o.usage.unwrap();
            assert_eq!(
                (u.total_input_tokens(), u.output_tokens),
                (input, output),
                "{case}"
            );
            gate.finish();
        }
    }
}

#[tokio::test]
async fn an_app_that_closes_before_the_last_event_is_a_disconnect() {
    let env = env(&[]).await;
    let gate = env.mock.gate();
    gate.step();
    let text = format!("Hi {}", gate.steps_marker());
    let (id, mut body) = open_stream(
        &env,
        "/v1/responses",
        false,
        &asking("/v1/responses", "gpt-4o", &text),
    )
    .await;
    read_until(&mut body, "event: response.created").await;
    drop(body);
    let o = outcome(&env, |o| o.request_id.to_string() == id).await;
    assert_eq!((o.status, o.cancelled), (499, true));
    assert_eq!(o.error_kind.as_deref(), Some("client_disconnected"));
    assert!(o.usage_estimated);
    gate.finish();
}

#[tokio::test]
async fn a_tool_call_the_decoder_held_back_is_logged_when_the_stream_breaks() {
    let env = env_with_groq(&[]).await;
    set_content_logging(&env, true).await;
    let text = "Hi [mock:fixture=tool-header-after-arguments] [mock:cut]";
    let r = send(
        &env,
        "/v1/chat/completions",
        false,
        streaming(chat("groq/openai/gpt-oss-20b", text)),
    )
    .await;
    assert_eq!(r.status, 200);
    assert!(!r.text().contains("tool_calls"), "{}", r.text());
    let id = r.header("kaeso-request-id").unwrap().to_owned();
    let o = outcome(&env, |o| o.request_id.to_string() == id).await;
    assert_eq!(o.error_kind.as_deref(), Some("stream_interrupted"));
    let reply = o.reply.as_ref().unwrap();
    let calls: Vec<_> = reply
        .blocks
        .iter()
        .filter_map(|b| match b {
            kaeso_kpp::Block::ToolCall(c) => Some(c),
            _ => None,
        })
        .collect();
    assert_eq!(calls.len(), 1, "{reply:?}");
    assert!(calls[0].arguments.get().contains("location"), "{reply:?}");
    assert!(o.usage_estimated);
    assert!(o.usage.unwrap().output_tokens >= 3);
}

#[tokio::test]
async fn nothing_after_the_last_event_fails_a_stream() {
    use http_body_util::BodyExt;
    let cases: [(&str, &[(&str, &str)]); 3] = [
        (
            "silent provider",
            &[("KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT", "1s")],
        ),
        ("stream limit", &[("KAESO_STREAMS_MAX_DURATION", "1s")]),
        ("shutdown", &[]),
    ];
    for (case, settings) in cases {
        let env = env(settings).await;
        let gate = hold_back_the_end(&env, "openai_responses", "text-basic-stream");
        let text = format!("Hi {}", gate.steps_marker());
        let (id, mut body) = open_stream(
            &env,
            "/v1/responses",
            false,
            &asking("/v1/responses", "gpt-4o", &text),
        )
        .await;
        let mut seen = read_until(&mut body, "event: response.completed").await;
        if case == "shutdown" {
            env.app.state.in_flight.cutter().cancel();
        }
        let rest = body.collect().await.unwrap().to_bytes();
        seen.push_str(&String::from_utf8_lossy(&rest));
        gate.finish();
        let completed = seen.find("event: response.completed").unwrap();
        assert_eq!(
            seen[completed..].matches("\n\n").count(),
            1,
            "{case}: {seen}"
        );
        let o = outcome(&env, |o| o.request_id.to_string() == id).await;
        assert_eq!(o.status, 200, "{case}: {:?}", o.error_message);
        assert_eq!(o.error_kind, None, "{case}");
        assert!(!o.usage_estimated, "{case}");
    }
}

#[tokio::test]
async fn a_request_body_that_stops_arriving_is_refused() {
    use axum::body::{Body, Bytes};
    use axum::http::Request;
    use futures::StreamExt;
    use tower::ServiceExt;
    let env = env(&[("KAESO_SERVER_BODY_READ_TIMEOUT", "1s")]).await;
    let stalled =
        futures::stream::iter([Ok::<_, std::io::Error>(Bytes::from_static(b"{\"model\":"))])
            .chain(futures::stream::pending());
    let req = Request::builder()
        .uri("/v1/messages")
        .method("POST")
        .header("x-api-key", &env.key)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json")
        .body(Body::from_stream(stalled))
        .unwrap();
    let started = Instant::now();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), 400);
    let body = axum::body::to_bytes(resp.into_body(), 1 << 20)
        .await
        .unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        json["error"]["message"],
        "The request body did not arrive in time; send it again."
    );
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[tokio::test]
async fn a_request_body_that_breaks_off_is_not_called_too_large() {
    use axum::body::{Body, Bytes};
    use axum::http::Request;
    use tower::ServiceExt;
    let env = env(&[]).await;
    let broken = futures::stream::iter([
        Ok(Bytes::from_static(b"{\"model\":")),
        Err(std::io::Error::other("the connection was reset")),
    ]);
    let req = Request::builder()
        .uri("/v1/chat/completions")
        .method("POST")
        .header("authorization", format!("Bearer {}", env.key))
        .header("content-type", "application/json")
        .body(Body::from_stream(broken))
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), 400);
    let id = resp.headers()["kaeso-request-id"]
        .to_str()
        .unwrap()
        .to_owned();
    let body = axum::body::to_bytes(resp.into_body(), 1 << 20)
        .await
        .unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        json["error"]["message"],
        "The request body broke off before it was complete; send it again."
    );
    let o = outcome(&env, |o| o.request_id.to_string() == id).await;
    assert_eq!(o.error_kind.as_deref(), Some("invalid_request"));
    assert!(env.mock.received().is_empty());
}

#[tokio::test]
async fn a_stream_its_app_stopped_reading_is_recorded_as_a_shutdown_when_kaeso_restarts() {
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let env = env(&[]).await;
    let tag = "unread-at-shutdown";
    let body = streaming(chat(
        "claude-haiku-4-5",
        &format!(
            "Hi [mock:gen=8] [mock:tps=400000] [mock:endless] [mock:delta=4096] [mock:tag={tag}]"
        ),
    ));
    // Holds the reply without asking for more, as only a connection over HTTP/2 does.
    let req = Request::builder()
        .uri("/v1/chat/completions")
        .version(axum::http::Version::HTTP_2)
        .method("POST")
        .header("authorization", format!("Bearer {}", env.key))
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), 200);
    let id = resp.headers()["kaeso-request-id"]
        .to_str()
        .unwrap()
        .to_owned();
    let mut unread = resp.into_body();
    assert!(unread.frame().await.unwrap().unwrap().is_data());
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while env.mock.text_sent(tag) < 1 << 20 {
        assert!(
            std::time::Instant::now() < deadline,
            "the mock stopped sending at {} bytes",
            env.mock.text_sent(tag)
        );
        tokio::task::yield_now().await;
    }
    assert_eq!(
        env.app.state.in_flight.end(Duration::from_secs(10)).await,
        0
    );
    drop(unread);
    let o = outcome(&env, |o| o.request_id.to_string() == id).await;
    assert_eq!(
        o.error_kind.as_deref(),
        Some("shutdown"),
        "{:?}",
        o.error_message
    );
    assert_eq!(o.status, 503);
}

#[tokio::test]
async fn a_request_body_dripped_in_time_for_each_part_is_refused_at_its_deadline() {
    use axum::body::{Body, Bytes};
    use axum::http::Request;
    use tokio::sync::mpsc;
    use tokio::time::Instant;
    use tower::ServiceExt;
    const DEADLINE: Duration = Duration::from_secs(2);
    const GAP: Duration = Duration::from_millis(400);
    let env = env(&[
        ("KAESO_SERVER_BODY_READ_TIMEOUT", "1s"),
        ("KAESO_SERVER_BODY_READ_DEADLINE", "2s"),
    ])
    .await;
    let (parts, queued) = mpsc::unbounded_channel::<Bytes>();
    let (asking, mut asked) = mpsc::unbounded_channel::<()>();
    let dripped = futures::stream::unfold((queued, asking), |(mut queued, asking)| async move {
        asking.send(()).ok()?;
        let part = queued.recv().await?;
        Some((Ok::<_, std::io::Error>(part), (queued, asking)))
    });
    let req = Request::builder()
        .uri("/v1/chat/completions")
        .method("POST")
        .header("authorization", format!("Bearer {}", env.key))
        .header("content-type", "application/json")
        .body(Body::from_stream(dripped))
        .unwrap();
    let sent = Instant::now();
    let answer = tokio::spawn(env.app.router.clone().oneshot(req));
    asked.recv().await.expect("the gateway reads the body");
    let reading = Instant::now();
    tokio::time::pause();
    let mut bytes = serde_json::to_vec(&chat("gpt-4o", "Hi"))
        .unwrap()
        .into_iter();
    let refused = loop {
        tokio::time::advance(GAP).await;
        let byte = bytes
            .next()
            .expect("the gateway refuses the body before all of it arrives");
        let _ = parts.send(Bytes::from(vec![byte]));
        if asked.recv().await.is_none() {
            break Instant::now();
        }
    };
    tokio::time::resume();
    assert!(refused >= sent + DEADLINE, "{:?}", refused - sent);
    assert!(
        refused < reading + DEADLINE + GAP,
        "{:?}",
        refused - reading
    );
    let resp = answer.await.unwrap().unwrap();
    assert_eq!(resp.status(), 400);
    let body = axum::body::to_bytes(resp.into_body(), 1 << 20)
        .await
        .unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        json["error"]["message"],
        "The request body did not arrive in time; send it again."
    );
    assert!(env.mock.received().is_empty());
}

fn gemini_frames(text: &str) -> (usize, Vec<Value>) {
    if text.is_empty() {
        return (0, Vec::new());
    }
    let body = text
        .strip_suffix("\n\n")
        .unwrap_or_else(|| panic!("unterminated Gemini SSE stream: {text:?}"));
    let mut keepalives = 0;
    let mut chunks = Vec::new();
    for frame in body.split("\n\n") {
        if frame.is_empty() {
            keepalives += 1;
        } else {
            let data = frame
                .strip_prefix("data: ")
                .unwrap_or_else(|| panic!("unexpected Gemini SSE frame: {frame:?} in {text:?}"));
            chunks.push(serde_json::from_str(data.trim_end()).unwrap());
        }
    }
    (keepalives, chunks)
}

#[tokio::test]
async fn tool_call_arguments_stream_to_anthropic_apps_and_gemini_apps_hear_keepalives_meanwhile() {
    let env = env(&[("KAESO_STREAMS_KEEPALIVE_INTERVAL", "1s")]).await;
    let r = env
        .app
        .post(
            &format!("/orgs/{}/projects/{}/models", env.owner.org_id, env.project),
            json!({
                "provider": "openai", "model_id": "chat-only", "custom": true,
                "overrides": {
                    "input_modalities": ["text"], "output_modalities": ["text"],
                    "context_limit": 32000, "output_limit": 4000,
                    "input_price": "1", "output_price": "1", "egress_dialect": "openai_chat"
                }
            }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, 201, "{:?}", r.body);
    let responses = "Weather? [mock:fixture=function-call-stream] [mock:slow=500]";
    let chat = "Weather? [mock:fixture=tools-single] [mock:slow=250]";
    let boston = json!({ "city": "Boston", "unit": "fahrenheit" });
    let paris = json!({ "location": "Paris, France", "unit": "celsius" });
    let anthropic = [
        ("gpt-4o", responses, DialectId::OpenAiResponses, &boston),
        ("chat-only", chat, DialectId::OpenAiChat, &paris),
    ]
    .map(|(model, text, provider, arguments)| {
        let env = &env;
        async move {
            let body = streaming(messages(model, text));
            let r = send(env, "/v1/messages", true, body).await;
            assert_eq!(r.status, 200, "{model}: {}", r.text());
            let text = r.text();
            let ping = keepalive_of(DialectId::AnthropicMessages);
            let frames: Vec<&str> = text.split_inclusive("\n\n").collect();
            let at = |event: &str| {
                frames
                    .iter()
                    .position(|f| f.starts_with(&format!("event: {event}\n")))
                    .unwrap_or_else(|| panic!("{model}: no {event} in {text}"))
            };
            assert!(
                at("content_block_delta") < at("content_block_stop"),
                "{model}: {text}"
            );
            let deltas: Vec<Value> = frames
                .iter()
                .filter(|f| f.starts_with("event: content_block_delta\n"))
                .map(|f| {
                    serde_json::from_str(f.lines().nth(1).unwrap().trim_start_matches("data: "))
                        .unwrap()
                })
                .collect();
            assert!(deltas.len() > 1, "{model}: {text}");
            assert!(
                deltas
                    .iter()
                    .all(|d| d["delta"]["type"] == "input_json_delta"),
                "{model}: {text}"
            );
            let joined: String = deltas
                .iter()
                .map(|d| d["delta"]["partial_json"].as_str().unwrap())
                .collect();
            let sent: Value = serde_json::from_str(&joined).unwrap();
            assert_eq!(&sent, arguments, "{model}");
            assert!(
                text.contains("\"stop_reason\":\"tool_use\""),
                "{model}: {text}"
            );
            let id = r.header("kaeso-request-id").unwrap().to_owned();
            let o = outcome(env, |o| o.request_id.to_string() == id).await;
            assert_eq!(o.egress, Some(provider), "{model}");
            let written = frames.iter().filter(|f| **f == ping).count();
            assert_eq!(
                o.stream_progress.unwrap().keepalives as usize,
                written,
                "{model}: {text}"
            );
        }
    });
    let gemini = async {
        let path = format!(
            "/v1beta/models/gpt-4o:streamGenerateContent?alt=sse&key={}",
            env.key
        );
        let body = json!({ "contents": [{ "role": "user", "parts": [{ "text": responses }] }] });
        let r = call(&env, &path, None, false, Some(body)).await;
        assert_eq!(r.status, 200, "{}", r.text());
        let text = r.text();
        assert_eq!(keepalive_of(DialectId::Gemini), "\n\n");
        let (blank, chunks) = gemini_frames(&text);
        assert!(blank >= 2, "{text:?}");
        let calls: Vec<&Value> = chunks
            .iter()
            .filter_map(|c| c["candidates"][0]["content"]["parts"].as_array())
            .flatten()
            .filter_map(|p| p.get("functionCall"))
            .collect();
        assert_eq!(calls.len(), 1, "{text}");
        assert_eq!(calls[0]["name"], "get_weather");
        assert_eq!(calls[0]["args"], boston);
        let before = text.find("functionCall").unwrap();
        let (waiting, _) = gemini_frames(&text[..text[..before].rfind("data: ").unwrap()]);
        assert_eq!(waiting, blank, "{text:?}");
        let id = r.header("kaeso-request-id").unwrap().to_owned();
        let o = outcome(&env, |o| o.request_id.to_string() == id).await;
        assert_eq!(o.stream_progress.unwrap().keepalives as usize, blank);
    };
    tokio::join!(futures::future::join_all(anthropic), gemini);
}

#[tokio::test]
async fn the_request_log_counts_the_keepalives_written_in_place_of_hidden_events() {
    let env = env(&[]).await;
    let body = streaming(chat(
        "claude-haiku-4-5",
        "Think [mock:fixture=thinking-long-tool-loop]",
    ));
    let r = send(&env, "/v1/chat/completions", false, body).await;
    assert_eq!(r.status, 200, "{}", r.text());
    let text = r.text();
    let keepalive = keepalive_of(DialectId::OpenAiChat);
    let written = text.matches(&keepalive).count();
    assert!(written >= 2, "{text}");
    let id = r.header("kaeso-request-id").unwrap().to_owned();
    let o = outcome(&env, |o| o.request_id.to_string() == id).await;
    assert_eq!(o.stream_progress.unwrap().keepalives as usize, written);

    let body = streaming(messages("claude-haiku-4-5", "Hi"));
    let r = send(&env, "/v1/messages", true, body).await;
    assert_eq!(r.status, 200, "{}", r.text());
    assert!(r.text().contains("event: ping\n"), "{}", r.text());
    let id = r.header("kaeso-request-id").unwrap().to_owned();
    let o = outcome(&env, |o| o.request_id.to_string() == id).await;
    assert_eq!(
        o.stream_progress.unwrap().keepalives,
        0,
        "the provider's own pings are its events"
    );
}

#[tokio::test]
async fn a_stream_counts_as_a_model_request_in_flight_until_it_ends() {
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let recorder = metrics_exporter_prometheus::PrometheusBuilder::new().build_recorder();
    let handle = recorder.handle();
    let _local = metrics::set_default_local_recorder(&recorder);
    let env = env(&[]).await;
    let in_flight = || -> f64 {
        handle
            .render()
            .lines()
            .find_map(|l| l.strip_prefix("kaeso_model_requests_in_flight "))
            .map_or(0.0, |v| v.parse().unwrap())
    };
    let body = streaming(messages("claude-haiku-4-5", "Tell me a story [mock:slow]"));
    let req = Request::builder()
        .uri("/v1/messages")
        .method("POST")
        .header("x-api-key", &env.key)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), 200);
    assert_eq!(in_flight(), 1.0, "the stream outlives its handler");
    resp.into_body().collect().await.unwrap();
    env.app.state.in_flight.settled().await;
    let mut left = in_flight();
    for _ in 0..100 {
        if left == 0.0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
        left = in_flight();
    }
    assert_eq!(left, 0.0);
}
