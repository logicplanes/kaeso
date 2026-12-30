#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::v1::{Answer, Capture, Env};
use serde_json::{Value, json};
use tower::ServiceExt;

async fn env() -> Env {
    common::v1::env(Some(Arc::new(Capture::default())), None).await
}

async fn send(
    env: &Env,
    key: &str,
    method: &str,
    path: &str,
    content_type: Option<String>,
    body: Vec<u8>,
) -> Answer {
    let mut req = Request::builder()
        .uri(path)
        .method(method)
        .header("authorization", format!("Bearer {key}"));
    if let Some(ct) = content_type {
        req = req.header("content-type", ct);
    }
    let resp = env
        .app
        .router
        .clone()
        .oneshot(req.body(Body::from(body)).unwrap())
        .await
        .unwrap();
    let status = resp.status();
    let headers = resp.headers().clone();
    let body = http_body_util::BodyExt::collect(resp.into_body())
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

fn line(id: &str, url: &str, model: &str, text: &str) -> String {
    let body = if url == "/v1/embeddings" {
        json!({ "model": model, "input": text })
    } else {
        json!({ "model": model, "messages": [{ "role": "user", "content": text }], "max_tokens": 50 })
    };
    json!({ "custom_id": id, "method": "POST", "url": url, "body": body }).to_string()
}

async fn upload(env: &Env, key: &str, lines: &[String]) -> Answer {
    let file = lines.join("\n") + "\n";
    let form = kaeso_codecs::multipart::FormWriter::write(&[
        kaeso_codecs::multipart::FormField::Text("purpose", "batch"),
        kaeso_codecs::multipart::FormField::File(
            "file",
            "input.jsonl",
            "application/jsonl",
            file.as_bytes(),
        ),
    ]);
    let ct = form.content_type();
    send(env, key, "POST", "/v1/files", Some(ct), form.into_body()).await
}

async fn create(env: &Env, key: &str, file: &str) -> Answer {
    let body = json!({ "input_file_id": file, "endpoint": "/v1/chat/completions", "completion_window": "24h", "metadata": { "job": "nightly" } });
    send(
        env,
        key,
        "POST",
        "/v1/batches",
        Some("application/json".into()),
        body.to_string().into_bytes(),
    )
    .await
}

#[tokio::test]
async fn batches_respect_hard_budgets_and_unpriced_features() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let files = Arc::new(AtomicUsize::new(0));
    let batches = Arc::new(AtomicUsize::new(0));
    let files_post = Arc::clone(&files);
    let batches_post = Arc::clone(&batches);
    let out_line = |completion_tokens: u64| {
        format!(
            "{}\n",
            json!({
                "id": "batch_req_1",
                "custom_id": "fit-1",
                "response": {
                    "status_code": 200,
                    "request_id": "req_1",
                    "body": {
                        "id": "chatcmpl-1",
                        "object": "chat.completion",
                        "created": 1_700_000_000,
                        "model": "gpt-4o",
                        "choices": [{
                            "index": 0,
                            "message": { "role": "assistant", "content": "blue" },
                            "finish_reason": "stop"
                        }],
                        "usage": {
                            "prompt_tokens": 10,
                            "completion_tokens": completion_tokens,
                            "total_tokens": 10 + completion_tokens
                        }
                    }
                },
                "error": null
            })
        )
    };
    let out_one = out_line(18);
    let out_two = out_line(100);
    let upstream = axum::Router::new()
        .route(
            "/v1/files",
            axum::routing::post(move || {
                let n = files_post.fetch_add(1, Ordering::SeqCst) + 1;
                async move {
                    axum::Json(json!({
                        "id": format!("file-up-{n}"),
                        "object": "file",
                        "purpose": "batch"
                    }))
                }
            }),
        )
        .route(
            "/v1/batches",
            axum::routing::post(move || {
                let n = batches_post.fetch_add(1, Ordering::SeqCst) + 1;
                async move {
                    axum::Json(json!({
                        "id": format!("batch-up-{n}"),
                        "object": "batch",
                        "endpoint": "/v1/chat/completions",
                        "status": "validating",
                        "completion_window": "24h"
                    }))
                }
            }),
        )
        .route(
            "/v1/batches/batch-up-1",
            axum::routing::get(|| async {
                axum::Json(json!({
                    "id": "batch-up-1",
                    "object": "batch",
                    "endpoint": "/v1/chat/completions",
                    "status": "completed",
                    "output_file_id": "file-out-1"
                }))
            }),
        )
        .route(
            "/v1/batches/batch-up-2",
            axum::routing::get(|| async {
                axum::Json(json!({
                    "id": "batch-up-2",
                    "object": "batch",
                    "endpoint": "/v1/chat/completions",
                    "status": "completed",
                    "output_file_id": "file-out-2"
                }))
            }),
        )
        .route(
            "/v1/files/file-out-1/content",
            axum::routing::get(move || {
                let body = out_one.clone();
                async move { body }
            }),
        )
        .route(
            "/v1/files/file-out-2/content",
            axum::routing::get(move || {
                let body = out_two.clone();
                async move { body }
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let up_url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let _ = axum::serve(listener, upstream).await;
    });

    let env = common::v1::env(None, Some(&[("KAESO_PROVIDERS_OPENAI_BASE_URL", &up_url)])).await;
    let limits_path = format!("/orgs/{}/projects/{}/limits", env.owner.org_id, env.project);
    for body in [
        json!({ "level": "project", "kind": "token_rate", "period": "minute", "amount": 20 }),
        json!({ "level": "project", "kind": "token_budget", "period": "day", "amount": 250, "hard": true }),
    ] {
        env.app
            .post(&limits_path, body, Some(&env.owner.cookie))
            .await
            .expect_status(StatusCode::CREATED);
    }

    let big_line = json!({
        "custom_id": "big-1",
        "method": "POST",
        "url": "/v1/chat/completions",
        "body": { "model": "gpt-4o", "messages": [{ "role": "user", "content": "Hi" }], "max_tokens": 300 }
    })
    .to_string();
    let big_file = upload(&env, &env.key, &[big_line]).await.json()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let over_tokens = create(&env, &env.key, &big_file).await;
    assert_eq!(
        over_tokens.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{}",
        over_tokens.text()
    );

    let fit_line = json!({
        "custom_id": "fit-1",
        "method": "POST",
        "url": "/v1/chat/completions",
        "body": { "model": "gpt-4o", "messages": [{ "role": "user", "content": "Say blue." }], "max_tokens": 140 }
    })
    .to_string();
    let fit_file = upload(&env, &env.key, &[fit_line]).await.json()["id"]
        .as_str()
        .unwrap()
        .to_owned();

    let nul_meta = send(
        &env,
        &env.key,
        "POST",
        "/v1/batches",
        Some("application/json".into()),
        json!({
            "input_file_id": fit_file,
            "endpoint": "/v1/chat/completions",
            "completion_window": "24h",
            "metadata": { "note": "a\u{0000}b" }
        })
        .to_string()
        .into_bytes(),
    )
    .await;
    assert_eq!(
        nul_meta.status,
        StatusCode::BAD_REQUEST,
        "{}",
        nul_meta.text()
    );

    let first = create(&env, &env.key, &fit_file).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.text());
    let first_id = first.json()["id"].as_str().unwrap().to_owned();

    let held_busy = create(&env, &env.key, &fit_file).await;
    assert_eq!(
        held_busy.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{}",
        held_busy.text()
    );

    let settled = send(
        &env,
        &env.key,
        "GET",
        &format!("/v1/batches/{first_id}"),
        None,
        vec![],
    )
    .await;
    assert_eq!(settled.status, StatusCode::OK, "{}", settled.text());
    assert_eq!(settled.json()["status"], "completed");

    let second = create(&env, &env.key, &fit_file).await;
    assert_eq!(second.status, StatusCode::OK, "{}", second.text());
    let second_id = second.json()["id"].as_str().unwrap().to_owned();
    let second_settled = send(
        &env,
        &env.key,
        "GET",
        &format!("/v1/batches/{second_id}"),
        None,
        vec![],
    )
    .await;
    assert_eq!(second_settled.status, StatusCode::OK);

    let after_settled_usage = create(&env, &env.key, &fit_file).await;
    assert_eq!(
        after_settled_usage.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{}",
        after_settled_usage.text()
    );

    env.app
        .post(
            &limits_path,
            json!({ "level": "project", "kind": "spend_budget", "period": "day", "amount": "10", "hard": true }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);

    let priority_line = json!({
        "custom_id": "prio-1",
        "method": "POST",
        "url": "/v1/chat/completions",
        "body": {
            "model": "gpt-4o",
            "messages": [{ "role": "user", "content": "Hi" }],
            "max_tokens": 20,
            "service_tier": "priority"
        }
    })
    .to_string();
    let priority_file = upload(&env, &env.key, &[priority_line]).await.json()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let unpriced = create(&env, &env.key, &priority_file).await;
    assert_eq!(
        unpriced.status,
        StatusCode::FORBIDDEN,
        "{}",
        unpriced.text()
    );
    assert!(
        unpriced.text().contains("service_tier: priority"),
        "{}",
        unpriced.text()
    );

    let small_line = json!({
        "custom_id": "small-1",
        "method": "POST",
        "url": "/v1/chat/completions",
        "body": { "model": "gpt-4o", "messages": [{ "role": "user", "content": "Hi" }], "max_tokens": 20 }
    })
    .to_string();
    let small_file = upload(&env, &env.key, &[small_line]).await.json()["id"]
        .as_str()
        .unwrap()
        .to_owned();

    let key_resp = env
        .app
        .post(
            &format!("/orgs/{}/projects/{}/keys", env.owner.org_id, env.project),
            json!({ "name": "tight-spend" }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let tight_key = key_resp.body["secret"].as_str().unwrap().to_owned();
    let tight_id = key_resp.body["id"].as_str().unwrap().to_owned();
    env.app
        .post(
            &limits_path,
            json!({
                "level": "key",
                "key": tight_id,
                "kind": "spend_budget",
                "period": "day",
                "amount": "0.00001",
                "hard": true
            }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let over_spend = create(&env, &tight_key, &small_file).await;
    assert_eq!(
        over_spend.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{}",
        over_spend.text()
    );
}

#[tokio::test]
async fn a_batch_runs_at_openai_and_its_lines_are_charged_at_the_batch_price() {
    let env = env().await;
    let lines = [
        line(
            "request-1",
            "/v1/chat/completions",
            "openai/gpt-4o",
            "Say blue.",
        ),
        line(
            "request-2",
            "/v1/chat/completions",
            "openai/gpt-4o",
            "Say green. [mock:batch-fail]",
        ),
    ];
    let r = upload(&env, &env.key, &lines).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let file = r.json();
    assert!(file["id"].as_str().unwrap().starts_with("file_"), "{file}");
    assert_eq!(
        (&file["purpose"], &file["object"]),
        (&json!("batch"), &json!("file"))
    );
    let uploaded = env.mock.last().unwrap();
    assert_eq!(uploaded.path, "/v1/files");
    assert!(
        String::from_utf8_lossy(&uploaded.body).contains("\"model\":\"gpt-4o\""),
        "the provider's model id goes to OpenAI"
    );
    assert!(!String::from_utf8_lossy(&uploaded.body).contains("openai/gpt-4o"));
    let file_id = file["id"].as_str().unwrap().to_owned();

    let r = send(
        &env,
        &env.key,
        "GET",
        &format!("/v1/files/{file_id}"),
        None,
        vec![],
    )
    .await;
    assert_eq!(r.json()["id"], file_id);

    let r = create(&env, &env.key, &file_id).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let batch = r.json();
    assert_eq!(batch["status"], "validating");
    assert_eq!(batch["input_file_id"], file_id);
    assert!(batch["id"].as_str().unwrap().starts_with("batch_"));
    let sent = env.mock.last().unwrap().json();
    assert_eq!(
        sent["input_file_id"], "file-mockin1",
        "the provider's own file id"
    );
    assert_eq!(sent["metadata"]["job"], "nightly");
    let batch_id = batch["id"].as_str().unwrap().to_owned();

    let r = send(
        &env,
        &env.key,
        "GET",
        &format!("/v1/batches/{batch_id}"),
        None,
        vec![],
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let done = r.json();
    assert_eq!(done["status"], "completed");
    assert_eq!(
        done["request_counts"],
        json!({ "total": 2, "completed": 1, "failed": 1 })
    );
    let output = done["output_file_id"].as_str().unwrap().to_owned();
    assert!(output.starts_with("file_"), "{done}");

    let lines: Vec<_> = env
        .outcomes()
        .await
        .into_iter()
        .filter(|o| {
            o.model_id.as_deref() == Some("gpt-4o")
                && o.upstream_request_id
                    .as_deref()
                    .is_some_and(|i| i.starts_with("request-"))
        })
        .collect();
    assert_eq!(lines.len(), 2, "one recorded request per line");
    let ok = lines.iter().find(|o| o.status == 200).unwrap();
    assert_eq!(
        ok.usage.as_ref().map(|u| (u.input_tokens, u.output_tokens)),
        Some((19, 10))
    );
    let prices = ok.prices.as_ref().unwrap();
    assert_eq!(
        (prices.input_price, prices.output_price),
        (Some("1.25".parse().unwrap()), Some("5".parse().unwrap())),
        "half of gpt-4o's price"
    );
    assert!(lines.iter().any(|o| o.status == 400 && o.usage.is_none()));

    let r = send(
        &env,
        &env.key,
        "GET",
        &format!("/v1/batches/{batch_id}"),
        None,
        vec![],
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let again = env
        .outcomes()
        .await
        .into_iter()
        .filter(|o| {
            o.upstream_request_id
                .as_deref()
                .is_some_and(|i| i.starts_with("request-"))
        })
        .count();
    assert_eq!(again, 2, "a batch is charged once");

    let r = send(
        &env,
        &env.key,
        "GET",
        &format!("/v1/files/{output}/content"),
        None,
        vec![],
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let text = r.text();
    assert!(
        text.contains("\"custom_id\":\"request-1\"")
            && text.contains("\"custom_id\":\"request-2\""),
        "{text}"
    );

    let r = send(&env, &env.key, "GET", "/v1/batches?limit=10", None, vec![]).await;
    assert_eq!(r.json()["data"].as_array().unwrap().len(), 1);
    assert_eq!(r.json()["data"][0]["id"], batch_id);
    assert_eq!(r.json()["has_more"], false);

    let r = send(
        &env,
        &env.key,
        "DELETE",
        &format!("/v1/files/{file_id}"),
        None,
        vec![],
    )
    .await;
    assert_eq!(
        r.json(),
        json!({ "id": file_id, "object": "file", "deleted": true })
    );
    let r = send(
        &env,
        &env.key,
        "GET",
        &format!("/v1/files/{file_id}"),
        None,
        vec![],
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn batch_uploads_hold_the_translation_budget_and_check_line_depth() {
    let env = common::v1::env(None, Some(&[("KAESO_BODY_LIMITS_IN_FLIGHT", "64MiB")])).await;
    let base = format!("/orgs/{}/projects/{}", env.owner.org_id, env.project);
    let make_key = |name: &'static str| {
        let app = &env.app;
        let path = format!("{base}/keys");
        let cookie = env.owner.cookie.clone();
        async move {
            let r = app
                .post(&path, json!({ "name": name }), Some(&cookie))
                .await
                .expect_status(StatusCode::CREATED);
            let secret = r.body["secret"].as_str().unwrap().to_owned();
            let id: kaeso_core::id::ApiKeyId = r.body["id"].as_str().unwrap().parse().unwrap();
            (secret, id.uuid())
        }
    };
    let (greedy, greedy_id) = make_key("greedy-batch").await;
    let (other, _) = make_key("other-batch").await;

    let deep = format!("{}1{}", "[".repeat(150), "]".repeat(150));
    let deep_line = format!(
        r#"{{"custom_id":"deep-1","method":"POST","url":"/v1/chat/completions","body":{{"model":"openai/gpt-4o","messages":[{{"role":"user","content":"Hi"}}],"extra":{deep}}}}}"#
    );
    let deep_res = upload(&env, &other, &[deep_line]).await;
    assert_eq!(
        deep_res.status,
        StatusCode::BAD_REQUEST,
        "{}",
        deep_res.text()
    );
    assert!(
        deep_res.text().contains("more than 127 levels deep"),
        "{}",
        deep_res.text()
    );

    let budget = &env.app.state.translating;
    let share = budget.hold(greedy_id, u64::MAX).await.unwrap();
    let one_line = [line(
        "req-1",
        "/v1/chat/completions",
        "openai/gpt-4o",
        "Say blue.",
    )];
    let refused = upload(&env, &greedy, &one_line);
    let served = async {
        common::eventually("the greedy key's batch upload waits", || async {
            budget.waiting() == 1
        })
        .await;
        upload(&env, &other, &one_line).await
    };
    let (refused, served) = tokio::join!(refused, served);
    assert_eq!(served.status, StatusCode::OK, "{}", served.text());
    assert_eq!(
        refused.status,
        StatusCode::SERVICE_UNAVAILABLE,
        "{}",
        refused.text()
    );
    assert_eq!(refused.header("retry-after"), Some("10"));
    assert_eq!(
        refused.json()["error"]["message"],
        "Kaeso is busy translating other requests; try again shortly."
    );
    drop(share);
    assert_eq!(budget.free(), 64 << 20);
}

#[tokio::test]
async fn a_file_is_refused_by_the_line_that_breaks_the_rules() {
    let env = env().await;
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
    let limited = env
        .app
        .post(
            &format!("{base}/keys"),
            json!({ "name": "one model", "models": [gpt] }),
            Some(&env.owner.cookie),
        )
        .await
        .body["secret"]
        .as_str()
        .unwrap()
        .to_owned();
    let whisper = env
        .app
        .post(
            &format!("{base}/models"),
            json!({ "provider": "openai", "model_id": "whisper-1" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(whisper.status, StatusCode::CREATED, "{:?}", whisper.body);
    let chat = |id: &str, model: &str| line(id, "/v1/chat/completions", model, "Hi");
    for (key, lines, message) in [
        (
            &limited,
            vec![chat("a", "claude-haiku-4-5")],
            "Line 1 of the file: no model `claude-haiku-4-5` is available to this key.",
        ),
        (
            &env.key,
            vec![chat("a", "gpt-4o"), chat("b", "claude-haiku-4-5")],
            "Line 2 of the file: it names `claude-haiku-4-5`, but the file's first line names `gpt-4o`; a batch runs one model.",
        ),
        (
            &env.key,
            vec![chat("a", "gpt-4o"), chat("a", "gpt-4o")],
            "Line 2 of the file: `custom_id` `a` is used before.",
        ),
        (
            &env.key,
            vec![
                chat("a", "gpt-4o"),
                line("b", "/v1/embeddings", "gpt-4o", "Hi"),
            ],
            "Line 2 of the file: it asks for `/v1/embeddings`, but the file's first line asks for `/v1/chat/completions`; a batch runs one endpoint.",
        ),
        (
            &env.key,
            vec![chat("a", "claude-haiku-4-5")],
            "Line 1 of the file: Anthropic runs no batches Kaeso can send.",
        ),
        (
            &env.key,
            vec![line("a", "/v1/embeddings", "gpt-4o", "Hi")],
            "Line 1 of the file: `gpt-4o` isn't served in this endpoint's format; Kaeso doesn't translate batches yet.",
        ),
        (
            &env.key,
            vec![chat("a", "whisper-1")],
            "Line 1 of the file: The model `whisper-1` is a transcription model; send it to `/v1/audio/transcriptions`.",
        ),
        (
            &env.key,
            vec!["{".to_owned()],
            "Line 1 of the file: it isn't a JSON object.",
        ),
        (&env.key, vec![], "The file holds no requests."),
    ] {
        let before = env.mock.received().len();
        let r = upload(&env, key, &lines).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{message}: {}", r.text());
        assert_eq!(r.json()["error"]["message"], message);
        assert_eq!(env.mock.received().len(), before, "nothing reached OpenAI");
    }
    let r = upload(&env, &limited, &[chat("a", "gpt-4o")]).await;
    assert_eq!(
        r.status,
        StatusCode::OK,
        "the key's one model runs: {}",
        r.text()
    );
}

#[tokio::test]
async fn a_files_further_models_are_held_to_the_keys_models_on_upload_and_when_it_runs() {
    let env = env().await;
    let base = format!("/orgs/{}/projects/{}", env.owner.org_id, env.project);
    let r = env
        .app
        .post(
            &format!("{base}/models"),
            json!({ "provider": "openai", "model_id": "gpt-image-1-mini" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let image = r.body["id"].clone();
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
    let key = async |models: Value| {
        let r = env
            .app
            .post(
                &format!("{base}/keys"),
                json!({ "name": "narrow", "models": models }),
                Some(&env.owner.cookie),
            )
            .await;
        (
            r.body["id"].clone(),
            r.body["secret"].as_str().unwrap().to_owned(),
        )
    };
    let asks = json!({ "custom_id": "a", "method": "POST", "url": "/v1/responses", "body": {
        "model": "gpt-4o",
        "input": "Draw a cat.",
        "tools": [{ "type": "image_generation", "model": "gpt-image-1-mini" }],
    } })
    .to_string();
    let (_, narrow) = key(json!([gpt])).await;
    let r = upload(&env, &narrow, std::slice::from_ref(&asks)).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "Line 1 of the file: You can't use `gpt-image-1-mini` in `tools.0.model`; an admin can add it to the project or your models."
    );
    assert!(env.mock.received().is_empty());

    // The key loses the model between the upload and the batch.
    let (id, both) = key(json!([gpt, image])).await;
    let r = upload(&env, &both, &[asks]).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let file = r.json()["id"].clone();
    let r = env
        .app
        .call(
            axum::http::Method::PATCH,
            &format!("{base}/keys/{}/models", id.as_str().unwrap()),
            Some(json!({ "models": [gpt] })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let body =
        json!({ "input_file_id": file, "endpoint": "/v1/responses", "completion_window": "24h" });
    let r = send(
        &env,
        &both,
        "POST",
        "/v1/batches",
        Some("application/json".into()),
        body.to_string().into_bytes(),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(r.json()["error"]["param"], "input_file_id");
    assert!(
        r.text()
            .contains("Line 1 of the file: You can't use `gpt-image-1-mini`"),
        "{}",
        r.text()
    );
    assert!(
        !env.mock.received().iter().any(|r| r.path == "/v1/batches"),
        "no batch started"
    );
}

#[tokio::test]
async fn another_projects_files_and_batches_answer_404_and_a_running_batch_can_be_cancelled() {
    let env = env().await;
    let r = upload(
        &env,
        &env.key,
        &[line(
            "a",
            "/v1/chat/completions",
            "gpt-4o",
            "Hi [mock:batch-running]",
        )],
    )
    .await;
    let file = r.json()["id"].as_str().unwrap().to_owned();
    let batch = create(&env, &env.key, &file).await.json()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let r = send(
        &env,
        &env.key,
        "GET",
        &format!("/v1/batches/{batch}"),
        None,
        vec![],
    )
    .await;
    assert_eq!(r.json()["status"], "in_progress");
    let r = send(
        &env,
        &env.key,
        "POST",
        &format!("/v1/batches/{batch}/cancel"),
        None,
        vec![],
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.json()["status"], "cancelling");
    assert_eq!(
        env.mock.last().unwrap().path,
        "/v1/batches/batch_mock1/cancel"
    );

    let other =
        common::create_project(&env.app, &env.owner.org_id, &env.owner.cookie, "Other").await;
    let key = env
        .app
        .post(
            &format!("/orgs/{}/projects/{other}/keys", env.owner.org_id),
            json!({ "name": "other" }),
            Some(&env.owner.cookie),
        )
        .await
        .body["secret"]
        .as_str()
        .unwrap()
        .to_owned();
    for (method, path) in [
        ("GET", format!("/v1/batches/{batch}")),
        ("POST", format!("/v1/batches/{batch}/cancel")),
        ("GET", format!("/v1/files/{file}")),
        ("GET", format!("/v1/files/{file}/content")),
        ("DELETE", format!("/v1/files/{file}")),
    ] {
        let r = send(&env, &key, method, &path, None, vec![]).await;
        assert_eq!(
            r.status,
            StatusCode::NOT_FOUND,
            "{method} {path}: {}",
            r.text()
        );
    }
    let r = create(&env, &key, &file).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(r.json()["error"]["param"], "input_file_id");
    let r = send(&env, &key, "GET", "/v1/batches", None, vec![]).await;
    assert_eq!(r.json()["data"], json!([]));
    let _: Value = r.json();
}

const TOGETHER_VIDEO: &str = "example/clip-1";

#[tokio::test]
async fn follow_up_routes_and_jobs_leave_key_fragments_out_of_provider_errors() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let tries = Arc::new(AtomicUsize::new(0));
    let tries_post = Arc::clone(&tries);
    let upstream = axum::Router::new()
        .route(
            "/v1/files",
            axum::routing::post(|| async {
                axum::Json(json!({ "id": "file-up1", "object": "file", "purpose": "batch" }))
            }),
        )
        .route(
            "/v1/batches",
            axum::routing::post(move || {
                let n = tries_post.fetch_add(1, Ordering::SeqCst);
                async move {
                    if n == 0 {
                        (
                            StatusCode::TOO_MANY_REQUESTS,
                            axum::Json(json!({
                                "error": {
                                    "message": "Rate limit for key sk-proj-SecretFragment999 in org-AbCdEf123456.",
                                    "type": "rate_limit_error"
                                }
                            })),
                        )
                    } else {
                        (
                            StatusCode::OK,
                            axum::Json(json!({
                                "id": "batch_up1",
                                "object": "batch",
                                "status": "failed",
                                "output_file_id": "file-out1",
                                "error_file_id": "file-err1",
                                "errors": {
                                    "object": "list",
                                    "data": [{
                                        "code": "rate_limit",
                                        "message": "Key sk-proj-SecretFragment999 in org-AbCdEf123456 hit RPM."
                                    }]
                                },
                                "organization_id": "org-AbCdEf123456"
                            })),
                        )
                    }
                }
            }),
        )
        .route(
            "/v1/batches/batch_up1",
            axum::routing::get(|| async {
                axum::Json(json!({
                    "id": "batch_up1",
                    "object": "batch",
                    "status": "failed",
                    "output_file_id": "file-out1",
                    "error_file_id": "file-err1",
                    "errors": {
                        "object": "list",
                        "data": [{
                            "code": "rate_limit",
                            "message": "Key sk-proj-SecretFragment999 in org-AbCdEf123456 hit RPM."
                        }]
                    },
                    "organization_id": "org-AbCdEf123456"
                }))
            }),
        )
        .route(
            "/v1/files/file-err1/content",
            axum::routing::get(|| async {
                format!(
                    "{}\n",
                    json!({
                        "id": "batch_req_1",
                        "custom_id": "request-1",
                        "response": null,
                        "error": {
                            "code": "invalid_api_key",
                            "message": "Rejected sk-proj-SecretFragment999 for org-AbCdEf123456."
                        }
                    })
                )
            }),
        )
        .route(
            "/v1/files/file-out1/content",
            axum::routing::get(|| async {
                format!(
                    "{}\n{}\n{}\n",
                    json!({
                        "id": "batch_req_2",
                        "custom_id": "request-2",
                        "response": {
                            "status_code": 200,
                            "body": {
                                "id": "chatcmpl-1",
                                "object": "chat.completion",
                                "model": "gpt-4o",
                                "choices": [{
                                    "index": 0,
                                    "message": { "role": "assistant", "content": "Literal sk-proj-ExampleLiteral123456 stays as written." },
                                    "finish_reason": "stop"
                                }]
                            }
                        },
                        "error": null
                    }),
                    json!({
                        "id": "batch_req_3",
                        "custom_id": "request-3",
                        "response": {
                            "status_code": 401,
                            "body": {
                                "error": {
                                    "message": "Incorrect key sk-proj-SecretFragment999 in org-AbCdEf123456."
                                }
                            }
                        },
                        "error": null
                    }),
                    json!({
                        "id": "batch_req_4",
                        "custom_id": "request-4",
                        "response": {
                            "status_code": 200,
                            "body": {
                                "id": "resp_failed_1",
                                "object": "response",
                                "status": "failed",
                                "error": {
                                    "code": "server_error",
                                    "message": "Response failed for sk-proj-SecretFragment999 in org-AbCdEf123456."
                                }
                            }
                        },
                        "error": null
                    })
                )
            }),
        )
        .route(
            "/v1/voices",
            axum::routing::get(|| async {
                (
                    StatusCode::TOO_MANY_REQUESTS,
                    axum::Json(json!({
                        "detail": {
                            "status": "quota_exceeded",
                            "message": "Quota exceeded for sk-proj-SecretFragment999 in org-AbCdEf123456."
                        }
                    })),
                )
            }),
        )
        .route(
            "/v2/videos",
            axum::routing::post(|| async {
                axum::Json(json!({
                    "id": "vid_up1",
                    "object": "video",
                    "status": "in_progress",
                    "progress": 10
                }))
            }),
        )
        .route(
            "/v2/videos/vid_up1",
            axum::routing::get(|| async {
                axum::Json(json!({
                    "id": "vid_up1",
                    "object": "video",
                    "status": "failed",
                    "error": {
                        "code": "server_error",
                        "message": "Video failed for sk-proj-SecretFragment999 in org-AbCdEf123456."
                    }
                }))
            }),
        )
        .route(
            "/v1/flows/image",
            axum::routing::post(|| async {
                axum::Json(json!({
                    "id": "gen_up1",
                    "status": "pending"
                }))
            }),
        )
        .route(
            "/v1/flows/image/gen_up1",
            axum::routing::get(|| async {
                axum::Json(json!({
                    "id": "gen_up1",
                    "status": "failed",
                    "failure_reason": "timeout",
                    "error_message": "Image failed for sk-proj-SecretFragment999 in org-AbCdEf123456."
                }))
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let _ = axum::serve(listener, upstream).await;
    });

    let env = common::v1::env(
        None,
        Some(&[
            ("KAESO_PROVIDERS_OPENAI_BASE_URL", &base),
            ("KAESO_PROVIDERS_ELEVENLABS_BASE_URL", &base),
            ("KAESO_PROVIDERS_TOGETHERAI_BASE_URL", &base),
        ]),
    )
    .await;
    for (provider, secret) in [
        ("elevenlabs", "sk_test_elevenlabs_000000000000"),
        ("togetherai", "tgp_v1_test_togetherai_000000000000"),
    ] {
        env.app
            .post(
                &format!("/orgs/{}/credentials", env.owner.org_id),
                json!({ "provider": provider, "name": provider, "secret": secret }),
                Some(&env.owner.cookie),
            )
            .await
            .expect_status(StatusCode::CREATED);
    }
    // KPMR retired every Together AI video model on 2026-12-18, so the test adds its own.
    for model in [
        json!({ "provider": "elevenlabs", "model_id": "bytedance-seedream-5-lite" }),
        json!({
            "provider": "togetherai", "model_id": TOGETHER_VIDEO, "custom": true,
            "overrides": { "input_modalities": ["text"], "output_modalities": ["video"] }
        }),
    ] {
        env.app
            .post(
                &format!("/orgs/{}/projects/{}/models", env.owner.org_id, env.project),
                model,
                Some(&env.owner.cookie),
            )
            .await
            .expect_status(StatusCode::CREATED);
    }

    let file = upload(
        &env,
        &env.key,
        &[line("request-1", "/v1/chat/completions", "gpt-4o", "Hi")],
    )
    .await
    .json()["id"]
        .as_str()
        .unwrap()
        .to_owned();

    let first = create(&env, &env.key, &file).await;
    assert_eq!(
        first.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{}",
        first.text()
    );
    assert!(
        !first.text().contains("SecretFragment999"),
        "{}",
        first.text()
    );
    assert!(!first.text().contains("AbCdEf123456"), "{}", first.text());

    let second = create(&env, &env.key, &file).await;
    assert_eq!(second.status, StatusCode::OK, "{}", second.text());
    assert!(
        !second.text().contains("SecretFragment999"),
        "{}",
        second.text()
    );
    assert!(!second.text().contains("AbCdEf123456"), "{}", second.text());
    let second_json = second.json();
    let batch_id = second_json["id"].as_str().unwrap().to_owned();

    let fetched = send(
        &env,
        &env.key,
        "GET",
        &format!("/v1/batches/{batch_id}"),
        None,
        vec![],
    )
    .await;
    assert_eq!(fetched.status, StatusCode::OK);
    assert!(
        !fetched.text().contains("SecretFragment999"),
        "{}",
        fetched.text()
    );
    assert!(
        !fetched.text().contains("AbCdEf123456"),
        "{}",
        fetched.text()
    );
    let fetched_json = fetched.json();
    let out_file = fetched_json["output_file_id"].as_str().unwrap().to_owned();
    let err_file = fetched_json["error_file_id"].as_str().unwrap().to_owned();

    let err_content = send(
        &env,
        &env.key,
        "GET",
        &format!("/v1/files/{err_file}/content"),
        None,
        vec![],
    )
    .await;
    assert_eq!(err_content.status, StatusCode::OK);
    assert!(
        !err_content.text().contains("SecretFragment999"),
        "{}",
        err_content.text()
    );
    assert!(
        !err_content.text().contains("AbCdEf123456"),
        "{}",
        err_content.text()
    );

    let out_content = send(
        &env,
        &env.key,
        "GET",
        &format!("/v1/files/{out_file}/content"),
        None,
        vec![],
    )
    .await;
    assert_eq!(out_content.status, StatusCode::OK);
    assert!(
        !out_content.text().contains("SecretFragment999"),
        "{}",
        out_content.text()
    );
    assert!(
        !out_content.text().contains("AbCdEf123456"),
        "{}",
        out_content.text()
    );
    assert!(
        out_content.text().contains("sk-proj-ExampleLiteral123456"),
        "{}",
        out_content.text()
    );

    let voices = send(&env, &env.key, "GET", "/v1/voices", None, vec![]).await;
    assert_eq!(
        voices.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{}",
        voices.text()
    );
    assert!(
        !voices.text().contains("SecretFragment999"),
        "{}",
        voices.text()
    );
    assert!(!voices.text().contains("AbCdEf123456"), "{}", voices.text());

    let started = send(
        &env,
        &env.key,
        "POST",
        "/v1/videos",
        Some("application/json".into()),
        json!({ "model": TOGETHER_VIDEO, "prompt": "A calm ocean wave." })
            .to_string()
            .into_bytes(),
    )
    .await;
    assert_eq!(started.status, StatusCode::OK, "{}", started.text());
    let video_id = started.json()["id"].as_str().unwrap().to_owned();
    let polled = send(
        &env,
        &env.key,
        "GET",
        &format!("/v1/videos/{video_id}"),
        None,
        vec![],
    )
    .await;
    assert_eq!(polled.status, StatusCode::OK, "{}", polled.text());
    assert!(
        !polled.text().contains("SecretFragment999"),
        "{}",
        polled.text()
    );
    assert!(!polled.text().contains("AbCdEf123456"), "{}", polled.text());

    let gen_started = send(
        &env,
        &env.key,
        "POST",
        "/v1/flows/image",
        Some("application/json".into()),
        json!({ "model_id": "bytedance-seedream-5-lite", "prompt": "A calm ocean wave." })
            .to_string()
            .into_bytes(),
    )
    .await;
    assert_eq!(gen_started.status, StatusCode::OK, "{}", gen_started.text());
    let gen_id = gen_started.json()["id"].as_str().unwrap().to_owned();
    let gen_polled = send(
        &env,
        &env.key,
        "GET",
        &format!("/v1/flows/image/{gen_id}"),
        None,
        vec![],
    )
    .await;
    assert_eq!(gen_polled.status, StatusCode::OK, "{}", gen_polled.text());
    assert!(
        !gen_polled.text().contains("SecretFragment999"),
        "{}",
        gen_polled.text()
    );
    assert!(
        !gen_polled.text().contains("AbCdEf123456"),
        "{}",
        gen_polled.text()
    );
}

/// An OpenAI stand-in that takes one batch, `batch-up-1`, and reports it completed.
async fn one_batch_upstream(at_first: &'static str) -> String {
    let upstream = axum::Router::new()
        .route(
            "/v1/files",
            axum::routing::post(|| async {
                axum::Json(json!({ "id": "file-up-1", "object": "file", "purpose": "batch" }))
            }),
        )
        .route(
            "/v1/batches",
            axum::routing::post(move || async move {
                axum::Json(json!({ "id": "batch-up-1", "object": "batch", "endpoint": "/v1/chat/completions", "status": at_first, "output_file_id": (at_first == "completed").then_some("file-out-1"), "completion_window": "24h" }))
            }),
        )
        .route(
            "/v1/batches/batch-up-1",
            axum::routing::get(|| async {
                axum::Json(json!({ "id": "batch-up-1", "object": "batch", "endpoint": "/v1/chat/completions", "status": "completed", "output_file_id": "file-out-1" }))
            }),
        )
        .route(
            "/v1/files/file-out-1/content",
            axum::routing::get(|| async {
                format!(
                    "{}\n",
                    json!({ "id": "batch_req_1", "custom_id": "fit-1", "response": { "status_code": 200, "request_id": "req_1", "body": { "id": "chatcmpl-1", "object": "chat.completion", "created": 1_700_000_000, "model": "gpt-4o", "choices": [{ "index": 0, "message": { "role": "assistant", "content": "blue" }, "finish_reason": "stop" }], "usage": { "prompt_tokens": 10, "completion_tokens": 18, "total_tokens": 28 } } }, "error": null })
                )
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let up_url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let _ = axum::serve(listener, upstream).await;
    });
    up_url
}

/// A file of one line that reserves about 150 tokens of a token budget.
async fn fit_file(env: &Env) -> String {
    let fit_line = json!({
        "custom_id": "fit-1",
        "method": "POST",
        "url": "/v1/chat/completions",
        "body": { "model": "gpt-4o", "messages": [{ "role": "user", "content": "Say blue." }], "max_tokens": 140 }
    })
    .to_string();
    upload(env, &env.key, &[fit_line]).await.json()["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// The holds a batch noted when it was admitted.
async fn noted_holds(env: &Env) -> Vec<String> {
    let mut conn = env.app.state.valkey.conn();
    let noted: Vec<String> = redis::cmd("KEYS")
        .arg(env.app.state.valkey.key("batchhold:*"))
        .query_async(&mut conn)
        .await
        .unwrap();
    let mut holds = Vec::new();
    for key in noted {
        let mut members: Vec<String> = redis::cmd("SMEMBERS")
            .arg(&key)
            .query_async(&mut conn)
            .await
            .unwrap();
        holds.append(&mut members);
    }
    holds
}

async fn holding(env: &Env, holds: &str) -> i64 {
    let mut conn = env.app.state.valkey.conn();
    redis::cmd("ZCARD")
        .arg(format!("{holds}:f"))
        .query_async::<i64>(&mut conn)
        .await
        .unwrap()
}

#[tokio::test]
async fn a_batch_lets_go_of_a_budget_whose_scope_moved_away_from_it() {
    let up_url = one_batch_upstream("validating").await;
    let env = common::v1::env(None, Some(&[("KAESO_PROVIDERS_OPENAI_BASE_URL", &up_url)])).await;
    let limits_path = format!("/orgs/{}/projects/{}/limits", env.owner.org_id, env.project);
    let budget = env
        .app
        .post(
            &limits_path,
            json!({ "level": "project", "kind": "token_budget", "period": "day", "amount": 250, "hard": true, "providers": ["openai"] }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let budget_id = budget.body["id"].as_str().unwrap().to_owned();
    let fit_file = fit_file(&env).await;
    let created = create(&env, &env.key, &fit_file).await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.text());
    let batch_id = created.json()["id"].as_str().unwrap().to_owned();
    let holds = noted_holds(&env).await;
    assert_eq!(holds.len(), 1, "the OpenAI budget's holds: {holds:?}");
    assert_eq!(holding(&env, &holds[0]).await, 1);

    env.app
        .call(
            axum::http::Method::PATCH,
            &format!("{limits_path}/{budget_id}"),
            Some(json!({ "providers": ["anthropic"] })),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    let settled = send(
        &env,
        &env.key,
        "GET",
        &format!("/v1/batches/{batch_id}"),
        None,
        vec![],
    )
    .await;
    assert_eq!(settled.status, StatusCode::OK, "{}", settled.text());
    assert_eq!(settled.json()["status"], "completed");
    assert_eq!(
        holding(&env, &holds[0]).await,
        0,
        "the hold it made is gone, though the budget no longer counts OpenAI"
    );
    assert!(noted_holds(&env).await.is_empty());
}

#[tokio::test]
async fn a_budget_widened_while_a_batch_runs_keeps_counting_what_it_holds() {
    let up_url = one_batch_upstream("validating").await;
    let env = common::v1::env(None, Some(&[("KAESO_PROVIDERS_OPENAI_BASE_URL", &up_url)])).await;
    let limits_path = format!("/orgs/{}/projects/{}/limits", env.owner.org_id, env.project);
    let budget = env
        .app
        .post(
            &limits_path,
            json!({ "level": "project", "kind": "token_budget", "period": "day", "amount": 250, "hard": true, "providers": ["openai"] }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let budget_id = budget.body["id"].as_str().unwrap().to_owned();
    let fit_file = fit_file(&env).await;
    let first = create(&env, &env.key, &fit_file).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.text());
    let first_id = first.json()["id"].as_str().unwrap().to_owned();
    let holds = noted_holds(&env).await;
    assert_eq!(holds.len(), 1, "{holds:?}");

    env.app
        .call(
            axum::http::Method::PATCH,
            &format!("{limits_path}/{budget_id}"),
            Some(json!({ "providers": ["openai", "anthropic"] })),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    let second = create(&env, &env.key, &fit_file).await;
    assert_eq!(
        second.status,
        StatusCode::TOO_MANY_REQUESTS,
        "the first batch's reservation still counts under the wider scope: {}",
        second.text()
    );

    let settled = send(
        &env,
        &env.key,
        "GET",
        &format!("/v1/batches/{first_id}"),
        None,
        vec![],
    )
    .await;
    assert_eq!(settled.status, StatusCode::OK, "{}", settled.text());
    assert_eq!(settled.json()["status"], "completed");
    assert_eq!(
        holding(&env, &holds[0]).await,
        0,
        "settling let go of its hold"
    );
}

#[tokio::test]
async fn a_batch_counts_under_its_model_when_the_provider_knows_that_model_by_another_id() {
    let up_url = one_batch_upstream("validating").await;
    let env = common::v1::env(None, Some(&[("KAESO_PROVIDERS_OPENAI_BASE_URL", &up_url)])).await;
    let models = format!("/orgs/{}/projects/{}/models", env.owner.org_id, env.project);
    let listed = env.app.get(&models, &env.owner.cookie).await;
    let gpt = listed.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["model_id"] == "gpt-4o")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    env.app
        .call(
            axum::http::Method::PATCH,
            &format!("{models}/{gpt}"),
            Some(json!({ "overrides": { "upstream_model": "gpt-4o-2024-08-06" } })),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    let org_limits = format!("/orgs/{}/limits", env.owner.org_id);
    let budget = env
        .app
        .post(
            &org_limits,
            json!({ "kind": "token_budget", "period": "day", "amount": 1000, "models": ["openai/gpt-4o"] }),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::CREATED);
    let budget_id = budget.body["id"].as_str().unwrap().to_owned();

    let file = fit_file(&env).await;
    let created = create(&env, &env.key, &file).await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.text());
    assert_eq!(
        noted_holds(&env).await.len(),
        1,
        "held under the organization's budget"
    );
    let batch_id = created.json()["id"].as_str().unwrap().to_owned();
    let settled = send(
        &env,
        &env.key,
        "GET",
        &format!("/v1/batches/{batch_id}"),
        None,
        vec![],
    )
    .await;
    assert_eq!(settled.json()["status"], "completed", "{}", settled.text());
    env.app.state.in_flight.settled().await;
    kaeso_server::services::usage::flush(&env.app.state)
        .await
        .unwrap();

    let r = env
        .app
        .get(&format!("{org_limits}/{budget_id}"), &env.owner.cookie)
        .await;
    assert_eq!(
        r.body["used"], "28",
        "its line's 10 + 18 tokens: {:?}",
        r.body
    );
    assert!(noted_holds(&env).await.is_empty());
}

async fn run_job(env: &Env, name: &str) -> kaeso_server::jobs::Ran {
    let job = kaeso_server::jobs::all()
        .into_iter()
        .find(|j| j.name == name)
        .unwrap();
    kaeso_server::jobs::run_once(&env.app.state, job)
        .await
        .unwrap()
        .unwrap()
}

async fn recorded(env: &Env, prefix: &str) -> Vec<String> {
    let mut ids: Vec<String> = env
        .outcomes()
        .await
        .into_iter()
        .filter_map(|o| o.upstream_request_id)
        .filter(|i| i.starts_with(prefix))
        .collect();
    ids.sort();
    ids
}

/// A batch of `ids`, created and not yet asked about.
async fn created_batch(env: &Env, ids: &[&str]) -> (String, uuid::Uuid) {
    let lines: Vec<String> = ids
        .iter()
        .map(|id| line(id, "/v1/chat/completions", "openai/gpt-4o", "Say blue."))
        .collect();
    let r = upload(env, &env.key, &lines).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let r = create(env, &env.key, r.json()["id"].as_str().unwrap()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let id = r.json()["id"].as_str().unwrap().to_owned();
    let uuid = id.parse::<kaeso_core::id::BatchId>().unwrap().uuid();
    (id, uuid)
}

async fn ask(env: &Env, id: &str) -> Value {
    let r = send(
        env,
        &env.key,
        "GET",
        &format!("/v1/batches/{id}"),
        None,
        vec![],
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    r.json()
}

async fn settled(env: &Env, id: uuid::Uuid) -> bool {
    sqlx::query_scalar::<_, bool>(
        "SELECT accounted_at IS NOT NULL AND settling_until IS NULL FROM batches WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&env.app.state.pg)
    .await
    .unwrap()
}

#[tokio::test]
async fn settling_that_stopped_halfway_records_only_the_rest() {
    let env = env().await;
    let (id, uuid) = created_batch(&env, &["half-1", "half-2", "half-3"]).await;
    let pg = &env.app.state.pg;
    let now = env.app.state.clock.now();
    let store = |until| kaeso_store::pg::batches::lease_settling(pg, uuid, now, until);
    assert!(store(now + time::Duration::hours(1)).await.unwrap());
    let noted = kaeso_store::pg::batches::note_recorded(pg, uuid, &["half-1".to_owned()])
        .await
        .unwrap();
    assert_eq!(noted, ["half-1"]);

    assert_eq!(ask(&env, &id).await["status"], "completed");
    assert!(
        recorded(&env, "half-").await.is_empty(),
        "another gateway is recording them"
    );
    assert!(!settled(&env, uuid).await);

    sqlx::query("UPDATE batches SET settling_until = $2 WHERE id = $1")
        .bind(uuid)
        .bind(now - time::Duration::seconds(1))
        .execute(pg)
        .await
        .unwrap();
    let ran = run_job(&env, "batches").await;
    assert!(!ran.idle, "{ran:?}");
    assert_eq!(recorded(&env, "half-").await, ["half-2", "half-3"]);
    assert!(settled(&env, uuid).await);

    ask(&env, &id).await;
    run_job(&env, "batches").await;
    assert_eq!(recorded(&env, "half-").await, ["half-2", "half-3"]);
    run_job(&env, "cleanup").await;
    let left: i64 =
        sqlx::query_scalar("SELECT count(*) FROM batch_results_recorded WHERE batch_id = $1")
            .bind(uuid)
            .fetch_one(pg)
            .await
            .unwrap();
    assert_eq!(left, 0, "a settled batch's notes go");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn settles_at_once_record_each_line_once() {
    let env = common::v1::env(Some(Arc::new(Capture::default())), Some(&[common::RACING])).await;
    let (id, uuid) = created_batch(&env, &["twice-1", "twice-2", "twice-3"]).await;
    let (a, b, _) = tokio::join!(ask(&env, &id), ask(&env, &id), run_job(&env, "batches"));
    assert_eq!(
        (&a["status"], &b["status"]),
        (&json!("completed"), &json!("completed"))
    );
    ask(&env, &id).await;
    assert_eq!(
        recorded(&env, "twice-").await,
        ["twice-1", "twice-2", "twice-3"]
    );
    assert!(settled(&env, uuid).await);
}

// The statements a gateway from before the settling lease runs: its job picks batches whose
// `accounted_at` is NULL, and it records a whole batch right after this update takes it.
const EARLIER_GATEWAY_TAKES: &str =
    "UPDATE batches SET accounted_at = $2 WHERE id = $1 AND accounted_at IS NULL";
const EARLIER_GATEWAY_PICKS: &str =
    "SELECT count(*) FROM batches WHERE id = $1 AND accounted_at IS NULL";

#[tokio::test]
async fn an_earlier_gateway_leaves_a_batch_alone_while_it_is_being_recorded() {
    let env = env().await;
    let (id, uuid) = created_batch(&env, &["roll-1", "roll-2"]).await;
    let pg = &env.app.state.pg;
    let now = env.app.state.clock.now();
    assert!(
        kaeso_store::pg::batches::lease_settling(pg, uuid, now, now + time::Duration::hours(1))
            .await
            .unwrap()
    );
    kaeso_store::pg::batches::note_recorded(pg, uuid, &["roll-1".to_owned()])
        .await
        .unwrap();
    let picked: i64 = sqlx::query_scalar(EARLIER_GATEWAY_PICKS)
        .bind(uuid)
        .fetch_one(pg)
        .await
        .unwrap();
    assert_eq!(picked, 0);
    let taken = sqlx::query(EARLIER_GATEWAY_TAKES)
        .bind(uuid)
        .bind(now)
        .execute(pg)
        .await
        .unwrap()
        .rows_affected();
    assert_eq!(taken, 0, "it would record roll-1 a second time");
    assert!(!settled(&env, uuid).await);
    assert_eq!(ask(&env, &id).await["status"], "completed");
    assert!(recorded(&env, "roll-").await.is_empty());
}

#[tokio::test]
async fn a_batch_an_earlier_gateway_took_is_left_to_it() {
    let env = env().await;
    let (id, uuid) = created_batch(&env, &["old-1", "old-2"]).await;
    let taken = sqlx::query(EARLIER_GATEWAY_TAKES)
        .bind(uuid)
        .bind(env.app.state.clock.now())
        .execute(&env.app.state.pg)
        .await
        .unwrap()
        .rows_affected();
    assert_eq!(taken, 1);
    ask(&env, &id).await;
    run_job(&env, "batches").await;
    assert!(
        recorded(&env, "old-").await.is_empty(),
        "the earlier gateway records the whole batch"
    );
    assert!(settled(&env, uuid).await);
}

#[tokio::test]
async fn an_output_larger_than_a_provider_answer_streams_through_and_is_recorded_once() {
    let env = common::v1::env(
        Some(Arc::new(Capture::default())),
        Some(&[("KAESO_BODY_LIMITS_PROVIDER_RESPONSE", "16KiB")]),
    )
    .await;
    let ids: Vec<String> = (0..1_100).map(|n| format!("many-{n}")).collect();
    let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
    let (id, uuid) = created_batch(&env, &refs).await;
    let done = ask(&env, &id).await;
    assert_eq!(done["status"], "completed", "{done}");
    assert_eq!(recorded(&env, "many-").await.len(), 1_100);
    assert!(settled(&env, uuid).await);

    let output = done["output_file_id"].as_str().unwrap();
    let r = send(
        &env,
        &env.key,
        "GET",
        &format!("/v1/files/{output}/content"),
        None,
        vec![],
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(r.body.len() > 16 * 1024, "{}", r.body.len());
    let got: std::collections::HashSet<String> = r
        .text()
        .lines()
        .map(|l| {
            serde_json::from_str::<Value>(l).unwrap()["custom_id"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(got.len(), 1_100);
}

fn a_batchs_line(o: &kaeso_server::model_api::hooks::Outcome) -> bool {
    o.upstream_request_id
        .as_deref()
        .is_some_and(|id| id.starts_with("gone-"))
}

#[tokio::test]
async fn a_batch_is_recorded_whole_when_the_app_leaves_while_its_lines_are_charged() {
    let (env, charging) = common::v1::env_waiting(a_batchs_line).await;
    let (id, uuid) = created_batch(&env, &["gone-1", "gone-2", "gone-3"]).await;
    common::v1::leaves(ask(&env, &id), charging.holds_one()).await;
    charging.let_go();
    assert_eq!(
        recorded(&env, "gone-").await,
        ["gone-1", "gone-2", "gone-3"]
    );
    assert!(settled(&env, uuid).await);
}

#[tokio::test]
async fn a_batchs_lines_name_the_provider_key_that_paid() {
    let env = env().await;
    let (id, uuid) = created_batch(&env, &["paid-1"]).await;
    ask(&env, &id).await;
    let key: uuid::Uuid = sqlx::query_scalar("SELECT credential_id FROM batches WHERE id = $1")
        .bind(uuid)
        .fetch_one(&env.app.state.pg)
        .await
        .unwrap();
    let outcomes = env.outcomes().await;
    let line = outcomes
        .iter()
        .find(|o| o.upstream_request_id.as_deref() == Some("paid-1"))
        .unwrap();
    assert_eq!(line.credential_id, Some(key));
}

async fn file_of_one(env: &Env) -> String {
    let lines = [line("a", "/v1/chat/completions", "gpt-4o", "Say blue.")];
    let r = upload(env, &env.key, &lines).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    r.json()["id"].as_str().unwrap().to_owned()
}

fn create_with(file: &str, job: &str) -> Vec<u8> {
    json!({
        "input_file_id": file, "endpoint": "/v1/chat/completions", "completion_window": "24h",
        "metadata": { "job": job }
    })
    .to_string()
    .into_bytes()
}

#[tokio::test]
async fn a_batch_is_kept_when_the_app_leaves_while_the_provider_starts_it() {
    let env = env().await;
    let file = file_of_one(&env).await;
    let mut gate = env.mock.gate();
    let body = create_with(&file, &gate.marker());
    let json = Some("application/json".to_owned());
    let asked = send(&env, &env.key, "POST", "/v1/batches", json, body);
    common::v1::leaves(asked, gate.wait_for(1)).await;
    gate.open();
    env.app.state.in_flight.settled().await;
    let listed = send(&env, &env.key, "GET", "/v1/batches", None, vec![]).await;
    assert_eq!(
        listed.json()["data"].as_array().unwrap().len(),
        1,
        "{}",
        listed.text()
    );
}

#[tokio::test]
async fn a_batch_kaeso_cannot_keep_is_cancelled_at_the_provider() {
    let env = env().await;
    let file = file_of_one(&env).await;
    sqlx::query("ALTER TABLE batches ADD CONSTRAINT full_disk CHECK (false) NOT VALID")
        .execute(&env.app.state.pg)
        .await
        .unwrap();
    let r = create(&env, &env.key, &file).await;
    assert!(r.status.is_server_error(), "{}", r.text());
    assert_eq!(r.header("x-should-retry"), Some("false"), "{}", r.text());
    let last = env.mock.last().unwrap();
    assert_eq!(
        (last.method.as_str(), last.path.as_str()),
        ("POST", "/v1/batches/batch_mock1/cancel")
    );
}

#[tokio::test]
async fn a_batch_that_ended_as_it_began_is_answered_and_recorded_later_when_kaeso_cannot_now() {
    let up_url = one_batch_upstream("completed").await;
    let env = common::v1::env(None, Some(&[("KAESO_PROVIDERS_OPENAI_BASE_URL", &up_url)])).await;
    let file = fit_file(&env).await;
    let pg = &env.app.state.pg;
    for sql in [
        "CREATE FUNCTION no_room() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'no room'; END $$",
        "CREATE TRIGGER no_room BEFORE UPDATE ON batches FOR EACH ROW EXECUTE FUNCTION no_room()",
    ] {
        sqlx::query(sql).execute(pg).await.unwrap();
    }
    let r = create(&env, &env.key, &file).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let id = r.json()["id"].as_str().unwrap().to_owned();
    sqlx::query("DROP TRIGGER no_room ON batches")
        .execute(pg)
        .await
        .unwrap();
    run_job(&env, "batches").await;
    let id: kaeso_core::id::BatchId = id.parse().unwrap();
    assert!(settled(&env, id.uuid()).await);
}
