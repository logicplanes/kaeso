use crate::common;

use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::v1::{ANTHROPIC_SECRET, Capture, Env, OPENAI_SECRET, call, chat, messages};
use http_body_util::BodyExt;
use secrecy::ExposeSecret;
use serde_json::json;
use tower::ServiceExt;

async fn env() -> Env {
    let capture = Arc::new(Capture::default());
    common::v1::env(Some(capture), None).await
}

#[tokio::test]
async fn same_provider_calls_send_the_credential_and_only_kpp_output() {
    let env = env().await;
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("claude-haiku-4-5", "Hello")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.json()["type"], "message");
    assert_eq!(r.header("kaeso-model"), Some("claude-haiku-4-5"));
    assert_eq!(r.header("kaeso-provider"), Some("anthropic"));
    assert!(r.header("kaeso-request-id").unwrap().starts_with("req_"));
    let sent = env.mock.last().unwrap();
    assert_eq!(sent.path, "/v1/messages");
    assert_eq!(sent.header("x-api-key"), Some(ANTHROPIC_SECRET));
    assert_eq!(sent.header("authorization"), None);
    assert!(
        !sent.headers.iter().any(|(_, v)| v.contains(&env.key)),
        "the Kaeso key never reaches a provider"
    );
    assert_eq!(sent.header("anthropic-version"), Some("2023-06-01"));

    let outcomes = env.outcomes().await;
    let o = outcomes.last().unwrap();
    assert_eq!(o.status, 200);
    assert_eq!(o.provider, Some("anthropic"));
    assert_eq!(o.model_id.as_deref(), Some("claude-haiku-4-5"));
    assert!(o.usage.as_ref().unwrap().output_tokens > 0);
    assert!(o.prices.as_ref().unwrap().input_price.is_some());
    assert!(!o.cancelled);

    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat("gpt-4o", "Hello")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.json()["object"], "chat.completion");
    let sent = env.mock.last().unwrap();
    assert_eq!(sent.path, "/v1/responses");
    assert_eq!(
        sent.header("authorization"),
        Some(format!("Bearer {OPENAI_SECRET}").as_str())
    );
    assert_eq!(sent.json()["store"], false);
}

// Every test that calls a built-in model relies on it (`common::kpmr::snapshot`).
#[tokio::test]
async fn the_models_of_the_tests_answer_after_their_providers_have_shut_them_down() {
    let env = env().await;
    env.app.clock.advance(time::Duration::days(3 * 365));
    let a = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat("gpt-4o", "Hello")),
    )
    .await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.text());
}

