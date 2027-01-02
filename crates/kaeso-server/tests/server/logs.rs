#![allow(clippy::unwrap_used)]

use crate::common;

use std::sync::Arc;
use std::time::Duration;

use axum::http::{Method, StatusCode};
use common::v1::{Env, call, chat, messages};
use kaeso_core::clock::Clock;
use kaeso_server::model_api::hooks::Sink;
use kaeso_store::clickhouse::logs::{self as ch, ContentRow, LogRow};
use secrecy::ExposeSecret;
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

async fn env(extra: &[(&str, &str)]) -> Env {
    let e = common::v1::env(None, Some(extra)).await;
    if extra.iter().all(|(k, _)| *k != "KAESO_CLICKHOUSE_URL") {
        e.app
            .state
            .clickhouse
            .as_ref()
            .unwrap()
            .migrate(&e.app.state.pg)
            .await
            .unwrap();
    }
    e
}

fn base(env: &Env) -> String {
    format!("/orgs/{}/projects/{}", env.owner.org_id, env.project)
}

async fn flush(env: &Env) {
    env.app.state.in_flight.settled().await;
    kaeso_server::services::logs::flush_all(&env.app.state, Duration::from_secs(10)).await;
    assert_eq!(env.app.state.logs.len(), 0, "the buffer drained");
}

async fn logs(env: &Env, query: &str) -> Value {
    let r = env
        .app
        .get(&format!("{}/logs{query}", base(env)), &env.owner.cookie)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    r.body
}

// A 1x1 PNG: the smallest file that states its own size.
const PIXEL: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

