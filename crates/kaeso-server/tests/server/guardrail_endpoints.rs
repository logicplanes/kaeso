#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use crate::common;

use std::time::Duration;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::v1::{Answer, Env};
use http_body_util::BodyExt;
use kaeso_testkit::guardrail::MockGuardrail;
use serde_json::{Value, json};
use tower::ServiceExt;

const EMAIL: &str = "ada@example.com";

struct Endpoint {
    kind: &'static str,
    path: &'static str,
    body: fn(&str) -> Value,
}

const ENDPOINTS: [Endpoint; 10] = [
    Endpoint {
        kind: "chat",
        path: "/v1/chat/completions",
        body: |t| json!({ "model": "gpt-4o", "messages": [{ "role": "user", "content": t }] }),
    },
    Endpoint {
        kind: "token_count",
        path: "/v1/messages/count_tokens",
        body: |t| json!({ "model": "claude-haiku-4-5", "messages": [{ "role": "user", "content": t }] }),
    },
    Endpoint {
        kind: "embedding",
        path: "/v1/embeddings",
        body: |t| json!({ "model": "text-embedding-3-small", "input": [t, "second"] }),
    },
    Endpoint {
        kind: "rerank",
        path: "/v1/rerank",
        body: |t| json!({ "model": "rerank-v5.0-fast", "query": "Who is it?", "documents": ["first", t] }),
    },
    Endpoint {
        kind: "decision",
        path: "/v1/decisions",
        body: |t| {
            json!({ "model": "gpt-6-luna", "input": t, "questions": [
            { "type": "predicate", "name": "polite", "instructions": "Is it polite?" }
        ] })
        },
    },
    Endpoint {
        kind: "image",
        path: "/v1/images/generations",
        body: |t| json!({ "model": "gpt-image-2", "prompt": t }),
    },
    Endpoint {
        kind: "video",
        path: "/v1/videos",
        body: |t| json!({ "model": "grok-imagine-video-1.5", "prompt": t }),
    },
    Endpoint {
        kind: "speech",
        path: "/v1/audio/speech",
        body: |t| json!({ "model": "gpt-4o-mini-tts", "input": t, "voice": "alloy" }),
    },
    Endpoint {
        kind: "sound_effect",
        path: "/v1/sound-generation",
        body: |t| json!({ "text": t, "duration_seconds": 0.5 }),
    },
    Endpoint {
        kind: "music",
        path: "/v1/music",
        body: |t| json!({ "prompt": t, "music_length_ms": 3000 }),
    },
];

async fn env() -> Env {
    let env = common::v1::env(
        None,
        Some(&[("KAESO_GUARDRAILS_ALLOWED_NETWORKS", "127.0.0.0/8")]),
    )
    .await;
    env.app
        .state
        .clickhouse
        .as_ref()
        .unwrap()
        .migrate(&env.app.state.pg)
        .await
        .unwrap();
    let org = &env.owner.org_id;
    for (provider, secret) in [
        ("cohere", "cohere-test-credential-0007"),
        ("xai", "xai-test-credential-0000000000000000000000000000"),
        ("elevenlabs", "elevenlabs-test-credential-000000000000"),
    ] {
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
    for (provider, model) in [
        ("openai", "text-embedding-3-small"),
        ("cohere", "rerank-v5.0-fast"),
        ("openai", "gpt-6-luna"),
        ("openai", "gpt-image-2"),
        ("xai", "grok-imagine-video-1.5"),
        ("openai", "gpt-4o-mini-tts"),
        ("elevenlabs", "eleven_text_to_sound_v2"),
        ("elevenlabs", "music_v1"),
    ] {
        let r = env
            .app
            .post(
                &format!("/orgs/{org}/projects/{}/models", env.project),
                json!({ "provider": provider, "model_id": model }),
                Some(&env.owner.cookie),
            )
            .await;
        assert!(
            r.status == StatusCode::CREATED || r.status == StatusCode::CONFLICT,
            "{model}: {:?}",
            r.body
        );
    }
    env
}

async fn attach(env: &Env, guardrail: Value) {
    let path = format!("/orgs/{}/guardrails", env.owner.org_id);
    let r = env
        .app
        .post(&path, guardrail, Some(&env.owner.cookie))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let id = r.body["guardrail"]["id"].as_str().unwrap();
    let set = env
        .app
        .call(
            Method::PUT,
            &format!("{path}/projects"),
            Some(json!({ "project": env.project, "guardrails": [id] })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(set.status, StatusCode::OK, "{:?}", set.body);
}

async fn rules(env: &Env, rules: Value) {
    attach(
        env,
        json!({ "kind": "rules", "name": "Built-in", "rules": rules }),
    )
    .await;
}

async fn send(env: &Env, e: &Endpoint, text: &str) -> Answer {
    env.mock.clear();
    let req = Request::builder()
        .uri(e.path)
        .method("POST")
        .header("authorization", format!("Bearer {}", env.key))
        .header("x-api-key", &env.key)
        .header("xi-api-key", &env.key)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&(e.body)(text)).unwrap()))
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let headers = resp.headers().clone();
    let body = resp
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec();
    env.app.state.in_flight.settled().await;
    Answer {
        status,
        headers,
        body,
    }
}