#[tokio::test]
async fn an_anthropic_end_user_id_longer_than_openai_takes_reaches_it_hashed() {
    use sha2::{Digest, Sha256};
    let env = env().await;
    let id = format!(
        r#"{{"device_id":"{}","account_uuid":"","session_id":"0193a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b"}}"#,
        "a".repeat(64)
    );
    let hashed: String = Sha256::digest(id.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let with_user = |model: &str, user: &str| {
        let mut body = messages(model, "Hi");
        body["metadata"] = json!({ "user_id": user });
        body
    };
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(with_user("openai/gpt-4o", &id)),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-adapted"), Some("metadata.user_id"));
    assert_eq!(env.mock.last().unwrap().json()["safety_identifier"], hashed);

    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(with_user("openai/gpt-4o", "user-42")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-adapted"), None);
    assert_eq!(
        env.mock.last().unwrap().json()["safety_identifier"],
        "user-42"
    );

    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(with_user("claude-haiku-4-5", &id)),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(env.mock.last().unwrap().json()["metadata"]["user_id"], id);
}

#[tokio::test]
async fn apps_reach_the_other_provider_through_kpp() {
    let env = env().await;
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat("claude-haiku-4-5", "Hi")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.json()["object"], "chat.completion");
    let sent = env.mock.last().unwrap();
    assert_eq!(sent.path, "/v1/messages");
    assert_eq!(sent.json()["max_tokens"], 64000);
    assert_eq!(sent.json()["model"], "claude-haiku-4-5");

    let mut body = messages("openai/gpt-4o", "Hi");
    body["stream"] = json!(true);
    let r = call(&env, "/v1/messages", Some(&env.key), true, Some(body)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(
        r.header("content-type")
            .unwrap()
            .starts_with("text/event-stream")
    );
    let text = r.text();
    assert!(
        text.contains("event: message_start") && text.contains("event: message_stop"),
        "{text}"
    );
    let sent = env.mock.last().unwrap();
    assert_eq!(sent.path, "/v1/responses");
    assert_eq!(sent.json()["model"], "gpt-4o");
    assert_eq!(sent.json()["stream"], true);

    let mut body = chat("claude-haiku-4-5", "Hi");
    body["stream"] = json!(true);
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(body),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(
        r.text().contains("chat.completion.chunk") && r.text().trim_end().ends_with("data: [DONE]"),
        "{}",
        r.text()
    );
    let mut found = None;
    for _ in 0..100 {
        if let Some(o) = env
            .capture
            .all()
            .into_iter()
            .rev()
            .find(|o| o.stream && o.provider == Some("anthropic"))
        {
            found = Some(o);
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let o = found.expect("stream outcome");
    assert!(o.usage.unwrap().output_tokens > 0);
    assert!(o.reply.is_some());
}

#[tokio::test]
async fn token_counting_embeddings_and_listings() {
    let env = env().await;
    let count =
        json!({ "model": "claude-haiku-4-5", "messages": [{ "role": "user", "content": "Hi" }] });
    let r = call(
        &env,
        "/v1/messages/count_tokens",
        Some(&env.key),
        true,
        Some(count),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert!(r.json()["input_tokens"].as_u64().unwrap() > 0);
    let count = json!({ "model": "gpt-4o", "messages": [{ "role": "user", "content": "Hi" }] });
    let r = call(
        &env,
        "/v1/messages/count_tokens",
        Some(&env.key),
        true,
        Some(count),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(env.mock.last().unwrap().path, "/v1/responses/input_tokens");
    let r = call(
        &env,
        "/v1/responses/input_tokens",
        Some(&env.key),
        false,
        Some(json!({ "model": "gpt-4o", "input": "Hi" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());

    let r = call(
        &env,
        "/v1/embeddings",
        Some(&env.key),
        false,
        Some(json!({ "model": "text-embedding-3-small", "input": "hello" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.json()["object"], "list");
    let r = call(
        &env,
        "/v1/embeddings",
        Some(&env.key),
        false,
        Some(json!({ "model": "claude-haiku-4-5", "input": "hello" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert!(
        r.json()["error"]["message"]
            .as_str()
            .unwrap()
            .contains("cannot create embeddings")
    );

    let r = call(&env, "/v1/models", Some(&env.key), false, None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let ids: Vec<String> = r.json()["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(r.json()["object"], "list");
    assert!(
        ids.iter().any(|i| i == "claude-haiku-4-5") && ids.iter().any(|i| i == "gpt-4o"),
        "{ids:?}"
    );
    let r = call(&env, "/v1/models", Some(&env.key), true, None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let first = &r.json()["data"][0];
    assert_eq!(first["type"], "model");
    assert!(first["display_name"].as_str().is_some());
    let r = call(
        &env,
        "/v1/models/claude-haiku-4-5",
        Some(&env.key),
        true,
        None,
    )
    .await;
    assert_eq!(r.json()["display_name"], "Claude Haiku 4.5 (latest)");
    assert_eq!(r.json()["created_at"], "2025-10-15T00:00:00Z");
    let r = call(
        &env,
        "/v1/models/openai%2Fgpt-4o",
        Some(&env.key),
        false,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.json()["owned_by"], "openai");
    let r = call(&env, "/v1/models/gpt-5", Some(&env.key), false, None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // OpenAI apps get each model described in OpenRouter's fields, from the catalogue.
    let r = call(
        &env,
        "/v1/models/claude-haiku-4-5",
        Some(&env.key),
        false,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let m = r.json();
    assert_eq!(m["name"], "Claude Haiku 4.5 (latest)");
    assert_eq!(m["context_length"], 200_000);
    assert_eq!(
        m["top_provider"],
        json!({"context_length": 200_000, "max_completion_tokens": 64_000})
    );
    assert_eq!(
        m["architecture"],
        json!({"modality": "text+image+pdf->text", "input_modalities": ["text", "image", "pdf"],
               "output_modalities": ["text"]})
    );
    assert_eq!(
        (&m["pricing"]["prompt"], &m["pricing"]["completion"]),
        (&json!("0.000001"), &json!("0.000005"))
    );
    let params = m["supported_parameters"].as_array().unwrap();
    for p in ["tools", "reasoning", "structured_outputs", "temperature"] {
        assert!(params.contains(&json!(p)), "{p}: {params:?}");
    }
    let r = call(&env, "/v1/models", Some(&env.key), false, None).await;
    let listed = r.json()["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == "claude-haiku-4-5")
        .cloned()
        .unwrap();
    assert_eq!(listed, m, "the list and the model say the same");
}

#[tokio::test]
async fn errors_arrive_in_the_apps_format() {
    let env = env().await;
    let r = call(
        &env,
        "/v1/messages",
        None,
        true,
        Some(messages("claude-haiku-4-5", "x")),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(r.json()["type"], "error");
    assert_eq!(r.json()["error"]["type"], "authentication_error");
    assert_eq!(r.header("x-should-retry"), Some("false"));
    let r = call(
        &env,
        "/v1/chat/completions",
        Some("sk-kso-nope"),
        false,
        Some(chat("gpt-4o", "x")),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert!(r.json()["error"]["message"].as_str().is_some());
    assert_eq!(r.header("x-should-retry"), Some("false"));
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("claude-opus-4-6", "x")),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.text());
    let unknown = r.json();
    assert_eq!(
        unknown["error"]["message"],
        "The model `claude-opus-4-6` does not exist or this key may not use it."
    );
    let base = format!("/orgs/{}/projects/{}", env.owner.org_id, env.project);
    let models = env
        .app
        .get(&format!("{base}/models"), &env.owner.cookie)
        .await;
    let gpt = models.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["model_id"] == "gpt-4o")
        .unwrap()["id"]
        .clone();
    let narrow = env
        .app
        .post(
            &format!("{base}/keys"),
            json!({ "name": "narrow", "models": [gpt] }),
            Some(&env.owner.cookie),
        )
        .await;
    let narrow_key = narrow.body["secret"].as_str().unwrap();
    let r = call(
        &env,
        "/v1/messages",
        Some(narrow_key),
        true,
        Some(messages("claude-haiku-4-5", "x")),
    )
    .await;
    assert_eq!(
        r.status,
        StatusCode::NOT_FOUND,
        "a known model the key may not use answers like an unknown one: {}",
        r.text()
    );
    let disallowed = r.json();
    assert_eq!(
        disallowed["error"]["message"],
        "The model `claude-haiku-4-5` does not exist or this key may not use it."
    );
    assert_eq!(disallowed["error"]["type"], unknown["error"]["type"]);
    let r = call(
        &env,
        "/v1/messages",
        Some(narrow_key),
        true,
        Some(messages("claude-opus-4-6", "x")),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(
        r.json()["error"],
        unknown["error"],
        "the narrow key sees the same"
    );
    let before = env.mock.received().len();
    let mut body = messages("gpt-4o", "x");
    body["container"] = json!("container_011");
    let r = call(&env, "/v1/messages", Some(&env.key), true, Some(body)).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert!(r.text().contains("container"));
    assert_eq!(env.mock.received().len(), before, "nothing was sent");
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("claude-haiku-4-5", "[mock:error=rate-limit]")),
    )
    .await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(r.json()["error"]["type"], "rate_limit_error");
    assert_eq!(r.header("retry-after"), Some("20"));
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat("claude-haiku-4-5", "[mock:error=overloaded]")),
    )
    .await;
    assert!(r.status.is_server_error(), "{}", r.status);
    assert_eq!(
        r.header("kaeso-upstream-request-id"),
        Some("req_011CMeCSVvpKS9NrLro7CU5X"),
        "an error the provider answered carries its id"
    );
    assert!(r.json()["error"]["message"].as_str().is_some());
    let started = std::time::Instant::now();
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat("gpt-4o-mini", "[mock:stall]")),
    )
    .await;
    assert_eq!(r.status, StatusCode::GATEWAY_TIMEOUT, "{}", r.text());
    assert!(started.elapsed() < Duration::from_secs(5));
    let creds = env
        .app
        .get(
            &format!("/orgs/{}/credentials", env.owner.org_id),
            &env.owner.cookie,
        )
        .await;
    let openai = creds.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["provider"] == "openai")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    env.app
        .call(
            axum::http::Method::DELETE,
            &format!("/orgs/{}/credentials/{openai}", env.owner.org_id),
            None,
            Some(&env.owner.cookie),
        )
        .await;
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat("gpt-4o", "x")),
    )
    .await;
    // No key for the provider is the install's problem, as a refused key is, not the app's.
    assert_eq!(r.status, StatusCode::BAD_GATEWAY, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "This project has no provider key for OpenAI. Ask an organization admin to add one under Providers."
    );
    let r = call(&env, "/v1/nothing", Some(&env.key), true, Some(json!({}))).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(r.json()["type"], "error");
}

#[tokio::test]
async fn a_disconnect_cancels_the_provider_request_and_is_recorded() {
    let env = env().await;
    let mut body = messages("claude-haiku-4-5", "[mock:slow]");
    body["stream"] = json!(true);
    let req = Request::builder()
        .uri("/v1/messages")
        .method("POST")
        .header("x-api-key", &env.key)
        .header("anthropic-version", "2023-06-01")
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let mut body = resp.into_body();
    let first = body.frame().await.unwrap().unwrap();
    assert!(first.is_data());
    drop(body);
    let mut dropped = false;
    for _ in 0..200 {
        if env.mock.stream_counts().2 == 1 {
            dropped = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(
        dropped,
        "the provider stream was not cancelled: {:?}",
        env.mock.stream_counts()
    );
    let mut cancelled = None;
    for _ in 0..200 {
        if let Some(o) = env.capture.all().into_iter().find(|o| o.cancelled) {
            cancelled = Some(o);
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let o = cancelled.expect("a cancelled outcome");
    assert!(o.stream);
    assert_eq!(o.status, 499);
    assert_eq!(o.error_kind.as_deref(), Some("client_disconnected"));
    let p = o.stream_progress.expect("how far the stream got");
    assert!(p.events > 0 && p.bytes > 0, "{p:?}");
    assert!(
        o.usage.is_some(),
        "usage received before the disconnect is kept"
    );

    let mut body = chat("claude-haiku-4-5", "[mock:cut]");
    body["stream"] = json!(true);
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(body),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(r.text().contains("\"error\""), "{}", r.text());
}

#[tokio::test]
async fn every_upstream_body_is_what_kpp_encoded() {
    use kaeso_codecs::{EgressCtx, HeaderList, dispatch};
    use kaeso_kpp::{DialectId, Request as KppRequest, RequestKind, StreamMode};
    let env = env().await;
    let cases = [
        (
            "/v1/chat/completions",
            false,
            DialectId::OpenAiChat,
            chat("gpt-4o", "one"),
            DialectId::OpenAiResponses,
            "openai",
        ),
        (
            "/v1/messages",
            true,
            DialectId::AnthropicMessages,
            messages("claude-haiku-4-5", "two"),
            DialectId::AnthropicMessages,
            "anthropic",
        ),
        (
            "/v1/chat/completions",
            false,
            DialectId::OpenAiChat,
            json!({ "model": "claude-haiku-4-5", "stream": true, "messages": [{ "role": "user", "content": "three" }] }),
            DialectId::AnthropicMessages,
            "anthropic",
        ),
    ];
    for (path, anthropic, ingress, body, egress, provider) in cases {
        let r = call(&env, path, Some(&env.key), anthropic, Some(body.clone())).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        let sent = env.mock.last().unwrap();
        let mut req = dispatch::decode_request(
            ingress,
            RequestKind::Generate,
            &serde_json::to_vec(&body).unwrap(),
            &HeaderList::new(),
        )
        .unwrap();
        let app_req = req.clone();
        if let KppRequest::Generate(g) = &mut req {
            if egress == DialectId::AnthropicMessages && g.sampling.max_output_tokens.is_none() {
                g.sampling.max_output_tokens = Some(64000);
            }
            if let StreamMode::On { include_usage, .. } = &mut g.stream {
                *include_usage = true;
            }
        }
        let mut ctx = EgressCtx::new(&app_req).with_provider(provider);
        if provider == "anthropic" {
            ctx = ctx.with_adaptive_thinking(false);
        }
        let expected = dispatch::encode_request(egress, &req, &mut ctx).unwrap();
        assert_eq!(
            sent.body.as_ref(),
            expected.body.as_slice(),
            "{path}: the provider received something kpp did not encode"
        );
    }
}

#[tokio::test]
async fn rejections_are_errors_in_the_apps_format() {
    let env = env().await;
    let raw =
        |method: &str, path: &str, anthropic: bool, content_type: Option<&str>, body: &str| {
            let mut req = Request::builder().method(method).uri(path);
            if anthropic {
                req = req
                    .header("x-api-key", env.key.as_str())
                    .header("anthropic-version", "2023-06-01");
            } else {
                req = req.header("authorization", format!("Bearer {}", env.key));
            }
            if let Some(c) = content_type {
                req = req.header("content-type", c);
            }
            req.body(Body::from(body.to_owned())).unwrap()
        };
    let cases = [
        (
            raw("GET", "/v1/chat/completions", false, None, ""),
            405,
            false,
        ),
        (raw("DELETE", "/v1/messages", true, None, ""), 405, true),
        (raw("POST", "/v1/models", false, None, ""), 405, false),
        (raw("GET", "/v1/decisions", false, None, ""), 405, false),
        (raw("GET", "/v1/systemone", true, None, ""), 405, true),
        (
            raw(
                "POST",
                "/v1/decisions",
                false,
                Some("application/json"),
                "{",
            ),
            400,
            false,
        ),
        (raw("GET", "/v1", false, None, ""), 404, false),
        (raw("GET", "/v1/nope", true, None, ""), 404, true),
        (
            raw(
                "POST",
                "/v1/chat/completions",
                false,
                Some("application/json"),
                "{",
            ),
            400,
            false,
        ),
        (
            raw("POST", "/v1/messages", true, Some("application/json"), "{"),
            400,
            true,
        ),
        (
            raw(
                "POST",
                "/v1/chat/completions",
                false,
                Some("text/plain"),
                "hello",
            ),
            400,
            false,
        ),
    ];
    for (req, status, anthropic) in cases {
        let what = format!("{} {}", req.method(), req.uri());
        let resp = env.app.router.clone().oneshot(req).await.unwrap();
        assert_eq!(resp.status().as_u16(), status, "{what}");
        let content_type = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_owned();
        assert!(
            content_type.starts_with("application/json"),
            "{what}: {content_type}"
        );
        let request_id = resp.headers()["kaeso-request-id"]
            .to_str()
            .unwrap()
            .to_owned();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let body: serde_json::Value = serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| panic!("{what}: not JSON: {}", String::from_utf8_lossy(&bytes)));
        if anthropic {
            assert_eq!(body["type"], "error", "{what}: {body}");
            assert!(body["error"]["type"].as_str().is_some(), "{what}: {body}");
            assert_eq!(body["request_id"], request_id.as_str(), "{what}: {body}");
        } else {
            assert!(
                !String::from_utf8_lossy(&bytes).contains(&request_id),
                "{what}"
            );
            assert!(body["error"]["type"].as_str().is_some(), "{what}: {body}");
            assert!(body.get("type").is_none(), "{what}: {body}");
        }
        assert!(
            body["error"]["message"]
                .as_str()
                .is_some_and(|m| !m.is_empty()),
            "{what}: {body}"
        );
    }
}

#[tokio::test]
async fn rejections_under_v1_are_in_geminis_shape_for_geminis_key_or_a_gemini_method() {
    let env = env().await;
    let send = |method: &str, path: &str, key: Option<(&str, String)>| {
        let mut req = Request::builder().method(method).uri(path);
        if let Some((name, value)) = key {
            req = req.header(name, value);
        }
        req.body(Body::empty()).unwrap()
    };
    let goog = || Some(("x-goog-api-key", env.key.clone()));
    let bearer = || Some(("authorization", format!("Bearer {}", env.key)));
    let query = format!("/v1/nope?key={}", env.key);
    let cases = [
        (send("GET", "/v1/nope", goog()), 404, true),
        (send("GET", &query, None), 404, true),
        (send("GET", "/v1/nope", bearer()), 404, false),
        (send("POST", "/v1/models", goog()), 405, true),
        (send("POST", "/v1/models", bearer()), 405, false),
        (send("GET", "/v1/decisions", goog()), 405, true),
        (send("GET", "/v1/decisions", bearer()), 405, false),
        (send("PUT", "/v1/models/m:countTokens", bearer()), 405, true),
        (
            send("PUT", "/v1/models/ft:gpt-4o:acme::abc", bearer()),
            405,
            false,
        ),
        (
            send("POST", "/v1/models/m:batchGenerateContent", goog()),
            404,
            true,
        ),
        (
            send("POST", "/v1/models/m:batchGenerateContent", bearer()),
            405,
            false,
        ),
    ];
    for (req, status, gemini) in cases {
        let what = format!("{} {}", req.method(), req.uri().path());
        let resp = env.app.router.clone().oneshot(req).await.unwrap();
        assert_eq!(resp.status().as_u16(), status, "{what}");
        let body: serde_json::Value =
            serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes()).unwrap();
        if gemini {
            assert_eq!(body["error"]["code"], status, "{what}: {body}");
            assert!(body["error"]["status"].is_string(), "{what}: {body}");
        } else {
            assert!(body["error"]["type"].is_string(), "{what}: {body}");
            assert!(body["error"].get("status").is_none(), "{what}: {body}");
        }
    }
    assert!(env.mock.received().is_empty());
}

#[tokio::test]
async fn tool_and_reasoning_controls_a_model_rejects_are_refused_in_the_apps_words() {
    let env = env().await;
    let base = format!("/orgs/{}/projects/{}", env.owner.org_id, env.project);
    for model in ["claude-opus-5-5", "claude-opus-4-5"] {
        let r = env
            .app
            .post(
                &format!("{base}/models"),
                json!({ "provider": "anthropic", "model_id": model }),
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    }
    let tool = json!({"type": "function", "function": {"name": "emit_token", "parameters": {"type": "object"}}});
    let before = env.mock.received().len();
    let mut body = chat("claude-opus-5-5", "Reply with exactly: pong");
    body["tools"] = json!([tool]);
    body["tool_choice"] = json!("required");
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(body.clone()),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(
        r.json()["error"],
        json!({
            "message": "The model `claude-opus-5-5` does not accept `tool_choice` `required`; send `auto` and name the tool in the prompt.",
            "type": "invalid_request_error",
            "param": "tool_choice",
            "code": null,
        })
    );
    body["tool_choice"] = json!({"type": "function", "function": {"name": "emit_token"}});
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(body.clone()),
    )
    .await;
    assert!(
        r.text().contains("a named function in `tool_choice`"),
        "{}",
        r.text()
    );
    assert!(!r.text().contains("\"tool\""), "{}", r.text());
    let responses = json!({
        "model": "claude-opus-5-5",
        "input": "Reply with exactly: pong",
        "tools": [{"type": "function", "name": "emit_token", "parameters": {"type": "object"}}],
        "tool_choice": {"type": "function", "name": "emit_token"},
    });
    let r = call(
        &env,
        "/v1/responses",
        Some(&env.key),
        false,
        Some(responses),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert!(
        r.text().contains("a named function in `tool_choice`"),
        "{}",
        r.text()
    );
    let mut own = messages("claude-opus-5-5", "Reply with exactly: pong");
    own["tools"] = json!([{"name": "emit_token", "input_schema": {"type": "object"}}]);
    own["tool_choice"] = json!({"type": "any"});
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(own.clone()),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "The model `claude-opus-5-5` does not accept `tool_choice` `any`; send `auto` and name the tool in the prompt."
    );
    assert_eq!(env.mock.received().len(), before, "nothing was sent");

    body["tool_choice"] = json!("none");
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(body),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let sent = env.mock.last().unwrap().json();
    assert_eq!(sent["tool_choice"], json!({"type": "none"}));
    assert_eq!(sent["tools"][0]["name"], "emit_token");
    own["tool_choice"] = json!({"type": "auto"});
    let r = call(&env, "/v1/messages", Some(&env.key), true, Some(own)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());

    let minimal =
        json!({"model": "claude-opus-5-5", "input": "Hi", "reasoning": {"effort": "minimal"}});
    let r = call(&env, "/v1/responses", Some(&env.key), false, Some(minimal)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-adapted"), Some("reasoning.effort"));
    assert_eq!(
        env.mock.last().unwrap().json()["output_config"]["effort"],
        "low",
        "the nearest level Claude lists"
    );
    let mut sampled = chat("claude-opus-5-5", "Hi");
    sampled["temperature"] = json!(0.2);
    sampled["top_p"] = json!(0.9);
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(sampled),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-left-out"), Some("temperature, top_p"));
    let sent = env.mock.last().unwrap().json();
    assert!(
        sent.get("temperature").is_none() && sent.get("top_p").is_none(),
        "Claude 5 takes only its default sampling: {sent}"
    );
    let mut top_k = messages("claude-opus-5-5", "Hi");
    top_k["top_k"] = json!(5);
    let r = call(&env, "/v1/messages", Some(&env.key), true, Some(top_k)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-left-out"), Some("top_k"));
    assert!(env.mock.last().unwrap().json().get("top_k").is_none());
    let turbo =
        json!({"model": "claude-opus-5-5", "input": "Hi", "reasoning": {"effort": "turbo"}});
    let r = call(&env, "/v1/responses", Some(&env.key), false, Some(turbo)).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(r.json()["error"]["param"], "reasoning.effort");
    let before = env.mock.received().len();
    let mut adaptive = messages("claude-opus-4-5", "Hi");
    adaptive["thinking"] = json!({"type": "adaptive"});
    let r = call(&env, "/v1/messages", Some(&env.key), true, Some(adaptive)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-adapted"), Some("thinking"));
    assert_eq!(
        env.mock.last().unwrap().json()["thinking"],
        json!({"type": "enabled", "budget_tokens": 8192}),
        "adaptive thinking becomes a medium budget on a Claude model without it"
    );
    assert_eq!(env.mock.received().len(), before + 1);
    let mut budget = messages("claude-opus-5-5", "Hi");
    budget["max_tokens"] = json!(16_000);
    budget["thinking"] = json!({"type": "enabled", "budget_tokens": 8_192});
    let r = call(&env, "/v1/messages", Some(&env.key), true, Some(budget)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-adapted"), Some("thinking"));
    let sent = env.mock.last().unwrap().json();
    assert_eq!(
        (&sent["thinking"], &sent["output_config"]),
        (&json!({"type": "adaptive"}), &json!({"effort": "medium"})),
        "a budget becomes adaptive thinking on a Claude model that refuses budgets"
    );
    let mut effort = messages("claude-haiku-4-5", "Hi");
    effort["output_config"] = json!({"effort": "low"});
    let r = call(&env, "/v1/messages", Some(&env.key), true, Some(effort)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-left-out"), Some("output_config.effort"));
    let sent = env.mock.last().unwrap().json();
    assert_eq!(sent["output_config"], json!({}), "{sent}");
    let mut budget = chat("claude-opus-4-5", "Hi");
    budget["reasoning_effort"] = json!("high");
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(budget),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let sent = env.mock.last().unwrap().json();
    assert_eq!(
        sent["thinking"],
        json!({"type": "enabled", "budget_tokens": 24576, "display": "summarized"}),
        "a Chat app that asks for reasoning gets Claude's thinking summaries"
    );
    assert!(sent.get("output_config").is_none(), "{sent}");
}

#[tokio::test]
async fn anthropic_apps_must_send_max_tokens_and_errors_name_the_request_id() {
    let env = env().await;
    let before = env.mock.received().len();
    let mut body = messages("claude-haiku-4-5", "Hi");
    body.as_object_mut().unwrap().remove("max_tokens");
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(body.clone()),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(
        r.json(),
        json!({
            "type": "error",
            "error": {
                "type": "invalid_request_error",
                "message": "The request body is not a valid Anthropic Messages request: `max_tokens` is required.",
            },
            "request_id": r.header("kaeso-request-id").unwrap(),
        })
    );
    body["model"] = json!("gpt-4o");
    let r = call(&env, "/v1/messages", Some(&env.key), true, Some(body)).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(env.mock.received().len(), before, "nothing was sent");
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages(
            "claude-haiku-4-5",
            "[mock:error=recorded-thinking]",
        )),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    let id = r.header("kaeso-request-id").unwrap();
    assert_eq!(
        r.json(),
        json!({
            "type": "error",
            "error": {
                "type": "invalid_request_error",
                "message": "messages.1.content.0: Invalid `signature` in `thinking` block",
            },
            "request_id": id,
        })
    );
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat("claude-haiku-4-5", "[mock:error=recorded-thinking]")),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    let id = r.header("kaeso-request-id").unwrap();
    assert!(!r.text().contains(id), "{}", r.text());
    assert!(r.json().get("request_id").is_none(), "{}", r.text());
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat("claude-haiku-4-5", "Hi")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(env.mock.last().unwrap().json()["max_tokens"], 64000);
}

#[tokio::test]
async fn a_provider_response_beyond_the_limit_fails_in_the_apps_format() {
    let capture = Arc::new(Capture::default());
    let env = common::v1::env(
        Some(capture),
        Some(&[("KAESO_BODY_LIMITS_PROVIDER_RESPONSE", "64B")]),
    )
    .await;
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("claude-haiku-4-5", "Hello")),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_GATEWAY, "{}", r.text());
    assert_eq!(r.json()["type"], "error");
    assert_eq!(
        r.json()["error"]["message"],
        "The provider's response is larger than this install accepts."
    );
    let mut streaming = messages("claude-haiku-4-5", "Hello");
    streaming["stream"] = json!(true);
    let streamed = call(&env, "/v1/messages", Some(&env.key), true, Some(streaming)).await;
    assert_eq!(streamed.status, StatusCode::OK, "{}", streamed.text());
    assert!(
        streamed.text().contains("message_stop"),
        "streams are not capped by it"
    );
}

// What Kaeso counts for a Messages request no usage came for: its words, not its bytes.
#[allow(clippy::unwrap_used)]
fn sent_tokens(body: &[u8]) -> u64 {
    let request = kaeso_codecs::dispatch::decode_request(
        kaeso_kpp::DialectId::AnthropicMessages,
        kaeso_kpp::RequestKind::Generate,
        body,
        &kaeso_codecs::HeaderList::new(),
    )
    .unwrap();
    let tokens = kaeso_core::estimate::sent_tokens(&request, body.len() as u64);
    assert!(tokens < kaeso_core::estimate::tokens_of_bytes(body.len() as u64));
    tokens
}

#[tokio::test]
async fn a_request_cancelled_while_the_provider_works_is_charged_its_input() {
    let env = env().await;
    let mut gate = env.mock.gate();
    let held = messages("claude-haiku-4-5", &format!("Hi {}", gate.marker()));
    let mut sent = Box::pin(call(&env, "/v1/messages", Some(&env.key), true, Some(held)));
    let early = tokio::select! {
        r = &mut sent => Some(r.text()),
        () = gate.wait_for(1) => None,
    };
    assert!(early.is_none(), "the held request answered: {early:?}");
    drop(sent);
    common::eventually("the provider request is cancelled", || async {
        env.mock.abandoned() == 1
    })
    .await;
    let o = env
        .outcomes()
        .await
        .into_iter()
        .find(|o| o.cancelled)
        .expect("a cancelled outcome");
    assert!(!o.stream);
    assert_eq!(o.status, 499);
    assert_eq!(o.error_kind.as_deref(), Some("client_disconnected"));
    assert!(o.usage_estimated);
    let upstream = env.mock.last().unwrap();
    let usage = o.usage.unwrap();
    assert_eq!(
        (usage.input_tokens, usage.output_tokens),
        (sent_tokens(&upstream.body), 0)
    );
    gate.open();
}

async fn cancel_while_the_provider_works(env: &Env, text: &str) -> Option<kaeso_kpp::Usage> {
    let before = env.outcomes().await.len();
    let mut gate = env.mock.gate();
    let held = messages("claude-haiku-4-5", &format!("{text} {}", gate.marker()));
    let mut sent = Box::pin(call(env, "/v1/messages", Some(&env.key), true, Some(held)));
    let early = tokio::select! {
        r = &mut sent => Some(r.text()),
        () = gate.wait_for(1) => None,
    };
    assert!(early.is_none(), "the held request answered: {early:?}");
    drop(sent);
    common::eventually("the cancelled request is recorded", || async {
        env.outcomes().await.len() > before
    })
    .await;
    gate.open();
    env.outcomes()
        .await
        .into_iter()
        .rfind(|o| o.cancelled && o.usage_estimated)
        .and_then(|o| o.usage)
}

#[tokio::test]
async fn a_cancelled_request_prices_what_its_key_just_sent_the_model_as_cache_reads() {
    let env = env().await;
    let first = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("claude-haiku-4-5", "Hi")),
    )
    .await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.text());
    let earlier = env
        .outcomes()
        .await
        .into_iter()
        .find(|o| o.status == 200)
        .and_then(|o| o.usage)
        .unwrap()
        .total_input_tokens();
    assert!(earlier > 0);

    let usage = cancel_while_the_provider_works(&env, "Hi, and a longer follow-up question")
        .await
        .unwrap();
    let estimate = sent_tokens(&env.mock.last().unwrap().body);
    assert!(estimate > earlier, "{estimate} {earlier}");
    assert_eq!(
        (usage.cache_read_tokens, usage.input_tokens),
        (earlier, estimate - earlier),
        "what the first request sent is read from the provider's cache"
    );

    env.app.clock.advance(time::Duration::minutes(5));
    let usage = cancel_while_the_provider_works(&env, "Hi, and a longer follow-up question")
        .await
        .unwrap();
    assert_eq!(
        (usage.cache_read_tokens, usage.input_tokens),
        (0, estimate),
        "after five minutes the provider's cache has let it go"
    );
}

#[tokio::test]
async fn large_requests_are_translated_like_small_ones() {
    let env = env().await;
    let text = "a long document line\n".repeat(20_000);
    assert!(text.len() > kaeso_server::model_api::pipeline::OFF_THREAD_BYTES);
    for (path, anthropic, body) in [
        (
            "/v1/chat/completions",
            false,
            chat("claude-haiku-4-5", &text),
        ),
        ("/v1/messages", true, messages("gpt-4o", &text)),
    ] {
        let r = call(&env, path, Some(&env.key), anthropic, Some(body)).await;
        assert_eq!(r.status, StatusCode::OK, "{path}: {}", r.text());
        let sent: serde_json::Value =
            serde_json::from_slice(&env.mock.last().unwrap().body).unwrap();
        assert!(sent.to_string().contains("a long document line"), "{path}");
    }
    let mut broken = serde_json::to_vec(&chat("gpt-4o", &text)).unwrap();
    broken.truncate(broken.len() - 2);
    let r = env
        .app
        .router
        .clone()
        .oneshot(
            Request::post("/v1/chat/completions")
                .header("authorization", format!("Bearer {}", env.key))
                .header("content-type", "application/json")
                .body(Body::from(broken))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::BAD_REQUEST);
    let body = r.into_body().collect().await.unwrap().to_bytes();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["error"]["type"], "invalid_request_error", "{body}");
}

#[tokio::test]
async fn a_key_with_a_model_list_gets_no_other_model_from_models_cached_before_it() {
    let env = env().await;
    let state = &env.app.state;
    let project = common::uuid(&env.project);
    let owner = common::uuid(&env.owner.user_id);
    let base = format!("/orgs/{}/projects/{}", env.owner.org_id, env.project);
    let models = env
        .app
        .get(&format!("{base}/models"), &env.owner.cookie)
        .await;
    let haiku = common::uuid(
        models.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["model_id"] == "claude-haiku-4-5")
            .unwrap()["id"]
            .as_str()
            .unwrap(),
    );
    kaeso_server::services::catalogue::project_models(state, project)
        .await
        .unwrap();
    let secret = kaeso_server::platform::keys::new_secret(kaeso_core::keys::KeyKind::Project);
    let narrow = uuid::Uuid::now_v7();
    let mut tx = state.pg.begin().await.unwrap();
    kaeso_store::pg::keys::insert(
        &mut *tx,
        &kaeso_store::pg::keys::NewKey {
            id: narrow,
            org_id: common::uuid(&env.owner.org_id),
            project_id: project,
            user_id: Some(owner),
            service_account_id: None,
            name: "narrow",
            secret_hash: &secret.hash,
            secret_prefix: &secret.prefix,
            secret_last4: &secret.last4,
            inference: true,
            platform: false,
            tools: false,
            expires_at: None,
            created_by_kind: "user",
            created_by_id: Some(owner),
            rotated_from: None,
            allowed_networks: &[],
        },
    )
    .await
    .unwrap();
    kaeso_store::pg::catalogue::set_access(
        &mut tx,
        project,
        kaeso_store::pg::catalogue::Subject::Key(narrow),
        Some(&[haiku].into()),
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    let cached = state
        .caches
        .project_models
        .cached(&project.to_string())
        .await
        .unwrap();
    assert!(
        !cached.knows(Some(narrow), None),
        "the cached models were loaded before the key existed"
    );
    let narrow_key = secret.secret.expose_secret();
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(narrow_key),
        false,
        Some(chat("gpt-4o", "x")),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.text());
    let r = call(&env, "/v1/models", Some(narrow_key), false, None).await;
    let listed = r.json();
    let listed: Vec<&str> = listed["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap())
        .collect();
    assert_eq!(listed, ["claude-haiku-4-5"], "{}", r.text());
    let r = call(
        &env,
        "/v1/messages",
        Some(narrow_key),
        true,
        Some(messages("claude-haiku-4-5", "x")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
}

#[tokio::test]
async fn a_complete_reply_says_what_it_cost_to_a_key_whose_owner_sees_costs() {
    let env = env().await;
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat("claude-haiku-4-5", "Hi")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let o = env.outcomes().await.pop().unwrap();
    let logged = kaeso_server::services::usage::costed(&o)
        .1
        .normalize()
        .to_string();
    assert_ne!(logged, "0");
    assert_eq!(r.header("kaeso-cost"), Some(logged.as_str()));

    let streamed = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(json!({ "model": "claude-haiku-4-5", "stream": true, "messages": [{ "role": "user", "content": "Hi" }] })),
    )
    .await;
    assert_eq!(streamed.status, StatusCode::OK);
    assert_eq!(streamed.header("kaeso-cost"), None, "streams carry none");

    let base = format!("/orgs/{}/projects/{}", env.owner.org_id, env.project);
    let account = env
        .app
        .post(
            &format!("{base}/service-accounts"),
            json!({ "name": "no-costs", "role": "developer", "rights_removed": ["costs.view"] }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(account.status, StatusCode::CREATED, "{:?}", account.body);
    let key = env
        .app
        .post(
            &format!(
                "{base}/service-accounts/{}/keys",
                account.body["id"].as_str().unwrap()
            ),
            json!({ "name": "no-costs" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(key.status, StatusCode::CREATED, "{:?}", key.body);
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(key.body["secret"].as_str().unwrap()),
        false,
        Some(chat("claude-haiku-4-5", "Hi")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        r.header("kaeso-cost"),
        None,
        "the owner may not see the project's costs"
    );
}

#[tokio::test]
async fn nextchats_neutral_penalties_reach_claude_left_out_and_named() {
    let env = env().await;
    let mut body: serde_json::Value = serde_json::from_str(include_str!(
        "../../../kaeso-codecs/fixtures/openai_chat/requests/nextchat-defaults.json"
    ))
    .unwrap();
    body["model"] = json!("claude-haiku-4-5");
    body["stream"] = json!(false);
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(body.clone()),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        r.header("kaeso-left-out"),
        Some("frequency_penalty, presence_penalty")
    );
    let sent = env.mock.last().unwrap().json();
    assert!(
        sent.get("frequency_penalty").is_none() && sent.get("presence_penalty").is_none(),
        "{sent}"
    );
    assert_eq!(sent["temperature"], json!(0.5));

    body["presence_penalty"] = json!(0.6);
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(body),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(r.json()["error"]["param"], "presence_penalty");
}

#[tokio::test]
async fn message_threads_are_refused_as_anthropic_refuses_one_it_cannot_serve() {
    let env = env().await;
    let before = env.mock.received().len();
    let continued = json!({
        "model": "claude-haiku-4-5",
        "max_tokens": 64,
        "messages": [{ "role": "user", "content": [{ "type": "tool_result", "tool_use_id": "toolu_01", "content": "Sunny 21C" }] }],
        "thread": { "type": "continue", "previous_message_id": "msg_01" },
    });
    let mut bodies = vec![continued];
    for model in ["claude-haiku-4-5", "gpt-4o"] {
        let mut created = messages(model, "Weather in Paris? Use the tool.");
        created["thread"] = json!({ "type": "create" });
        bodies.push(created);
    }
    for body in bodies {
        let r = call(
            &env,
            "/v1/messages",
            Some(&env.key),
            true,
            Some(body.clone()),
        )
        .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{body}: {}", r.text());
        let error = &r.json()["error"];
        assert_eq!(error["type"], "invalid_request_error", "{body}");
        assert_eq!(
            error["message"],
            "Kaeso keeps no message threads; send the whole conversation without `thread`."
        );
        assert_eq!(
            error["details"],
            json!({ "error_code": "thread_unsupported_request", "unsupported": ["thread"] })
        );
    }
    assert_eq!(
        env.mock.received().len(),
        before,
        "nothing reached a provider"
    );

    // What a tool runner sends next: the whole conversation without `thread`, which goes
    // through. `thread: null` asks for no thread.
    let mut unthreaded = messages("claude-haiku-4-5", "Weather in Paris? Use the tool.");
    for thread in [None, Some(json!(null))] {
        if let Some(t) = thread {
            unthreaded["thread"] = t;
        }
        let r = call(
            &env,
            "/v1/messages",
            Some(&env.key),
            true,
            Some(unthreaded.clone()),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{unthreaded}: {}", r.text());
    }
    assert_eq!(env.mock.received().len(), before + 2);

    // Served in another format, `thread: null` is left out and named.
    let mut other = messages("gpt-4o", "Hi");
    other["thread"] = json!(null);
    let r = call(&env, "/v1/messages", Some(&env.key), true, Some(other)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-left-out"), Some("thread"));
    assert!(env.mock.last().unwrap().json().get("thread").is_none());
}

#[tokio::test]
async fn multi_agent_participant_names_reach_claude_left_out_and_named() {
    let env = env().await;
    for (fixture, named) in [
        (
            include_str!(
                "../../../kaeso-codecs/fixtures/openai_chat/requests/autogen-user-name.json"
            ),
            "messages[1].name",
        ),
        (
            include_str!(
                "../../../kaeso-codecs/fixtures/openai_chat/requests/crewai-tool-name.json"
            ),
            "messages[3].name",
        ),
    ] {
        let mut body: serde_json::Value = serde_json::from_str(fixture).unwrap();
        body["model"] = json!("claude-haiku-4-5");
        body["max_tokens"] = json!(200);
        let r = call(
            &env,
            "/v1/chat/completions",
            Some(&env.key),
            false,
            Some(body),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{named}: {}", r.text());
        assert_eq!(r.header("kaeso-left-out"), Some(named));
        let sent = env.mock.last().unwrap().json();
        assert!(!sent.to_string().contains("\"name\":\"user\""), "{sent}");
        let result = &sent["messages"][2]["content"][0];
        assert_eq!(result["type"], "tool_result", "{sent}");
        assert!(result.get("name").is_none(), "{sent}");
    }
}

#[tokio::test]
async fn cursors_replayed_tool_calls_reach_claude_without_their_stream_index() {
    let env = env().await;
    let mut body: serde_json::Value = serde_json::from_str(include_str!(
        "../../../kaeso-codecs/fixtures/openai_chat/requests/cursor-tool-call-replay.json"
    ))
    .unwrap();
    body["model"] = json!("claude-haiku-4-5");
    body["stream"] = json!(false);
    body.as_object_mut().unwrap().remove("stream_options");
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(body),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        r.header("kaeso-left-out"),
        Some("messages[6].name, messages[7].name")
    );
    let sent = env.mock.last().unwrap().json();
    assert!(!sent.to_string().contains("\"index\""), "{sent}");
    let calls: Vec<&str> = sent["messages"][4]["content"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b["type"] == "tool_use")
        .filter_map(|b| b["id"].as_str())
        .collect();
    assert_eq!(
        calls,
        [
            "toolu_01AbCdEfGhIjKlMnOpQrStUv",
            "toolu_01WxYzAbCdEfGhIjKlMnOpQr"
        ]
    );
}

#[tokio::test]
async fn cursors_call_only_turn_with_an_empty_content_array_reaches_claude() {
    let env = env().await;
    let mut body: serde_json::Value = serde_json::from_str(include_str!(
        "../../../kaeso-codecs/fixtures/openai_chat/requests/cursor-empty-content-replay.json"
    ))
    .unwrap();
    body["model"] = json!("claude-haiku-4-5");
    body["stream"] = json!(false);
    body.as_object_mut().unwrap().remove("stream_options");
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(body),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-left-out"), Some("messages[4].name"));
    let sent = env.mock.last().unwrap().json();
    assert_eq!(
        sent["messages"][2],
        json!({"role": "assistant", "content": [{"type": "tool_use",
            "id": "toolu_01QrStUvWxYzAbCdEfGhIjKl", "name": "shell",
            "input": {"command": "cargo test -- --list", "description": "List the tests"}}]}),
        "{sent}"
    );
    assert!(!sent.to_string().contains("\"text\":\"\""), "{sent}");
}

#[tokio::test]
async fn an_assistant_turn_without_content_or_calls_is_refused_before_any_provider() {
    let env = env().await;
    for content in [json!([]), json!(null)] {
        let body = json!({"model": "claude-haiku-4-5", "max_tokens": 64, "messages": [
            {"role": "user", "content": "Say hi."},
            {"role": "assistant", "content": content},
            {"role": "user", "content": "Again."},
        ]});
        let r = call(
            &env,
            "/v1/chat/completions",
            Some(&env.key),
            false,
            Some(body),
        )
        .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
        assert_eq!(
            r.json()["error"]["message"],
            "Message 1 has no content.",
            "{content}"
        );
        assert_eq!(r.json()["error"]["param"], "messages[1]", "{content}");
    }
    assert!(env.mock.last().is_none());
}

#[tokio::test]
async fn instructors_json_mode_reaches_claude_as_a_sentence_in_the_system_prompt() {
    let env = env().await;
    let mut body: serde_json::Value = serde_json::from_str(include_str!(
        "../../../kaeso-codecs/fixtures/openai_chat/requests/instructor-json-mode.json"
    ))
    .unwrap();
    body["model"] = json!("claude-haiku-4-5");
    body["max_tokens"] = json!(200);
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(body),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-adapted"), Some("response_format"));
    let sent = env.mock.last().unwrap().json();
    assert!(sent.get("output_config").is_none(), "{sent}");
    let system: Vec<&str> = sent["system"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|b| b["text"].as_str())
        .collect();
    assert_eq!(system.len(), 2, "{sent}");
    assert!(system[0].contains("json_schema"), "{sent}");
    assert!(
        system[1].starts_with("Answer with one JSON object"),
        "{sent}"
    );
}