#[tokio::test]
async fn images_and_files_inside_a_chat_request_are_logged_as_their_type_and_size() {
    let env = env(&[]).await;
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(json!({
            "model": "claude-haiku-4-5",
            "messages": [{ "role": "user", "content": [
                { "type": "text", "text": "What is in this picture?" },
                { "type": "image_url", "image_url": { "url": format!("data:image/png;base64,{PIXEL}") } },
            ]}],
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let chat = r.header("kaeso-request-id").unwrap().to_owned();
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(json!({
            "model": "claude-haiku-4-5",
            "max_tokens": 64,
            "messages": [{ "role": "user", "content": [
                { "type": "image", "source": { "type": "base64", "media_type": "image/png", "data": PIXEL } },
                { "type": "text", "text": "And in this one?" },
            ]}],
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let messages = r.header("kaeso-request-id").unwrap().to_owned();
    flush(&env).await;

    let left_out = json!({ "kaeso_media": {
        "media_type": "image/png", "bytes": 70, "width": 1, "height": 1, "reason": "not_kept"
    }});
    let entry = env
        .app
        .get(&format!("{}/logs/{chat}", base(&env)), &env.owner.cookie)
        .await
        .body;
    let parts = &entry["content"]["request"]["messages"][0]["content"];
    assert_eq!(parts[0]["text"], "What is in this picture?");
    assert_eq!(parts[1]["image_url"]["url"], left_out);
    let entry = env
        .app
        .get(
            &format!("{}/logs/{messages}", base(&env)),
            &env.owner.cookie,
        )
        .await
        .body;
    let parts = &entry["content"]["request"]["messages"][0]["content"];
    assert_eq!(parts[0]["source"]["data"], left_out);
    assert_eq!(parts[0]["source"]["media_type"], "image/png");
    assert_eq!(parts[1]["text"], "And in this one?");

    let storage = env
        .app
        .get(
            &format!("/orgs/{}/logs/storage", env.owner.org_id),
            &env.owner.cookie,
        )
        .await
        .body;
    assert!(
        storage["logical_bytes"].as_u64().unwrap() > 0,
        "{storage:?}"
    );
}

#[tokio::test]
async fn a_refused_body_and_media_inside_strings_are_logged_without_the_media() {
    let env = env(&[]).await;
    let send = |body: String| {
        let req = axum::http::Request::builder()
            .uri("/v1/chat/completions")
            .method("POST")
            .header("authorization", format!("Bearer {}", env.key))
            .header("content-type", "application/json")
            .body(axum::body::Body::from(body))
            .unwrap();
        tower::ServiceExt::oneshot(env.app.router.clone(), req)
    };
    let broken = format!(
        r#"{{"model":"claude-haiku-4-5","note":"\ud83d","messages":[{{"role":"user","content":[{{"type":"image_url","image_url":{{"url":"DATA:image/png;base64,{PIXEL}"}}}}]}}],}}"#
    );
    let refused = send(broken).await.unwrap();
    assert_eq!(refused.status(), StatusCode::BAD_REQUEST);
    let refused = refused.headers()["kaeso-request-id"]
        .to_str()
        .unwrap()
        .to_owned();
    let inside = json!({
        "model": "claude-haiku-4-5",
        "messages": [
            { "role": "user", "content": format!("What is ![this](data:image/png;base64,{PIXEL})?") },
            { "role": "assistant", "content": null, "tool_calls": [{ "id": "call_1", "type": "function", "function": {
                "name": "lookup", "arguments": json!({ "picture": format!("data:image/png;base64,{PIXEL}") }).to_string(),
            }}]},
            { "role": "tool", "tool_call_id": "call_1", "content": json!([{ "type": "image", "mimeType": "image/png", "data": PIXEL }]).to_string() },
        ],
        "tools": [{ "type": "function", "function": { "name": "lookup", "parameters": { "type": "object" } } }],
    });
    let ok = send(inside.to_string()).await.unwrap();
    assert_eq!(ok.status(), StatusCode::OK);
    let ok = ok.headers()["kaeso-request-id"]
        .to_str()
        .unwrap()
        .to_owned();
    flush(&env).await;

    for id in [refused, ok] {
        let entry = env
            .app
            .get(&format!("{}/logs/{id}", base(&env)), &env.owner.cookie)
            .await
            .body;
        let request = entry["content"]["request"].to_string();
        assert!(!request.contains(PIXEL), "{request}");
        assert!(request.contains("not_kept"), "{request}");
    }
}

async fn patch(env: &Env, path: &str, body: Value) -> common::Resp {
    env.app
        .call(Method::PATCH, path, Some(body), Some(&env.owner.cookie))
        .await
}

async fn ask_about_a_pixel(env: &Env) -> String {
    let r = call(
        env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(json!({
            "model": "claude-haiku-4-5",
            "messages": [{ "role": "user", "content": [
                { "type": "text", "text": "What is in this picture?" },
                { "type": "image_url", "image_url": { "url": format!("data:image/png;base64,{PIXEL}") } },
            ]}],
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    r.header("kaeso-request-id").unwrap().to_owned()
}

async fn logged_image(env: &Env, id: &str) -> Value {
    let r = env
        .app
        .get(&format!("{}/logs/{id}", base(env)), &env.owner.cookie)
        .await;
    r.body
        .pointer("/content/request/messages/0/content/1/image_url/url")
        .cloned()
        .unwrap_or_default()
}

// A body this large is written for the log while it is decoded, on a blocking thread.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_large_request_is_logged_as_a_small_one_is_with_or_without_its_media() {
    use base64::Engine as _;
    let env = env(&[]).await;
    let mut png = base64::engine::general_purpose::STANDARD
        .decode(PIXEL)
        .unwrap();
    png.resize(400 << 10, 7);
    let url = format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&png)
    );
    let ask = || async {
        let r = call(
            &env,
            "/v1/chat/completions",
            Some(&env.key),
            false,
            Some(json!({
                "model": "claude-haiku-4-5",
                "messages": [{ "role": "user", "content": [
                    { "type": "text", "text": "What is in this picture?" },
                    { "type": "image_url", "image_url": { "url": url } },
                ]}],
            })),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        r.header("kaeso-request-id").unwrap().to_owned()
    };
    let left_out = ask().await;
    patch(
        &env,
        &format!("/orgs/{}/logs/settings", env.owner.org_id),
        json!({ "keep_media": true }),
    )
    .await;
    patch(
        &env,
        &format!("{}/logs/settings", base(&env)),
        json!({ "keep_media": true }),
    )
    .await;
    let kept = ask().await;
    flush(&env).await;

    assert_eq!(
        logged_image(&env, &left_out).await,
        json!({ "kaeso_media": {
            "media_type": "image/png", "bytes": png.len(), "width": 1, "height": 1, "reason": "not_kept"
        }})
    );
    assert_eq!(logged_image(&env, &kept).await, url.as_str());
}

#[tokio::test]
async fn a_long_request_is_read_for_the_log_after_its_reply_and_logged_whole() {
    let env = common::v1::env(
        Some(std::sync::Arc::new(common::v1::Capture::default())),
        None,
    )
    .await;
    let state = &env.app.state;
    state
        .clickhouse
        .as_ref()
        .unwrap()
        .migrate(&state.pg)
        .await
        .unwrap();
    let file = "the build reads every file in the workspace before it writes the log ".repeat(400);
    let long = json!({
        "model": "claude-haiku-4-5",
        "max_tokens": 64,
        "system": file,
        "messages": [
            { "role": "user", "content": format!("Read this file.\n{file}") },
            { "role": "assistant", "content": "Done." },
            { "role": "user", "content": "Summarize it." },
        ],
    });
    let short = json!({
        "model": "claude-haiku-4-5",
        "max_tokens": 64,
        "messages": [{ "role": "user", "content": "Say hello." }],
    });
    for body in [long.clone(), short] {
        let r = call(&env, "/v1/messages", Some(&env.key), true, Some(body)).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    }
    let outcomes = env.outcomes().await;
    assert_eq!(outcomes.len(), 2);
    let (long_one, short_one) = (outcomes.first().unwrap(), outcomes.last().unwrap());
    // The log reads the member's groups, which stay cached once their first request read them.
    let caller = short_one.caller.as_ref().unwrap();
    kaeso_server::services::limits::member_groups(state, caller.org_id, caller.user_id.unwrap())
        .await
        .unwrap();

    let mut logging = std::pin::pin!(kaeso_server::services::logs::record(state, short_one));
    assert!(
        futures::poll!(logging.as_mut()).is_ready(),
        "a short request is logged in one step"
    );
    assert_eq!(state.logs.len(), 1);
    let mut logging = std::pin::pin!(kaeso_server::services::logs::record(state, long_one));
    assert!(
        futures::poll!(logging.as_mut()).is_pending(),
        "a long one lets the reply end first"
    );
    assert_eq!(state.logs.len(), 1, "nothing of the long one is queued yet");
    logging.await;
    kaeso_server::services::logs::flush_all(state, Duration::from_secs(10)).await;

    let one = env
        .app
        .get(
            &format!("{}/logs/{}", base(&env), long_one.request_id),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(one.status, StatusCode::OK, "{:?}", one.body);
    let logged = &one.body["content"]["request"];
    assert_eq!(logged["system"], long["system"]);
    assert_eq!(logged["messages"], long["messages"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_large_request_that_fails_to_decode_or_is_cancelled_is_logged_without_its_media() {
    use axum::body::Body;
    use axum::http::Request;
    use base64::Engine as _;
    use tower::ServiceExt;
    let env = env(&[]).await;
    let mut png = base64::engine::general_purpose::STANDARD
        .decode(PIXEL)
        .unwrap();
    png.resize(400 << 10, 7);
    let url = format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&png)
    );
    let left_out = json!({ "kaeso_media": {
        "media_type": "image/png", "bytes": png.len(), "width": 1, "height": 1, "reason": "not_kept"
    }});
    let ask = |text: String, second: Value| {
        json!({
            "model": "claude-haiku-4-5",
            "messages": [{ "role": "user", "content": [
                { "type": "text", "text": text },
                { "type": "image_url", "image_url": { "url": url } },
            ]}, second],
        })
    };

    let refused = ask("Hi".into(), json!({ "role": "robot", "content": "Hi" }));
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(refused),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    let refused = r.header("kaeso-request-id").unwrap().to_owned();

    let mut gate = env.mock.gate();
    let held = ask(
        format!("Wait {}", gate.marker()),
        json!({ "role": "assistant", "content": "Looking." }),
    );
    let req = Request::builder()
        .uri("/v1/chat/completions")
        .method("POST")
        .header("authorization", format!("Bearer {}", env.key))
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&held).unwrap()))
        .unwrap();
    let router = env.app.router.clone();
    let task = tokio::spawn(async move { router.oneshot(req).await });
    gate.wait_for(1).await;
    task.abort();
    let _ = task.await;
    gate.open();
    let mut cancelled = Value::Null;
    for _ in 0..300 {
        flush(&env).await;
        if let Some(e) = logs(&env, "?status=499").await["data"].get(0) {
            cancelled = e["id"].clone();
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    flush(&env).await;

    assert_eq!(logged_image(&env, &refused).await, left_out);
    assert_eq!(
        logged_image(&env, cancelled.as_str().unwrap()).await,
        left_out
    );
}

#[tokio::test]
async fn media_is_kept_only_where_the_org_and_the_project_keep_it_and_every_switch_is_audited() {
    let env = env(&[]).await;
    let org = format!("/orgs/{}/logs/settings", env.owner.org_id);
    let project = format!("{}/logs/settings", base(&env));
    let r = env.app.get(&org, &env.owner.cookie).await;
    assert_eq!(r.body["keep_media"], false, "{:?}", r.body);
    assert_eq!(r.body["media_bytes_per_request"], 10 << 20);
    let r = env.app.get(&project, &env.owner.cookie).await;
    assert_eq!(
        (&r.body["keep_media"], &r.body["effective_keep_media"]),
        (&json!(false), &json!(false))
    );

    let r = patch(&env, &project, json!({ "keep_media": true })).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    let r = patch(&env, &org, json!({ "keep_media": true })).await;
    assert_eq!(r.body["keep_media"], true, "{:?}", r.body);
    let off = ask_about_a_pixel(&env).await;
    let r = patch(&env, &project, json!({ "keep_media": true })).await;
    assert_eq!(r.body["effective_keep_media"], true, "{:?}", r.body);
    assert_eq!(r.body["content_logging"], true, "left as it was");
    let kept = ask_about_a_pixel(&env).await;
    flush(&env).await;

    assert_eq!(
        logged_image(&env, &off).await["kaeso_media"]["reason"],
        "not_kept"
    );
    assert_eq!(
        logged_image(&env, &kept).await,
        format!("data:image/png;base64,{PIXEL}").as_str()
    );
    let req = axum::http::Request::builder()
        .uri(format!(
            "/platform/v1{}/logs/export?include_content=true",
            base(&env)
        ))
        .header(
            "cookie",
            format!("__Host-kaeso_session={}", env.owner.cookie),
        )
        .body(axum::body::Body::empty())
        .unwrap();
    let resp = tower::ServiceExt::oneshot(env.app.router.clone(), req)
        .await
        .unwrap();
    let export = http_body_util::BodyExt::collect(resp.into_body())
        .await
        .unwrap()
        .to_bytes();
    assert_eq!(
        std::str::from_utf8(&export).unwrap().matches(PIXEL).count(),
        1,
        "an export with content holds the kept image and not the one left out"
    );

    let r = patch(&env, &project, json!({ "content_logging": false })).await;
    assert_eq!(
        (&r.body["keep_media"], &r.body["effective_keep_media"]),
        (&json!(true), &json!(false)),
        "media is content, so nothing is kept without content logging"
    );
    patch(&env, &project, json!({ "content_logging": true })).await;
    patch(&env, &org, json!({ "keep_media": false })).await;
    let r = env.app.get(&project, &env.owner.cookie).await;
    assert_eq!(
        r.body["effective_keep_media"], false,
        "the org is the ceiling"
    );
    let after = ask_about_a_pixel(&env).await;
    flush(&env).await;
    assert_eq!(
        logged_image(&env, &after).await["kaeso_media"]["reason"],
        "not_kept"
    );

    let audit = env
        .app
        .get(
            &format!("/orgs/{}/audit-log?action=logs.", env.owner.org_id),
            &env.owner.cookie,
        )
        .await;
    let events = audit.body["data"].as_array().unwrap();
    let changed = |action: &str, to: bool| {
        events.iter().any(|e| {
            e["action"] == action
                && e["before"]["keep_media"] == !to
                && e["after"]["keep_media"] == to
        })
    };
    assert!(changed("logs.settings_update", true), "{events:?}");
    assert!(changed("logs.settings_update", false), "{events:?}");
    assert!(changed("logs.project_keep_media", true), "{events:?}");
}

#[tokio::test]
async fn an_alias_request_is_logged_with_the_steps_it_tried_first() {
    let env = env(&[]).await;
    let models = env
        .app
        .get(&format!("{}/models", base(&env)), &env.owner.cookie)
        .await;
    let id = |name: &str| {
        models.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["model_id"] == name)
            .unwrap()["id"]
            .clone()
    };
    let r = env
        .app
        .post(
            &format!("{}/aliases", base(&env)),
            serde_json::json!({
                "name": "sturdy",
                "route": {
                    "type": "model", "model": id("claude-haiku-4-5"),
                    "fallback": { "type": "model", "model": id("gpt-4o") }
                }
            }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let answer = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat("sturdy", "Hi [mock:fail=claude-haiku-4-5 overloaded]")),
    )
    .await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
    flush(&env).await;

    let entry = &logs(&env, "").await["data"][0];
    assert_eq!(entry["requested_model"], "sturdy", "{entry}");
    assert_eq!(entry["alias"], "sturdy", "{entry}");
    assert_eq!(entry["model"], "gpt-4o", "{entry}");
    let fell = &entry["fallbacks"][0];
    assert_eq!(fell["model"], "anthropic/claude-haiku-4-5", "{entry}");
    assert_eq!(
        fell["catalogue_model_id"],
        id("claude-haiku-4-5"),
        "{entry}"
    );
    assert_eq!(fell["status"], 529, "{entry}");
    assert_eq!(fell["error_kind"], "overloaded", "{entry}");
    assert!(fell["duration_ms"].is_u64(), "{entry}");
}

#[tokio::test]
async fn a_prompt_longer_than_a_price_tier_is_billed_at_its_prices() {
    let env = env(&[]).await;
    let models = env
        .app
        .get(&format!("{}/models", base(&env)), &env.owner.cookie)
        .await;
    let haiku = models.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["model_id"] == "claude-haiku-4-5")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let tiers = |context_above: u64| {
        json!({ "overrides": { "price_tiers": [
            { "context_above": context_above, "input_price": "2", "output_price": "10" }
        ] } })
    };
    let entry = format!("{}/models/{haiku}", base(&env));
    for (context_above, cost) in [(10, "0.0001"), (9, "0.0002")] {
        let r = env
            .app
            .call(
                Method::PATCH,
                &entry,
                Some(tiers(context_above)),
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        assert_eq!(
            r.body["effective"]["price_tiers"][0]["input_price"], "2",
            "{:?}",
            r.body
        );
        let answer = call(
            &env,
            "/v1/messages",
            Some(&env.key),
            false,
            Some(messages("claude-haiku-4-5", "Hello")),
        )
        .await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.text());
        flush(&env).await;
        let entry = &logs(&env, "").await["data"][0];
        assert_eq!(entry["usage"]["input_tokens"], 10, "{entry}");
        assert_eq!(entry["cost"], cost, "above {context_above} tokens: {entry}");
        env.app.clock.advance(time::Duration::seconds(1));
    }
}

#[tokio::test]
async fn requests_are_logged_with_metadata_and_content() {
    let env = env(&[]).await;
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("claude-haiku-4-5", "Hello")),
    )
    .await;
    let request_id = r.header("kaeso-request-id").unwrap().to_owned();
    env.app.clock.advance(time::Duration::seconds(1));
    let failed = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat("claude-haiku-4-5", "[mock:error=rate-limit]")),
    )
    .await;
    assert_eq!(failed.status, StatusCode::TOO_MANY_REQUESTS);
    flush(&env).await;

    let list = logs(&env, "").await;
    let data = list["data"].as_array().unwrap();
    assert_eq!(data.len(), 2);
    assert_eq!(data[0]["status"], 429);
    assert_eq!(data[0]["error_kind"], "rate_limited");
    assert_eq!(data[0]["provider"], "anthropic");
    assert_eq!(data[0]["ingress_dialect"], "openai_chat");
    let ok = &data[1];
    assert_eq!(ok["id"], request_id);
    assert_eq!(ok["endpoint"], "messages");
    assert_eq!(ok["ingress_dialect"], "anthropic_messages");
    assert_eq!(ok["egress_dialect"], "anthropic_messages");
    assert_eq!(ok["model"], "claude-haiku-4-5");
    assert_eq!(ok["usage"]["input_tokens"], 10);
    assert_eq!(ok["usage"]["output_tokens"], 18);
    assert_eq!(ok["cost"], "0.0001");
    assert_eq!(ok["has_content"], true);
    assert!(ok["overhead_us"].is_u64(), "{ok}");
    assert!(ok["request_upload_us"].is_u64(), "{ok}");
    assert!(
        ok["response_cache"].is_null(),
        "the cache is off by default: {ok}"
    );
    assert!(
        data[0]["overhead_us"].is_u64(),
        "failures after the provider call keep it"
    );
    assert!(ok.get("content").is_none(), "lists carry metadata only");
    assert_eq!(
        ok["cache_breakpoints"], 0,
        "the app marked nothing to cache"
    );
    assert_eq!(
        data[0]["cache_breakpoints"], 1,
        "Kaeso marks a breakpoint for apps in OpenAI's formats"
    );

    let one = env
        .app
        .get(
            &format!("{}/logs/{request_id}", base(&env)),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(one.status, StatusCode::OK, "{:?}", one.body);
    assert_eq!(
        one.body["content"]["request"]["messages"][0]["content"],
        "Hello"
    );
    assert!(
        one.body["content"]["reply"]["blocks"].is_array(),
        "{:?}",
        one.body["content"]
    );
    let all = one.body.to_string();
    assert!(!all.contains(&env.key) && !all.contains("sk-ant-test"));

    assert_eq!(
        logs(&env, "?failed=true").await["data"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        logs(&env, "?provider=anthropic").await["data"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        logs(&env, "?status=200").await["data"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        logs(&env, "?provider=openai").await["data"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    for bad in ["OpenAI", "open%20ai", "a--b", "x%27%20OR%201%3D1"] {
        let r = env
            .app
            .get(
                &format!("{}/logs?provider={bad}", base(&env)),
                &env.owner.cookie,
            )
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{bad}");
        assert_eq!(r.body["error"]["param"], "provider", "{bad}");
    }
    for (query, matches) in [
        ("?ingress_dialect=openai_chat", 1),
        ("?ingress_dialect=anthropic_messages", 1),
        (
            "?ingress_dialect=openai_chat&egress_dialect=anthropic_messages",
            1,
        ),
        ("?egress_dialect=anthropic_messages", 2),
        ("?egress_dialect=openai_responses", 0),
    ] {
        assert_eq!(
            logs(&env, query).await["data"].as_array().unwrap().len(),
            matches,
            "{query}"
        );
    }
    for (param, bad) in [
        ("ingress_dialect", "openai"),
        ("egress_dialect", "Anthropic%20Messages"),
    ] {
        let r = env
            .app
            .get(
                &format!("{}/logs?{param}={bad}", base(&env)),
                &env.owner.cookie,
            )
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{bad}");
        assert_eq!(r.body["error"]["param"], param, "{bad}");
    }
    assert_eq!(
        logs(&env, "?error_kind=rate_limited").await["data"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let page = logs(&env, "?limit=1").await;
    assert_eq!(page["has_more"], true);
    let next = logs(
        &env,
        &format!("?limit=1&after={}", page["next_cursor"].as_str().unwrap()),
    )
    .await;
    assert_eq!(next["data"][0]["id"], request_id);
    assert_eq!(next["has_more"], false);

    kaeso_server::services::usage::flush(&env.app.state)
        .await
        .unwrap();
    let usage = env
        .app
        .get(
            &format!("{}/usage?group_by=model", base(&env)),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(usage.status, StatusCode::OK, "{:?}", usage.body);
    let rows = usage.body["data"].as_array().unwrap();
    let haiku = rows
        .iter()
        .find(|r| r["key"] == "anthropic/claude-haiku-4-5")
        .unwrap();
    assert_eq!(haiku["requests"], 2);
    assert_eq!(haiku["errors"], 1);
    assert_eq!(haiku["cost"], "0.0001");
    let org = env
        .app
        .get(
            &format!("/orgs/{}/usage?group_by=project", env.owner.org_id),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(org.body["data"][0]["requests"], 2);
    assert_eq!(org.body["data"][0]["errors"], 1);
    assert_eq!(org.body["data"][0]["key"], env.project);
    for (group, prefix) in [("key", "key_"), ("member", "user:usr_")] {
        let r = env
            .app
            .get(
                &format!("{}/usage?group_by={group}", base(&env)),
                &env.owner.cookie,
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        let key = r.body["data"][0]["key"].as_str().unwrap();
        assert!(key.starts_with(prefix), "{group}: {key}");
    }

    let storage = env
        .app
        .get(
            &format!("/orgs/{}/logs/storage", env.owner.org_id),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(storage.status, StatusCode::OK, "{:?}", storage.body);
    assert_eq!(storage.body["entries"], 2);
    assert!(storage.body["logical_bytes"].as_u64().unwrap() > 0);
    assert_eq!(storage.body["projects"][0]["project_id"], env.project);
}

#[tokio::test]
async fn cursors_from_elsewhere_are_refused_as_invalid() {
    use base64::Engine;
    let env = env(&[]).await;
    let id = Uuid::now_v7();
    for text in [
        format!("{}.{id}", i128::MAX),
        format!("{}.{id}", i128::MIN),
        format!("99999999999999999999.{id}"),
        "1760000000000.not-a-uuid".to_owned(),
    ] {
        let cursor = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&text);
        let r = env
            .app
            .get(
                &format!("{}/logs?after={cursor}", base(&env)),
                &env.owner.cookie,
            )
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{text}: {:?}", r.body);
        assert_eq!(r.body["error"]["param"], "after");
        assert_eq!(
            r.body["error"]["message"],
            "`after` is not a cursor from a previous page."
        );
    }
}

#[tokio::test]
async fn content_follows_the_switches_and_the_rights() {
    let env = env(&[]).await;
    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("{}/logs/settings", base(&env)),
            Some(json!({ "content_logging": false })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.body["effective_content_logging"], false, "{:?}", r.body);
    call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("claude-haiku-4-5", "secret prompt")),
    )
    .await;
    flush(&env).await;
    let entry = &logs(&env, "").await["data"][0];
    assert_eq!(entry["has_content"], false);
    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("/orgs/{}/logs/settings", env.owner.org_id),
            Some(json!({ "content_logging": false })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("{}/logs/settings", base(&env)),
            Some(json!({ "content_logging": true })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    env.app
        .call(
            Method::PATCH,
            &format!("/orgs/{}/logs/settings", env.owner.org_id),
            Some(json!({ "content_logging": true })),
            Some(&env.owner.cookie),
        )
        .await;
    env.app
        .call(
            Method::PATCH,
            &format!("{}/logs/settings", base(&env)),
            Some(json!({ "content_logging": true })),
            Some(&env.owner.cookie),
        )
        .await;
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("claude-haiku-4-5", "visible prompt")),
    )
    .await;
    let id = r.header("kaeso-request-id").unwrap().to_owned();
    flush(&env).await;

    let svc = env
        .app
        .post(
            &format!("{}/service-accounts", base(&env)),
            json!({ "name": "reader", "preset": "viewer" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(svc.status, StatusCode::CREATED, "{:?}", svc.body);
    let key = env
        .app
        .post(
            &format!(
                "{}/service-accounts/{}/keys",
                base(&env),
                svc.body["id"].as_str().unwrap()
            ),
            json!({ "name": "reader", "access": "platform" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(key.status, StatusCode::CREATED, "{:?}", key.body);
    let secret = key.body["secret"].as_str().unwrap();
    let r = env
        .app
        .with_key(
            Method::GET,
            &format!("{}/logs/{id}", base(&env)),
            None,
            secret,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["has_content"], true);
    assert_eq!(r.body["content"], Value::Null);
    let r = env
        .app
        .with_key(
            Method::GET,
            &format!("{}/logs/export?include_content=true", base(&env)),
            None,
            secret,
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = env
        .app
        .get(&format!("{}/logs/{id}", base(&env)), &env.owner.cookie)
        .await;
    assert_eq!(
        r.body["content"]["request"]["messages"][0]["content"],
        "visible prompt"
    );
}

#[tokio::test]
async fn an_archived_projects_content_switch_stays_as_it_was() {
    let env = env(&[]).await;
    let org = env.owner.org_id.clone();
    let r = env
        .app
        .post(
            &format!("/orgs/{org}/projects"),
            json!({ "name": "Old experiments" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let project = format!("/orgs/{org}/projects/{}", r.body["id"].as_str().unwrap());
    let r = env
        .app
        .post(
            &format!("{project}/archive"),
            json!({}),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("{project}/logs/settings"),
            Some(json!({ "content_logging": false })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    assert_eq!(
        r.body["error"]["message"],
        "The project is archived and cannot be changed."
    );
    let r = env
        .app
        .get(&format!("{project}/logs/settings"), &env.owner.cookie)
        .await;
    assert_eq!(r.body["content_logging"], true, "{:?}", r.body);
}

#[tokio::test]
async fn streams_that_fail_after_their_headers_are_logged_as_failures() {
    let env = env(&[]).await;
    let mut ok = messages("claude-haiku-4-5", "Hello");
    ok["stream"] = json!(true);
    let r = call(&env, "/v1/messages", Some(&env.key), true, Some(ok)).await;
    assert_eq!(r.status, StatusCode::OK);
    let received = r.body.len() as u64;
    env.app.clock.advance(time::Duration::seconds(1));
    let mut cut = chat(
        "claude-haiku-4-5",
        "[mock:fixture=thinking-long-tool-loop] [mock:cut]",
    );
    cut["stream"] = json!(true);
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(cut),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(r.text().contains("\"error\""), "{}", r.text());
    let keepalives = r.text().matches(": keepalive\n").count();
    assert!(keepalives > 0, "{}", r.text());
    flush(&env).await;

    let data = logs(&env, "").await["data"].as_array().unwrap().clone();
    assert_eq!(data.len(), 2);
    let broken = &data[0];
    assert_eq!(broken["status"], 502);
    assert_eq!(broken["error_kind"], "stream_interrupted");
    let p = &broken["stream_progress"];
    assert!(p["events"].as_u64().unwrap() > 0, "{broken}");
    assert!(p["bytes"].as_u64().unwrap() > 0, "{broken}");
    assert!(p["first_byte_ms"].is_u64(), "{broken}");
    assert_eq!(p["keepalives"], keepalives, "{broken}");
    let one = env
        .app
        .get(
            &format!("{}/logs/{}", base(&env), broken["id"].as_str().unwrap()),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(
        one.body["content"]["reply"]["stop"],
        json!({ "other": "incomplete" }),
        "{:?}",
        one.body
    );
    let fine = &data[1];
    assert_eq!(fine["status"], 200);
    assert!(fine["error_kind"].is_null());
    assert_eq!(fine["stream_progress"]["bytes"], received);
    assert_eq!(
        logs(&env, "?failed=true&error_kind=stream_interrupted").await["data"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    kaeso_server::services::usage::flush(&env.app.state)
        .await
        .unwrap();
    let usage = env
        .app
        .get(
            &format!("{}/usage?group_by=model", base(&env)),
            &env.owner.cookie,
        )
        .await;
    let haiku = usage.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == "anthropic/claude-haiku-4-5")
        .unwrap()
        .clone();
    assert_eq!(haiku["errors"], 1, "{haiku}");
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("claude-haiku-4-5", "Hi")),
    )
    .await;
    let id = r.header("kaeso-request-id").unwrap().to_owned();
    flush(&env).await;
    let one = env
        .app
        .get(&format!("{}/logs/{id}", base(&env)), &env.owner.cookie)
        .await;
    assert!(one.body["stream_progress"].is_null(), "{:?}", one.body);
}

#[tokio::test]
async fn disconnects_charge_limits_with_the_logged_estimate() {
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let env = env(&[]).await;
    let r = env
        .app
        .post(
            &format!("{}/limits", base(&env)),
            json!({ "level": "project", "kind": "token_budget", "period": "day", "amount": 1_000_000 }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let limit = r.body["id"].as_str().unwrap().to_owned();
    let mut body = messages("gpt-4o", "Tell me a story [mock:slow]");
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
    let mut stream = resp.into_body();
    let mut seen = String::new();
    while !seen.contains("text_delta") {
        if let Ok(data) = stream.frame().await.unwrap().unwrap().into_data() {
            seen.push_str(&String::from_utf8_lossy(&data));
        }
    }
    drop(stream);
    let mut entry = Value::Null;
    for _ in 0..300 {
        flush(&env).await;
        if let Some(e) = logs(&env, "?status=499").await["data"].get(0) {
            entry = e.clone();
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(entry["error_kind"], "client_disconnected", "{entry}");
    assert!(entry["overhead_us"].is_u64(), "{entry}");
    assert!(
        entry["stream_progress"]["processing_us"].is_u64(),
        "{entry}"
    );
    let usage = &entry["usage"];
    assert_eq!(usage["estimated"], true, "{entry}");
    assert_eq!(usage["input_tokens"], 11, "{entry}");
    assert!(usage["output_tokens"].as_u64().unwrap() >= 1, "{entry}");
    assert_ne!(entry["cost"], "0", "{entry}");
    let total = [
        "input_tokens",
        "output_tokens",
        "cache_read_tokens",
        "cache_write_tokens",
    ]
    .iter()
    .map(|k| usage[*k].as_u64().unwrap())
    .sum::<u64>();
    let l = env
        .app
        .get(&format!("{}/limits/{limit}", base(&env)), &env.owner.cookie)
        .await;
    assert_eq!(l.body["used"], total.to_string(), "{:?}", l.body);
}

#[tokio::test]
async fn kaesos_times_under_a_millisecond_are_logged_in_microseconds() {
    let env = common::v1::env(Some(std::sync::Arc::default()), Some(&[])).await;
    env.app
        .state
        .clickhouse
        .as_ref()
        .unwrap()
        .migrate(&env.app.state.pg)
        .await
        .unwrap();
    let mut body = messages("claude-haiku-4-5", "Hello");
    body["stream"] = json!(true);
    let r = call(&env, "/v1/messages", Some(&env.key), true, Some(body)).await;
    assert_eq!(r.status, StatusCode::OK);
    let mut outcome = env
        .capture
        .recorded(r.header("kaeso-request-id").unwrap())
        .await;
    outcome.upload = Some(Duration::from_micros(40));
    outcome.overhead = Some(Duration::from_micros(180));
    outcome.stream_processing = Some(Duration::from_micros(7));
    kaeso_server::services::logs::record(&env.app.state, &outcome).await;
    flush(&env).await;

    let entry = &logs(&env, "").await["data"][0];
    assert_eq!(entry["request_upload_us"], 40, "{entry}");
    assert_eq!(entry["overhead_us"], 180, "{entry}");
    assert_eq!(entry["stream_progress"]["processing_us"], 7, "{entry}");
}

#[tokio::test]
async fn timings_logged_in_whole_milliseconds_read_as_microseconds() {
    let env = env(&[]).await;
    let org: kaeso_core::id::OrgId = env.owner.org_id.parse().unwrap();
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    let now = env.app.clock.now().replace_nanosecond(0).unwrap();
    let millis = |t: OffsetDateTime| i64::try_from(t.unix_timestamp_nanos() / 1_000_000).unwrap();
    let clickhouse = env.app.state.clickhouse.as_ref().unwrap();
    for (at, overhead, upload, processing) in [
        (now - time::Duration::minutes(2), "3", "0", "2"),
        (now - time::Duration::minutes(1), "0", "NULL", "0"),
    ] {
        clickhouse
            .client()
            .query(&format!(
                "INSERT INTO request_log (request_id, org_id, project_id, principal_kind, started_at, \
                 finished_at, expires_at, stream, overhead_ms, request_upload_ms, stream_processing_ms) \
                 VALUES (?, ?, ?, 'user', fromUnixTimestamp64Milli(?), fromUnixTimestamp64Milli(?), \
                 now() + INTERVAL 90 DAY, true, {overhead}, {upload}, {processing})"
            ))
            .bind(Uuid::now_v7())
            .bind(org.uuid())
            .bind(project.uuid())
            .bind(millis(at))
            .bind(millis(at))
            .execute()
            .await
            .unwrap();
    }

    let data = logs(&env, "").await["data"].clone();
    let (under_a_millisecond, measured) = (&data[0], &data[1]);
    assert_eq!(measured["overhead_us"], 3000, "{measured}");
    assert_eq!(
        measured["stream_progress"]["processing_us"], 2000,
        "{measured}"
    );
    assert!(
        measured["request_upload_us"].is_null(),
        "a time under a millisecond was logged as 0 and is unknown in microseconds: {measured}"
    );
    assert!(
        under_a_millisecond["overhead_us"].is_null(),
        "{under_a_millisecond}"
    );
    assert!(
        under_a_millisecond["request_upload_us"].is_null(),
        "{under_a_millisecond}"
    );
    assert!(
        under_a_millisecond["stream_progress"]["processing_us"].is_null(),
        "{under_a_millisecond}"
    );
}

pub(crate) fn row(org: Uuid, project: Uuid, at: OffsetDateTime, i: u64) -> (LogRow, ContentRow) {
    let id = Uuid::now_v7();
    (
        LogRow {
            request_id: id,
            org_id: org,
            project_id: project,
            key_id: Uuid::nil(),
            principal_kind: "user".into(),
            principal_id: Uuid::nil(),
            started_at: at,
            finished_at: at,
            duration_ms: 5,
            ttfb_ms: Some(2),
            endpoint: "messages".into(),
            ingress_dialect: "anthropic_messages".into(),
            egress_dialect: "anthropic_messages".into(),
            provider: "anthropic".into(),
            requested_model: "m".into(),
            resolved_model: "m".into(),
            stream: false,
            status: 200,
            error_kind: String::new(),
            error_message: String::new(),
            input_tokens: i,
            output_tokens: 1,
            cache_read_tokens: 0,
            cache_write_tokens: 0,
            reasoning_tokens: 0,
            cost: 0,
            user_agent: "ua, with comma".into(),
            client_ip: String::new(),
            upstream_request_id: String::new(),
            has_content: true,
            logical_bytes: 10,
            expires_at: at + time::Duration::days(90),
            stream_events: 0,
            stream_bytes: 0,
            stream_first_byte_ms: None,
            stream_keepalives: 0,
            usage_estimated: false,
            source: "api".into(),
            overhead_us: Some(180),
            stream_processing_us: None,
            cache_breakpoints: Some(2),
            request_upload_us: Some(40),
            response_cache: "hit".into(),
            alias: String::new(),
            fallbacks: String::new(),
            media_unit: String::new(),
            media_input: 0,
            media_output: 0,
            media_detail: String::new(),
            cost_known: true,
            cost_basis: String::new(),
            line: String::new(),
            tags: Vec::new(),
            guardrails: String::new(),
            guardrail_actions: Vec::new(),
            credential_id: Uuid::nil(),
            source_id: Uuid::nil(),
            reasoning_effort: String::new(),
            route_choices: String::new(),
            prompt_id: Uuid::nil(),
            prompt_name: String::new(),
            prompt_version: 0,
            eval_run_id: Uuid::nil(),
            client_session_id: String::new(),
            client_prompt_id: String::new(),
            client_agent_id: String::new(),
            client_parent_agent_id: String::new(),
            client_agent_type: String::new(),
            client_request_class: String::new(),
            route_labels: Vec::new(),
            route_classified: String::new(),
            routed_for: Uuid::nil(),
            repository: String::new(),
            branch: String::new(),
            agent_rules: Vec::new(),
            agent_tripped: String::new(),
            price_source: String::new(),
            price_id: Uuid::nil(),
            prices: String::new(),
            groups: vec![],
            search_cap: 0,
            chosen_model: String::new(),
        },
        ContentRow {
            request_id: id,
            org_id: org,
            project_id: project,
            started_at: at,
            request_body: format!("{{\"n\":{i}}}"),
            reply: "{}".into(),
            expires_at: at + time::Duration::days(30),
            request_parts: 0,
            prompt_variables: String::new(),
        },
    )
}

async fn seed(env: &Env, n: u64, at: OffsetDateTime) {
    let org: kaeso_core::id::OrgId = env.owner.org_id.parse().unwrap();
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    let (logs, contents): (Vec<_>, Vec<_>) = (0..n)
        .map(|i| {
            row(
                org.uuid(),
                project.uuid(),
                at + time::Duration::milliseconds(i as i64),
                i,
            )
        })
        .unzip();
    ch::insert_logs(env.app.state.clickhouse.as_ref().unwrap(), &logs)
        .await
        .unwrap();
    ch::insert_contents(env.app.state.clickhouse.as_ref().unwrap(), &contents)
        .await
        .unwrap();
}

#[tokio::test]
async fn an_export_longer_than_a_page_streams_every_row_once_newest_first_in_chunks() {
    let env = env(&[]).await;
    let now = env.app.clock.now().replace_nanosecond(0).unwrap();
    seed(&env, 10_500, now - time::Duration::hours(1)).await;
    let req = axum::http::Request::builder()
        .uri(format!("/platform/v1{}/logs/export", base(&env)))
        .header(
            "cookie",
            format!("__Host-kaeso_session={}", env.owner.cookie),
        )
        .body(axum::body::Body::empty())
        .unwrap();
    let resp = tower::ServiceExt::oneshot(env.app.router.clone(), req)
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let mut body = resp.into_body();
    let mut lines: Vec<Value> = Vec::new();
    while let Some(frame) = http_body_util::BodyExt::frame(&mut body).await {
        let Ok(data) = frame.unwrap().into_data() else {
            continue;
        };
        let chunk: Vec<Value> = std::str::from_utf8(&data)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert!(chunk.len() <= 1000, "a chunk of {} rows", chunk.len());
        lines.extend(chunk);
    }
    assert_eq!(lines.len(), 10_500);
    let ids: std::collections::HashSet<_> = lines
        .iter()
        .map(|l| l["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(ids.len(), 10_500);
    let started: Vec<OffsetDateTime> = lines
        .iter()
        .map(|l| {
            OffsetDateTime::parse(
                l["started_at"].as_str().unwrap(),
                &time::format_description::well_known::Rfc3339,
            )
            .unwrap()
        })
        .collect();
    assert!(started.windows(2).all(|w| w[0] >= w[1]), "newest first");
}

#[tokio::test]
async fn exports_stream_large_ranges_in_both_formats() {
    let env = env(&[]).await;
    let now = env.app.clock.now().replace_nanosecond(0).unwrap();
    seed(&env, 2500, now - time::Duration::hours(1)).await;
    let req = axum::http::Request::builder()
        .uri(format!(
            "/platform/v1{}/logs/export?include_content=true",
            base(&env)
        ))
        .header(
            "cookie",
            format!("__Host-kaeso_session={}", env.owner.cookie),
        )
        .body(axum::body::Body::empty())
        .unwrap();
    let resp = tower::ServiceExt::oneshot(env.app.router.clone(), req)
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(resp.headers()["content-type"], "application/x-ndjson");
    let mut body = resp.into_body();
    let mut lines: Vec<Value> = Vec::new();
    while let Some(frame) = http_body_util::BodyExt::frame(&mut body).await {
        let Ok(data) = frame.unwrap().into_data() else {
            continue;
        };
        let chunk: Vec<Value> = std::str::from_utf8(&data)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert!(chunk.len() <= 1000, "a chunk of {} rows", chunk.len());
        lines.extend(chunk);
    }
    assert_eq!(lines.len(), 2500);
    assert!(lines[0]["content"]["request"]["n"].is_u64());
    let ids: std::collections::HashSet<_> = lines
        .iter()
        .map(|l| l["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(ids.len(), 2500);

    let req = axum::http::Request::builder()
        .uri(format!(
            "/platform/v1{}/logs/export?format=csv&from={}",
            base(&env),
            (now - time::Duration::minutes(61))
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap()
        ))
        .header(
            "cookie",
            format!("__Host-kaeso_session={}", env.owner.cookie),
        )
        .body(axum::body::Body::empty())
        .unwrap();
    let resp = tower::ServiceExt::oneshot(env.app.router.clone(), req)
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = http_body_util::BodyExt::collect(resp.into_body())
        .await
        .unwrap()
        .to_bytes();
    let text = std::str::from_utf8(&body).unwrap();
    assert!(text.starts_with("id,started_at,"));
    assert!(
        text.lines().next().unwrap().ends_with(
            ",source,overhead_us,stream_processing_us,cache_breakpoints,request_upload_us,response_cache,alias,fallbacks,media_unit,media_input,media_output,media_detail,cost_known,cost_basis,tags,client,client_version,guardrails,reasoning_effort,feedback,prompt,prompt_version,eval_run,route_labels,routed_for,client_session,client_prompt,client_agent,client_parent_agent,client_agent_type,client_request_class,repository,branch,price_source,price_id,groups,chosen_model"
        ),
        "{text}"
    );
    assert_eq!(text.lines().count(), 2501);
    assert!(
        text.lines().skip(1).all(|l| l.ends_with(
            ",\"api\",180,,2,40,\"hit\",\"\",\"\",\"\",,,\"\",true,\"reported\",\"\",\"other\",\"\",\"\",\"\",\"\",\"\",,\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\""
        )),
        "the overhead, the breakpoints, the upload and the response cache are exported, and a stream's processing time is empty for other requests"
    );
    assert!(text.contains("\"ua, with comma\""), "CSV fields are quoted");

    for (dialect, lines) in [("anthropic_messages", 2501), ("openai_chat", 1)] {
        let req = axum::http::Request::builder()
            .uri(format!(
                "/platform/v1{}/logs/export?format=csv&from={}&egress_dialect={dialect}",
                base(&env),
                (now - time::Duration::minutes(61))
                    .format(&time::format_description::well_known::Rfc3339)
                    .unwrap()
            ))
            .header(
                "cookie",
                format!("__Host-kaeso_session={}", env.owner.cookie),
            )
            .body(axum::body::Body::empty())
            .unwrap();
        let resp = tower::ServiceExt::oneshot(env.app.router.clone(), req)
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = http_body_util::BodyExt::collect(resp.into_body())
            .await
            .unwrap()
            .to_bytes();
        assert_eq!(
            std::str::from_utf8(&body).unwrap().lines().count(),
            lines,
            "{dialect}"
        );
    }
}

#[tokio::test]
async fn a_formula_after_a_separator_is_never_a_cell_of_its_own_in_the_csv_export() {
    let env = env(&[]).await;
    let ua = "probe;=HYPERLINK(CHAR(104)&CHAR(116)&CHAR(116)&CHAR(112))";
    let req = axum::http::Request::builder()
        .uri("/v1/chat/completions")
        .method("POST")
        .header("authorization", format!("Bearer {}", env.key))
        .header("content-type", "application/json")
        .header("user-agent", ua)
        .body(axum::body::Body::from(
            serde_json::to_vec(&chat("gpt-4o", "Hi")).unwrap(),
        ))
        .unwrap();
    let resp = tower::ServiceExt::oneshot(env.app.router.clone(), req)
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let unknown = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat("m|=1+1", "Hi")),
    )
    .await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    flush(&env).await;
    let req = axum::http::Request::builder()
        .uri(format!("/platform/v1{}/logs/export?format=csv", base(&env)))
        .header(
            "cookie",
            format!("__Host-kaeso_session={}", env.owner.cookie),
        )
        .body(axum::body::Body::empty())
        .unwrap();
    let resp = tower::ServiceExt::oneshot(env.app.router.clone(), req)
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = http_body_util::BodyExt::collect(resp.into_body())
        .await
        .unwrap()
        .to_bytes();
    let csv = std::str::from_utf8(&body).unwrap();
    let guarded = ua.replace(";=", ";'=");
    assert!(csv.contains(&format!(",\"'{guarded}\",")), "{csv}");
    assert!(csv.contains(",\"'m|'=1+1\","), "{csv}");
    assert!(csv.contains(",\"gpt-4o\","), "{csv}");
    for line in csv.lines().skip(1) {
        for cell in line.split([',', ';', '|', '\t']) {
            assert!(!cell.starts_with(['=', '+', '-', '@']), "{cell} in {line}");
        }
    }
}

#[tokio::test]
async fn retention_shrinks_and_deletions_remove_rows() {
    let env = env(&[]).await;
    let now = env.app.clock.now().replace_nanosecond(0).unwrap();
    seed(&env, 3, now - time::Duration::days(50)).await;
    seed(&env, 2, now - time::Duration::days(10)).await;
    seed(&env, 1, now - time::Duration::hours(1)).await;
    let count = |q: &'static str| {
        let env = &env;
        async move { logs(env, q).await["data"].as_array().unwrap().len() }
    };
    assert_eq!(count("?limit=100").await, 6);
    call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("claude-haiku-4-5", "x")),
    )
    .await;
    flush(&env).await;
    let org: kaeso_core::id::OrgId = env.owner.org_id.parse().unwrap();
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    let rows = ch::search(
        env.app.state.clickhouse.as_ref().unwrap(),
        org.uuid(),
        project.uuid(),
        &ch::Filter::default(),
        None,
        1,
    )
    .await
    .unwrap();
    let days = (rows[0].expires_at - rows[0].started_at).whole_days();
    assert!((89..=90).contains(&days), "{days}");

    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("/orgs/{}/logs/settings", env.owner.org_id),
            Some(json!({ "metadata_retention_days": 30, "content_retention_days": 7 })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let bad = env
        .app
        .call(
            Method::PATCH,
            &format!("/orgs/{}/logs/settings", env.owner.org_id),
            Some(json!({ "content_retention_days": 40 })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    kaeso_server::services::logs::run_jobs(&env.app.state)
        .await
        .unwrap();
    let mut left = 0;
    for _ in 0..100 {
        left = count("?limit=100").await;
        if left == 4 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(left, 4);

    let from = (now - time::Duration::days(11))
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    let to = (now - time::Duration::days(9))
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    let r = env
        .app
        .post(
            &format!("/orgs/{}/logs/deletions", env.owner.org_id),
            json!({ "from": from, "to": to }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{:?}", r.body);
    let deletions = format!("/orgs/{}/logs/deletions", env.owner.org_id);
    let all_done = |jobs: &Value| {
        jobs["data"]
            .as_array()
            .is_some_and(|a| a.iter().all(|j| j["state"] == "done"))
    };
    let mut jobs = Value::Null;
    for _ in 0..100 {
        left = count("?limit=100").await;
        jobs = env.app.get(&deletions, &env.owner.cookie).await.body;
        if left == 2 && all_done(&jobs) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(left, 2);
    assert!(all_done(&jobs), "{jobs:?}");
    let audit = env
        .app
        .get(
            &format!("/orgs/{}/audit-log?action=logs.", env.owner.org_id),
            &env.owner.cookie,
        )
        .await;
    let actions: Vec<&str> = audit.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["action"].as_str().unwrap())
        .collect();
    assert!(
        actions.contains(&"logs.delete") && actions.contains(&"logs.settings_update"),
        "{actions:?}"
    );
}

#[tokio::test]
async fn entries_a_shortened_retention_keeps_expire_by_it() {
    let env = env(&[]).await;
    let now = env.app.clock.now().replace_nanosecond(0).unwrap();
    seed(&env, 2, now - time::Duration::days(1)).await;
    let org: kaeso_core::id::OrgId = env.owner.org_id.parse().unwrap();
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    let ch = env.app.state.clickhouse.as_ref().unwrap();
    let kept_days = || async {
        ch::search(
            ch,
            org.uuid(),
            project.uuid(),
            &ch::Filter::default(),
            None,
            10,
        )
        .await
        .unwrap()
        .iter()
        .map(|r| (r.expires_at - r.started_at).whole_days())
        .collect::<Vec<_>>()
    };
    assert!(kept_days().await.iter().all(|d| (89..=90).contains(d)));
    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("/orgs/{}/logs/settings", env.owner.org_id),
            Some(json!({ "metadata_retention_days": 30, "content_retention_days": 7 })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    kaeso_server::services::logs::run_jobs(&env.app.state)
        .await
        .unwrap();
    let mut days = Vec::new();
    for _ in 0..100 {
        days = kept_days().await;
        if days.len() == 2 && days.iter().all(|d| (29..=30).contains(d)) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(days.len(), 2, "{days:?}");
    assert!(days.iter().all(|d| (29..=30).contains(d)), "{days:?}");
}

#[tokio::test]
async fn lowering_the_install_maximum_lowers_organizations_above_it() {
    let env = env(&[]).await;
    let now = env.app.clock.now().replace_nanosecond(0).unwrap();
    seed(&env, 3, now - time::Duration::days(50)).await;
    seed(&env, 1, now - time::Duration::days(10)).await;
    let settings = format!("/orgs/{}/logs/settings", env.owner.org_id);
    let before = env.app.get(&settings, &env.owner.cookie).await.body;
    assert_eq!(before["metadata_retention_days"], 90);
    let r = env
        .app
        .call(
            Method::PATCH,
            "/instance/settings",
            Some(json!({ "metadata_retention_days": 30, "content_retention_days": 7, "max_metadata_retention_days": 30, "max_content_retention_days": 14 })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let after = env.app.get(&settings, &env.owner.cookie).await.body;
    assert_eq!(
        (
            &after["metadata_retention_days"],
            &after["max_metadata_retention_days"]
        ),
        (&json!(30), &json!(30))
    );
    assert!(
        after["content_retention_days"].as_i64().unwrap() <= 14,
        "{after}"
    );

    let r = env
        .app
        .call(
            Method::PATCH,
            &settings,
            Some(json!({ "content_logging": false })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);

    // An organization left above the maximum by an earlier version still saves other settings.
    let org: kaeso_core::id::OrgId = env.owner.org_id.parse().unwrap();
    sqlx::query("UPDATE organizations SET metadata_retention_days = 90 WHERE id = $1")
        .bind(org.uuid())
        .execute(&env.app.state.pg)
        .await
        .unwrap();
    let r = env
        .app
        .call(
            Method::PATCH,
            &settings,
            Some(json!({ "keep_media": true })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let r = env
        .app
        .call(
            Method::PATCH,
            &settings,
            Some(json!({ "metadata_retention_days": 60 })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "metadata_retention_days");

    kaeso_server::services::logs::run_jobs(&env.app.state)
        .await
        .unwrap();
    let mut left = 0;
    for _ in 0..100 {
        left = logs(&env, "?limit=100").await["data"]
            .as_array()
            .unwrap()
            .len();
        if left == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(left, 1, "entries older than the new maximum are gone");
}

#[tokio::test]
async fn shortening_both_retentions_at_once_drops_content_past_the_new_content_retention() {
    let env = env(&[]).await;
    let now = env.app.clock.now().replace_nanosecond(0).unwrap();
    seed(&env, 1, now - time::Duration::days(10)).await;
    seed(&env, 1, now - time::Duration::hours(1)).await;
    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("/orgs/{}/logs/settings", env.owner.org_id),
            Some(json!({ "metadata_retention_days": 30, "content_retention_days": 7 })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    kaeso_server::services::logs::run_jobs(&env.app.state)
        .await
        .unwrap();
    let listed = logs(&env, "?limit=100").await;
    let rows = listed["data"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "metadata is kept for 30 days");
    let content = |id: String| {
        let env = &env;
        async move {
            env.app
                .get(&format!("{}/logs/{id}", base(env)), &env.owner.cookie)
                .await
                .body["content"]
                .clone()
        }
    };
    let id = |i: usize| rows[i]["id"].as_str().unwrap().to_owned();
    let (recent, old) = (id(0), id(1));
    let mut left = Value::Null;
    for _ in 0..100 {
        left = content(old.clone()).await;
        if left.is_null() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(left, Value::Null, "content older than 7 days is removed");
    assert!(!content(recent).await.is_null(), "newer content stays");
}

#[tokio::test]
async fn no_query_reaches_another_orgs_logs() {
    let env = env(&[]).await;
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("claude-haiku-4-5", "x")),
    )
    .await;
    let id = r.header("kaeso-request-id").unwrap().to_owned();
    flush(&env).await;
    let other = env
        .app
        .post(
            "/me/orgs",
            json!({ "name": "Other" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(other.status, StatusCode::CREATED, "{:?}", other.body);
    let other_org = other.body["id"].as_str().unwrap();
    let other_project =
        &common::create_project(&env.app, other_org, &env.owner.cookie, "Other").await;
    let list = env
        .app
        .get(
            &format!("/orgs/{other_org}/projects/{other_project}/logs"),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(list.body["data"].as_array().unwrap().len(), 0);
    let one = env
        .app
        .get(
            &format!("/orgs/{other_org}/projects/{other_project}/logs/{id}"),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(one.status, StatusCode::NOT_FOUND);
    let storage = env
        .app
        .get(
            &format!("/orgs/{other_org}/logs/storage"),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(storage.body["entries"], 0);
    let usage = env
        .app
        .get(&format!("/orgs/{other_org}/usage"), &env.owner.cookie)
        .await;
    assert_eq!(usage.body["data"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn requests_never_wait_for_clickhouse_and_drops_are_counted() {
    let env = env(&[
        ("KAESO_CLICKHOUSE_URL", "http://127.0.0.1:1"),
        ("KAESO_LOGS_BUFFER_SIZE", "3KiB"),
    ])
    .await;
    for _ in 0..10 {
        let r = call(
            &env,
            "/v1/messages",
            Some(&env.key),
            true,
            Some(messages("claude-haiku-4-5", "Hello")),
        )
        .await;
        assert_eq!(
            r.status,
            StatusCode::OK,
            "requests do not depend on ClickHouse"
        );
    }
    let state = &env.app.state;
    state.in_flight.settled().await;
    assert!(!state.logs.is_empty());
    assert!(
        state.logs.dropped() > 0,
        "the oldest rows were dropped beyond the buffer size"
    );
    let before = state.logs.len();
    assert!(
        kaeso_server::services::logs::flush_once(state)
            .await
            .is_err()
    );
    assert_eq!(state.logs.len(), before, "failed writes keep the rows");
    let r = env
        .app
        .get(&format!("{}/logs", base(&env)), &env.owner.cookie)
        .await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn a_shutdown_flush_keeps_trying_and_keeps_what_it_could_not_write() {
    let env = env(&[("KAESO_CLICKHOUSE_URL", "http://127.0.0.1:1")]).await;
    for _ in 0..3 {
        let r = call(
            &env,
            "/v1/messages",
            Some(&env.key),
            true,
            Some(messages("claude-haiku-4-5", "Hello")),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK);
    }
    let state = &env.app.state;
    common::eventually("the requests are buffered", || async {
        state.logs.len() == 3
    })
    .await;
    let started = std::time::Instant::now();
    let written = kaeso_server::services::logs::flush_all(state, Duration::from_millis(2500)).await;
    assert_eq!(written, 0);
    assert_eq!(state.logs.len(), 3, "unwritten rows stay in the buffer");
    let waited = started.elapsed();
    assert!(waited >= Duration::from_secs(2), "it retried: {waited:?}");
    assert!(waited < Duration::from_secs(10), "{waited:?}");
}

#[tokio::test]
async fn a_full_log_buffer_says_in_the_log_that_it_drops_rows() {
    let logs = crate::jobs::Captured::default();
    let _logging = tracing::subscriber::set_default(
        tracing_subscriber::fmt()
            .json()
            .with_writer(logs.clone())
            .finish(),
    );
    let env = env(&[
        ("KAESO_CLICKHOUSE_URL", "http://127.0.0.1:1"),
        ("KAESO_LOGS_BUFFER_SIZE", "3KiB"),
        ("KAESO_LOGS_FLUSH_INTERVAL", "10ms"),
    ])
    .await;
    let state = &env.app.state;
    let stop = tokio_util::sync::CancellationToken::new();
    let _stop = stop.clone().drop_guard();
    kaeso_server::services::logs::spawn_writer(state.clone(), stop.clone(), stop.clone());
    while state.logs.dropped() == 0 {
        call(
            &env,
            "/v1/messages",
            Some(&env.key),
            true,
            Some(messages("claude-haiku-4-5", "Hello")),
        )
        .await;
        state.in_flight.settled().await;
    }
    tokio::time::timeout(Duration::from_secs(10), async {
        while !logs.text().contains("the request log buffer is full") {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the drop is in the log");
}

#[tokio::test]
async fn long_metadata_counts_toward_the_log_buffer() {
    let env = env(&[
        ("KAESO_CLICKHOUSE_URL", "http://127.0.0.1:1"),
        ("KAESO_LOGS_BUFFER_SIZE", "64KiB"),
    ])
    .await;
    let r = env
        .app
        .call(
            Method::PATCH,
            &format!("/orgs/{}/logs/settings", env.owner.org_id),
            Some(json!({ "content_logging": false })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let long = "m".repeat(100_000);
    for _ in 0..3 {
        let r = call(
            &env,
            "/v1/messages",
            Some(&env.key),
            true,
            Some(messages(&long, "Hello")),
        )
        .await;
        assert_eq!(r.status, StatusCode::NOT_FOUND);
    }
    let state = &env.app.state;
    state.in_flight.settled().await;
    assert_eq!(
        state.logs.len(),
        0,
        "rows larger than the buffer are not kept"
    );
    assert_eq!(state.logs.dropped(), 3);
}

#[tokio::test]
async fn content_exports_fetch_large_bodies_a_few_at_a_time() {
    let env = env(&[]).await;
    let org: kaeso_core::id::OrgId = env.owner.org_id.parse().unwrap();
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    let at = env.app.clock.now() - time::Duration::hours(1);
    let (logs, contents): (Vec<_>, Vec<_>) = (0..3u64)
        .map(|i| {
            let (mut log, content) = row(
                org.uuid(),
                project.uuid(),
                at + time::Duration::milliseconds(i as i64),
                i,
            );
            log.logical_bytes = 40 << 20;
            (log, content)
        })
        .unzip();
    ch::insert_logs(env.app.state.clickhouse.as_ref().unwrap(), &logs)
        .await
        .unwrap();
    ch::insert_contents(env.app.state.clickhouse.as_ref().unwrap(), &contents)
        .await
        .unwrap();
    let req = axum::http::Request::builder()
        .uri(format!(
            "/platform/v1{}/logs/export?include_content=true",
            base(&env)
        ))
        .header(
            "cookie",
            format!("__Host-kaeso_session={}", env.owner.cookie),
        )
        .body(axum::body::Body::empty())
        .unwrap();
    let resp = tower::ServiceExt::oneshot(env.app.router.clone(), req)
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let mut body = resp.into_body();
    let mut chunks = Vec::new();
    while let Some(frame) = http_body_util::BodyExt::frame(&mut body).await {
        if let Ok(data) = frame.unwrap().into_data()
            && !data.is_empty()
        {
            chunks.push(data);
        }
    }
    assert_eq!(chunks.len(), 3, "one body of 40 MiB per batch");
    for chunk in &chunks {
        let line: Value = serde_json::from_slice(chunk.trim_ascii_end()).unwrap();
        assert!(line["content"]["request"]["n"].is_u64(), "{line}");
    }
}

#[tokio::test]
async fn an_org_queues_only_a_few_log_deletions_at_once() {
    let env = env(&[("KAESO_CLICKHOUSE_URL", "http://127.0.0.1:1")]).await;
    let path = format!("/orgs/{}/logs/deletions", env.owner.org_id);
    let ask = || {
        env.app.post(
            &path,
            json!({ "from": "2026-01-01T00:00:00Z", "to": "2026-02-01T00:00:00Z" }),
            Some(&env.owner.cookie),
        )
    };
    for _ in 0..10 {
        let r = ask().await;
        assert_eq!(r.status, StatusCode::ACCEPTED, "{:?}", r.body);
    }
    let r = ask().await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    assert_eq!(
        r.body["error"]["message"],
        "10 log deletions are still waiting; try again once they have run."
    );
}

#[tokio::test]
async fn a_request_keeps_the_content_decision_it_started_with() {
    let env = env(&[]).await;
    let switch = |on: bool| {
        let path = format!("{}/logs/settings", base(&env));
        let cookie = env.owner.cookie.clone();
        let app = &env.app;
        async move {
            let r = app
                .call(
                    Method::PATCH,
                    &path,
                    Some(json!({ "content_logging": on })),
                    Some(&cookie),
                )
                .await;
            assert_eq!(r.body["effective_content_logging"], on, "{:?}", r.body);
        }
    };
    switch(false).await;
    let mut gate = env.mock.gate();
    let held = messages("claude-haiku-4-5", &format!("held {}", gate.marker()));
    let sent = call(&env, "/v1/messages", Some(&env.key), true, Some(held));
    let reply = async {
        gate.wait_for(1).await;
        switch(true).await;
        gate.open();
    };
    let (r, ()) = tokio::join!(sent, reply);
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    flush(&env).await;
    let entry = &logs(&env, "").await["data"][0];
    assert_eq!(entry["has_content"], false, "{entry}");
}

#[tokio::test]
async fn a_clickhouse_that_stops_answering_does_not_hold_the_log_writer() {
    let silent = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", silent.local_addr().unwrap());
    let held = tokio::spawn(async move {
        let mut open = Vec::new();
        while let Ok((socket, _)) = silent.accept().await {
            open.push(socket);
        }
    });
    let env = env(&[("KAESO_CLICKHOUSE_URL", &url)]).await;
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("claude-haiku-4-5", "Hello")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    env.app.state.in_flight.settled().await;
    let rows = env.app.state.logs.len();
    assert!(rows > 0);
    let started = std::time::Instant::now();
    let written =
        kaeso_server::services::logs::flush_within(&env.app.state, Duration::from_millis(300))
            .await;
    assert_eq!(written.unwrap(), 0);
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(
        env.app.state.logs.len(),
        rows,
        "the rows wait for the next write"
    );
    held.abort();
}

#[tokio::test]
async fn the_last_flush_at_shutdown_waits_for_the_write_under_way() {
    let silent = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", silent.local_addr().unwrap());
    let held = tokio::spawn(async move {
        let mut open = Vec::new();
        while let Ok((socket, _)) = silent.accept().await {
            open.push(socket);
        }
    });
    let env = env(&[("KAESO_CLICKHOUSE_URL", &url)]).await;
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("claude-haiku-4-5", "Hello")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let state = &env.app.state;
    state.in_flight.settled().await;
    let rows = state.logs.len();
    assert!(rows > 0);
    // The background writer takes the rows and writes them to a ClickHouse that answers too late.
    let writer = {
        let state = state.clone();
        tokio::spawn(async move {
            kaeso_server::services::logs::flush_within(&state, Duration::from_millis(1500)).await
        })
    };
    common::eventually("the writer took the rows", || async {
        state.logs.is_empty()
    })
    .await;
    assert_eq!(state.logs.held(), rows, "rows being written are still held");
    let started = std::time::Instant::now();
    kaeso_server::services::logs::flush_all(state, Duration::from_millis(2500)).await;
    let waited = started.elapsed();
    assert!(
        waited >= Duration::from_secs(1),
        "the last flush waited for the writer: {waited:?}"
    );
    assert_eq!(
        state.logs.len(),
        rows,
        "what the writer could not write is back in the buffer, not lost"
    );
    assert_eq!(writer.await.unwrap().unwrap(), 0);
    held.abort();
}

// Passes everything through to ClickHouse but the first insert into the request log, which it
// holds without an answer.
pub(crate) async fn hold_the_first_log_insert(listener: tokio::net::TcpListener, upstream: String) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let held = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    while let Ok((client, _)) = listener.accept().await {
        let (upstream, held) = (upstream.clone(), held.clone());
        tokio::spawn(async move {
            let server = tokio::net::TcpStream::connect(&upstream).await.unwrap();
            let (mut from_client, mut to_client) = client.into_split();
            let (mut from_server, mut to_server) = server.into_split();
            let back =
                tokio::spawn(
                    async move { tokio::io::copy(&mut from_server, &mut to_client).await },
                );
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                let n = match from_client.read(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => n,
                };
                let chunk = buf.get(..n).unwrap_or_default();
                let has = |m: &[u8]| chunk.windows(m.len()).any(|w| w == m);
                if has(b"INSERT")
                    && has(b"%60request_log%60")
                    && !held.swap(true, std::sync::atomic::Ordering::SeqCst)
                {
                    std::future::pending::<()>().await;
                }
                if to_server.write_all(chunk).await.is_err() {
                    break;
                }
            }
            back.abort();
        });
    }
}

// Passes everything through to ClickHouse, but breaks the connection of the first insert into the
// request log when its answer comes: ClickHouse stored the rows, and the gateway never hears so.
async fn lose_the_answer_to_the_first_log_insert(
    listener: tokio::net::TcpListener,
    upstream: String,
) {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let lost = Arc::new(AtomicBool::new(false));
    while let Ok((client, _)) = listener.accept().await {
        let (upstream, lost) = (upstream.clone(), lost.clone());
        tokio::spawn(async move {
            let server = tokio::net::TcpStream::connect(&upstream).await.unwrap();
            let (mut from_client, mut to_client) = client.into_split();
            let (mut from_server, mut to_server) = server.into_split();
            let losing = Arc::new(AtomicBool::new(false));
            let back = {
                let losing = losing.clone();
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 64 * 1024];
                    loop {
                        let n = match from_server.read(&mut buf).await {
                            Ok(0) | Err(_) => break,
                            Ok(n) => n,
                        };
                        if losing.load(Ordering::SeqCst) {
                            break;
                        }
                        let chunk = buf.get(..n).unwrap_or_default();
                        if to_client.write_all(chunk).await.is_err() {
                            break;
                        }
                    }
                })
            };
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                let n = match from_client.read(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => n,
                };
                let chunk = buf.get(..n).unwrap_or_default();
                let has = |m: &[u8]| chunk.windows(m.len()).any(|w| w == m);
                if has(b"INSERT") && has(b"%60request_log%60") && !lost.swap(true, Ordering::SeqCst)
                {
                    losing.store(true, Ordering::SeqCst);
                }
                if to_server.write_all(chunk).await.is_err() {
                    break;
                }
            }
            back.abort();
        });
    }
}

#[tokio::test]
async fn a_write_clickhouse_stored_but_never_answered_is_not_logged_twice() {
    let proxy = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut url = url::Url::parse(&kaeso_testkit::services::clickhouse_url()).unwrap();
    let upstream = format!(
        "{}:{}",
        url.host_str().unwrap(),
        url.port_or_known_default().unwrap()
    );
    url.set_host(Some("127.0.0.1")).unwrap();
    url.set_port(Some(proxy.local_addr().unwrap().port()))
        .unwrap();
    let losing = tokio::spawn(lose_the_answer_to_the_first_log_insert(proxy, upstream));
    let env = env(&[("KAESO_CLICKHOUSE_URL", url.as_str())]).await;
    let state = &env.app.state;
    state
        .clickhouse
        .as_ref()
        .unwrap()
        .migrate(&state.pg)
        .await
        .unwrap();
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("claude-haiku-4-5", "Hello")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    state.in_flight.settled().await;
    assert!(
        kaeso_server::services::logs::flush_once(state)
            .await
            .is_err(),
        "the write's answer was lost"
    );
    assert_eq!(state.logs.len(), 1, "the row waits to be written again");
    flush(&env).await;
    let logged = logs(&env, "").await;
    assert_eq!(
        logged["data"].as_array().unwrap().len(),
        1,
        "the request is logged once: {logged}"
    );
    let counted = env
        .services
        .clickhouse
        .client()
        .query("SELECT count() FROM request_log")
        .fetch_one::<u64>()
        .await
        .unwrap();
    assert_eq!(counted, 1, "the timeline and error counts read one row");
    losing.abort();
}

#[tokio::test]
async fn a_stuck_write_does_not_keep_the_last_flush_from_writing_what_is_queued() {
    let proxy = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut url = url::Url::parse(&kaeso_testkit::services::clickhouse_url()).unwrap();
    let upstream = format!(
        "{}:{}",
        url.host_str().unwrap(),
        url.port_or_known_default().unwrap()
    );
    url.set_host(Some("127.0.0.1")).unwrap();
    url.set_port(Some(proxy.local_addr().unwrap().port()))
        .unwrap();
    let held = tokio::spawn(hold_the_first_log_insert(proxy, upstream));
    let env = env(&[("KAESO_CLICKHOUSE_URL", url.as_str())]).await;
    let state = &env.app.state;
    let ch = state.clickhouse.as_ref().unwrap();
    ch.migrate(&state.pg).await.unwrap();
    let ask = |text: &'static str| {
        call(
            &env,
            "/v1/messages",
            Some(&env.key),
            true,
            Some(messages("claude-haiku-4-5", text)),
        )
    };
    assert_eq!(ask("first").await.status, StatusCode::OK);
    state.in_flight.settled().await;
    let first = state.logs.len();
    assert!(first > 0);
    // The background writer's insert of the first request hangs.
    let writer = {
        let state = state.clone();
        tokio::spawn(async move {
            kaeso_server::services::logs::flush_within(&state, Duration::from_millis(2500)).await
        })
    };
    common::eventually("the writer took the first request's rows", || async {
        state.logs.is_empty()
    })
    .await;
    assert_eq!(ask("second").await.status, StatusCode::OK);
    state.in_flight.settled().await;
    let second = state.logs.len();
    assert!(second > 0);
    let started = std::time::Instant::now();
    kaeso_server::services::logs::flush_all(state, Duration::from_millis(1500)).await;
    let waited = started.elapsed();
    assert_eq!(state.logs.len(), 0, "what was queued was written");
    assert_eq!(
        state.logs.held(),
        first,
        "the stuck write's rows are still held"
    );
    assert!(
        waited >= Duration::from_secs(1),
        "the last flush waited for the stuck write: {waited:?}"
    );
    let logged = logs(&env, "").await;
    let rows = logged["data"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{logged}");
    assert_eq!(writer.await.unwrap().unwrap(), 0);
    assert_eq!(
        state.logs.len(),
        first,
        "the stuck write's rows are queued again"
    );
    held.abort();
}

#[tokio::test]
async fn a_column_a_migration_added_after_the_first_write_is_fetched_again() {
    let env = env(&[]).await;
    let ch = env.app.state.clickhouse.as_ref().unwrap();
    let alter = |sql: &'static str| async move { ch.client().query(sql).execute().await.unwrap() };
    // As before a migration: the first write fetches the table's columns without the new one.
    alter("ALTER TABLE request_log DROP COLUMN overhead_us").await;
    call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("claude-haiku-4-5", "x")),
    )
    .await;
    env.app.state.in_flight.settled().await;
    let before = kaeso_server::services::logs::flush_once(&env.app.state).await;
    assert!(before.is_err(), "{before:?}");
    assert!(env.app.state.logs.failing());
    assert_eq!(env.app.state.logs.len(), 1, "the row waits in memory");
    alter("ALTER TABLE request_log ADD COLUMN overhead_us Nullable(UInt32)").await;
    let after = kaeso_server::services::logs::flush_once(&env.app.state).await;
    assert_eq!(after.unwrap(), 1, "the columns were fetched again");
    assert!(!env.app.state.logs.failing());
    assert_eq!(
        logs(&env, "?limit=10").await["data"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn a_column_a_migration_gave_another_type_is_fetched_again() {
    let env = env(&[]).await;
    let ask = || async {
        call(
            &env,
            "/v1/messages",
            Some(&env.key),
            true,
            Some(messages("claude-haiku-4-5", "x")),
        )
        .await;
        env.app.state.in_flight.settled().await;
        kaeso_server::services::logs::flush_once(&env.app.state).await
    };
    assert_eq!(ask().await.unwrap(), 1);
    let ch = env.app.state.clickhouse.as_ref().unwrap();
    ch.client()
        .query("ALTER TABLE request_log MODIFY COLUMN principal_kind String")
        .execute()
        .await
        .unwrap();
    let refused = ask().await;
    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(env.app.state.logs.len(), 1, "the row waits in memory");
    let after = kaeso_server::services::logs::flush_once(&env.app.state).await;
    assert_eq!(after.unwrap(), 1, "the columns were fetched again");
    assert!(!env.app.state.logs.failing());
    let logged = logs(&env, "?limit=10").await;
    assert_eq!(logged["data"].as_array().unwrap().len(), 2, "{logged}");
}

#[tokio::test]
async fn the_timeline_counts_requests_by_minute_and_hour() {
    let env = env(&[]).await;
    let hour = env
        .app
        .clock
        .now()
        .replace_minute(0)
        .unwrap()
        .replace_second(0)
        .unwrap()
        .replace_nanosecond(0)
        .unwrap()
        - time::Duration::hours(2);
    seed(&env, 3, hour + time::Duration::minutes(5)).await;
    seed(&env, 2, hour + time::Duration::minutes(7)).await;
    let org: kaeso_core::id::OrgId = env.owner.org_id.parse().unwrap();
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    let (mut priced, _) = row(
        org.uuid(),
        project.uuid(),
        hour + time::Duration::minutes(7),
        9,
    );
    priced.cost = 1_250_000_000;
    ch::insert_logs(env.app.state.clickhouse.as_ref().unwrap(), &[priced])
        .await
        .unwrap();
    let rfc = |t: OffsetDateTime| {
        t.format(&time::format_description::well_known::Rfc3339)
            .unwrap()
    };
    let range = format!(
        "from={}&to={}",
        rfc(hour),
        rfc(hour + time::Duration::hours(1))
    );

    let by_minute = env
        .app
        .get(
            &format!("{}/usage/timeline?{range}&step=minute", base(&env)),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(by_minute.status, StatusCode::OK, "{:?}", by_minute.body);
    let data = by_minute.body["data"].as_array().unwrap();
    assert_eq!(data.len(), 2);
    assert_eq!(data[0]["start"], rfc(hour + time::Duration::minutes(5)));
    assert_eq!(data[0]["requests"], 3);
    assert_eq!(data[0]["input_tokens"], 3);
    assert_eq!(data[0]["output_tokens"], 3);
    assert_eq!(data[1]["requests"], 3);
    assert_eq!(data[1]["cost"], "0.00125");

    let by_hour = env
        .app
        .get(
            &format!(
                "/orgs/{}/usage/timeline?{range}&step=hour",
                env.owner.org_id
            ),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(by_hour.status, StatusCode::OK, "{:?}", by_hour.body);
    let data = by_hour.body["data"].as_array().unwrap();
    assert_eq!(data.len(), 1);
    assert_eq!(data[0]["start"], rfc(hour));
    assert_eq!(data[0]["requests"], 6);

    let too_long = env
        .app
        .get(
            &format!(
                "{}/usage/timeline?from={}&to={}&step=minute",
                base(&env),
                rfc(hour - time::Duration::days(3)),
                rfc(hour)
            ),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(too_long.status, StatusCode::BAD_REQUEST);
    assert_eq!(too_long.body["error"]["param"], "from");
    let unknown = env
        .app
        .get(
            &format!("{}/usage/timeline?{range}&step=second", base(&env)),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(unknown.status, StatusCode::BAD_REQUEST);
    assert_eq!(unknown.body["error"]["param"], "step");

    let env = &env;
    let get = |query: String| async move {
        env.app
            .get(
                &format!("{}/usage/timeline?{query}", base(env)),
                &env.owner.cookie,
            )
            .await
    };
    let last_day = get(String::new()).await;
    assert_eq!(last_day.status, StatusCode::OK, "{:?}", last_day.body);
    assert_eq!(last_day.body["data"].as_array().unwrap().len(), 2);
    let ten_days = get(format!(
        "from={}&to={}",
        rfc(hour - time::Duration::days(9)),
        rfc(hour + time::Duration::days(1))
    ))
    .await;
    assert_eq!(ten_days.status, StatusCode::OK, "{:?}", ten_days.body);
    assert_eq!(ten_days.body["data"][0]["start"], rfc(hour));
    for (query, param) in [
        ("from=yesterday".to_string(), "from"),
        (format!("from={}&to={}", rfc(hour), rfc(hour)), "from"),
        (
            format!(
                "from={}&to={}&step=hour",
                rfc(hour - time::Duration::days(70)),
                rfc(hour)
            ),
            "from",
        ),
    ] {
        let refused = get(query).await;
        assert_eq!(
            refused.status,
            StatusCode::BAD_REQUEST,
            "{:?}",
            refused.body
        );
        assert_eq!(refused.body["error"]["param"], param);
    }
}

#[tokio::test]
async fn the_timeline_counts_the_hours_of_the_instances_clocks() {
    let env = env(&[]).await;
    // An hour begins at a quarter past in UTC.
    sqlx::query("UPDATE instance_settings SET timezone = 'Asia/Kathmandu'")
        .execute(&env.app.state.pg)
        .await
        .unwrap();
    let hour = OffsetDateTime::from_unix_timestamp(
        env.app.clock.now().unix_timestamp() / 3_600 * 3_600 - 7_200,
    )
    .unwrap();
    seed(&env, 3, hour + time::Duration::minutes(5)).await;
    seed(&env, 2, hour + time::Duration::minutes(20)).await;
    let rfc = |t: OffsetDateTime| {
        t.format(&time::format_description::well_known::Rfc3339)
            .unwrap()
    };
    let range = format!(
        "from={}&to={}",
        rfc(hour),
        rfc(hour + time::Duration::hours(1))
    );
    let env = &env;
    let get = |query: &str| {
        let path = format!("{}/usage/timeline?{range}&{query}", base(env));
        async move { env.app.get(&path, &env.owner.cookie).await }
    };
    let counted = |answer: &common::Resp| -> Vec<(String, u64)> {
        assert_eq!(answer.status, StatusCode::OK, "{:?}", answer.body);
        answer.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| {
                (
                    b["start"].as_str().unwrap().to_owned(),
                    b["requests"].as_u64().unwrap(),
                )
            })
            .collect()
    };
    let minutes = |m: i64| rfc(hour + time::Duration::minutes(m));
    assert_eq!(
        counted(&get("step=hour&time_zone=instance").await),
        [(minutes(-45), 3), (minutes(15), 2)]
    );
    assert_eq!(counted(&get("step=hour").await), [(minutes(0), 5)]);
    assert_eq!(
        counted(&get("step=minute&time_zone=instance").await),
        [(minutes(5), 3), (minutes(20), 2)]
    );
    let elsewhere = get("step=hour&time_zone=Europe/Berlin").await;
    assert_eq!(elsewhere.status, StatusCode::BAD_REQUEST);
    assert_eq!(elsewhere.body["error"]["param"], "time_zone");
}

#[tokio::test]
async fn the_timeline_counts_a_finished_job_once_with_its_cost_and_no_zero_duration() {
    let env = env(&[]).await;
    let hour = env
        .app
        .clock
        .now()
        .replace_minute(0)
        .unwrap()
        .replace_second(0)
        .unwrap()
        .replace_nanosecond(0)
        .unwrap()
        - time::Duration::hours(2);
    let org: kaeso_core::id::OrgId = env.owner.org_id.parse().unwrap();
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    let five = hour + time::Duration::minutes(5);
    let started = LogRow {
        endpoint: "videos".into(),
        duration_ms: 400,
        ttfb_ms: Some(400),
        ..row(org.uuid(), project.uuid(), five, 1).0
    };
    let mut completed = LogRow {
        endpoint: "videos/completed".into(),
        duration_ms: 0,
        ttfb_ms: None,
        status: 502,
        ..row(org.uuid(), project.uuid(), five, 1).0
    };
    completed.cost = 2_000_000_000;
    let image = LogRow {
        endpoint: "flows/image/completed".into(),
        duration_ms: 0,
        ttfb_ms: None,
        ..row(org.uuid(), project.uuid(), five, 1).0
    };
    ch::insert_logs(
        env.app.state.clickhouse.as_ref().unwrap(),
        &[started, completed, image],
    )
    .await
    .unwrap();
    let rfc = |t: OffsetDateTime| {
        t.format(&time::format_description::well_known::Rfc3339)
            .unwrap()
    };
    let r = env
        .app
        .get(
            &format!(
                "{}/usage/timeline?from={}&to={}&step=minute",
                base(&env),
                rfc(hour),
                rfc(hour + time::Duration::hours(1))
            ),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let data = r.body["data"].as_array().unwrap();
    assert_eq!(data.len(), 1, "{data:?}");
    assert_eq!(data[0]["requests"], 1);
    assert_eq!(data[0]["errors"], 0);
    assert_eq!(data[0]["cost"], "0.002");
    assert_eq!(data[0]["input_tokens"], 3);
    assert_eq!(
        (
            &data[0]["duration_p50_ms"],
            &data[0]["duration_p95_ms"],
            &data[0]["duration_max_ms"],
            &data[0]["ttfb_p50_ms"]
        ),
        (&json!(400), &json!(400), &json!(400), &json!(400))
    );
}

#[tokio::test]
async fn the_timeline_filters_groups_and_measures_latency() {
    let env = env(&[]).await;
    let hour = env
        .app
        .clock
        .now()
        .replace_minute(0)
        .unwrap()
        .replace_second(0)
        .unwrap()
        .replace_nanosecond(0)
        .unwrap()
        - time::Duration::hours(2);
    let org: kaeso_core::id::OrgId = env.owner.org_id.parse().unwrap();
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    let other_id =
        common::create_project(&env.app, &env.owner.org_id, &env.owner.cookie, "Other").await;
    let other: kaeso_core::id::ProjectId = other_id.parse().unwrap();
    let (user, account, key) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
    let five = hour + time::Duration::minutes(5);
    let seven = hour + time::Duration::minutes(7);
    let anthropic = |at: OffsetDateTime, duration_ms: u32, ttfb_ms: Option<u32>| LogRow {
        principal_id: user,
        duration_ms,
        ttfb_ms,
        ..row(org.uuid(), project.uuid(), at, 1).0
    };
    let openai = |duration_ms: u32, status: u16, error_kind: &str| LogRow {
        key_id: key,
        principal_kind: "service_account".into(),
        principal_id: account,
        provider: "openai".into(),
        resolved_model: "gpt-5".into(),
        ingress_dialect: "openai_chat".into(),
        egress_dialect: "openai_responses".into(),
        duration_ms,
        ttfb_ms: None,
        status,
        error_kind: error_kind.into(),
        endpoint: "chat/completions".into(),
        alias: "fast".into(),
        response_cache: String::new(),
        ..row(org.uuid(), project.uuid(), five, 1).0
    };
    let rows = [
        anthropic(five, 100, Some(40)),
        anthropic(five, 300, Some(60)),
        anthropic(five, 200, Some(80)),
        openai(1000, 429, "rate_limited"),
        openai(2000, 200, ""),
        LogRow {
            status: 502,
            error_kind: "provider_error".into(),
            ..anthropic(seven, 50, None)
        },
        row(org.uuid(), other.uuid(), five, 1).0,
    ];
    ch::insert_logs(env.app.state.clickhouse.as_ref().unwrap(), &rows)
        .await
        .unwrap();
    let rfc = |t: OffsetDateTime| {
        t.format(&time::format_description::well_known::Rfc3339)
            .unwrap()
    };
    let range = format!(
        "from={}&to={}&step=minute",
        rfc(hour),
        rfc(hour + time::Duration::hours(1))
    );
    let o = format!("/orgs/{}", env.owner.org_id);
    let p = base(&env);
    let env = &env;
    let get = async |path: String| {
        let r = env.app.get(&path, &env.owner.cookie).await;
        assert_eq!(r.status, StatusCode::OK, "{path}: {:?}", r.body);
        r.body["data"].as_array().unwrap().clone()
    };
    let summary = |data: &[Value]| -> Vec<(String, Value, u64)> {
        data.iter()
            .map(|b| {
                (
                    b["start"].as_str().unwrap().to_owned(),
                    b["key"].clone(),
                    b["requests"].as_u64().unwrap(),
                )
            })
            .collect()
    };
    let (at5, at7) = (rfc(five), rfc(seven));
    let bucket = |at: &str, key: Value, n: u64| (at.to_owned(), key, n);

    let all = get(format!("{p}/usage/timeline?{range}")).await;
    assert_eq!(
        summary(&all),
        [bucket(&at5, Value::Null, 5), bucket(&at7, Value::Null, 1)]
    );
    assert_eq!(all[0]["errors"], 1);
    assert_eq!(all[0]["duration_p50_ms"], 300);
    assert_eq!(all[0]["duration_max_ms"], 2000);
    let p95 = all[0]["duration_p95_ms"].as_u64().unwrap();
    assert!((1000..=2000).contains(&p95), "{p95}");
    assert_eq!(all[0]["ttfb_p50_ms"], 60);
    let ttfb_p95 = all[0]["ttfb_p95_ms"].as_u64().unwrap();
    assert!((60..=80).contains(&ttfb_p95), "{ttfb_p95}");
    assert_eq!(all[0]["cost"], "0");
    assert_eq!(
        (
            &all[1]["duration_p50_ms"],
            &all[1]["duration_p95_ms"],
            &all[1]["duration_max_ms"]
        ),
        (&json!(50), &json!(50), &json!(50))
    );
    assert_eq!(
        all[1]["ttfb_p50_ms"],
        Value::Null,
        "no request reached a provider"
    );
    assert_eq!(all[1]["ttfb_p95_ms"], Value::Null);

    let by_model = get(format!("{p}/usage/timeline?{range}&group_by=model")).await;
    assert_eq!(
        summary(&by_model),
        [
            bucket(&at5, json!("anthropic/m"), 3),
            bucket(&at5, json!("openai/gpt-5"), 2),
            bucket(&at7, json!("anthropic/m"), 1),
        ]
    );
    assert_eq!(by_model[0]["duration_p50_ms"], 200);
    assert_eq!(by_model[1]["ttfb_p50_ms"], Value::Null);
    let busiest = get(format!("{p}/usage/timeline?{range}&group_by=model&top=1")).await;
    assert_eq!(
        summary(&busiest),
        [
            bucket(&at5, json!("anthropic/m"), 3),
            bucket(&at7, json!("anthropic/m"), 1),
        ]
    );
    let errors = get(format!(
        "{p}/usage/timeline?{range}&group_by=error_kind&failed=true"
    ))
    .await;
    assert_eq!(
        summary(&errors),
        [
            bucket(&at5, json!("rate_limited"), 1),
            bucket(&at7, json!("provider_error"), 1),
        ]
    );
    let succeeded = get(format!("{p}/usage/timeline?{range}&failed=false")).await;
    assert_eq!(summary(&succeeded), [bucket(&at5, Value::Null, 4)]);
    assert_eq!(succeeded[0]["errors"], 0);

    let key_id = kaeso_core::id::ApiKeyId::from_uuid(key).to_string();
    let by_key = get(format!("{p}/usage/timeline?{range}&group_by=key")).await;
    assert_eq!(
        summary(&by_key),
        [
            bucket(&at5, json!(key_id), 2),
            bucket(&at5, json!("playground"), 3),
            bucket(&at7, json!("playground"), 1),
        ]
    );
    let user_id = format!("user:{}", kaeso_core::id::UserId::from_uuid(user));
    let account_id = format!(
        "service_account:{}",
        kaeso_core::id::ServiceAccountId::from_uuid(account)
    );
    let by_member = get(format!("{p}/usage/timeline?{range}&group_by=member")).await;
    assert_eq!(
        summary(&by_member),
        [
            bucket(&at5, json!(account_id), 2),
            bucket(&at5, json!(user_id), 3),
            bucket(&at7, json!(user_id), 1),
        ]
    );
    for (group, expected) in [
        (
            "alias",
            vec![
                bucket(&at5, json!(""), 3),
                bucket(&at5, json!("fast"), 2),
                bucket(&at7, json!(""), 1),
            ],
        ),
        (
            "endpoint",
            vec![
                bucket(&at5, json!("chat/completions"), 2),
                bucket(&at5, json!("messages"), 3),
                bucket(&at7, json!("messages"), 1),
            ],
        ),
        (
            "status",
            vec![
                bucket(&at5, json!("200"), 4),
                bucket(&at5, json!("429"), 1),
                bucket(&at7, json!("502"), 1),
            ],
        ),
        (
            "response_cache",
            vec![
                bucket(&at5, json!(""), 2),
                bucket(&at5, json!("hit"), 3),
                bucket(&at7, json!("hit"), 1),
            ],
        ),
    ] {
        let data = get(format!("{p}/usage/timeline?{range}&group_by={group}")).await;
        assert_eq!(summary(&data), expected, "{group}");
    }
    let by_alias = get(format!("{p}/usage/timeline?{range}&group_by=alias")).await;
    assert_eq!(
        by_alias[1]["duration_p95_ms"].as_u64().map(|ms| ms >= 1000),
        Some(true),
        "each alias its own p95"
    );
    let by_route = get(format!("{p}/usage/timeline?{range}&group_by=route")).await;
    assert_eq!(
        by_route[0]["key"],
        "anthropic_messages:anthropic_messages:anthropic"
    );

    for (filter, expected) in [
        (
            "key=playground".to_owned(),
            vec![bucket(&at5, Value::Null, 3), bucket(&at7, Value::Null, 1)],
        ),
        (format!("key={key_id}"), vec![bucket(&at5, Value::Null, 2)]),
        (
            format!("member={account_id}"),
            vec![bucket(&at5, Value::Null, 2)],
        ),
        (
            "model=openai/gpt-5".to_owned(),
            vec![bucket(&at5, Value::Null, 2)],
        ),
        (
            "model=m".to_owned(),
            vec![bucket(&at5, Value::Null, 3), bucket(&at7, Value::Null, 1)],
        ),
        ("model=openai/m".to_owned(), vec![]),
        (
            "provider=openai".to_owned(),
            vec![bucket(&at5, Value::Null, 2)],
        ),
        (
            "route=openai_chat:openai_responses:openai".to_owned(),
            vec![bucket(&at5, Value::Null, 2)],
        ),
    ] {
        let data = get(format!("{p}/usage/timeline?{range}&{filter}")).await;
        assert_eq!(summary(&data), expected, "{filter}");
    }

    let by_project = get(format!("{o}/usage/timeline?{range}&group_by=project")).await;
    let mut projects = summary(&by_project)[..2].to_vec();
    projects.sort_by_key(|p| p.2);
    assert_eq!(
        projects,
        [
            bucket(&at5, json!(other_id), 1),
            bucket(&at5, json!(env.project), 5)
        ]
    );
    let other_only = get(format!("{o}/usage/timeline?{range}&project={other_id}")).await;
    assert_eq!(summary(&other_only), [bucket(&at5, Value::Null, 1)]);

    for (path, param, message) in [
        (
            format!("{p}/usage/timeline?{range}&group_by=project"),
            "group_by",
            "Group by a field of the request log, such as `model`, `status` or `response_cache`.",
        ),
        (
            format!("{o}/usage/timeline?{range}&group_by=day"),
            "group_by",
            "Group by `project` or a field of the request log, such as `model` or `status`.",
        ),
        (
            format!("{p}/usage/timeline?{range}&group_by=model&top=0"),
            "top",
            "`top` is out of range.",
        ),
        (
            format!("{p}/usage/timeline?{range}&group_by=model&top=51"),
            "top",
            "`top` is out of range.",
        ),
        (
            format!("{p}/usage/timeline?{range}&member=nobody"),
            "member",
            "`member` must be a `key` that grouping by `member` returns.",
        ),
    ] {
        let r = env.app.get(&path, &env.owner.cookie).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{path}: {:?}", r.body);
        assert_eq!(r.body["error"]["param"], param, "{path}");
        assert_eq!(r.body["error"]["message"], message, "{path}");
    }
}

#[tokio::test]
async fn the_request_log_finds_requests_that_took_long() {
    let env = env(&[]).await;
    let now = env.app.clock.now().replace_nanosecond(0).unwrap();
    let org: kaeso_core::id::OrgId = env.owner.org_id.parse().unwrap();
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    let rows: Vec<LogRow> = [120, 900, 4000]
        .into_iter()
        .map(|duration_ms| LogRow {
            duration_ms,
            ..row(
                org.uuid(),
                project.uuid(),
                now - time::Duration::minutes(1),
                1,
            )
            .0
        })
        .collect();
    ch::insert_logs(env.app.state.clickhouse.as_ref().unwrap(), &rows)
        .await
        .unwrap();
    let slow = logs(&env, "?min_duration_ms=900").await;
    let mut durations: Vec<u64> = slow["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["duration_ms"].as_u64().unwrap())
        .collect();
    durations.sort_unstable();
    assert_eq!(durations, [900, 4000]);
}

#[tokio::test]
async fn kaeso_log_content_off_keeps_one_requests_content_out_of_the_log() {
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let env = env(&[]).await;
    let send = |value: Option<&'static str>| {
        let env = &env;
        async move {
            let mut req = Request::builder()
                .uri("/v1/chat/completions")
                .method("POST")
                .header("authorization", format!("Bearer {}", env.key))
                .header("content-type", "application/json");
            if let Some(v) = value {
                req = req.header("kaeso-log-content", v);
            }
            let req = req
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "model": "claude-haiku-4-5",
                        "messages": [{ "role": "user", "content": "My card is 4111 1111 1111 1111" }],
                    }))
                    .unwrap(),
                ))
                .unwrap();
            let resp = env.app.router.clone().oneshot(req).await.unwrap();
            let status = resp.status();
            let id = resp
                .headers()
                .get("kaeso-request-id")
                .map(|v| v.to_str().unwrap().to_owned());
            let body: Value =
                serde_json::from_slice(&resp.into_body().collect().await.unwrap().to_bytes())
                    .unwrap();
            (status, id.unwrap_or_default(), body)
        }
    };
    let (status, kept, _) = send(None).await;
    assert_eq!(status, StatusCode::OK);
    let (status, off, _) = send(Some("off")).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _, refused) = send(Some("no")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{refused}");
    assert_eq!(refused["error"]["param"], "kaeso-log-content");
    flush(&env).await;

    let entry = |id: String| {
        let env = &env;
        async move {
            env.app
                .get(&format!("{}/logs/{id}", base(env)), &env.owner.cookie)
                .await
                .body
        }
    };
    let with_content = entry(kept).await;
    assert_eq!(with_content["has_content"], true, "{with_content}");
    let without = entry(off).await;
    assert_eq!(without["has_content"], false, "{without}");
    assert_eq!(without["content"], Value::Null, "{without}");
    assert_eq!(without["status"], 200);
    assert_eq!(
        without["model"], "claude-haiku-4-5",
        "metadata is still logged"
    );
    assert!(!without.to_string().contains("4111"), "{without}");
}

// A route step's failed tries as the gateway logs them, each tried again or fallen back from.
fn tried(again: &[bool]) -> String {
    let steps: Vec<Value> = again
        .iter()
        .map(|retried| {
            json!({
                "catalogue_model_id": Uuid::now_v7(),
                "path": "route",
                "model": "anthropic/claude-haiku-4-5",
                "status": 529,
                "error_kind": "overloaded",
                "error_message": "Overloaded",
                "duration_ms": 40,
                "retried": retried,
            })
        })
        .collect();
    Value::from(steps).to_string()
}

#[tokio::test]
async fn the_request_log_filters_by_alias_fallback_endpoint_and_cost() {
    let env = env(&[]).await;
    let now = env.app.clock.now().replace_nanosecond(0).unwrap();
    let org: kaeso_core::id::OrgId = env.owner.org_id.parse().unwrap();
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    let base_row = || {
        row(
            org.uuid(),
            project.uuid(),
            now - time::Duration::minutes(1),
            1,
        )
        .0
    };
    // Costs are stored with 12 decimal places: 0.5 USD is 5 * 10^11.
    let usd = |micro: i128| micro * 1_000_000;
    let rows = [
        LogRow {
            alias: "fast".into(),
            fallbacks: "[{\"status\":529}]".into(),
            endpoint: "chat/completions".into(),
            cost: usd(600_000),
            ..base_row()
        },
        LogRow {
            alias: "fast".into(),
            endpoint: "chat/completions".into(),
            cost: usd(500_000),
            ..base_row()
        },
        LogRow {
            alias: "fastest".into(),
            endpoint: "responses".into(),
            cost: usd(499_999),
            ..base_row()
        },
        LogRow {
            endpoint: "messages".into(),
            cost: 0,
            ..base_row()
        },
        // A step that only tried its model again didn't fall back.
        LogRow {
            endpoint: "embeddings".into(),
            fallbacks: tried(&[true]),
            ..base_row()
        },
        LogRow {
            endpoint: "embeddings".into(),
            fallbacks: tried(&[true, false]),
            ..base_row()
        },
    ];
    ch::insert_logs(env.app.state.clickhouse.as_ref().unwrap(), &rows)
        .await
        .unwrap();
    let count = |query: &'static str| {
        let env = &env;
        async move { logs(env, query).await["data"].as_array().unwrap().len() }
    };
    assert_eq!(count("?alias=fast").await, 2, "the exact name");
    assert_eq!(count("?alias=fast&fell_back=true").await, 1);
    assert_eq!(count("?fell_back=false").await, 4);
    assert_eq!(count("?fell_back=true").await, 2);
    let mixed = logs(&env, "?endpoint=embeddings&fell_back=true").await;
    let retried: Vec<&Value> = mixed["data"][0]["fallbacks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| &f["retried"])
        .collect();
    assert_eq!(retried, [&json!(true), &json!(false)]);
    assert_eq!(count("?endpoint=chat/completions").await, 2);
    assert_eq!(count("?endpoint=messages").await, 1);
    assert_eq!(count("?min_cost=0.5").await, 2, "0.499999 is below it");
    assert_eq!(count("?min_cost=0.500000000000").await, 2);
    assert_eq!(count("?min_cost=0").await, 6);
    assert_eq!(count("?alias=fast&min_cost=0.55").await, 1);

    for (query, param) in [
        ("?endpoint=chat", "endpoint"),
        ("?min_cost=-1", "min_cost"),
        ("?min_cost=cheap", "min_cost"),
        ("?min_cost=0.0000000000001", "min_cost"),
    ] {
        let r = env
            .app
            .get(&format!("{}/logs{query}", base(&env)), &env.owner.cookie)
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{query}: {:?}", r.body);
        assert_eq!(r.body["error"]["param"], param, "{query}");
    }

    let req = axum::http::Request::builder()
        .uri(format!(
            "/platform/v1{}/logs/export?alias=fast&fell_back=true",
            base(&env)
        ))
        .header(
            "cookie",
            format!("__Host-kaeso_session={}", env.owner.cookie),
        )
        .body(axum::body::Body::empty())
        .unwrap();
    let resp = tower::ServiceExt::oneshot(env.app.router.clone(), req)
        .await
        .unwrap();
    let export = http_body_util::BodyExt::collect(resp.into_body())
        .await
        .unwrap()
        .to_bytes();
    assert_eq!(
        std::str::from_utf8(&export).unwrap().lines().count(),
        1,
        "the export takes the same filters"
    );
}

#[tokio::test]
async fn the_request_log_finds_requests_by_the_name_the_app_sent() {
    let env = env(&[]).await;
    let now = env.app.clock.now().replace_nanosecond(0).unwrap();
    let org: kaeso_core::id::OrgId = env.owner.org_id.parse().unwrap();
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    let base_row = || {
        row(
            org.uuid(),
            project.uuid(),
            now - time::Duration::minutes(1),
            1,
        )
        .0
    };
    let rows = [
        LogRow {
            requested_model: "old-name".into(),
            resolved_model: String::new(),
            provider: String::new(),
            status: 404,
            error_kind: "not_found".into(),
            ..base_row()
        },
        LogRow {
            requested_model: "openai/gpt-5".into(),
            resolved_model: "gpt-5".into(),
            ..base_row()
        },
        LogRow {
            requested_model: "gpt-5".into(),
            resolved_model: "gpt-5".into(),
            ..base_row()
        },
    ];
    ch::insert_logs(env.app.state.clickhouse.as_ref().unwrap(), &rows)
        .await
        .unwrap();
    let found = |query: &'static str| {
        let env = &env;
        async move {
            logs(env, query).await["data"]
                .as_array()
                .unwrap()
                .iter()
                .map(|l| l["requested_model"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        }
    };
    assert_eq!(found("?requested_model=old-name").await, ["old-name"]);
    assert_eq!(
        found("?requested_model=openai/gpt-5").await,
        ["openai/gpt-5"],
        "exactly as sent"
    );
    assert_eq!(found("?requested_model=gpt-5").await, ["gpt-5"]);
    assert_eq!(found("?model=gpt-5").await.len(), 2, "the resolved model");
    assert!(found("?requested_model=GPT-5").await.is_empty());
}

#[tokio::test]
async fn kaeso_tags_label_a_request_in_the_log_its_filter_and_its_export() {
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let env = env(&[]).await;
    let send = |tags: &'static [&'static str]| {
        let env = &env;
        async move {
            let mut req = Request::builder()
                .uri("/v1/chat/completions")
                .method("POST")
                .header("authorization", format!("Bearer {}", env.key))
                .header("content-type", "application/json");
            for t in tags {
                req = req.header("kaeso-tags", *t);
            }
            let req = req
                .body(Body::from(
                    serde_json::to_vec(&json!({
                        "model": "claude-haiku-4-5",
                        "messages": [{ "role": "user", "content": "Hi" }],
                    }))
                    .unwrap(),
                ))
                .unwrap();
            let resp = env.app.router.clone().oneshot(req).await.unwrap();
            let status = resp.status();
            let body = resp.into_body().collect().await.unwrap().to_bytes();
            (
                status,
                serde_json::from_slice::<Value>(&body).unwrap_or(Value::Null),
            )
        }
    };
    assert_eq!(
        send(&["checkout, eval-42,checkout"]).await.0,
        StatusCode::OK
    );
    assert_eq!(send(&["eval:run_7.b", "search"]).await.0, StatusCode::OK);
    assert_eq!(send(&[]).await.0, StatusCode::OK);
    let too_many = "a,b,c,d,e,f,g,h,i,j,k";
    let long = "x".repeat(65);
    let long: &'static str = Box::leak(long.into_boxed_str());
    for bad in ["Checkout", "", "a,,b", "two words", too_many, long] {
        let (status, body) = send(Box::leak(Box::new([bad]))).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}: {body}");
        assert_eq!(body["error"]["param"], "kaeso-tags", "{bad}");
    }
    flush(&env).await;

    let list = |query: &str| {
        let env = &env;
        let query = query.to_owned();
        async move {
            env.app
                .get(&format!("{}/logs?{query}", base(env)), &env.owner.cookie)
                .await
        }
    };
    let all = list("status=200").await;
    let mut tags: Vec<String> = all.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["tags"].to_string())
        .collect();
    tags.sort();
    assert_eq!(
        tags,
        [
            r#"["checkout","eval-42"]"#,
            r#"["eval:run_7.b","search"]"#,
            "[]"
        ]
    );
    let checkout = list("tag=checkout").await;
    assert_eq!(
        checkout.body["data"].as_array().unwrap().len(),
        1,
        "{:?}",
        checkout.body
    );
    assert_eq!(
        checkout.body["data"][0]["tags"],
        json!(["checkout", "eval-42"])
    );
    assert_eq!(
        list("tag=eval").await.body["data"]
            .as_array()
            .unwrap()
            .len(),
        0,
        "a tag matches whole"
    );
    let refused = list("tag=Not%20a%20tag").await;
    assert_eq!(
        refused.status,
        StatusCode::BAD_REQUEST,
        "{:?}",
        refused.body
    );
    assert_eq!(refused.body["error"]["param"], "tag");

    let req = Request::builder()
        .uri(format!(
            "/platform/v1{}/logs/export?format=csv&tag=search",
            base(&env)
        ))
        .header(
            "cookie",
            format!("__Host-kaeso_session={}", env.owner.cookie),
        )
        .body(Body::empty())
        .unwrap();
    let resp = env.app.router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    let text = std::str::from_utf8(&body).unwrap();
    assert_eq!(text.lines().count(), 2, "{text}");
    assert!(
        text.lines()
            .nth(1)
            .unwrap()
            .ends_with(",\"eval:run_7.b search\",\"\",\"\",\"\",\"\",\"\",\"\",,\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"kpmr\",\"\",\"\",\"\""),
        "{text}"
    );
}

#[tokio::test]
async fn the_request_log_finds_errors_by_their_message_and_counts_the_most_common() {
    let env = env(&[]).await;
    let now = env.app.clock.now().replace_nanosecond(0).unwrap();
    let org: kaeso_core::id::OrgId = env.owner.org_id.parse().unwrap();
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    let at = |minutes: i64| {
        row(
            org.uuid(),
            project.uuid(),
            now - time::Duration::minutes(minutes),
            1,
        )
        .0
    };
    let failed = |minutes: i64, status: u16, kind: &str, message: &str| LogRow {
        status,
        error_kind: kind.into(),
        error_message: message.into(),
        ..at(minutes)
    };
    let rows = [
        failed(
            5,
            429,
            "rate_limited",
            "Rate limit reached for req_01aa; retry after 12 s.",
        ),
        failed(
            4,
            429,
            "rate_limited",
            "Rate limit reached for req_01bb; retry after 30 s.",
        ),
        failed(
            3,
            429,
            "rate_limited",
            "Rate limit reached for req_01cc; retry after 7 s.",
        ),
        failed(
            2,
            403,
            "permission_denied",
            "Your QUOTA is used up for project 3f2b1c4d-0000-4000-8000-000000000001.",
        ),
        failed(1, 500, "provider_error", "The provider failed."),
        at(1),
    ];
    let newest_rate = rows[2].request_id;
    ch::insert_logs(env.app.state.clickhouse.as_ref().unwrap(), &rows)
        .await
        .unwrap();
    let count = |query: &'static str| {
        let env = &env;
        async move { logs(env, query).await["data"].as_array().unwrap().len() }
    };
    assert_eq!(
        count("?failed=true&error_message=quota").await,
        1,
        "any case"
    );
    assert_eq!(count("?error_message=retry%20after").await, 3);
    assert_eq!(count("?error_message=nothing%20like%20it").await, 0);
    for query in [
        "?error_message=",
        &format!("?error_message={}", "x".repeat(201)),
    ] {
        let r = env
            .app
            .get(&format!("{}/logs{query}", base(&env)), &env.owner.cookie)
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{query}: {:?}", r.body);
        assert_eq!(r.body["error"]["param"], "error_message");
    }

    let errors = |query: &'static str| {
        let env = &env;
        async move {
            env.app
                .get(
                    &format!("{}/logs/errors{query}", base(env)),
                    &env.owner.cookie,
                )
                .await
        }
    };
    let all = errors("").await;
    assert_eq!(all.status, StatusCode::OK, "{:?}", all.body);
    let groups = all.body["data"].as_array().unwrap();
    assert_eq!(groups.len(), 3, "{groups:?}");
    assert_eq!(
        groups[0]["count"], 3,
        "the retries count as one: {groups:?}"
    );
    assert_eq!(groups[0]["status"], 429);
    assert_eq!(groups[0]["error_kind"], "rate_limited");
    assert_eq!(
        groups[0]["example"],
        "Rate limit reached for req_01cc; retry after 7 s."
    );
    assert_eq!(
        groups[0]["request_id"],
        kaeso_core::id::RequestId::from_uuid(newest_rate).to_string()
    );
    assert!(groups[0]["first_at"].as_str().unwrap() < groups[0]["last_at"].as_str().unwrap());
    assert_eq!(
        groups
            .iter()
            .map(|g| g["count"].as_u64().unwrap())
            .sum::<u64>(),
        5
    );
    let quota = errors("?error_message=quota&limit=1").await;
    assert_eq!(quota.body["data"].as_array().unwrap().len(), 1);
    assert_eq!(quota.body["data"][0]["status"], 403);
    let one = errors("?limit=1").await;
    assert_eq!(one.body["data"].as_array().unwrap().len(), 1);
    for limit in ["0", "51"] {
        let r = env
            .app
            .get(
                &format!("{}/logs/errors?limit={limit}", base(&env)),
                &env.owner.cookie,
            )
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{limit}");
        assert_eq!(r.body["error"]["param"], "limit");
    }
}

#[tokio::test]
async fn the_request_log_names_the_client_app_filters_and_groups_by_it() {
    let env = env(&[]).await;
    let hour = env
        .app
        .clock
        .now()
        .replace_minute(0)
        .unwrap()
        .replace_second(0)
        .unwrap()
        .replace_nanosecond(0)
        .unwrap()
        - time::Duration::hours(1);
    let org: kaeso_core::id::OrgId = env.owner.org_id.parse().unwrap();
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    let five = hour + time::Duration::minutes(5);
    let from = |ua: &str| LogRow {
        user_agent: ua.into(),
        ..row(org.uuid(), project.uuid(), five, 1).0
    };
    let rows = [
        from("codex_cli_rs/0.59.0 (Mac OS 26.1.0; arm64) Ghostty/1.2.3"),
        from("codex_cli_rs/0.60.1"),
        from("OpenAI/Python 2.9.0"),
        from("Mozilla/5.0"),
        from("Studio Desktop/2.1 (macOS 26.1; arm64)"),
        from("grok-pager/1.0.116 grok-shell/1.0.116 (macos; aarch64)"),
        from(""),
        LogRow {
            source: "eval".into(),
            ..from("")
        },
    ];
    ch::insert_logs(env.app.state.clickhouse.as_ref().unwrap(), &rows)
        .await
        .unwrap();
    let count = |query: &'static str| {
        let env = &env;
        async move { logs(env, query).await["data"].as_array().unwrap().len() }
    };
    assert_eq!(count("?client=codex").await, 2);
    assert_eq!(count("?client=openai-python").await, 1);
    assert_eq!(
        count("?client=other").await,
        2,
        "user agents Kaeso doesn't know"
    );
    assert_eq!(count("?client=grok-build").await, 1);
    assert_eq!(
        count("?client=kaeso").await,
        1,
        "the request Kaeso sent itself"
    );
    let refused = env
        .app
        .get(
            &format!("{}/logs?client=vim", base(&env)),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(
        refused.status,
        StatusCode::BAD_REQUEST,
        "{:?}",
        refused.body
    );
    assert_eq!(refused.body["error"]["param"], "client");
    let python = logs(&env, "?client=openai-python").await;
    assert_eq!(python["data"][0]["client"], "openai-python");
    assert_eq!(python["data"][0]["client_version"], "2.9.0");
    let all = logs(&env, "").await;
    let mut seen: Vec<String> = all["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            format!(
                "{}|{}|{}",
                r["client"], r["client_name"], r["client_version"]
            )
        })
        .collect();
    seen.sort();
    assert_eq!(
        seen,
        [
            "\"codex\"|\"Codex\"|\"0.59.0\"",
            "\"codex\"|\"Codex\"|\"0.60.1\"",
            "\"grok-build\"|\"Grok Build\"|\"1.0.116\"",
            "\"kaeso\"|\"Kaeso\"|null",
            "\"openai-python\"|\"OpenAI Python SDK\"|\"2.9.0\"",
            "\"other\"|\"Studio Desktop\"|\"2.1\"",
            "\"other\"|null|null",
            "null|null|null"
        ]
    );

    let rfc = |t: OffsetDateTime| {
        t.format(&time::format_description::well_known::Rfc3339)
            .unwrap()
    };
    let timeline = env
        .app
        .get(
            &format!(
                "{}/usage/timeline?from={}&to={}&step=minute&group_by=client",
                base(&env),
                rfc(hour),
                rfc(hour + time::Duration::hours(1))
            ),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(timeline.status, StatusCode::OK, "{:?}", timeline.body);
    let groups: Vec<(String, u64)> = timeline.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| {
            (
                b["key"].as_str().unwrap().to_owned(),
                b["requests"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        groups,
        [
            (String::new(), 1),
            ("codex".to_owned(), 2),
            ("grok-build".to_owned(), 1),
            ("kaeso".to_owned(), 1),
            ("openai-python".to_owned(), 1),
            ("other".to_owned(), 2)
        ]
    );
}

#[tokio::test]
async fn the_log_and_its_export_say_what_each_cost_rests_on() {
    let env = env(&[]).await;
    let now = env.app.clock.now().replace_nanosecond(0).unwrap();
    let org: kaeso_core::id::OrgId = env.owner.org_id.parse().unwrap();
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    let rows: Vec<LogRow> = ["", "none", "estimated", "measured"]
        .into_iter()
        .enumerate()
        .map(|(i, basis)| LogRow {
            cost_basis: basis.into(),
            endpoint: format!("e{i}"),
            ..row(
                org.uuid(),
                project.uuid(),
                now - time::Duration::minutes(1),
                1,
            )
            .0
        })
        .collect();
    ch::insert_logs(env.app.state.clickhouse.as_ref().unwrap(), &rows)
        .await
        .unwrap();
    let mut listed: Vec<(String, String)> = logs(&env, "").await["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            (
                l["endpoint"].as_str().unwrap().to_owned(),
                l["cost_basis"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    listed.sort();
    assert_eq!(
        listed,
        [
            ("e0".to_owned(), "reported".to_owned()),
            ("e1".to_owned(), "none".to_owned()),
            ("e2".to_owned(), "estimated".to_owned()),
            ("e3".to_owned(), "measured".to_owned()),
        ]
    );

    let req = axum::http::Request::builder()
        .uri(format!("/platform/v1{}/logs/export?format=csv", base(&env)))
        .header(
            "cookie",
            format!("__Host-kaeso_session={}", env.owner.cookie),
        )
        .body(axum::body::Body::empty())
        .unwrap();
    let resp = tower::ServiceExt::oneshot(env.app.router.clone(), req)
        .await
        .unwrap();
    let csv = http_body_util::BodyExt::collect(resp.into_body())
        .await
        .unwrap()
        .to_bytes();
    let csv = std::str::from_utf8(&csv).unwrap();
    // The fields of one CSV line, quotes removed; the export quotes text that holds commas.
    let fields = |line: &str| -> Vec<String> {
        let (mut out, mut field, mut quoted) = (Vec::new(), String::new(), false);
        for c in line.chars() {
            match c {
                '"' => quoted = !quoted,
                ',' if !quoted => out.push(std::mem::take(&mut field)),
                c => field.push(c),
            }
        }
        out.push(field);
        out
    };
    let mut lines = csv.lines();
    let column = fields(lines.next().unwrap())
        .iter()
        .position(|h| h == "cost_basis")
        .unwrap();
    let mut exported: Vec<String> = lines.map(|l| fields(l)[column].clone()).collect();
    exported.sort();
    assert_eq!(
        exported,
        ["estimated", "measured", "none", "reported"],
        "{csv}"
    );
}

// Passes everything through to ClickHouse until `silent` turns true; from then on it holds every
// byte and every close in both directions, as a ClickHouse that stopped answering without closing
// anything (a hung process, a network that drops packets).
async fn clickhouse_that_stops_answering(
    listener: tokio::net::TcpListener,
    upstream: String,
    silent: tokio::sync::watch::Receiver<bool>,
) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    async fn relay(
        mut from: tokio::net::tcp::OwnedReadHalf,
        mut to: tokio::net::tcp::OwnedWriteHalf,
        silent: tokio::sync::watch::Receiver<bool>,
    ) {
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let read = from.read(&mut buf).await;
            if *silent.borrow() {
                std::future::pending::<()>().await;
            }
            let n = match read {
                Ok(0) | Err(_) => return,
                Ok(n) => n,
            };
            if to
                .write_all(buf.get(..n).unwrap_or_default())
                .await
                .is_err()
            {
                return;
            }
        }
    }
    while let Ok((client, _)) = listener.accept().await {
        let (upstream, silent) = (upstream.clone(), silent.clone());
        tokio::spawn(async move {
            let server = tokio::net::TcpStream::connect(&upstream).await.unwrap();
            let (from_client, to_client) = client.into_split();
            let (from_server, to_server) = server.into_split();
            tokio::select! {
                () = relay(from_client, to_server, silent.clone()) => {}
                () = relay(from_server, to_client, silent) => {}
            }
        });
    }
}

#[tokio::test]
async fn a_log_read_fails_within_the_read_timeout_when_clickhouse_stops_answering() {
    let proxy = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut url = url::Url::parse(&kaeso_testkit::services::clickhouse_url()).unwrap();
    let upstream = format!(
        "{}:{}",
        url.host_str().unwrap(),
        url.port_or_known_default().unwrap()
    );
    url.set_host(Some("127.0.0.1")).unwrap();
    url.set_port(Some(proxy.local_addr().unwrap().port()))
        .unwrap();
    let (silence, silent) = tokio::sync::watch::channel(false);
    let serving = tokio::spawn(clickhouse_that_stops_answering(proxy, upstream, silent));
    let env = env(&[
        ("KAESO_CLICKHOUSE_URL", url.as_str()),
        ("KAESO_CLICKHOUSE_READ_TIMEOUT", "2s"),
    ])
    .await;
    let state = &env.app.state;
    state
        .clickhouse
        .as_ref()
        .unwrap()
        .migrate(&state.pg)
        .await
        .unwrap();
    let path = format!("{}/logs", base(&env));
    let r = env.app.get(&path, &env.owner.cookie).await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    silence.send_replace(true);
    let started = std::time::Instant::now();
    let r = tokio::time::timeout(
        Duration::from_secs(30),
        env.app.get(&path, &env.owner.cookie),
    )
    .await
    .unwrap_or_else(|_| panic!("the read still waits after {:?}", started.elapsed()));
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE, "{:?}", r.body);
    assert_eq!(
        r.body["error"]["message"],
        "Request logs are unavailable right now; try again shortly."
    );
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "{:?}",
        started.elapsed()
    );
    serving.abort();
}

// A request's row waits in the gateway's memory until the next write, about a second, and for as
// long as ClickHouse is away; a deletion asked for meanwhile runs on what ClickHouse holds.
#[tokio::test]
async fn a_request_deleted_while_its_row_waits_to_be_written_stays_deleted() {
    let env = env(&[]).await;
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("claude-haiku-4-5", "Something private")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    env.app.state.in_flight.settled().await;
    assert_eq!(env.app.state.logs.len(), 1, "the row waits to be written");
    let now = env.app.state.clock.now();
    let rfc = |t: OffsetDateTime| {
        t.format(&time::format_description::well_known::Rfc3339)
            .unwrap()
    };
    let r = env
        .app
        .post(
            &format!("/orgs/{}/logs/deletions", env.owner.org_id),
            json!({ "from": rfc(now - time::Duration::hours(1)), "to": rfc(now + time::Duration::seconds(1)) }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{:?}", r.body);
    let deletions = format!("/orgs/{}/logs/deletions", env.owner.org_id);
    common::eventually("the deletion ran", || async {
        kaeso_server::services::logs::run_jobs(&env.app.state)
            .await
            .unwrap();
        env.app.get(&deletions, &env.owner.cookie).await.body["data"][0]["state"] == "done"
    })
    .await;
    flush(&env).await;
    let logged = logs(&env, "").await;
    assert_eq!(
        logged["data"].as_array().unwrap().len(),
        0,
        "the deleted request stays deleted: {logged}"
    );
}

#[tokio::test]
async fn a_request_records_the_groups_its_member_was_in_and_the_log_filters_by_one() {
    let env = env(&[]).await;
    let groups = format!("/orgs/{}/groups", env.owner.org_id);
    let mut made = Vec::new();
    for name in ["Platform", "Support"] {
        let r = env
            .app
            .post(&groups, json!({ "name": name }), Some(&env.owner.cookie))
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
        made.push(r.body["id"].as_str().unwrap().to_owned());
    }
    for group in &made {
        env.app
            .call(
                axum::http::Method::PUT,
                &format!("{groups}/{group}/members/{}", env.owner.user_id),
                None,
                Some(&env.owner.cookie),
            )
            .await
            .expect_status(StatusCode::OK);
    }
    let mut sorted = made.clone();
    sorted.sort();
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(json!({ "model": "claude-haiku-4-5", "messages": [{ "role": "user", "content": "hi" }] })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    flush(&env).await;

    let all = logs(&env, "").await;
    assert_eq!(all["data"][0]["groups"], json!(sorted), "{all:?}");
    for group in &made {
        let found = logs(&env, &format!("?group={group}")).await;
        assert_eq!(found["data"].as_array().unwrap().len(), 1, "{group}");
    }
    let other = logs(&env, "?group=grp_00000000000000000000000000").await;
    assert!(other["data"].as_array().unwrap().is_empty());
    let r = env
        .app
        .get(
            &format!("{}/logs?group=platform", base(&env)),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "group");

    let rfc = |t: OffsetDateTime| {
        t.format(&time::format_description::well_known::Rfc3339)
            .unwrap()
    };
    let now = env.app.clock.now();
    let r = env
        .app
        .get(
            &format!(
                "{}/usage/timeline?from={}&to={}&step=hour&group_by=group&top=1",
                base(&env),
                rfc(now - time::Duration::hours(1)),
                rfc(now + time::Duration::minutes(1))
            ),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let keys: Vec<&str> = r.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["key"].as_str().unwrap())
        .collect();
    assert_eq!(
        keys,
        [sorted[0].as_str()],
        "a request counts toward each of its groups; top keeps one: {:?}",
        r.body
    );

    let member = format!(
        "{}:{}",
        common::uuid(&env.owner.org_id),
        common::uuid(&env.owner.user_id)
    );
    assert!(
        env.app
            .state
            .caches
            .member_group_ids
            .keeps_warm(&member)
            .await,
        "a request after a pause would wait for the member's groups"
    );
    env.app
        .call(
            axum::http::Method::DELETE,
            &format!("{groups}/{}/members/{}", made[1], env.owner.user_id),
            None,
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(json!({ "model": "claude-haiku-4-5", "messages": [{ "role": "user", "content": "again" }] })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let after = r.header("kaeso-request-id").unwrap().to_owned();
    flush(&env).await;
    let all = logs(&env, "").await;
    let groups_of = |wanted: bool| {
        all["data"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| (row["id"] == after.as_str()) == wanted)
            .map(|row| row["groups"].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        groups_of(true),
        [json!([made[0]])],
        "the next request records a change to the member's groups: {all:?}"
    );
    assert_eq!(groups_of(false), [json!(sorted)], "{all:?}");
}

async fn on_flaky_postgres(
    capture: Option<Arc<common::v1::Capture>>,
    more: &[(&'static str, &'static str)],
) -> (common::flaky_postgres::FlakyPostgres, Env) {
    let services = kaeso_testkit::services::TestServices::start().await;
    let pg = common::flaky_postgres::FlakyPostgres::start(services.pg_url.expose_secret()).await;
    let mut extra = vec![("KAESO_POSTGRES_URL", pg.url.as_str()), common::RACING];
    extra.extend(more);
    let sink = capture.clone().map(|c| c as Arc<dyn Sink>);
    let env = common::v1::env_on(services, capture, None, sink, Some(&extra), false).await;
    let state = &env.app.state;
    let clickhouse = state.clickhouse.as_ref().unwrap();
    clickhouse.migrate(&state.pg).await.unwrap();
    (pg, env)
}

// As once the settings a gateway keeps in memory have run out: the next to ask reads PostgreSQL.
async fn forget_settings(env: &Env) {
    let project: kaeso_core::id::ProjectId = env.project.parse().unwrap();
    kaeso_server::services::logs::forget(&env.app.state, project.uuid()).await;
}

#[tokio::test]
async fn a_request_that_ends_while_postgresql_is_away_is_logged_once_it_is_back() {
    let (pg, env) = on_flaky_postgres(None, &[]).await;
    let state = &env.app.state;
    let mut gate = env.mock.gate();
    let body = messages("claude-haiku-4-5", &format!("Hello {}", gate.marker()));
    let request = call(&env, "/v1/messages", Some(&env.key), true, Some(body));
    let meanwhile = async {
        gate.next_arrival().await;
        pg.cut();
        forget_settings(&env).await;
        gate.open();
    };
    let (r, ()) = tokio::join!(request, meanwhile);
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    state.in_flight.settled().await;
    assert_eq!((state.logs.undecided(), state.logs.held()), (1, 1));
    assert!(!kaeso_server::services::logs::decide_waiting(state).await);
    assert_eq!(state.logs.held(), 1, "it waits on");
    assert_eq!(state.logs.dropped(), 0);

    pg.restore();
    common::eventually("the settings can be read again", || async {
        kaeso_server::services::logs::decide_waiting(state).await
    })
    .await;
    assert_eq!((state.logs.undecided(), state.logs.held()), (0, 1));
    flush(&env).await;
    let logged = logs(&env, "").await;
    let rows = logged["data"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{logged}");
    assert_eq!(rows[0]["has_content"], true, "with its content: {logged}");
    assert_eq!(state.logs.held(), 0);
}

#[tokio::test]
async fn at_shutdown_rows_that_can_be_written_go_out_and_the_others_have_until_the_end() {
    let (pg, env) = on_flaky_postgres(Some(Arc::default()), &[]).await;
    let state = &env.app.state;
    let body = messages("claude-haiku-4-5", "Hello");
    let r = call(&env, "/v1/messages", Some(&env.key), true, Some(body)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let id = r.header("kaeso-request-id").unwrap();
    let outcome = env.capture.recorded(id).await;
    kaeso_server::services::logs::record(state, &outcome).await;
    pg.cut();
    forget_settings(&env).await;
    kaeso_server::services::logs::record(state, &outcome).await;
    assert_eq!((state.logs.undecided(), state.logs.held()), (1, 2));

    let last = Duration::from_secs(20);
    let flushed = kaeso_server::services::logs::flush_all(state, last);
    let back = async {
        common::eventually("the row that can be written is", || async {
            state.logs.held() == 1
        })
        .await;
        assert_eq!(state.logs.undecided(), 1);
        pg.restore();
    };
    let (written, ()) = tokio::join!(flushed, back);
    assert_eq!((written, state.logs.held()), (2, 0));
}

#[tokio::test]
async fn requests_that_wait_for_their_log_settings_stay_within_the_log_buffer() {
    let (pg, env) =
        on_flaky_postgres(Some(Arc::default()), &[("KAESO_LOGS_BUFFER_SIZE", "64KiB")]).await;
    let state = &env.app.state;
    let body = messages("claude-haiku-4-5", &"x".repeat(20_000));
    let r = call(&env, "/v1/messages", Some(&env.key), true, Some(body)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    state.in_flight.settled().await;
    flush(&env).await;
    let id = r.header("kaeso-request-id").unwrap();
    let outcome = env.capture.recorded(id).await;
    pg.cut();
    for _ in 0..8 {
        forget_settings(&env).await;
        kaeso_server::services::logs::record(state, &outcome).await;
    }
    assert!(state.logs.dropped() > 0, "the oldest are dropped");
    let held = state.logs.held();
    assert!((1..8).contains(&held), "{held} wait");
    assert_eq!(held as u64 + state.logs.dropped(), 8);
}