// The mock provider answers music with the 402 it was recorded with, after it took the request.
fn reached(e: &Endpoint, a: &Answer) -> bool {
    a.status.is_success() || e.kind == "music"
}

fn provider_got(env: &Env) -> String {
    env.mock
        .received()
        .iter()
        .map(|r| String::from_utf8_lossy(&r.body).into_owned())
        .collect::<Vec<_>>()
        .join("\n")
}

async fn logged(env: &Env, a: &Answer) -> Value {
    kaeso_server::services::logs::flush_all(&env.app.state, Duration::from_secs(10)).await;
    let id = a.header("kaeso-request-id").unwrap();
    let r = env
        .app
        .get(
            &format!(
                "/orgs/{}/projects/{}/logs/{id}",
                env.owner.org_id, env.project
            ),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body
}

#[tokio::test]
async fn every_endpoint_sends_its_provider_the_placeholder_of_a_masked_value() {
    let env = env().await;
    rules(&env, json!({ "detectors": { "email": "mask" } })).await;
    for e in &ENDPOINTS {
        let a = send(&env, e, &format!("Write to {EMAIL} today")).await;
        assert!(reached(e, &a), "{}: {}", e.kind, a.text());
        let got = provider_got(&env);
        assert!(
            got.contains("Write to [EMAIL_1] today"),
            "{}: {got}",
            e.kind
        );
        assert!(!got.contains(EMAIL), "{}: {got}", e.kind);
        let header = a.header("kaeso-guardrails").unwrap();
        assert!(
            header.starts_with(r#""Built-in";phase=request;action=replace;dur="#),
            "{}: {header}",
            e.kind
        );
        let entry = logged(&env, &a).await;
        assert_eq!(
            entry["guardrails"][0]["found"],
            json!({ "email": 1 }),
            "{}",
            e.kind
        );
        assert!(!entry.to_string().contains(EMAIL), "{}: {entry}", e.kind);
    }
}

#[tokio::test]
async fn every_endpoint_refuses_a_request_with_a_blocked_value_before_any_provider() {
    let env = env().await;
    rules(&env, json!({ "detectors": { "email": "block" } })).await;
    for e in &ENDPOINTS {
        let a = send(&env, e, &format!("Write to {EMAIL} today")).await;
        // Cohere writes a filtered request as 498; every other format as 400.
        let want = if e.kind == "rerank" { 498 } else { 400 };
        assert_eq!(a.status.as_u16(), want, "{}: {}", e.kind, a.text());
        assert!(
            a.text().contains(
                "The guardrail `Built-in` blocked this request: it contains an email address."
            ),
            "{}: {}",
            e.kind,
            a.text()
        );
        assert!(env.mock.received().is_empty(), "{}", e.kind);
        let header = a.header("kaeso-guardrails").unwrap();
        assert!(
            header.starts_with(r#""Built-in";phase=request;action=block;category="email";dur="#),
            "{}: {header}",
            e.kind
        );
    }
}

#[tokio::test]
async fn every_endpoint_counts_a_value_and_sends_it_unchanged_while_the_log_masks_it() {
    let env = env().await;
    rules(
        &env,
        json!({ "detectors": { "email": "flag" }, "mask_log": true }),
    )
    .await;
    for e in &ENDPOINTS {
        let a = send(&env, e, &format!("Write to {EMAIL} today")).await;
        assert!(reached(e, &a), "{}: {}", e.kind, a.text());
        let got = provider_got(&env);
        assert!(
            got.contains(&format!("Write to {EMAIL} today")),
            "{}: {got}",
            e.kind
        );
        let header = a.header("kaeso-guardrails").unwrap();
        assert!(
            header.starts_with(r#""Built-in";phase=request;action=allow;dur="#),
            "{}: {header}",
            e.kind
        );
        let entry = logged(&env, &a).await;
        assert_eq!(
            entry["guardrails"][0]["found"],
            json!({ "email": 1 }),
            "{}",
            e.kind
        );
        assert!(!entry.to_string().contains(EMAIL), "{}: {entry}", e.kind);
    }
}

#[tokio::test]
async fn every_endpoint_takes_a_services_replacement_and_tells_it_the_endpoint() {
    let env = env().await;
    let service = MockGuardrail::start().await;
    attach(
        &env,
        json!({ "name": "Secrets", "url": service.url("/check") }),
    )
    .await;
    rules_after(&env).await;
    for e in &ENDPOINTS {
        let a = send(&env, e, "my secret is 42").await;
        assert!(reached(e, &a), "{}: {}", e.kind, a.text());
        let got = provider_got(&env);
        assert!(got.contains("my [REDACTED] is 42"), "{}: {got}", e.kind);
        assert!(!got.contains("secret"), "{}: {got}", e.kind);
        let asked = service.seen().pop().unwrap().body;
        assert_eq!(asked["endpoint"], e.kind);
        assert_eq!(asked["phase"], "request");
        let header = a.header("kaeso-guardrails").unwrap();
        let runs: Vec<&str> = header.split(", ").collect();
        assert_eq!(runs.len(), 2, "{}: {header}", e.kind);
        assert!(
            runs[0]
                .starts_with(r#""Secrets";phase=request;action=replace;category="secrets";dur="#),
            "{}: {header}",
            e.kind
        );
        assert!(
            runs[1].starts_with(r#""Built-in";phase=request;action=allow;dur="#),
            "{}: {header}",
            e.kind
        );
    }
}

// Puts built-in rules behind the service the project already uses, so a reply lists two runs.
async fn rules_after(env: &Env) {
    let path = format!("/orgs/{}/guardrails", env.owner.org_id);
    let r = env
        .app
        .post(
            &path,
            json!({ "kind": "rules", "name": "Built-in", "rules": { "detectors": { "email": "flag" } } }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let list = env.app.get(&path, &env.owner.cookie).await;
    let ids: Vec<Value> = ["Secrets", "Built-in"]
        .iter()
        .map(|name| {
            list.body["data"]
                .as_array()
                .unwrap()
                .iter()
                .find(|g| g["name"] == *name)
                .unwrap()["id"]
                .clone()
        })
        .collect();
    let set = env
        .app
        .call(
            Method::PUT,
            &format!("{path}/projects"),
            Some(json!({ "project": env.project, "guardrails": ids })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(set.status, StatusCode::OK, "{:?}", set.body);
}

#[tokio::test]
async fn a_replacement_of_another_shape_is_refused_on_every_endpoint() {
    let env = env().await;
    let service = MockGuardrail::start().await;
    attach(
        &env,
        json!({ "name": "Odd", "url": service.url("/misshapen") }),
    )
    .await;
    for e in &ENDPOINTS {
        let a = send(&env, e, "Hello there").await;
        assert!(
            a.status.is_server_error(),
            "{}: {} {}",
            e.kind,
            a.status,
            a.text()
        );
        assert!(env.mock.received().is_empty(), "{}", e.kind);
        assert!(
            a.header("kaeso-guardrails")
                .unwrap()
                .contains("action=block;failure=invalid"),
            "{}",
            e.kind
        );
    }
}

#[tokio::test]
async fn transcriptions_pass_unchecked() {
    let env = env().await;
    rules(&env, json!({ "detectors": { "email": "block" } })).await;
    let org = &env.owner.org_id;
    let r = env
        .app
        .post(
            &format!("/orgs/{org}/projects/{}/models", env.project),
            json!({ "provider": "openai", "model_id": "whisper-1" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert!(r.status == StatusCode::CREATED || r.status == StatusCode::CONFLICT);
    let boundary = "kaeso-test";
    let mut body = Vec::new();
    for (name, value) in [("model", "whisper-1"), ("prompt", EMAIL)] {
        body.extend_from_slice(
            format!(
                "--{boundary}\r\ncontent-disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            )
            .as_bytes(),
        );
    }
    body.extend_from_slice(
        format!("--{boundary}\r\ncontent-disposition: form-data; name=\"file\"; filename=\"a.wav\"\r\ncontent-type: audio/wav\r\n\r\nRIFF\r\n--{boundary}--\r\n")
            .as_bytes(),
    );
    let req = Request::builder()
        .uri("/v1/audio/transcriptions")
        .method("POST")
        .header("authorization", format!("Bearer {}", env.key))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
    assert!(resp.headers().get("kaeso-guardrails").is_none());
    assert_ne!(resp.status(), StatusCode::BAD_REQUEST);
}

fn line(i: usize, text: &str) -> String {
    json!({ "custom_id": format!("request-{i}"), "method": "POST", "url": "/v1/chat/completions",
        "body": { "model": "openai/gpt-4o", "messages": [{ "role": "user", "content": text }] } })
    .to_string()
}

async fn upload(env: &Env, texts: &[&str]) -> Answer {
    let file: String = texts
        .iter()
        .enumerate()
        .map(|(i, text)| line(i, text) + "\n")
        .collect();
    upload_file(env, &file).await
}

async fn upload_file(env: &Env, file: &str) -> Answer {
    env.mock.clear();
    let form = kaeso_codecs::multipart::FormWriter::write(&[
        kaeso_codecs::multipart::FormField::Text("purpose", "batch"),
        kaeso_codecs::multipart::FormField::File(
            "file",
            "input.jsonl",
            "application/jsonl",
            file.as_bytes(),
        ),
    ]);
    let req = Request::builder()
        .uri("/v1/files")
        .method("POST")
        .header("authorization", format!("Bearer {}", env.key))
        .header("content-type", form.content_type())
        .body(Body::from(form.into_body()))
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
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

#[tokio::test]
async fn a_batch_files_lines_are_masked_before_the_provider_stores_them() {
    let env = env().await;
    rules(&env, json!({ "detectors": { "email": "mask" } })).await;
    let r = upload(&env, &["Say blue.", &format!("Write to {EMAIL} today")]).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let got = provider_got(&env);
    assert!(got.contains("Say blue."), "{got}");
    assert!(got.contains("Write to [EMAIL_1] today"), "{got}");
    assert!(!got.contains(EMAIL), "{got}");
    assert!(got.contains("\"custom_id\":\"request-1\""), "{got}");
}

#[tokio::test]
async fn a_batch_file_is_refused_by_the_line_a_guardrail_blocks() {
    let env = env().await;
    rules(&env, json!({ "detectors": { "email": "block" } })).await;
    let r = upload(&env, &["Say blue.", &format!("Write to {EMAIL} today")]).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "Line 2 of the file: The guardrail `Built-in` blocked this request: it contains an email address."
    );
    assert!(env.mock.received().is_empty());
}

#[tokio::test]
async fn a_batch_files_lines_take_a_services_replacement_and_name_their_source() {
    let env = env().await;
    let service = MockGuardrail::start().await;
    attach(
        &env,
        json!({ "name": "Secrets", "url": service.url("/check") }),
    )
    .await;
    let r = upload(&env, &["my secret is 42"]).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let got = provider_got(&env);
    assert!(got.contains("my [REDACTED] is 42"), "{got}");
    let asked = service.seen().pop().unwrap().body;
    assert_eq!(
        (&asked["source"], &asked["endpoint"]),
        (&json!("batch"), &json!("chat"))
    );
}

#[tokio::test]
async fn the_response_cache_keys_on_the_text_after_masking() {
    let env = env().await;
    let on = env
        .app
        .call(
            Method::PATCH,
            &format!(
                "/orgs/{}/projects/{}/response-cache",
                env.owner.org_id, env.project
            ),
            Some(json!({ "enabled": true })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(on.status, StatusCode::OK, "{:?}", on.body);
    rules(&env, json!({ "detectors": { "email": "mask" } })).await;
    for e in ENDPOINTS
        .iter()
        .filter(|e| ["chat", "embedding", "rerank", "decision"].contains(&e.kind))
    {
        let first = send(&env, e, &format!("Write to {EMAIL} today")).await;
        assert_eq!(first.header("kaeso-cache"), Some("miss"), "{}", e.kind);
        let same = send(&env, e, "Write to bob@example.com today").await;
        assert_eq!(same.header("kaeso-cache"), Some("hit"), "{}", e.kind);
        assert!(env.mock.received().is_empty(), "{}", e.kind);
        let other = send(&env, e, &format!("Call {EMAIL} today")).await;
        assert_eq!(other.header("kaeso-cache"), Some("miss"), "{}", e.kind);
    }
}

#[tokio::test]
async fn a_card_number_written_as_a_json_number_reaches_the_provider_masked() {
    let env = env().await;
    rules(&env, json!({ "detectors": { "card": "mask" } })).await;
    env.mock.clear();
    let body = json!({ "model": "gpt-6-luna", "messages": [
        { "role": "user", "content": "Pay it." },
        { "role": "assistant", "tool_calls": [{ "id": "call_1", "type": "function", "function": {
            "name": "pay", "arguments": "{\"card\":4111111111111111}"
        } }] },
        { "role": "tool", "tool_call_id": "call_1", "content": "paid" }
    ] });
    let a = common::v1::call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(body),
    )
    .await;
    assert!(a.status.is_success(), "{}", a.text());
    let got = provider_got(&env);
    assert!(got.contains(r#"{\"card\":\"[CARD_1]\"}"#), "{got}");
    assert!(!got.contains("4111111111111111"), "{got}");
}

#[tokio::test]
async fn speech_is_charged_for_the_characters_it_sends_after_masking() {
    let env = env().await;
    rules(&env, json!({ "detectors": { "email": "mask" } })).await;
    let speech = ENDPOINTS.iter().find(|e| e.kind == "speech").unwrap();
    let a = send(&env, speech, &format!("Write to {EMAIL} today")).await;
    assert!(a.status.is_success(), "{}", a.text());
    let entry = logged(&env, &a).await;
    let sent = "Write to [EMAIL_1] today".chars().count() as u64;
    assert_eq!(
        (&entry["media"]["unit"], entry["media"]["input"].as_u64()),
        (&json!("character"), Some(sent)),
        "{entry}"
    );
}

#[tokio::test]
async fn a_batch_file_names_its_first_blocked_line_across_the_lines_checked_at_once() {
    let env = env().await;
    let service = MockGuardrail::start().await;
    attach(
        &env,
        json!({ "name": "Words", "url": service.url("/check") }),
    )
    .await;
    let mut texts = vec!["fine"; 50];
    texts[33] = "forbidden";
    texts[37] = "forbidden";
    let r = upload(&env, &texts).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "Line 34 of the file: The guardrail `Words` blocked this request: Forbidden words are not allowed."
    );
    assert_eq!(r.json()["error"]["param"], "file");
    assert!(env.mock.received().is_empty());
    assert_eq!(
        service.seen().len(),
        48,
        "the window with line 34 ends the check"
    );
    texts[3] = "forbidden";
    let r = upload(&env, &texts).await;
    assert!(
        r.text()
            .contains("Line 4 of the file: The guardrail `Words` blocked"),
        "{}",
        r.text()
    );
}

#[tokio::test]
async fn a_malformed_batch_file_is_refused_before_a_guardrail_is_asked() {
    let env = env().await;
    let service = MockGuardrail::start().await;
    attach(
        &env,
        json!({ "name": "Words", "url": service.url("/check") }),
    )
    .await;
    let file = format!(
        "{}\n\n{}\nnot json\n",
        line(0, "forbidden"),
        line(1, "fine")
    );
    let r = upload_file(&env, &file).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "Line 4 of the file: it isn't a JSON object."
    );
    assert!(service.seen().is_empty());
    let file = format!("{}\n\n{}\n", line(0, "fine"), line(1, "forbidden"));
    let r = upload_file(&env, &file).await;
    assert!(
        r.text()
            .contains("Line 3 of the file: The guardrail `Words` blocked"),
        "the number counts the blank line: {}",
        r.text()
    );
}

#[tokio::test]
async fn a_refused_batch_file_counts_against_the_request_rates() {
    let env = env().await;
    let service = MockGuardrail::start().await;
    attach(
        &env,
        json!({ "name": "Words", "url": service.url("/check") }),
    )
    .await;
    let r = env
        .app
        .post(
            &format!("/orgs/{}/projects/{}/limits", env.owner.org_id, env.project),
            json!({ "level": "project", "kind": "request_rate", "period": "minute", "amount": 1 }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let r = upload(&env, &["forbidden"]).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    let r = upload(&env, &["fine"]).await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.text());
    assert_eq!(service.seen().len(), 1, "the guardrail wasn't asked again");
}

#[tokio::test]
async fn a_request_without_text_is_not_asked_about() {
    let env = env().await;
    let service = MockGuardrail::start().await;
    attach(
        &env,
        json!({ "name": "Words", "url": service.url("/check") }),
    )
    .await;
    let embedding = ENDPOINTS.iter().find(|e| e.kind == "embedding").unwrap();
    let tokens = Endpoint {
        body: |_| json!({ "model": "text-embedding-3-small", "input": [[1, 2, 3]] }),
        ..*embedding
    };
    let a = send(&env, &tokens, "").await;
    assert!(a.status.is_success(), "{}", a.text());
    assert!(a.header("kaeso-guardrails").is_none());
    assert!(service.seen().is_empty());
}

#[tokio::test]
async fn a_service_test_names_a_format_of_its_endpoint_and_replies_only_for_chat() {
    let env = env().await;
    let service = MockGuardrail::start().await;
    let path = format!("/orgs/{}/guardrails", env.owner.org_id);
    let r = env
        .app
        .post(
            &path,
            json!({ "name": "Words", "url": service.url("/check"), "phases": ["request", "reply"] }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let id = r.body["guardrail"]["id"].as_str().unwrap().to_owned();
    let said = json!([{ "role": "user", "content": [{ "type": "text", "text": "Hi" }] }]);
    for (endpoint, format) in [
        ("chat", "openai_chat"),
        ("token_count", "anthropic_messages"),
        ("embedding", "openai_embeddings"),
        ("rerank", "cohere_rerank"),
        ("music", "elevenlabs"),
    ] {
        let r = env
            .app
            .post(
                &format!("{path}/{id}/test"),
                json!({ "endpoint": endpoint, "messages": said }),
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{endpoint}: {:?}", r.body);
        let asked = service.seen().pop().unwrap().body;
        assert_eq!(
            (&asked["endpoint"], &asked["format"]),
            (&json!(endpoint), &json!(format))
        );
    }
    let r = env
        .app
        .post(
            &format!("{path}/{id}/test"),
            json!({ "phase": "reply", "endpoint": "embedding", "messages": said,
                "reply": { "role": "assistant", "content": [{ "type": "text", "text": "Hi" }] } }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "endpoint");
}

async fn create_batch(env: &Env, file: &str) -> Answer {
    env.mock.clear();
    let body = json!({ "input_file_id": file, "endpoint": "/v1/chat/completions", "completion_window": "24h" });
    let req = Request::builder()
        .uri("/v1/batches")
        .method("POST")
        .header("authorization", format!("Bearer {}", env.key))
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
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

fn file_id(a: &Answer) -> String {
    assert_eq!(a.status, StatusCode::OK, "{}", a.text());
    a.json()["id"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn a_project_whose_guardrails_check_replies_runs_no_batches() {
    let env = env().await;
    let file = file_id(&upload(&env, &["Say blue."]).await);
    let service = MockGuardrail::start().await;
    attach(
        &env,
        json!({ "name": "Replies", "url": service.url("/check"), "phases": ["reply"] }),
    )
    .await;
    let refused = "This project's guardrails check replies, which batches skip; send the requests one by one.";
    let r = upload(&env, &["Say blue."]).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(r.json()["error"]["message"], refused);
    assert!(env.mock.received().is_empty());
    let r = create_batch(&env, &file).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(r.json()["error"]["message"], refused);
    assert!(
        env.mock.received().is_empty(),
        "no batch reached the provider"
    );
    assert!(service.seen().is_empty());
}

#[tokio::test]
async fn a_batch_takes_only_a_file_the_projects_request_guardrails_checked() {
    let env = env().await;
    let text = format!("Write to {EMAIL} today");
    let before = file_id(&upload(&env, &[&text]).await);
    rules(&env, json!({ "detectors": { "email": "mask" } })).await;
    let unchecked = |r: &Answer| {
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
        assert_eq!(
            (&r.json()["error"]["message"], &r.json()["error"]["param"]),
            (
                &json!(
                    "The project's guardrails haven't checked this file; upload it again so they do."
                ),
                &json!("input_file_id")
            )
        );
    };
    let r = create_batch(&env, &before).await;
    unchecked(&r);
    assert!(
        env.mock.received().is_empty(),
        "the unchecked text stays here"
    );
    let delete = Request::builder()
        .uri(format!("/v1/files/{before}"))
        .method("DELETE")
        .header("authorization", format!("Bearer {}", env.key))
        .body(Body::empty())
        .unwrap();
    let resp = env.app.router.clone().oneshot(delete).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK, "the mock reuses its file id");

    let checked = file_id(&upload(&env, &[&text]).await);
    assert!(provider_got(&env).contains("Write to [EMAIL_1] today"));
    let r = create_batch(&env, &checked).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());

    let uploaded_earlier = checked
        .parse::<kaeso_core::id::BatchFileId>()
        .unwrap()
        .uuid();
    sqlx::query("UPDATE batch_files SET guarded_by = NULL WHERE id = $1")
        .bind(uploaded_earlier)
        .execute(&env.app.state.pg)
        .await
        .unwrap();
    unchecked(&create_batch(&env, &checked).await);
}
