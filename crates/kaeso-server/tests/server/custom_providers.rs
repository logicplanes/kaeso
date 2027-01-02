#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::http::{Method, StatusCode};
use common::v1::{self, Capture, Env, call, call_app, chat, messages};
use common::{App, Owner, PASSWORD};
use kaeso_testkit::mock_provider::MockProvider;
use kaeso_testkit::services::TestServices;
use serde_json::{Value, json};

const LOOPBACK: (&str, &str) = (
    "KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS",
    "127.0.0.0/8,::1/128",
);
const LAB_SECRET: &str = "lab-test-key-0000000001";

async fn add_provider(app: &App, owner: &Owner, body: Value) -> common::Resp {
    app.post(
        &format!("/orgs/{}/custom-providers", owner.org_id),
        body,
        Some(&owner.cookie),
    )
    .await
}

async fn provider(
    app: &App,
    owner: &Owner,
    id: &str,
    base_url: &str,
    generation: &str,
    auth: &str,
) {
    let r = add_provider(
        app,
        owner,
        json!({ "id": id, "name": format!("Lab {id}"), "base_url": base_url, "auth": auth, "generation": generation }),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
}

async fn key(app: &App, owner: &Owner, provider: &str, secret: &str) {
    let r = app
        .post(
            &format!("/orgs/{}/credentials", owner.org_id),
            json!({ "provider": provider, "name": provider, "secret": secret }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
}

fn custom_model(provider: &str, model: &str, dialect: &str) -> Value {
    json!({
        "provider": provider,
        "model_id": model,
        "custom": true,
        "overrides": {
            "input_modalities": ["text"],
            "output_modalities": ["text"],
            "context_limit": 32768,
            "output_limit": 4096,
            "input_price": "0.10",
            "output_price": "0.20",
            "egress_dialect": dialect,
        },
    })
}

async fn add_model(app: &App, owner: &Owner, project: &str, body: Value) -> common::Resp {
    app.post(
        &format!("/orgs/{}/projects/{project}/models", owner.org_id),
        body,
        Some(&owner.cookie),
    )
    .await
}

async fn audit_actions(app: &App, owner: &Owner) -> Vec<Value> {
    app.get(&format!("/orgs/{}/audit-log", owner.org_id), &owner.cookie)
        .await
        .body["data"]
        .as_array()
        .unwrap()
        .clone()
}

async fn patch_if_match(
    app: &App,
    path: &str,
    body: Value,
    cookie: &str,
    tag: &str,
) -> common::Resp {
    let req = axum::http::Request::builder()
        .method(Method::PATCH)
        .uri(format!("/platform/v1{path}"))
        .header(
            axum::http::header::COOKIE,
            format!("__Host-kaeso_session={cookie}"),
        )
        .header(axum::http::header::ORIGIN, common::ORIGIN)
        .header(axum::http::header::IF_MATCH, tag)
        .header(axum::http::header::CONTENT_TYPE, "application/json")
        .body(axum::body::Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    app.raw(req).await
}

async fn env() -> Env {
    v1::env(Some(Arc::new(Capture::default())), Some(&[LOOPBACK])).await
}

async fn serve(response: String) -> (String, Arc<AtomicUsize>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let hits = Arc::new(AtomicUsize::new(0));
    let count = hits.clone();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            count.fetch_add(1, Ordering::SeqCst);
            let mut buf = vec![0u8; 1 << 16];
            let _ = socket.read(&mut buf).await;
            let _ = socket.write_all(response.as_bytes()).await;
            let _ = socket.shutdown().await;
        }
    });
    (format!("http://{addr}"), hits)
}

fn http_json(status: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn error_message(answer: &v1::Answer) -> String {
    let body = answer.json();
    body["error"]["message"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

#[tokio::test]
async fn admins_add_change_and_delete_custom_providers_with_their_own_rights_and_every_change_audited()
 {
    let s = TestServices::start().await;
    let app = App::start_with(&s, &[LOOPBACK]).await;
    let owner = app.setup().await;
    let org = owner.org_id.clone();
    let base = format!("/orgs/{org}/custom-providers");

    let created = add_provider(
        &app,
        &owner,
        json!({
            "id": "acme-vllm",
            "name": "  Acme vLLM ",
            "base_url": "http://127.0.0.1:9/serving",
            "auth": "bearer",
            "generation": "openai_chat",
            "embeddings": "openai_embeddings",
        }),
    )
    .await
    .expect_status(StatusCode::CREATED);
    assert_eq!(created.headers["etag"], "\"1\"");
    assert_eq!(
        created.body,
        json!({
            "id": "acme-vllm",
            "name": "Acme vLLM",
            "base_url": "http://127.0.0.1:9/serving",
            "auth": "bearer",
            "generation": "openai_chat",
            "more_formats": [],
            "embeddings": "openai_embeddings",
            "count_tokens": null,
            "server": null,
            "media": [],
            "decisions": null,
            "hides_built_in": null,
            "in_use": { "keys": 0, "models": 0, "projects": 0 },
            "created_by": created.body["created_by"],
            "created_at": created.body["created_at"],
            "updated_at": created.body["updated_at"],
            "revision": 1,
        })
    );
    assert_eq!(created.body["created_by"]["id"], owner.user_id);

    let listed = app
        .get(&base, &owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(listed.body["data"][0]["id"], "acme-vllm");
    let providers = app
        .get(&format!("/orgs/{org}/providers"), &owner.cookie)
        .await;
    let shown = providers.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "acme-vllm")
        .unwrap()
        .clone();
    assert_eq!(
        shown,
        json!({
            "id": "acme-vllm",
            "name": "Acme vLLM",
            "custom": true,
            "takes_key": true,
            "server": null,
            "hides_built_in": null,
            "key_page": null,
            "key_prefix": null,
            "dialects": ["openai_chat", "openai_embeddings"],
            "count_tokens": null,
            "embeddings": "openai_embeddings",
            "rerank": null,
            "account": null,
            "service_account": null,
            "account_scope": null,
            "regions": null,
            "key_endpoint": null,
            "aws": null,
            "entra_id": null,
            "model_routes": [],
        })
    );
    assert!(
        !providers.body.to_string().contains("127.0.0.1"),
        "the list never shows addresses"
    );

    let stale = patch_if_match(
        &app,
        &format!("{base}/acme-vllm"),
        json!({ "name": "Renamed" }),
        &owner.cookie,
        "\"7\"",
    )
    .await;
    assert_eq!(
        stale.status,
        StatusCode::PRECONDITION_FAILED,
        "{:?}",
        stale.body
    );
    let changed = patch_if_match(
        &app,
        &format!("{base}/acme-vllm"),
        json!({ "name": "Acme GPUs", "embeddings": null, "generation": "anthropic_messages", "count_tokens": "anthropic_messages", "auth": "x_api_key" }),
        &owner.cookie,
        "\"1\"",
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(changed.body["name"], "Acme GPUs");
    assert_eq!(changed.body["embeddings"], Value::Null);
    assert_eq!(changed.body["count_tokens"], "anthropic_messages");
    assert_eq!(changed.body["revision"], 2);
    assert_eq!(changed.headers["etag"], "\"2\"");

    let (dev, _) = common::join(
        &app,
        &owner,
        json!({ "email": "dev@example.com", "preset": "developer" }),
        "Dev",
    )
    .await;
    let (member, _) = common::join(
        &app,
        &owner,
        json!({ "email": "lin@example.com", "role": "member" }),
        "Lin",
    )
    .await;
    assert_eq!(app.get(&base, &dev).await.status, StatusCode::OK);
    let refused = app
        .post(&base, json!({ "id": "dev-own", "name": "Dev", "base_url": "https://llm.example.com", "auth": "bearer", "generation": "openai_chat" }), Some(&dev))
        .await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN, "{:?}", refused.body);
    assert!(
        refused.body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("providers.custom.manage")
    );
    assert_eq!(app.get(&base, &member).await.status, StatusCode::FORBIDDEN);
    assert_eq!(
        app.call(
            Method::DELETE,
            &format!("{base}/acme-vllm"),
            None,
            Some(&dev)
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );

    app.call(
        Method::DELETE,
        &format!("{base}/acme-vllm"),
        None,
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::NO_CONTENT);
    assert_eq!(
        app.get(&format!("{base}/acme-vllm"), &owner.cookie)
            .await
            .status,
        StatusCode::NOT_FOUND
    );

    let actions: Vec<String> = audit_actions(&app, &owner)
        .await
        .iter()
        .map(|e| e["action"].as_str().unwrap().to_owned())
        .filter(|a| a.starts_with("custom_provider."))
        .collect();
    assert_eq!(
        actions,
        [
            "custom_provider.delete",
            "custom_provider.update",
            "custom_provider.create"
        ]
    );
    let events = audit_actions(&app, &owner).await;
    let update = events
        .iter()
        .find(|e| e["action"] == "custom_provider.update")
        .unwrap();
    assert_eq!(update["target_kind"], "custom_provider");
    assert_eq!(update["target_id"], "acme-vllm");
    assert_eq!(update["before"]["name"], "Acme vLLM");
    assert_eq!(update["after"]["name"], "Acme GPUs");
    s.cleanup().await;
}

#[tokio::test]
async fn ids_and_addresses_are_checked_before_a_custom_provider_is_added() {
    let s = TestServices::start().await;
    let app = App::start_with(&s, &[LOOPBACK]).await;
    let owner = app.setup().await;
    let ok = json!({ "id": "lab", "name": "Lab", "base_url": "https://llm.example.com", "auth": "bearer", "generation": "openai_chat" });
    for (change, param, message) in [
        (
            json!({ "id": "groq" }),
            "id",
            "`groq` is a built-in provider; add its key under Provider keys, or choose another id.",
        ),
        (
            json!({ "id": "lmstudio" }),
            "id",
            "`lmstudio` is a provider listed in KPMR that Kaeso may add; choose another id.",
        ),
        (
            json!({ "id": "My_Lab" }),
            "id",
            "`id` must be lowercase letters and digits with single hyphens between them.",
        ),
        (
            json!({ "id": "a".repeat(41) }),
            "id",
            "`id` can have at most 40 characters.",
        ),
        (
            json!({ "name": " " }),
            "name",
            "The name must be 1 to 100 characters, without control characters.",
        ),
        (
            json!({ "base_url": "ftp://llm.example.com" }),
            "base_url",
            "`base_url` must start with `https://`, or `http://` for an allowed network.",
        ),
        (
            json!({ "base_url": "https://user:secret@llm.example.com" }),
            "base_url",
            "`base_url` can't hold a user name or password; add a provider key instead.",
        ),
        (
            json!({ "base_url": "https://llm.example.com/v1?key=1" }),
            "base_url",
            "`base_url` can't have a query or a fragment.",
        ),
        (
            json!({ "base_url": "http://1.1.1.1" }),
            "base_url",
            "`base_url` uses `http` for a public address; use `https`.",
        ),
        (
            json!({ "base_url": "https://169.254.169.254/latest" }),
            "base_url",
            "`base_url` points to an address this install does not allow.",
        ),
        (
            json!({ "base_url": "http://[fd00:ec2::254]" }),
            "base_url",
            "`base_url` points to an address this install does not allow.",
        ),
        (
            json!({ "count_tokens": "openai_responses" }),
            "count_tokens",
            "`count_tokens` must be `null` or the `generation` format, which must count tokens.",
        ),
        (
            json!({ "generation": "openai_embeddings" }),
            "generation",
            "`generation` must be one of `openai_chat`, `openai_responses`, `anthropic_messages`.",
        ),
        (
            json!({ "embeddings": true }),
            "embeddings",
            "`embeddings` must be one of `openai_embeddings`, `null`.",
        ),
        (
            json!({ "auth": 5 }),
            "auth",
            "`auth` must be one of `bearer`, `x_api_key`, `none`.",
        ),
    ] {
        let mut body = ok.clone();
        for (k, v) in change.as_object().unwrap() {
            body[k] = v.clone();
        }
        let r = add_provider(&app, &owner, body).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{change}: {:?}", r.body);
        assert_eq!(r.body["error"]["param"], param, "{change}");
        assert_eq!(r.body["error"]["message"], message, "{change}");
    }
    add_provider(&app, &owner, ok.clone())
        .await
        .expect_status(StatusCode::CREATED);
    let twice = add_provider(&app, &owner, ok).await;
    assert_eq!(twice.status, StatusCode::CONFLICT);
    assert_eq!(
        twice.body["error"]["message"],
        "This organization already has a custom provider `lab`."
    );
    s.cleanup().await;
}

#[tokio::test]
async fn a_name_that_resolves_to_a_private_address_is_refused_unless_the_instance_allows_it() {
    let s = TestServices::start().await;
    let closed = App::start(&s).await;
    let owner = closed.setup().await;
    let mock = MockProvider::start().await;
    let port = mock.base_url.rsplit(':').next().unwrap().to_owned();
    let itself = |host: &str| {
        format!(
            "`{host}` is Kaeso itself; enter an address that is public or in `KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS`."
        )
    };
    for (base_url, message) in [
        (format!("https://localhost:{port}"), itself("localhost")),
        (format!("http://localhost:{port}"), itself("localhost")),
        (mock.base_url.clone(), itself("127.0.0.1")),
        (
            "https://10.0.0.8".to_owned(),
            "`base_url` points to an address this install does not allow.".to_owned(),
        ),
    ] {
        let r = add_provider(
            &closed,
            &owner,
            json!({ "id": "lab", "name": "Lab", "base_url": base_url, "auth": "bearer", "generation": "openai_chat" }),
        )
        .await;
        assert_eq!(
            r.status,
            StatusCode::BAD_REQUEST,
            "{base_url}: {:?}",
            r.body
        );
        assert_eq!(r.body["error"]["message"], message);
    }
    let everything = App::start_with(
        &s,
        &[("KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS", "0.0.0.0/0,::/0")],
    )
    .await;
    let r = add_provider(
        &everything,
        &owner,
        json!({ "id": "metadata", "name": "Metadata", "base_url": "http://169.254.169.254", "auth": "none", "generation": "openai_chat" }),
    )
    .await;
    assert_eq!(
        r.status,
        StatusCode::BAD_REQUEST,
        "cloud metadata stays refused: {:?}",
        r.body
    );
    assert!(mock.received().is_empty());
    s.cleanup().await;
}

#[tokio::test]
async fn every_connection_is_checked_so_an_address_allowed_once_is_refused_once_the_instance_stops_allowing_it()
 {
    let env = env().await;
    let named = env.mock.base_url.replace("127.0.0.1", "localhost");
    provider(&env.app, &env.owner, "lab", &named, "openai_chat", "bearer").await;
    key(&env.app, &env.owner, "lab", LAB_SECRET).await;
    add_model(
        &env.app,
        &env.owner,
        &env.project,
        custom_model("lab", "llama", "openai_chat"),
    )
    .await
    .expect_status(StatusCode::CREATED);
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat("lab/llama", "hi")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let reached = env.mock.received().len();

    let strict = env.app.second_instance(&env.services).await;
    let r = call_app(
        &strict,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat("lab/llama", "hi")),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_GATEWAY, "{}", r.text());
    assert_eq!(
        error_message(&r),
        "The custom provider `lab` is at an address this install does not allow; ask its operator."
    );
    assert_eq!(
        env.mock.received().len(),
        reached,
        "nothing reached the provider"
    );
    assert_eq!(r.header("kaeso-provider"), Some("lab"));
}

#[tokio::test]
async fn a_custom_providers_redirect_is_never_followed() {
    let env = env().await;
    let target = format!("{}/v1/chat/completions", env.mock.base_url);
    let (redirecting, hits) = serve(format!(
        "HTTP/1.1 307 Temporary Redirect\r\nlocation: {target}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
    ))
    .await;
    provider(
        &env.app,
        &env.owner,
        "hop",
        &redirecting,
        "openai_chat",
        "bearer",
    )
    .await;
    key(&env.app, &env.owner, "hop", LAB_SECRET).await;
    add_model(
        &env.app,
        &env.owner,
        &env.project,
        custom_model("hop", "llama", "openai_chat"),
    )
    .await
    .expect_status(StatusCode::CREATED);
    env.mock.clear();
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat("hop/llama", "hi")),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_GATEWAY, "{}", r.text());
    assert_eq!(r.header("location"), None);
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    assert!(
        env.mock.received().is_empty(),
        "the redirect's target was never asked"
    );
}

#[tokio::test]
async fn a_request_reaches_a_custom_provider_in_each_generation_format_and_for_embeddings_and_counts()
 {
    let env = env().await;
    let (app, owner) = (&env.app, &env.owner);
    let base = env.mock.base_url.clone();
    for (id, generation, auth) in [
        ("lab-chat", "openai_chat", "bearer"),
        ("lab-responses", "openai_responses", "bearer"),
        ("lab-messages", "anthropic_messages", "x_api_key"),
    ] {
        let mut body = json!({ "id": id, "name": id, "base_url": base, "auth": auth, "generation": generation });
        if id == "lab-chat" {
            body["embeddings"] = json!("openai_embeddings");
        }
        if id == "lab-messages" {
            body["count_tokens"] = json!("anthropic_messages");
        }
        add_provider(app, owner, body)
            .await
            .expect_status(StatusCode::CREATED);
        key(app, owner, id, &format!("{LAB_SECRET}-{id}")).await;
        add_model(
            app,
            owner,
            &env.project,
            custom_model(id, "house-model", generation),
        )
        .await
        .expect_status(StatusCode::CREATED);
    }
    let mut embed = custom_model("lab-chat", "house-embed", "openai_embeddings");
    let overrides = embed["overrides"].as_object_mut().unwrap();
    overrides.remove("output_limit");
    overrides.insert("output_modalities".into(), json!(["embedding"]));
    overrides.insert("output_price".into(), json!("0"));
    add_model(app, owner, &env.project, embed)
        .await
        .expect_status(StatusCode::CREATED);

    for (model, path, anthropic, sent_to, header, secret) in [
        (
            "lab-chat/house-model",
            "/v1/chat/completions",
            false,
            "/v1/chat/completions",
            "authorization",
            "Bearer lab-test-key-0000000001-lab-chat",
        ),
        (
            "lab-chat/house-model",
            "/v1/messages",
            true,
            "/v1/chat/completions",
            "authorization",
            "Bearer lab-test-key-0000000001-lab-chat",
        ),
        (
            "lab-responses/house-model",
            "/v1/responses",
            false,
            "/v1/responses",
            "authorization",
            "Bearer lab-test-key-0000000001-lab-responses",
        ),
        (
            "lab-messages/house-model",
            "/v1/messages",
            true,
            "/v1/messages",
            "x-api-key",
            "lab-test-key-0000000001-lab-messages",
        ),
        (
            "lab-messages/house-model",
            "/v1/chat/completions",
            false,
            "/v1/messages",
            "x-api-key",
            "lab-test-key-0000000001-lab-messages",
        ),
    ] {
        env.mock.clear();
        let body = match path {
            "/v1/messages" => messages(model, "hi"),
            "/v1/responses" => json!({ "model": model, "input": "hi" }),
            _ => chat(model, "hi"),
        };
        let r = call(&env, path, Some(&env.key), anthropic, Some(body)).await;
        assert_eq!(r.status, StatusCode::OK, "{model} via {path}: {}", r.text());
        assert_eq!(
            r.header("kaeso-provider"),
            Some(model.split('/').next().unwrap())
        );
        let sent = env.mock.last().unwrap();
        assert_eq!(sent.path, sent_to, "{model} via {path}");
        assert_eq!(sent.header(header), Some(secret), "{model} via {path}");
        assert_eq!(sent.json()["model"], "house-model");
    }

    env.mock.clear();
    let r = call(
        &env,
        "/v1/embeddings",
        Some(&env.key),
        false,
        Some(json!({ "model": "lab-chat/house-embed", "input": "hi" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(env.mock.last().unwrap().path, "/v1/embeddings");

    let r = call(&env, "/v1/messages/count_tokens", Some(&env.key), true, Some(json!({ "model": "lab-messages/house-model", "messages": [{ "role": "user", "content": "hi" }] }))).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(env.mock.last().unwrap().path, "/v1/messages/count_tokens");
    let r = call(&env, "/v1/messages/count_tokens", Some(&env.key), true, Some(json!({ "model": "lab-chat/house-model", "messages": [{ "role": "user", "content": "hi" }] }))).await;
    assert!(r.estimated_count() > 0);

    let outcomes = env.outcomes().await;
    let logged: Vec<&str> = outcomes
        .iter()
        .filter_map(|o| o.custom_provider.as_deref())
        .collect();
    assert!(
        logged.contains(&"lab-chat") && logged.contains(&"lab-messages"),
        "{logged:?}"
    );
    assert!(
        outcomes
            .iter()
            .filter(|o| o.custom_provider.is_some())
            .all(|o| o.provider == Some("custom"))
    );

    let listed = call(&env, "/v1/models", Some(&env.key), false, None).await;
    let ids: Vec<String> = listed.json()["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap().to_owned())
        .collect();
    assert!(ids.contains(&"lab-chat/house-model".to_owned()), "{ids:?}");
    assert!(
        ids.contains(&"lab-chat/house-embed".to_owned()) || ids.contains(&"house-embed".to_owned()),
        "{ids:?}"
    );
}

#[tokio::test]
async fn each_model_of_one_custom_provider_is_sent_and_counted_in_its_own_format_with_one_key() {
    let env = env().await;
    let (app, owner) = (&env.app, &env.owner);
    let added = add_provider(
        app,
        owner,
        json!({
            "id": "lab", "name": "Lab", "base_url": env.mock.base_url, "auth": "bearer", "generation": "openai_chat",
            "more_formats": [
                { "format": "anthropic_messages", "count_tokens": true },
                { "format": "openai_responses", "count_tokens": false },
            ],
        }),
    )
    .await
    .expect_status(StatusCode::CREATED);
    assert_eq!(
        added.body["more_formats"],
        json!([
            { "format": "openai_responses", "count_tokens": false },
            { "format": "anthropic_messages", "count_tokens": true },
        ])
    );
    key(app, owner, "lab", LAB_SECRET).await;
    let secret = format!("Bearer {LAB_SECRET}");
    for (model, format, path) in [
        ("house-chat", "openai_chat", "/v1/chat/completions"),
        ("house-responses", "openai_responses", "/v1/responses"),
        ("house-claude", "anthropic_messages", "/v1/messages"),
    ] {
        add_model(app, owner, &env.project, custom_model("lab", model, format))
            .await
            .expect_status(StatusCode::CREATED);
        for (from, anthropic) in [("/v1/chat/completions", false), ("/v1/messages", true)] {
            env.mock.clear();
            let name = format!("lab/{model}");
            let body = if anthropic {
                messages(&name, "hi")
            } else {
                chat(&name, "hi")
            };
            let r = call(&env, from, Some(&env.key), anthropic, Some(body)).await;
            assert_eq!(r.status, StatusCode::OK, "{model} via {from}: {}", r.text());
            let sent = env.mock.last().unwrap();
            assert_eq!(sent.path, path, "{model} via {from}");
            assert_eq!(
                sent.header("authorization"),
                Some(secret.as_str()),
                "{model}"
            );
        }
    }

    let count = async |model: &str| {
        env.mock.clear();
        call(
            &env,
            "/v1/messages/count_tokens",
            Some(&env.key),
            true,
            Some(json!({ "model": model, "messages": [{ "role": "user", "content": "hi" }] })),
        )
        .await
    };
    let r = count("lab/house-claude").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(env.mock.last().unwrap().path, "/v1/messages/count_tokens");
    for model in ["lab/house-chat", "lab/house-responses"] {
        assert!(count(model).await.estimated_count() > 0, "{model}");
        assert!(env.mock.last().is_none(), "{model}");
    }
}

#[tokio::test]
async fn a_format_of_a_custom_provider_goes_only_once_no_model_is_sent_in_it() {
    let env = env().await;
    let (app, owner) = (&env.app, &env.owner);
    let path = format!("/orgs/{}/custom-providers/lab", owner.org_id);
    let change = async |body: Value| {
        app.call(Method::PATCH, &path, Some(body), Some(&owner.cookie))
            .await
    };
    let messages = json!([{ "format": "anthropic_messages", "count_tokens": false }]);
    add_provider(
        app,
        owner,
        json!({ "id": "lab", "name": "Lab", "base_url": env.mock.base_url, "auth": "bearer",
            "generation": "openai_chat", "more_formats": messages }),
    )
    .await
    .expect_status(StatusCode::CREATED);
    let mut models = Vec::new();
    for model in ["house-haiku", "house-sonnet"] {
        let added = add_model(
            app,
            owner,
            &env.project,
            custom_model("lab", model, "anthropic_messages"),
        )
        .await
        .expect_status(StatusCode::CREATED);
        models.push(added.body["id"].as_str().unwrap().to_owned());
    }
    add_model(
        app,
        owner,
        &env.project,
        custom_model("lab", "house-luna", "openai_responses"),
    )
    .await
    .expect_status(StatusCode::BAD_REQUEST);

    let kept = change(json!({ "more_formats": [] }))
        .await
        .expect_status(StatusCode::BAD_REQUEST);
    assert_eq!(kept.body["error"]["param"], "more_formats");
    assert_eq!(
        kept.body["error"]["message"],
        "Keep `anthropic_messages`: 2 models are sent in it, such as `house-haiku`."
    );
    change(json!({ "generation": "openai_responses", "more_formats": [] }))
        .await
        .expect_status(StatusCode::BAD_REQUEST);

    // The other way round, nothing goes: Messages becomes the first format and Chat stays.
    let turned = change(json!({ "generation": "anthropic_messages",
        "more_formats": [{ "format": "openai_chat", "count_tokens": false }] }))
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(turned.body["generation"], "anthropic_messages");
    assert_eq!(turned.body["more_formats"][0]["format"], "openai_chat");
    let same = change(json!({ "name": "Lab 2" }))
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(same.body["more_formats"], turned.body["more_formats"]);

    for id in &models {
        app.call(
            Method::PATCH,
            &format!(
                "/orgs/{}/projects/{}/models/{id}",
                owner.org_id, env.project
            ),
            Some(json!({ "overrides": { "egress_dialect": "openai_chat" } })),
            Some(&owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    }
    let one = change(json!({ "generation": "openai_chat", "more_formats": [] }))
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(one.body["more_formats"], json!([]));

    let refused = change(json!({ "generation": "anthropic_messages",
        "more_formats": [{ "format": "openai_chat", "count_tokens": true }] }))
    .await
    .expect_status(StatusCode::BAD_REQUEST);
    assert_eq!(
        refused.body["error"]["message"],
        "`openai_chat` counts no tokens; set its `count_tokens` to `false`."
    );
}

#[tokio::test]
async fn a_new_first_format_takes_the_models_of_the_old_one_along_in_every_project() {
    let env = env().await;
    let (app, owner) = (&env.app, &env.owner);
    let path = format!("/orgs/{}/custom-providers/lab", owner.org_id);
    add_provider(
        app,
        owner,
        json!({ "id": "lab", "name": "Lab", "base_url": env.mock.base_url, "auth": "bearer", "generation": "openai_chat",
            "embeddings": "openai_embeddings", "more_formats": [{ "format": "openai_responses", "count_tokens": false }] }),
    )
    .await
    .expect_status(StatusCode::CREATED);
    key(app, owner, "lab", LAB_SECRET).await;
    let second = app
        .post(
            &format!("/orgs/{}/projects", owner.org_id),
            json!({ "name": "Second" }),
            Some(&owner.cookie),
        )
        .await
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut embed = custom_model("lab", "house-embed", "openai_embeddings");
    let overrides = embed["overrides"].as_object_mut().unwrap();
    overrides.remove("output_limit");
    overrides.insert("output_modalities".into(), json!(["embedding"]));
    overrides.insert("output_price".into(), json!("0"));
    for (project, body) in [
        (&env.project, custom_model("lab", "house", "openai_chat")),
        (&second, custom_model("lab", "house", "openai_chat")),
        (
            &env.project,
            custom_model("lab", "house-kept", "openai_responses"),
        ),
        (&env.project, embed),
    ] {
        add_model(app, owner, project, body)
            .await
            .expect_status(StatusCode::CREATED);
    }
    let sent = async |project: &str| -> Vec<(String, String, i64)> {
        let r = app
            .get(
                &format!("/orgs/{}/projects/{project}/models", owner.org_id),
                &owner.cookie,
            )
            .await
            .expect_status(StatusCode::OK);
        let mut models: Vec<_> = r.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["provider"] == "lab")
            .map(|m| {
                let text = |name: &str| m[name].as_str().unwrap().to_owned();
                (
                    text("model_id"),
                    text("egress_dialect"),
                    m["revision"].as_i64().unwrap(),
                )
            })
            .collect();
        models.sort();
        models
    };
    // The gateway has the project's models in its cache before the change.
    let ask = async || {
        env.mock.clear();
        let r = call(
            &env,
            "/v1/chat/completions",
            Some(&env.key),
            false,
            Some(chat("lab/house", "hi")),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        env.mock.last().unwrap().path
    };
    assert_eq!(ask().await, "/v1/chat/completions");

    app.call(
        Method::PATCH,
        &path,
        Some(json!({ "generation": "anthropic_messages" })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    let model = |id: &str, format: &str, revision| (id.to_owned(), format.to_owned(), revision);
    assert_eq!(
        sent(&env.project).await,
        [
            model("house", "anthropic_messages", 2),
            model("house-embed", "openai_embeddings", 1),
            model("house-kept", "openai_responses", 1),
        ]
    );
    assert_eq!(
        sent(&second).await,
        [model("house", "anthropic_messages", 2)]
    );
    assert_eq!(ask().await, "/v1/messages");
    let moved = |entries: Vec<Value>| {
        entries
            .into_iter()
            .find(|e| e["action"] == "custom_provider.update")
            .unwrap()["after"]["moved_models"]
            .clone()
    };
    assert_eq!(moved(audit_actions(app, owner).await), 2);

    // Kept among the others, the old format keeps its models.
    app.call(
        Method::PATCH,
        &path,
        Some(json!({ "generation": "openai_chat", "more_formats": [
            { "format": "openai_responses", "count_tokens": false },
            { "format": "anthropic_messages", "count_tokens": false },
        ] })),
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(
        sent(&second).await,
        [model("house", "anthropic_messages", 2)]
    );
    assert_eq!(moved(audit_actions(app, owner).await), Value::Null);
}

#[tokio::test]
async fn a_custom_provider_that_cannot_be_reached_refuses_the_key_or_answers_unreadably_says_so() {
    let env = env().await;
    let (app, owner) = (&env.app, &env.owner);
    let closed = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        drop(l);
        format!("http://{addr}")
    };
    let (garbled, _) = serve(http_json(
        "200 OK",
        r#"{"answer": "not a chat completion"}"#,
    ))
    .await;
    provider(app, owner, "gone", &closed, "openai_chat", "bearer").await;
    provider(app, owner, "garbled", &garbled, "openai_chat", "bearer").await;
    provider(
        app,
        owner,
        "open-lab",
        &env.mock.base_url,
        "openai_chat",
        "none",
    )
    .await;
    provider(
        app,
        owner,
        "picky",
        &env.mock.base_url,
        "anthropic_messages",
        "x_api_key",
    )
    .await;
    for id in ["gone", "garbled"] {
        key(app, owner, id, LAB_SECRET).await;
    }
    let refused_key = app
        .post(
            &format!("/orgs/{}/credentials", owner.org_id),
            json!({ "provider": "open-lab", "name": "x", "secret": LAB_SECRET }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(refused_key.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        refused_key.body["error"]["message"],
        "The custom provider `open-lab` takes no key; Kaeso calls it without one."
    );
    for (id, dialect) in [
        ("gone", "openai_chat"),
        ("garbled", "openai_chat"),
        ("open-lab", "openai_chat"),
        ("picky", "anthropic_messages"),
    ] {
        add_model(app, owner, &env.project, custom_model(id, "m", dialect))
            .await
            .expect_status(StatusCode::CREATED);
    }

    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat("gone/m", "hi")),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_GATEWAY);
    assert_eq!(
        error_message(&r),
        "Kaeso cannot reach the custom provider `gone`; check its base URL."
    );

    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("garbled/m", "hi")),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_GATEWAY, "{}", r.text());
    assert_eq!(r.json()["type"], "error", "the app gets its own format");
    assert_eq!(
        error_message(&r),
        "The custom provider `garbled` answered in a form `openai_chat` cannot read; check its API format."
    );

    env.mock.clear();
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat("open-lab/m", "hi")),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_GATEWAY, "{}", r.text());
    assert_eq!(
        error_message(&r),
        "The custom provider `open-lab` asks for a key; an organization admin sets how it signs in under Providers."
    );
    assert_eq!(
        env.mock.last().unwrap().header("authorization"),
        None,
        "no key was sent"
    );

    // No key in the project is the install's problem, like a refused key, in every format.
    for (path, anthropic, body) in [
        ("/v1/messages", true, messages("picky/m", "hi")),
        ("/v1/chat/completions", false, chat("picky/m", "hi")),
        (
            "/v1/responses",
            false,
            json!({ "model": "picky/m", "input": "hi" }),
        ),
    ] {
        let r = call(&env, path, Some(&env.key), anthropic, Some(body)).await;
        assert_eq!(r.status, StatusCode::BAD_GATEWAY, "{path}: {}", r.text());
        assert_eq!(
            error_message(&r),
            "This project has no provider key for Lab picky. Ask an organization admin to add one under Providers.",
            "{path}"
        );
        assert!(!r.text().contains(&owner.org_id), "{path}: {}", r.text());
        assert!(!r.text().contains("/platform/"), "{path}: {}", r.text());
    }
    let logged = env.outcomes().await.pop().unwrap();
    assert!(
        !format!("{:?}", logged.error_message).contains(&owner.org_id),
        "{logged:?}"
    );
}

#[tokio::test]
async fn a_custom_provider_that_refuses_says_whether_it_is_the_key_the_permission_or_the_account() {
    let env = env().await;
    let (app, owner) = (&env.app, &env.owner);
    let body = |code: &str, said: &str| {
        json!({ "error": { "message": said, "type": code, "code": code } }).to_string()
    };
    let (key_line, sign_in) = (
        "ask an organization admin to check it under Providers.",
        "an organization admin sets how it signs in under Providers.",
    );
    let account = "refused this request for billing or quota reasons; ask an organization admin to check the account there.".to_owned();
    let not_listed = "did not list its models for billing reasons; check its account.";
    for (id, status, code, said, keyed, keyless, listing, keyless_listing) in [
        (
            "login",
            "401 Unauthorized",
            "invalid_api_key",
            "Upstream says no such key",
            format!("refused this project's key; {key_line}"),
            format!("asks for a key; {sign_in}"),
            "refused this project's key; check it under Providers.",
            "asks for a key; set how it signs in under Providers.",
        ),
        (
            "permission",
            "403 Forbidden",
            "permission_denied",
            "Upstream says not on this plan",
            format!(
                "doesn't allow this request with this project's key, for example for this model, plan or region; {key_line}"
            ),
            format!(
                "doesn't allow this request, for example for this model or without a key; {sign_in}"
            ),
            "doesn't let this project's key list models; type the model id.",
            "did not list its models; type the model id instead.",
        ),
        (
            "credit",
            "402 Payment Required",
            "insufficient_credit",
            "Upstream says you're out of credits",
            account.clone(),
            account.clone(),
            not_listed,
            not_listed,
        ),
        (
            "quota",
            "429 Too Many Requests",
            "insufficient_quota",
            "Upstream says the quota is used up",
            account.clone(),
            account.clone(),
            not_listed,
            not_listed,
        ),
    ] {
        let (base, _) = serve(http_json(status, &body(code, said))).await;
        for (auth, answer, offered) in [
            ("bearer", &keyed, listing),
            ("none", &keyless, keyless_listing),
        ] {
            let id = format!("{id}-{auth}");
            provider(app, owner, &id, &base, "openai_chat", auth).await;
            if auth == "bearer" {
                key(app, owner, &id, LAB_SECRET).await;
            }
            add_model(
                app,
                owner,
                &env.project,
                custom_model(&id, "m", "openai_chat"),
            )
            .await
            .expect_status(StatusCode::CREATED);
            let model = format!("{id}/m");
            for (path, anthropic, sent) in [
                ("/v1/chat/completions", false, chat(&model, "hi")),
                ("/v1/messages", true, messages(&model, "hi")),
            ] {
                let r = call(&env, path, Some(&env.key), anthropic, Some(sent)).await;
                assert_eq!(
                    r.status,
                    StatusCode::BAD_GATEWAY,
                    "{id} {path}: {}",
                    r.text()
                );
                assert_eq!(
                    error_message(&r),
                    format!("The custom provider `{id}` {answer}"),
                    "{path}"
                );
                assert!(!r.text().contains("Upstream says"), "{id}: {}", r.text());
                let logged = env.outcomes().await.pop().unwrap();
                assert!(
                    format!("{:?}", logged.error_message).contains(said),
                    "the request log keeps the provider's own words: {logged:?}"
                );
            }
            let r = app
                .get(
                    &format!(
                        "/orgs/{}/projects/{}/models/offered?provider={id}",
                        owner.org_id, env.project
                    ),
                    &owner.cookie,
                )
                .await;
            assert_eq!(r.status, StatusCode::BAD_GATEWAY, "{id}: {:?}", r.body);
            assert_eq!(
                r.body["error"]["message"],
                format!("The custom provider `{id}` {offered}")
            );
        }
    }
}

#[tokio::test]
async fn another_organization_can_neither_see_nor_call_a_custom_provider_and_may_use_the_same_id() {
    let s = TestServices::start().await;
    let mock = MockProvider::start().await;
    let other_mock = MockProvider::start().await;
    let app = App::start_with(&s, &[LOOPBACK, ("KAESO_INSTANCE_ORG_CREATION", "everyone")]).await;
    let owner = app.setup().await;
    let project = app
        .get(&format!("/orgs/{}/projects", owner.org_id), &owner.cookie)
        .await
        .body["data"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    provider(
        &app,
        &owner,
        "acme-vllm",
        &mock.base_url,
        "openai_chat",
        "bearer",
    )
    .await;
    key(&app, &owner, "acme-vllm", LAB_SECRET).await;
    add_model(
        &app,
        &owner,
        &project,
        custom_model("acme-vllm", "llama", "openai_chat"),
    )
    .await
    .expect_status(StatusCode::CREATED);

    app.post(
        "/instance/users/invites",
        json!({ "email": "bob@example.com" }),
        Some(&owner.cookie),
    )
    .await;
    app.wait_for_mail("bob@example.com", 1).await;
    let bob = app
        .post("/auth/invites/accept", json!({ "token": app.last_token("bob@example.com"), "name": "Bob", "password": PASSWORD }), None)
        .await
        .cookie()
        .unwrap();
    let bob_org = app
        .post("/me/orgs", json!({ "name": "Bob's org" }), Some(&bob))
        .await
        .expect_status(StatusCode::CREATED)
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let bob_project = common::create_project(&app, &bob_org, &bob, "Bob's project").await;
    let bob_owner = Owner {
        cookie: bob.clone(),
        user_id: String::new(),
        org_id: bob_org.clone(),
    };

    assert_eq!(
        app.get(&format!("/orgs/{}/custom-providers", owner.org_id), &bob)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        app.get(&format!("/orgs/{bob_org}/custom-providers"), &bob)
            .await
            .body["data"],
        json!([])
    );
    let providers = app.get(&format!("/orgs/{bob_org}/providers"), &bob).await;
    assert!(!providers.body.to_string().contains("acme-vllm"));
    let r = add_model(
        &app,
        &bob_owner,
        &bob_project,
        custom_model("acme-vllm", "llama", "openai_chat"),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.body["error"]["param"], "provider");
    let r = app
        .post(
            &format!("/orgs/{bob_org}/credentials"),
            json!({ "provider": "acme-vllm", "name": "x", "secret": LAB_SECRET }),
            Some(&bob),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);

    let bob_key = app
        .post(
            &format!("/orgs/{bob_org}/projects/{bob_project}/keys"),
            json!({ "name": "bob" }),
            Some(&bob),
        )
        .await
        .body["secret"]
        .as_str()
        .unwrap()
        .to_owned();
    let r = call_app(
        &app,
        "/v1/chat/completions",
        Some(&bob_key),
        false,
        Some(chat("acme-vllm/llama", "hi")),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.text());

    provider(
        &app,
        &bob_owner,
        "acme-vllm",
        &other_mock.base_url,
        "openai_chat",
        "bearer",
    )
    .await;
    key(&app, &bob_owner, "acme-vllm", "bob-test-key-00000000001").await;
    add_model(
        &app,
        &bob_owner,
        &bob_project,
        custom_model("acme-vllm", "llama", "openai_chat"),
    )
    .await
    .expect_status(StatusCode::CREATED);
    let owner_key = app
        .post(
            &format!("/orgs/{}/projects/{project}/keys", owner.org_id),
            json!({ "name": "owner" }),
            Some(&owner.cookie),
        )
        .await
        .body["secret"]
        .as_str()
        .unwrap()
        .to_owned();
    for (k, expected, other) in [
        (&bob_key, &other_mock, &mock),
        (&owner_key, &mock, &other_mock),
    ] {
        expected.clear();
        other.clear();
        let r = call_app(
            &app,
            "/v1/chat/completions",
            Some(k),
            false,
            Some(chat("acme-vllm/llama", "hi")),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        assert_eq!(expected.received().len(), 1);
        assert!(
            other.received().is_empty(),
            "each organization reaches only its own endpoint"
        );
        let sent = expected.last().unwrap();
        let secret = if k == &bob_key {
            "Bearer bob-test-key-00000000001".to_owned()
        } else {
            format!("Bearer {LAB_SECRET}")
        };
        assert_eq!(sent.header("authorization"), Some(secret.as_str()));
    }
    s.cleanup().await;
}

#[tokio::test]
async fn deleting_a_custom_provider_removes_its_keys_and_its_models_in_every_project() {
    let env = env().await;
    let (app, owner) = (&env.app, &env.owner);
    provider(
        app,
        owner,
        "lab",
        &env.mock.base_url,
        "openai_chat",
        "bearer",
    )
    .await;
    key(app, owner, "lab", LAB_SECRET).await;
    let second = app
        .post(
            &format!("/orgs/{}/projects", owner.org_id),
            json!({ "name": "Second" }),
            Some(&owner.cookie),
        )
        .await
        .body["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut entries = Vec::new();
    for p in [&env.project, &second] {
        let added = add_model(app, owner, p, custom_model("lab", "llama", "openai_chat"))
            .await
            .expect_status(StatusCode::CREATED);
        entries.push(added.body["id"].as_str().unwrap().to_owned());
    }
    let alias = app
        .post(
            &format!("/orgs/{}/projects/{}/aliases", owner.org_id, env.project),
            json!({ "name": "house", "route": { "type": "model", "model": entries[0] } }),
            Some(&owner.cookie),
        )
        .await;
    assert!(alias.status.is_success(), "{:?}", alias.body);
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat("house", "hi")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let one = app
        .get(
            &format!("/orgs/{}/custom-providers/lab", owner.org_id),
            &owner.cookie,
        )
        .await;
    assert_eq!(
        one.body["in_use"],
        json!({ "keys": 1, "models": 2, "projects": 2 })
    );

    app.call(
        Method::DELETE,
        &format!("/orgs/{}/custom-providers/lab", owner.org_id),
        None,
        Some(&owner.cookie),
    )
    .await
    .expect_status(StatusCode::NO_CONTENT);
    let keys = app
        .get(
            &format!("/orgs/{}/credentials", owner.org_id),
            &owner.cookie,
        )
        .await;
    assert!(
        !keys.body.to_string().contains("\"lab\""),
        "{:?}",
        keys.body
    );
    for p in [&env.project, &second] {
        let catalogue = app
            .get(
                &format!("/orgs/{}/projects/{p}/models", owner.org_id),
                &owner.cookie,
            )
            .await;
        assert!(!catalogue.body.to_string().contains("\"lab\""));
    }
    for model in ["house", "lab/llama"] {
        let r = call(
            &env,
            "/v1/chat/completions",
            Some(&env.key),
            false,
            Some(chat(model, "hi")),
        )
        .await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{model}: {}", r.text());
    }
    let events = audit_actions(app, owner).await;
    let deleted = events
        .iter()
        .find(|e| e["action"] == "custom_provider.delete")
        .unwrap();
    assert_eq!(deleted["after"]["removed_keys"], 1);
    assert_eq!(deleted["after"]["removed_models"], 2);
    assert_eq!(
        deleted["before"]["base_url"],
        format!("{}/", env.mock.base_url)
    );
}

#[tokio::test]
async fn a_built_in_provider_a_later_release_adds_under_an_organizations_id_stays_hidden_there() {
    let env = env().await;
    let (app, owner) = (&env.app, &env.owner);
    let own = MockProvider::start().await;
    sqlx::query(
        "INSERT INTO custom_providers (id, org_id, provider, name, base_url, auth, generation, created_by_kind) \
         VALUES (gen_random_uuid(), $1, 'groq', 'Our Groq proxy', $2, 'bearer', 'openai_chat', 'system')",
    )
    .bind(common::uuid(&owner.org_id))
    .bind(&own.base_url)
    .execute(&app.state.pg)
    .await
    .unwrap();
    for p in env
        .app
        .get(&format!("/orgs/{}/projects", owner.org_id), &owner.cookie)
        .await
        .body["data"]
        .as_array()
        .unwrap()
    {
        kaeso_server::services::catalogue::forget(
            &app.state,
            common::uuid(p["id"].as_str().unwrap()),
        )
        .await;
    }

    let providers = app
        .get(&format!("/orgs/{}/providers", owner.org_id), &owner.cookie)
        .await;
    let groq: Vec<&Value> = providers.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["id"] == "groq")
        .collect();
    assert_eq!(groq.len(), 1);
    assert_eq!(groq[0]["custom"], true);
    assert_eq!(groq[0]["hides_built_in"], "Groq");
    let listed = app
        .get(
            &format!("/orgs/{}/custom-providers", owner.org_id),
            &owner.cookie,
        )
        .await;
    assert_eq!(listed.body["data"][0]["hides_built_in"], "Groq");

    key(app, owner, "groq", LAB_SECRET).await;
    add_model(
        app,
        owner,
        &env.project,
        custom_model("groq", "llama-3.3-70b-versatile", "openai_chat"),
    )
    .await
    .expect_status(StatusCode::CREATED);
    env.mock.clear();
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat("groq/llama-3.3-70b-versatile", "hi")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        own.received().len(),
        1,
        "the organization's own endpoint answers"
    );
    assert!(
        env.mock.received().is_empty(),
        "the built-in Groq never sees the key"
    );

    let blocked = add_provider(app, owner, json!({ "id": "groq", "name": "x", "base_url": "https://x.example.com", "auth": "bearer", "generation": "openai_chat" })).await;
    assert_eq!(blocked.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn an_install_that_turns_custom_providers_off_refuses_them_without_losing_them() {
    let env = env().await;
    provider(
        &env.app,
        &env.owner,
        "lab",
        &env.mock.base_url,
        "openai_chat",
        "bearer",
    )
    .await;
    key(&env.app, &env.owner, "lab", LAB_SECRET).await;
    add_model(
        &env.app,
        &env.owner,
        &env.project,
        custom_model("lab", "llama", "openai_chat"),
    )
    .await
    .expect_status(StatusCode::CREATED);

    let off = App::start_with(
        &env.services,
        &[("KAESO_CUSTOM_PROVIDERS_ENABLED", "false")],
    )
    .await;
    let r = add_provider(&off, &env.owner, json!({ "id": "other", "name": "x", "base_url": "https://x.example.com", "auth": "bearer", "generation": "openai_chat" })).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(
        r.body["error"]["message"],
        "Custom providers are turned off on this install; ask its operator."
    );
    let providers = off
        .get(
            &format!("/orgs/{}/providers", env.owner.org_id),
            &env.owner.cookie,
        )
        .await;
    assert!(!providers.body.to_string().contains("\"lab\""));
    assert_eq!(
        off.get(
            &format!("/orgs/{}/custom-providers", env.owner.org_id),
            &env.owner.cookie
        )
        .await
        .body["data"][0]["id"],
        "lab"
    );
    let catalogue = off
        .get(
            &format!("/orgs/{}/projects/{}/models", env.owner.org_id, env.project),
            &env.owner.cookie,
        )
        .await;
    assert_eq!(catalogue.status, StatusCode::OK, "{:?}", catalogue.body);
    env.mock.clear();
    let r = call_app(
        &off,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat("lab/llama", "hi")),
    )
    .await;
    assert_eq!(r.status, StatusCode::INTERNAL_SERVER_ERROR, "{}", r.text());
    assert_eq!(
        error_message(&r),
        "Custom providers are turned off on this install, so `lab` cannot be called."
    );
    assert!(env.mock.received().is_empty());
}

#[tokio::test]
async fn a_custom_providers_model_listing_offers_model_ids_to_add() {
    let env = env().await;
    provider(
        &env.app,
        &env.owner,
        "lab",
        &env.mock.base_url,
        "openai_chat",
        "bearer",
    )
    .await;
    let base = format!(
        "/orgs/{}/projects/{}/models/offered",
        env.owner.org_id, env.project
    );
    let r = env
        .app
        .get(&format!("{base}?provider=lab"), &env.owner.cookie)
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{:?}", r.body);
    assert_eq!(
        r.body["error"]["message"],
        "No provider key for Lab lab is set up for this project; an org admin can add one."
    );
    key(&env.app, &env.owner, "lab", LAB_SECRET).await;
    let r = env
        .app
        .get(&format!("{base}?provider=lab"), &env.owner.cookie)
        .await
        .expect_status(StatusCode::OK);
    let ids: Vec<&str> = r.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["model_id"].as_str().unwrap())
        .collect();
    assert!(!ids.is_empty() && ids.is_sorted(), "{ids:?}");
    assert_eq!(env.mock.last().unwrap().path, "/v1/models");
    let first = ids[0].to_owned();
    add_model(
        &env.app,
        &env.owner,
        &env.project,
        custom_model("lab", &first, "openai_chat"),
    )
    .await
    .expect_status(StatusCode::CREATED);
    let again = env
        .app
        .get(&format!("{base}?provider=lab"), &env.owner.cookie)
        .await;
    assert!(again.body["data"][0]["catalogue_model_id"].is_string());
    let builtin = env
        .app
        .get(&format!("{base}?provider=openai"), &env.owner.cookie)
        .await;
    assert_eq!(builtin.status, StatusCode::BAD_REQUEST);

    let r = add_model(
        &env.app,
        &env.owner,
        &env.project,
        json!({ "provider": "lab", "model_id": "plain" }),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        r.body["error"]["message"],
        "`lab` is a custom provider; send `custom: true` with the model's values."
    );
    let r = env
        .app
        .post(
            &format!(
                "/orgs/{}/projects/{}/models/batch",
                env.owner.org_id, env.project
            ),
            json!({ "provider": "lab", "all_current": true }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    OpenAi,
    Anthropic,
    // Anthropic's form for a request with its headers, this listing in OpenAI's for any other.
    Both(&'static str),
    // The same behind a cache that gives an address the form it was first asked for in.
    Cached(&'static str),
    Unlisted,
    Page,
}

#[derive(Clone, Copy, PartialEq)]
enum Takes {
    Bearer,
    XApiKey,
    Either,
    // Bearer everywhere, `x-api-key` on the listing and Messages alone.
    XApiKeyOnMessages,
    Nothing,
}

type Seen = Arc<std::sync::Mutex<Vec<(String, String, Vec<u8>)>>>;

#[derive(Clone)]
struct Lab {
    shape: Shape,
    takes: Takes,
    public_listing: bool,
    routes: &'static [&'static str],
    seen: Seen,
    cache: Arc<std::sync::Mutex<std::collections::HashMap<String, bool>>>,
}

const OPENAI_MODELS: &str = r#"{"object":"list","data":[
    {"id":"meta-llama/Llama-3.3-70B-Instruct","object":"model","created":1730000000,"owned_by":"vllm","max_model_len":131072},
    {"id":"Snowflake/snowflake-arctic-embed-l-v2.0","object":"model","created":1730000000,"owned_by":"vllm"}]}"#;

const ANTHROPIC_MODELS: &str = r#"{"data":[
    {"id":"lab-sonnet","type":"model","display_name":"Lab Sonnet","created_at":"2025-05-14T00:00:00Z","max_input_tokens":200000,"max_tokens":64000}],
    "has_more":false,"first_id":"lab-sonnet","last_id":"lab-sonnet"}"#;

const BOTH_MODELS: &str = r#"{"data":[
    {"id":"lab-chat","type":"model","display_name":"Lab Chat","created_at":"2025-05-14T00:00:00Z"},
    {"id":"lab-embed","type":"model","display_name":"Lab Embed","created_at":"2025-05-14T00:00:00Z"},
    {"id":"lab-whisper","type":"model","display_name":"Lab Whisper","created_at":"2025-05-14T00:00:00Z"},
    {"id":"lab-image","type":"model","display_name":"Lab Image","created_at":"2025-05-14T00:00:00Z"},
    {"id":"lab-sonnet","type":"model","display_name":"Lab Sonnet","created_at":"2025-05-14T00:00:00Z","max_input_tokens":200000,"max_tokens":64000}],
    "has_more":false,"first_id":"lab-chat","last_id":"lab-sonnet"}"#;

async fn lab_answer(
    lab: Lab,
    method: axum::http::Method,
    uri: axum::http::Uri,
    headers: axum::http::HeaderMap,
    body: axum::body::Bytes,
) -> (StatusCode, [(&'static str, &'static str); 1], String) {
    use axum::http::Method as M;
    let path = uri.path().to_owned();
    lab.seen
        .lock()
        .unwrap()
        .push((method.to_string(), path.clone(), body.to_vec()));
    let bearer = headers.get("authorization").and_then(|v| v.to_str().ok())
        == Some(format!("Bearer {LAB_SECRET}").as_str());
    let x_api_key = headers.get("x-api-key").and_then(|v| v.to_str().ok()) == Some(LAB_SECRET);
    let allowed = match lab.takes {
        Takes::Bearer => bearer,
        Takes::XApiKey => x_api_key,
        Takes::Either => bearer || x_api_key,
        Takes::XApiKeyOnMessages => {
            bearer || (x_api_key && (path == "/v1/models" || path.starts_with("/v1/messages")))
        }
        Takes::Nothing => true,
    };
    if lab.routes.contains(&format!("hangs:{path}").as_str()) {
        std::future::pending::<()>().await;
    }
    let json = [("content-type", "application/json")];
    if lab.shape == Shape::Page {
        return (
            StatusCode::OK,
            [("content-type", "text/html")],
            "<html>Welcome</html>".into(),
        );
    }
    let listing = method == axum::http::Method::GET && path == "/v1/models";
    if !allowed && !(lab.public_listing && listing) {
        return (
            StatusCode::UNAUTHORIZED,
            json,
            r#"{"error":{"message":"Invalid API key","type":"authentication_error"}}"#.into(),
        );
    }
    match (method, path.as_str()) {
        (M::GET, "/v1/models") => match lab.shape {
            Shape::OpenAi => (StatusCode::OK, json, OPENAI_MODELS.into()),
            Shape::Anthropic => (StatusCode::OK, json, ANTHROPIC_MODELS.into()),
            Shape::Both(_) if headers.contains_key("anthropic-version") => {
                (StatusCode::OK, json, BOTH_MODELS.into())
            }
            Shape::Both(openai) => (StatusCode::OK, json, openai.into()),
            Shape::Cached(openai) => {
                let asked = headers.contains_key("anthropic-version");
                let mut cache = lab.cache.lock().unwrap();
                let anthropic = *cache.entry(uri.to_string()).or_insert(asked);
                let list = if anthropic { BOTH_MODELS } else { openai };
                (StatusCode::OK, json, list.into())
            }
            Shape::Unlisted | Shape::Page => (StatusCode::NOT_FOUND, json, "{}".into()),
        },
        (M::POST, p) if lab.routes.contains(&p) => (
            StatusCode::BAD_REQUEST,
            json,
            r#"{"error":{"message":"Field required: model","type":"invalid_request_error"}}"#
                .into(),
        ),
        _ => (
            StatusCode::NOT_FOUND,
            json,
            r#"{"detail":"Not Found"}"#.into(),
        ),
    }
}

async fn lab(shape: Shape, takes: Takes, routes: &'static [&'static str]) -> (String, Lab) {
    serve_lab(shape, takes, false, routes).await
}

async fn public_lab(shape: Shape, takes: Takes, routes: &'static [&'static str]) -> (String, Lab) {
    serve_lab(shape, takes, true, routes).await
}

async fn serve_lab(
    shape: Shape,
    takes: Takes,
    public_listing: bool,
    routes: &'static [&'static str],
) -> (String, Lab) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let state = Lab {
        shape,
        takes,
        public_listing,
        routes,
        seen: Arc::default(),
        cache: Arc::default(),
    };
    let served = state.clone();
    let router = axum::Router::new().fallback(move |method, uri, headers, body| {
        lab_answer(served.clone(), method, uri, headers, body)
    });
    tokio::spawn(async move { axum::serve(listener, router).await });
    (format!("127.0.0.1:{}", addr.port()), state)
}

async fn detect(app: &App, owner: &Owner, body: Value) -> common::Resp {
    app.post(
        &format!("/orgs/{}/custom-provider-detection", owner.org_id),
        body,
        Some(&owner.cookie),
    )
    .await
}

#[tokio::test]
async fn kaeso_detects_an_openai_compatible_server_from_its_base_url_and_key() {
    let s = TestServices::start().await;
    let app = App::start_with(&s, &[LOOPBACK]).await;
    let owner = app.setup().await;
    let (host, lab) = lab(
        Shape::OpenAi,
        Takes::Bearer,
        &["/v1/chat/completions", "/v1/embeddings"],
    )
    .await;

    let found = detect(
        &app,
        &owner,
        json!({ "base_url": format!("http://{host}/v1/"), "key": LAB_SECRET }),
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(
        found.body,
        json!({
            "base_url": format!("http://{host}/"),
            "name": "vLLM",
            "id": "vllm",
            "auth": "bearer",
            "generation": "openai_chat",
            "more_formats": [],
            "embeddings": "openai_embeddings",
            "count_tokens": null,
            "server": "vllm",
            "media": ["transcriptions"],
            "models": [
                { "model_id": "Snowflake/snowflake-arctic-embed-l-v2.0", "context_limit": null, "output_limit": null },
                { "model_id": "meta-llama/Llama-3.3-70B-Instruct", "context_limit": 131072, "output_limit": null },
            ],
        })
    );
    let seen = lab.seen.lock().unwrap().clone();
    assert!(
        seen.iter()
            .all(|(method, _, body)| method == "GET" || body.as_slice() == b"{}"),
        "every probe sends an empty body, so nothing is generated: {seen:?}"
    );
    assert!(!found.body.to_string().contains(LAB_SECRET));

    add_provider(
        &app,
        &owner,
        json!({
            "id": found.body["id"], "name": found.body["name"], "base_url": format!("http://{host}/v1"),
            "auth": found.body["auth"], "generation": found.body["generation"], "embeddings": found.body["embeddings"],
        }),
    )
    .await
    .expect_status(StatusCode::CREATED);
    let again = detect(
        &app,
        &owner,
        json!({ "base_url": format!("http://{host}"), "key": LAB_SECRET }),
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(
        again.body["id"], "vllm-2",
        "the id the org already has is skipped"
    );
    let listed = app
        .get(
            &format!("/orgs/{}/custom-providers", owner.org_id),
            &owner.cookie,
        )
        .await;
    assert_eq!(
        listed.body["data"][0]["base_url"],
        format!("http://{host}/"),
        "a base URL that ends in `/v1` loses it when the provider is added"
    );
}

#[tokio::test]
async fn kaeso_detects_anthropic_and_responses_servers_and_their_token_counting() {
    let s = TestServices::start().await;
    let app = App::start_with(&s, &[LOOPBACK]).await;
    let owner = app.setup().await;

    for takes in [Takes::XApiKey, Takes::Either] {
        let (host, _) = lab(
            Shape::Anthropic,
            takes,
            &["/v1/messages", "/v1/messages/count_tokens"],
        )
        .await;
        let found = detect(
            &app,
            &owner,
            json!({ "base_url": format!("http://{host}/v1/messages"), "key": LAB_SECRET }),
        )
        .await
        .expect_status(StatusCode::OK);
        assert_eq!(found.body["base_url"], format!("http://{host}/"));
        assert_eq!(found.body["auth"], "x_api_key");
        assert_eq!(found.body["generation"], "anthropic_messages");
        assert_eq!(found.body["count_tokens"], "anthropic_messages");
        assert_eq!(found.body["embeddings"], Value::Null);
        assert_eq!(
            found.body["models"],
            json!([{ "model_id": "lab-sonnet", "context_limit": 200000, "output_limit": 64000 }])
        );
    }

    let (host, _) = lab(
        Shape::OpenAi,
        Takes::Bearer,
        &["/v1/responses", "/v1/responses/input_tokens"],
    )
    .await;
    let found = detect(
        &app,
        &owner,
        json!({ "base_url": format!("http://{host}"), "key": LAB_SECRET }),
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(found.body["generation"], "openai_responses");
    assert_eq!(found.body["count_tokens"], "openai_responses");
    assert_eq!(found.body["embeddings"], Value::Null);
}

#[tokio::test]
async fn a_gateway_that_lists_in_both_forms_gets_messages_unless_it_says_a_model_takes_only_chat() {
    const SAYS_ONLY_CHAT: &str = r#"{"object":"list","data":[
        {"id":"lab-chat","object":"model","created":1,"owned_by":"lab","context_length":400000,"supported_endpoint_types":["openai","openai-response"]},
        {"id":"lab-embed","object":"model","created":1,"owned_by":"lab","supported_endpoint_types":["embeddings"]},
        {"id":"lab-sonnet","object":"model","created":1,"owned_by":"lab","context_length":1,"supported_endpoint_types":["anthropic","openai"]}]}"#;
    const SAYS_BOTH: &str = r#"{"object":"list","data":[
        {"id":"lab-chat","object":"model","created":1,"owned_by":"lab","context_length":400000,"supported_endpoint_types":["anthropic","openai"]},
        {"id":"lab-embed","object":"model","created":1,"owned_by":"lab","supported_endpoint_types":["openai"]},
        {"id":"lab-whisper","object":"model","created":1,"owned_by":"lab","supported_endpoint_types":["openai"]},
        {"id":"lab-image","object":"model","created":1,"owned_by":"lab","supported_endpoint_types":["image-generation","openai"]},
        {"id":"lab-unlisted","object":"model","created":1,"owned_by":"lab","supported_endpoint_types":["openai"]}]}"#;
    const SAYS_NOTHING: &str = r#"{"object":"list","data":[
        {"id":"lab-chat","object":"model","created":1,"owned_by":"lab","context_length":400000}]}"#;
    const SAYS_EITHER: &str = r#"{"object":"list","data":[
        {"id":"lab-chat","object":"model","created":1,"owned_by":"lab","context_length":400000,"supported_endpoint_types":["openai"]},
        {"id":"lab-sonnet","object":"model","created":1,"owned_by":"lab","supported_endpoint_types":["anthropic"]}]}"#;
    const BOTH_ROUTES: &[&str] = &["/v1/chat/completions", "/v1/messages"];
    let s = TestServices::start().await;
    let app = App::start_with(&s, &[LOOPBACK]).await;
    let owner = app.setup().await;

    for (case, openai, routes, fixed, generation, auth) in [
        (
            "one takes only chat",
            SAYS_ONLY_CHAT,
            BOTH_ROUTES,
            None,
            "openai_chat",
            "bearer",
        ),
        (
            "all take both",
            SAYS_BOTH,
            BOTH_ROUTES,
            None,
            "anthropic_messages",
            "x_api_key",
        ),
        (
            "it doesn't say",
            SAYS_NOTHING,
            BOTH_ROUTES,
            None,
            "anthropic_messages",
            "x_api_key",
        ),
        (
            "no format fits all",
            SAYS_EITHER,
            BOTH_ROUTES,
            None,
            "anthropic_messages",
            "x_api_key",
        ),
        (
            "it has no chat",
            SAYS_ONLY_CHAT,
            &["/v1/messages"],
            None,
            "anthropic_messages",
            "x_api_key",
        ),
        (
            "the format is given",
            SAYS_ONLY_CHAT,
            BOTH_ROUTES,
            Some("anthropic_messages"),
            "anthropic_messages",
            "x_api_key",
        ),
    ] {
        let (host, _) = lab(Shape::Both(openai), Takes::Either, routes).await;
        let mut body = json!({ "base_url": format!("http://{host}"), "key": LAB_SECRET });
        if let Some(g) = fixed {
            body["generation"] = json!(g);
        }
        let found = detect(&app, &owner, body)
            .await
            .expect_status(StatusCode::OK);
        assert_eq!(found.body["generation"], generation, "{case}");
        assert_eq!(found.body["auth"], auth, "{case}");
        assert_eq!(
            found.body["models"],
            json!([
                { "model_id": "lab-chat", "context_limit": 400000, "output_limit": null },
                { "model_id": "lab-embed", "context_limit": null, "output_limit": null },
                { "model_id": "lab-image", "context_limit": null, "output_limit": null },
                { "model_id": "lab-sonnet", "context_limit": 200000, "output_limit": 64000 },
                { "model_id": "lab-whisper", "context_limit": null, "output_limit": null },
            ]),
            "{case}: each limit from the form that names it, Anthropic's first"
        );
    }
}

#[tokio::test]
async fn kaeso_detects_every_format_a_server_answers_and_checks_the_ones_it_is_given() {
    let s = TestServices::start().await;
    let app = App::start_with(&s, &[LOOPBACK]).await;
    let owner = app.setup().await;
    let (host, _) = lab(
        Shape::OpenAi,
        Takes::Bearer,
        &[
            "/v1/chat/completions",
            "/v1/messages",
            "/v1/messages/count_tokens",
        ],
    )
    .await;
    let ask = |more: Option<Value>| {
        let mut body = json!({ "base_url": format!("http://{host}"), "key": LAB_SECRET });
        if let Some(more) = more {
            body["more_formats"] = more;
        }
        body
    };
    let found = detect(&app, &owner, ask(None))
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(found.body["generation"], "openai_chat");
    assert_eq!(found.body["count_tokens"], Value::Null);
    let all = json!([{ "format": "anthropic_messages", "count_tokens": true }]);
    assert_eq!(found.body["more_formats"], all);

    let given = json!([{ "format": "anthropic_messages", "count_tokens": false }]);
    let found = detect(&app, &owner, ask(Some(given.clone())))
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(found.body["more_formats"], given);
    let missing = detect(
        &app,
        &owner,
        ask(Some(
            json!([{ "format": "openai_responses", "count_tokens": true }]),
        )),
    )
    .await
    .expect_status(StatusCode::BAD_REQUEST);
    assert_eq!(missing.body["error"]["param"], "more_formats");
    assert_eq!(
        missing.body["error"]["message"],
        "The server has no `/v1/responses`; turn that API format off."
    );
}

#[tokio::test]
async fn a_server_that_hangs_on_a_path_it_does_not_know_is_found_in_time() {
    let s = TestServices::start().await;
    let app = App::start_with(&s, &[LOOPBACK]).await;
    let owner = app.setup().await;
    let (host, lab) = lab(
        Shape::OpenAi,
        Takes::Bearer,
        &[
            "/v1/chat/completions",
            "/v1/responses",
            "hangs:/v1/messages",
            "hangs:/v1/messages/count_tokens",
        ],
    )
    .await;
    let started = std::time::Instant::now();
    let found = detect(
        &app,
        &owner,
        json!({ "base_url": format!("http://{host}"), "key": LAB_SECRET }),
    )
    .await
    .expect_status(StatusCode::OK);
    assert!(
        started.elapsed() < std::time::Duration::from_secs(25),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(found.body["generation"], "openai_chat");
    let responses = json!([{ "format": "openai_responses", "count_tokens": false }]);
    assert_eq!(found.body["more_formats"], responses);

    // A list that names a format many times asks the server once.
    lab.seen.lock().unwrap().clear();
    detect(
        &app,
        &owner,
        json!({ "base_url": format!("http://{host}"), "key": LAB_SECRET, "generation": "openai_chat",
            "more_formats": vec![responses[0].clone(); 500] }),
    )
    .await
    .expect_status(StatusCode::OK);
    let asked = lab.seen.lock().unwrap().clone();
    assert_eq!(
        asked
            .iter()
            .filter(|(_, p, _)| p == "/v1/responses")
            .count(),
        1
    );
}

#[tokio::test]
async fn a_gateway_that_takes_x_api_key_on_messages_alone_is_called_with_bearer_for_all_its_formats()
 {
    const LISTED: &str = r#"{"object":"list","data":[{"id":"lab-sonnet","object":"model","created":1,"owned_by":"lab"}]}"#;
    let s = TestServices::start().await;
    let app = App::start_with(&s, &[LOOPBACK]).await;
    let owner = app.setup().await;
    for (routes, auth, more) in [
        (
            &["/v1/messages", "/v1/chat/completions"][..],
            "bearer",
            json!([{ "format": "openai_chat", "count_tokens": false }]),
        ),
        (&["/v1/messages"][..], "x_api_key", json!([])),
    ] {
        let (host, _) = lab(Shape::Both(LISTED), Takes::XApiKeyOnMessages, routes).await;
        let found = detect(
            &app,
            &owner,
            json!({ "base_url": format!("http://{host}"), "key": LAB_SECRET }),
        )
        .await
        .expect_status(StatusCode::OK);
        assert_eq!(found.body["generation"], "anthropic_messages");
        assert_eq!(found.body["auth"], auth);
        assert_eq!(found.body["more_formats"], more);
    }
}

#[tokio::test]
async fn a_server_without_a_model_listing_or_a_key_is_found_by_its_routes_over_plain_http() {
    let s = TestServices::start().await;
    let app = App::start_with(&s, &[LOOPBACK]).await;
    let owner = app.setup().await;

    let (host, _) = lab(Shape::Unlisted, Takes::Nothing, &["/v1/chat/completions"]).await;
    let found = detect(&app, &owner, json!({ "base_url": host.clone() }))
        .await
        .expect_status(StatusCode::OK);
    assert_eq!(
        found.body["base_url"],
        format!("http://{host}/"),
        "plain http once https fails"
    );
    assert_eq!(found.body["auth"], "none");
    assert_eq!(found.body["generation"], "openai_chat");
    assert_eq!(found.body["models"], Value::Null);

    let (host, _) = lab(Shape::Unlisted, Takes::XApiKey, &["/v1/messages"]).await;
    let found = detect(
        &app,
        &owner,
        json!({ "base_url": format!("http://{host}"), "key": LAB_SECRET }),
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(found.body["auth"], "x_api_key");
    assert_eq!(found.body["generation"], "anthropic_messages");
    assert_eq!(found.body["count_tokens"], Value::Null);
}

#[tokio::test]
async fn a_server_that_lists_its_models_to_anyone_still_has_its_key_checked_on_generation() {
    let s = TestServices::start().await;
    let app = App::start_with(&s, &[LOOPBACK]).await;
    let owner = app.setup().await;
    let (openai, _) = public_lab(Shape::OpenAi, Takes::Bearer, &["/v1/chat/completions"]).await;
    let (anthropic, _) = public_lab(Shape::Anthropic, Takes::Bearer, &["/v1/messages"]).await;
    let openai = format!("http://{openai}");
    let anthropic = format!("http://{anthropic}");

    for (body, message) in [
        (
            json!({ "base_url": openai, "key": "sk-wrong-key-0000000000" }),
            "The server refused the key; check it or choose another way to send it.",
        ),
        (
            json!({ "base_url": openai }),
            "The server asks for a key; enter the key it takes.",
        ),
        (
            json!({ "base_url": anthropic, "key": "sk-wrong-key-0000000000" }),
            "The server refused the key; check it or choose another way to send it.",
        ),
    ] {
        let r = detect(&app, &owner, body.clone()).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{body}: {:?}", r.body);
        assert_eq!(r.body["error"]["param"], "key", "{body}");
        assert_eq!(r.body["error"]["message"], message, "{body}");
    }

    for (base_url, generation) in [(&openai, "openai_chat"), (&anthropic, "anthropic_messages")] {
        let found = detect(
            &app,
            &owner,
            json!({ "base_url": base_url, "key": LAB_SECRET }),
        )
        .await
        .expect_status(StatusCode::OK);
        assert_eq!(found.body["auth"], "bearer", "{base_url}");
        assert_eq!(found.body["generation"], generation, "{base_url}");
    }
}

#[tokio::test]
async fn detection_checks_the_settings_it_is_given_and_says_what_to_fix() {
    let s = TestServices::start().await;
    let app = App::start_with(&s, &[LOOPBACK]).await;
    let owner = app.setup().await;
    let (openai, _) = lab(Shape::OpenAi, Takes::Bearer, &["/v1/chat/completions"]).await;
    let (page, _) = lab(Shape::Page, Takes::Nothing, &[]).await;
    let (bare, _) = lab(Shape::Unlisted, Takes::Nothing, &[]).await;
    let closed = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        drop(l);
        format!("http://127.0.0.1:{port}")
    };
    let openai = format!("http://{openai}");

    let checked = detect(
        &app,
        &owner,
        json!({ "base_url": openai, "key": LAB_SECRET, "auth": "bearer", "generation": "openai_chat", "embeddings": null }),
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(checked.body["generation"], "openai_chat");
    assert_eq!(checked.body["embeddings"], Value::Null);

    for (body, param, message) in [
        (
            json!({ "base_url": openai, "key": "sk-wrong-key-0000000000" }),
            "key",
            "The server refused the key; check it or choose another way to send it.",
        ),
        (
            json!({ "base_url": openai, "key": LAB_SECRET, "auth": "x_api_key" }),
            "auth",
            "The server refused the key; check it or choose another way to send it.",
        ),
        (
            json!({ "base_url": openai }),
            "key",
            "The server asks for a key; enter the key it takes.",
        ),
        (
            json!({ "base_url": openai, "auth": "bearer" }),
            "key",
            "The server asks for a key; enter the key it takes.",
        ),
        (
            json!({ "base_url": openai, "key": LAB_SECRET, "generation": "anthropic_messages" }),
            "generation",
            "The server has no `/v1/messages`; choose another API format.",
        ),
        (
            json!({ "base_url": openai, "key": LAB_SECRET, "embeddings": "openai_embeddings" }),
            "embeddings",
            "The server has no `/v1/embeddings`; turn embeddings off.",
        ),
        (
            json!({ "base_url": openai, "key": LAB_SECRET, "generation": "openai_responses", "count_tokens": "openai_responses" }),
            "generation",
            "The server has no `/v1/responses`; choose another API format.",
        ),
        (
            json!({ "base_url": openai, "key": LAB_SECRET, "count_tokens": "anthropic_messages" }),
            "count_tokens",
            "`count_tokens` must be `null` or the `generation` format, which must count tokens.",
        ),
        (
            json!({ "base_url": format!("http://{page}") }),
            "base_url",
            "`base_url` answers, but not in an API format Kaeso speaks; check the address.",
        ),
        (
            json!({ "base_url": format!("http://{bare}") }),
            "base_url",
            "Kaeso found no API at `base_url`; give the address that comes before `/v1`.",
        ),
        (
            json!({ "base_url": closed }),
            "base_url",
            "Kaeso can't reach `base_url`; check the address and that the server runs.",
        ),
        (
            json!({ "base_url": "ftp://llm.example.com" }),
            "base_url",
            "`base_url` must start with `https://`, or `http://` for an allowed network.",
        ),
    ] {
        let r = detect(&app, &owner, body.clone()).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{body}: {:?}", r.body);
        assert_eq!(r.body["error"]["param"], param, "{body}");
        assert_eq!(r.body["error"]["message"], message, "{body}");
    }

    let other = TestServices::start().await;
    let strict = App::start(&other).await;
    let owner = strict.setup().await;
    let r = detect(
        &strict,
        &owner,
        json!({ "base_url": openai, "key": LAB_SECRET }),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(
        r.body["error"]["message"],
        "`127.0.0.1` is Kaeso itself; enter an address that is public or in `KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS`."
    );
}

#[tokio::test]
async fn a_kaeso_on_somebodys_own_computer_says_how_to_reach_the_servers_there() {
    let s = TestServices::start().await;
    let app = App::start_with(&s, &[("KAESO_UPDATES_INSTALLED_WITH", "local")]).await;
    let owner = app.setup().await;
    for (typed, then) in [
        (
            "http://127.0.0.1:1234",
            "enter `http://host.docker.internal:1234`",
        ),
        ("localhost:1234", "enter `host.docker.internal:1234`"),
        ("http://host.docker.internal:1234", "try again"),
    ] {
        let r = detect(&app, &owner, json!({ "base_url": typed })).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{typed}: {:?}", r.body);
        assert_eq!(r.body["error"]["param"], "base_url", "{typed}");
        assert_eq!(
            r.body["error"]["message"],
            format!(
                "Let Kaeso reach this computer's servers with `kaeso local servers on`, then {then}."
            ),
            "{typed}"
        );
        assert_eq!(r.body["error"]["host"], Value::Null, "{typed}");
    }
}

#[tokio::test]
async fn offered_models_come_with_the_limits_and_capabilities_kaeso_found_and_prices_only_for_server_software()
 {
    let env = env().await;
    let (host, _) = lab(Shape::OpenAi, Takes::Bearer, &["/v1/chat/completions"]).await;
    provider(
        &env.app,
        &env.owner,
        "lab",
        &format!("http://{host}"),
        "openai_chat",
        "bearer",
    )
    .await;
    key(&env.app, &env.owner, "lab", LAB_SECRET).await;
    let r = env
        .app
        .get(
            &format!(
                "/orgs/{}/projects/{}/models/offered?provider=lab",
                env.owner.org_id, env.project
            ),
            &env.owner.cookie,
        )
        .await
        .expect_status(StatusCode::OK);
    let llama = r.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["model_id"] == "meta-llama/Llama-3.3-70B-Instruct")
        .unwrap()
        .clone();
    let detected = &llama["detected"];
    assert_eq!(
        detected["context_limit"], 131072,
        "the listing's own limit wins"
    );
    assert_eq!(detected["tool_call"], true, "KPMR knows the model");
    assert_eq!(detected["input_modalities"], json!(["text"]));
    for price in [
        "input_price",
        "output_price",
        "cache_read_price",
        "cache_write_price",
    ] {
        assert!(detected.get(price).is_none(), "{price}: {detected}");
    }
    let unknown = r.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["model_id"] == "Snowflake/snowflake-arctic-embed-l-v2.0")
        .unwrap()
        .clone();
    assert_eq!(unknown["detected"], json!({}), "{unknown}");

    patch_if_match(
        &env.app,
        &format!("/orgs/{}/custom-providers/lab", env.owner.org_id),
        json!({ "server": "vllm" }),
        &env.owner.cookie,
        "\"1\"",
    )
    .await
    .expect_status(StatusCode::OK);
    let r = env
        .app
        .get(
            &format!(
                "/orgs/{}/projects/{}/models/offered?provider=lab",
                env.owner.org_id, env.project
            ),
            &env.owner.cookie,
        )
        .await
        .expect_status(StatusCode::OK);
    for m in r.body["data"].as_array().unwrap() {
        let detected = &m["detected"];
        assert_eq!(detected["input_price"], "0", "{m}");
        assert_eq!(detected["output_price"], "0", "{m}");
        assert!(detected.get("cache_read_price").is_none(), "{m}");
    }
}

// A gateway's listing in OpenAI's form with prices as OpenRouter and OrcaRouter write them.
const PRICED_MODELS: &str = r#"{"object":"list","data":[
    {"id":"lab-chat","object":"model","created":1,"owned_by":"lab","context_length":400000,"max_completion_tokens":128000,
        "pricing":{"prompt":"0.0000001000","completion":"0.0000005000","prompt_per_million":"0.100000","completion_per_million":"0.500000",
            "input_cache_read":"0.0000000100","web_search":"0.01","audio":"0.0000004",
            "tiers":[{"max_input_tokens":272000,"prompt":"0.0000001000","completion":"0.0000005000"},
                {"max_input_tokens":0,"prompt":"0.0000002000","completion":"0.0000007500"}]}},
    {"id":"lab-image","object":"model","created":1,"owned_by":"lab","pricing":{"request":"0.084000"}},
    {"id":"lab-sonnet","object":"model","created":1,"owned_by":"lab","pricing":{"request":"0.000000"}}]}"#;

// The same in a unit that isn't per token: per thousand.
const PRICED_PER_THOUSAND: &str = r#"{"object":"list","data":[
    {"id":"lab-chat","object":"model","created":1,"owned_by":"lab","context_length":400000,"pricing":{"prompt":"0.0001","completion":"0.0005"}},
    {"id":"lab-sonnet","object":"model","created":1,"owned_by":"lab","pricing":{"prompt":"0.003","completion":"0.015"}}]}"#;

#[tokio::test]
async fn offered_models_bring_the_prices_their_providers_list_names_and_say_so() {
    for generation in ["openai_chat", "anthropic_messages"] {
        for (listing, priced) in [(PRICED_MODELS, true), (PRICED_PER_THOUSAND, false)] {
            let env = env().await;
            let routes = &["/v1/chat/completions", "/v1/messages"];
            let (host, _) = lab(Shape::Cached(listing), Takes::Bearer, routes).await;
            let base = format!("http://{host}");
            provider(&env.app, &env.owner, "lab", &base, generation, "bearer").await;
            key(&env.app, &env.owner, "lab", LAB_SECRET).await;
            let path = format!(
                "/orgs/{}/projects/{}/models/offered?provider=lab",
                env.owner.org_id, env.project
            );
            let r = env.app.get(&path, &env.owner.cookie).await;
            assert_eq!(r.status, StatusCode::OK, "{generation}: {:?}", r.body);
            let offered = |id: &str| {
                r.body["data"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|m| m["model_id"] == id)
                    .unwrap()
                    .clone()
            };
            let chat = offered("lab-chat");
            assert_eq!(chat["detected"]["context_limit"], 400_000, "{generation}");
            if !priced {
                assert_eq!(chat["from_listing"], json!(["context_limit"]));
                assert!(chat["detected"].get("input_price").is_none(), "{chat}");
                let sonnet = offered("lab-sonnet");
                assert!(sonnet["detected"].get("input_price").is_none(), "{sonnet}");
                continue;
            }
            assert_eq!(
                chat["detected"],
                json!({
                    "context_limit": 400_000, "output_limit": 128_000,
                    "input_price": "0.1", "output_price": "0.5", "cache_read_price": "0.01",
                    "price_tiers": [{ "context_above": 272_000, "input_price": "0.2", "output_price": "0.75" }],
                    "unit_prices": [{ "per": "search", "of": "input", "usd": "0.01" }],
                }),
                "{generation}"
            );
            assert_eq!(
                chat["from_listing"],
                json!([
                    "context_limit",
                    "output_limit",
                    "input_price",
                    "output_price",
                    "cache_read_price",
                    "price_tiers",
                    "unit_prices"
                ])
            );
            assert_eq!(chat["prices_left_out"], json!(["audio"]));
            let image = offered("lab-image");
            assert!(image["detected"].get("input_price").is_none(), "{image}");
            let free = offered("lab-sonnet");
            assert_eq!(free["detected"]["input_price"], "0", "{free}");

            let mut overrides = chat["detected"].clone();
            overrides["input_modalities"] = json!(["text"]);
            overrides["output_modalities"] = json!(["text"]);
            overrides["egress_dialect"] = json!(generation);
            let body = json!({ "provider": "lab", "model_id": "lab-chat", "custom": true, "overrides": overrides });
            let added = add_model(&env.app, &env.owner, &env.project, body).await;
            assert_eq!(added.status, StatusCode::CREATED, "{:?}", added.body);
        }
    }
}

#[tokio::test]
async fn an_offered_model_starts_in_a_format_its_listing_names_when_its_provider_has_several() {
    const LISTED: &str = r#"{"object":"list","data":[
        {"id":"lab/claude-sonnet","object":"model","created":1,"owned_by":"lab","supported_endpoint_types":["openai","anthropic"]},
        {"id":"lab/luna","object":"model","created":1,"owned_by":"lab","supported_endpoint_types":["anthropic","openai"]},
        {"id":"lab/only-messages","object":"model","created":1,"owned_by":"lab","supported_endpoint_types":["anthropic"]},
        {"id":"lab/only-responses","object":"model","created":1,"owned_by":"lab","supported_endpoint_types":["openai-response"]},
        {"id":"lab/silent","object":"model","created":1,"owned_by":"lab"}]}"#;
    let env = env().await;
    let (host, _) = lab(Shape::Both(LISTED), Takes::Bearer, &[]).await;
    let messages = json!([{ "format": "anthropic_messages", "count_tokens": false }]);
    for (id, more, formats) in [
        ("lab-one", json!([]), [None; 5]),
        (
            "lab-two",
            messages,
            [
                Some("anthropic_messages"),
                Some("openai_chat"),
                Some("anthropic_messages"),
                None,
                None,
            ],
        ),
    ] {
        add_provider(
            &env.app,
            &env.owner,
            json!({ "id": id, "name": id, "base_url": format!("http://{host}"), "auth": "bearer",
                "generation": "openai_chat", "more_formats": more }),
        )
        .await
        .expect_status(StatusCode::CREATED);
        key(&env.app, &env.owner, id, LAB_SECRET).await;
        let path = format!(
            "/orgs/{}/projects/{}/models/offered?provider={id}",
            env.owner.org_id, env.project
        );
        let r = env
            .app
            .get(&path, &env.owner.cookie)
            .await
            .expect_status(StatusCode::OK);
        let named: Vec<Option<&str>> = r.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["detected"]["egress_dialect"].as_str())
            .collect();
        assert_eq!(named, formats, "{id}: {:?}", r.body);
    }
}

async fn software_lab(
    owned_by: &'static str,
    server_header: Option<&'static str>,
    native: Option<(&'static str, &'static str)>,
) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let router = axum::Router::new().fallback(move |method: Method, uri: axum::http::Uri| async move {
        let mut headers = axum::http::HeaderMap::new();
        headers.insert("content-type", "application/json".parse().unwrap());
        if let Some(server) = server_header {
            headers.insert("server", server.parse().unwrap());
        }
        let (status, body) = match (method, uri.path()) {
            (Method::GET, "/v1/models") => (
                StatusCode::OK,
                format!(r#"{{"object":"list","data":[{{"id":"qwen3:0.6b","object":"model","created":1730000000,"owned_by":"{owned_by}"}}]}}"#),
            ),
            (Method::POST, "/v1/chat/completions") => (
                StatusCode::BAD_REQUEST,
                r#"{"error":{"message":"model is required","type":"invalid_request_error"}}"#.to_owned(),
            ),
            (Method::GET, path) if native.is_some_and(|(p, _)| p == path) => {
                (StatusCode::OK, native.unwrap().1.to_owned())
            }
            // LM Studio answers every unknown path with 200 and an error object.
            (Method::GET, _) => (
                StatusCode::OK,
                r#"{"error":"Unexpected endpoint or method."}"#.to_owned(),
            ),
            _ => (StatusCode::NOT_FOUND, r#"{"detail":"Not Found"}"#.to_owned()),
        };
        (status, headers, body)
    });
    tokio::spawn(async move { axum::serve(listener, router).await });
    format!("http://127.0.0.1:{}", addr.port())
}

#[tokio::test]
async fn kaeso_recognizes_the_server_software_from_its_listing_its_server_header_or_its_own_endpoint()
 {
    let s = TestServices::start().await;
    let app = App::start_with(&s, &[LOOPBACK]).await;
    let owner = app.setup().await;

    for (owned_by, header, native, server, name, id) in [
        ("sglang", None, None, json!("sglang"), "SGLang", "sglang"),
        (
            "organization_owner",
            None,
            None,
            json!("lm_studio"),
            "LM Studio",
            "lm-studio",
        ),
        (
            "docker",
            None,
            None,
            json!("docker_model_runner"),
            "Docker Model Runner",
            "docker-model-runner",
        ),
        (
            "library",
            Some("llama.cpp"),
            None,
            json!("llama_cpp"),
            "llama.cpp",
            "llama-cpp",
        ),
        (
            "library",
            None,
            Some(("/api/version", r#"{"version":"0.32.7"}"#)),
            json!("ollama"),
            "Ollama",
            "ollama",
        ),
        (
            "meta-llama/Llama-3.3-70B-Instruct",
            None,
            Some((
                "/info",
                r#"{"model_id":"meta-llama/Llama-3.3-70B-Instruct","router":"text-generation-router","version":"3.3.7"}"#,
            )),
            json!("tgi"),
            "Text Generation Inference",
            "tgi",
        ),
        (
            "library",
            Some("uvicorn"),
            None,
            json!(null),
            "127.0.0.1",
            "127-0-0-1",
        ),
    ] {
        let base = software_lab(owned_by, header, native).await;
        let found = detect(&app, &owner, json!({ "base_url": base }))
            .await
            .expect_status(StatusCode::OK);
        assert_eq!(found.body["server"], server, "{owned_by} {header:?}");
        assert_eq!(found.body["name"], name, "{owned_by} {header:?}");
        assert_eq!(found.body["id"], id, "{owned_by} {header:?}");
        assert_eq!(found.body["auth"], "none");
    }

    let servers = app
        .get(
            &format!("/orgs/{}/custom-provider-servers", owner.org_id),
            &owner.cookie,
        )
        .await
        .expect_status(StatusCode::OK);
    let servers = servers.body["data"].as_array().unwrap().clone();
    assert!(servers.contains(&json!({ "server": "ollama", "name": "Ollama", "port": 11434, "path": "", "detected": true, "media": [] })));
    assert!(servers.contains(&json!({ "server": "docker_model_runner", "name": "Docker Model Runner", "port": 12434, "path": "/engines", "detected": true, "media": [] })));
    assert!(servers.contains(&json!({ "server": "mlx_lm", "name": "MLX LM", "port": 8080, "path": "", "detected": false, "media": [] })));

    let base = software_lab("vllm", None, None).await;
    for (sent, kept) in [(json!(null), json!(null)), (json!("jan"), json!("jan"))] {
        let found = detect(&app, &owner, json!({ "base_url": base, "server": sent }))
            .await
            .expect_status(StatusCode::OK);
        assert_eq!(
            found.body["server"], kept,
            "a server sent along is kept, not detected"
        );
    }

    add_provider(
        &app,
        &owner,
        json!({ "id": "ollama", "name": "Ollama", "base_url": base, "auth": "none", "generation": "openai_chat", "server": "ollama" }),
    )
    .await
    .expect_status(StatusCode::CREATED);
    let one = app
        .get(
            &format!("/orgs/{}/custom-providers/ollama", owner.org_id),
            &owner.cookie,
        )
        .await;
    assert_eq!(one.body["server"], "ollama");
    let providers = app
        .get(&format!("/orgs/{}/providers", owner.org_id), &owner.cookie)
        .await;
    let listed: Vec<&Value> = providers.body["data"].as_array().unwrap().iter().collect();
    assert!(
        listed
            .iter()
            .any(|p| p["id"] == "ollama" && p["server"] == "ollama")
    );
    assert!(
        listed
            .iter()
            .filter(|p| p["custom"] == false)
            .all(|p| p["server"].is_null())
    );

    let changed = patch_if_match(
        &app,
        &format!("/orgs/{}/custom-providers/ollama", owner.org_id),
        json!({ "server": null }),
        &owner.cookie,
        "\"1\"",
    )
    .await
    .expect_status(StatusCode::OK);
    assert_eq!(changed.body["server"], Value::Null);
    let refused = add_provider(
        &app,
        &owner,
        json!({ "id": "other", "name": "Other", "base_url": base, "auth": "none", "generation": "openai_chat", "server": "vLLM" }),
    )
    .await;
    assert_eq!(
        refused.status,
        StatusCode::BAD_REQUEST,
        "{:?}",
        refused.body
    );
}

#[tokio::test]
async fn a_local_server_hears_system_messages_and_max_tokens_and_is_spared_hints_it_cannot_use() {
    let env = env().await;
    let (app, owner) = (&env.app, &env.owner);
    add_provider(
        app,
        owner,
        json!({ "id": "home-ollama", "name": "Ollama", "base_url": env.mock.base_url, "auth": "bearer", "generation": "openai_chat", "server": "ollama" }),
    )
    .await
    .expect_status(StatusCode::CREATED);
    key(app, owner, "home-ollama", LAB_SECRET).await;
    add_model(
        app,
        owner,
        &env.project,
        custom_model("home-ollama", "qwen3:0.6b", "openai_chat"),
    )
    .await
    .expect_status(StatusCode::CREATED);

    env.mock.clear();
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(json!({
            "model": "home-ollama/qwen3:0.6b",
            "messages": [
                { "role": "developer", "content": "Answer briefly." },
                { "role": "user", "content": "hi" },
            ],
            "max_completion_tokens": 200,
            "safety_identifier": "user-1",
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let sent = env.mock.last().unwrap().json();
    assert_eq!(sent["messages"][0]["role"], "system");
    assert_eq!(sent["max_tokens"], 200);
    for gone in ["max_completion_tokens", "safety_identifier"] {
        assert!(sent.get(gone).is_none(), "{gone}: {sent}");
    }

    env.mock.clear();
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(json!({ "model": "home-ollama/qwen3:0.6b", "messages": [{ "role": "user", "content": "hi" }], "logit_bias": { "1": 5 } })),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert!(error_message(&r).contains("logit_bias"), "{}", r.text());
    assert!(env.mock.last().is_none(), "a refused request is never sent");
}

#[tokio::test]
async fn a_local_servers_thinking_and_its_context_overflow_reach_an_anthropic_app_in_its_own_terms()
{
    let env = env().await;
    let (app, owner) = (&env.app, &env.owner);
    let thinking = http_json(
        "200 OK",
        r#"{"id":"chatcmpl-1","object":"chat.completion","created":1794160111,"model":"qwen3:0.6b","choices":[{"index":0,"message":{"role":"assistant","content":"4","reasoning":"Two and two make four."},"finish_reason":"stop"}],"usage":{"prompt_tokens":12,"completion_tokens":9,"total_tokens":21}}"#,
    );
    let overflow = http_json(
        "400 Bad Request",
        r#"{"error":{"message":"This model's maximum context length is 32768 tokens. However, you requested 40000 tokens in the messages.","type":"BadRequestError","param":null,"code":400}}"#,
    );
    for (id, server, answer) in [
        ("home-ollama", "ollama", thinking),
        ("home-vllm", "vllm", overflow.clone()),
        ("home-proxy", "", overflow),
    ] {
        let (base, _) = serve(answer).await;
        let mut body = json!({ "id": id, "name": id, "base_url": base, "auth": "none", "generation": "openai_chat" });
        if !server.is_empty() {
            body["server"] = json!(server);
        }
        add_provider(app, owner, body)
            .await
            .expect_status(StatusCode::CREATED);
        add_model(
            app,
            owner,
            &env.project,
            custom_model(id, "qwen3:0.6b", "openai_chat"),
        )
        .await
        .expect_status(StatusCode::CREATED);
    }

    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("home-ollama/qwen3:0.6b", "2+2?")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let content = r.json()["content"].clone();
    assert_eq!(content[0]["type"], "thinking", "{content}");
    assert_eq!(content[0]["thinking"], "Two and two make four.");
    assert_eq!(content[1], json!({ "type": "text", "text": "4" }));

    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("home-vllm/qwen3:0.6b", "hi")),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert!(
        error_message(&r).starts_with("prompt is too long"),
        "Claude Code compacts on this message: {}",
        r.text()
    );
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages("home-proxy/qwen3:0.6b", "hi")),
    )
    .await;
    assert!(
        !error_message(&r).starts_with("prompt is too long"),
        "a server of unknown software keeps its own error: {}",
        r.text()
    );
}

fn media_model(provider: &str, model: &str, output: &str) -> Value {
    let (per, of) = match output {
        "image" => ("image", "output"),
        "audio" => ("million_characters", "input"),
        "video" => ("second", "output"),
        _ => ("minute", "input"),
    };
    json!({
        "provider": provider,
        "model_id": model,
        "custom": true,
        "overrides": {
            "input_modalities": [if output == "text" { "audio" } else { "text" }],
            "output_modalities": [output],
            "unit_prices": [{ "per": per, "of": of, "usd": "0.01" }],
        },
    })
}

#[tokio::test]
async fn a_custom_provider_serves_the_media_apis_its_admin_turns_on_and_refuses_the_rest() {
    let env = env().await;
    let (app, owner) = (&env.app, &env.owner);
    let base = env.mock.base_url.clone();
    let r = add_provider(
        app,
        owner,
        json!({ "id": "studio", "name": "Studio", "base_url": base, "auth": "bearer", "generation": "openai_chat", "media": ["videos", "images", "speech", "transcriptions", "images"] }),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert_eq!(
        r.body["media"],
        json!(["images", "speech", "transcriptions", "videos"])
    );
    key(app, owner, "studio", LAB_SECRET).await;
    for (model, output) in [
        ("gpt-image-2", "image"),
        ("gpt-4o-mini-tts", "audio"),
        ("whisper-1", "text"),
    ] {
        add_model(
            app,
            owner,
            &env.project,
            media_model("studio", model, output),
        )
        .await
        .expect_status(StatusCode::CREATED);
    }
    let bearer = format!("Bearer {LAB_SECRET}");
    let r = call(
        &env,
        "/v1/images/generations",
        Some(&env.key),
        false,
        Some(json!({ "model": "studio/gpt-image-2", "prompt": "A red fox" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let sent = env.mock.last().unwrap();
    assert_eq!(sent.path, "/v1/images/generations");
    assert_eq!(sent.header("authorization"), Some(bearer.as_str()));

    let r = call(
        &env,
        "/v1/audio/speech",
        Some(&env.key),
        false,
        Some(json!({ "model": "studio/gpt-4o-mini-tts", "input": "Hi.", "voice": "alloy" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(env.mock.last().unwrap().path, "/v1/audio/speech");

    let r = add_provider(
        app,
        owner,
        json!({ "id": "studio-video", "name": "Studio video", "base_url": format!("{base}/openai"), "auth": "bearer", "generation": "openai_chat", "media": ["videos"] }),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    key(app, owner, "studio-video", LAB_SECRET).await;
    add_model(
        app,
        owner,
        &env.project,
        media_model("studio-video", "sora-like", "video"),
    )
    .await
    .expect_status(StatusCode::CREATED);
    let r = call(
        &env,
        "/v1/videos",
        Some(&env.key),
        false,
        Some(json!({ "model": "studio-video/sora-like", "prompt": "A red fox" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(env.mock.last().unwrap().path, "/openai/v1/videos");
    let id = r.json()["id"].as_str().unwrap().to_owned();
    let r = call(
        &env,
        &format!("/v1/videos/{id}"),
        Some(&env.key),
        false,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let polled = env.mock.last().unwrap();
    assert!(
        polled.path.starts_with("/openai/v1/videos/"),
        "{}",
        polled.path
    );
    assert_eq!(polled.header("authorization"), Some(bearer.as_str()));
    for _ in 0..3 {
        call(
            &env,
            &format!("/v1/videos/{id}"),
            Some(&env.key),
            false,
            None,
        )
        .await;
    }
    let done = env
        .outcomes()
        .await
        .into_iter()
        .find(|o| o.video == Some(kaeso_server::model_api::hooks::VideoCall::Completed))
        .unwrap();
    assert_eq!(done.custom_provider.as_deref(), Some("studio-video"));
    assert!(kaeso_server::services::usage::cost_known(&done));
    assert!(kaeso_server::services::usage::costed(&done).1 > rust_decimal::Decimal::ZERO);

    let r = patch_if_match(
        app,
        &format!("/orgs/{}/custom-providers/studio", owner.org_id),
        json!({ "media": [] }),
        &owner.cookie,
        "*",
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["media"], json!([]));
    let before = env.mock.received().len();
    let r = call(
        &env,
        "/v1/images/generations",
        Some(&env.key),
        false,
        Some(json!({ "model": "studio/gpt-image-2", "prompt": "A red fox" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "The custom provider `studio` has no Images API turned on; an org admin turns it on under Providers."
    );
    assert_eq!(env.mock.received().len(), before, "nothing was sent");
}

#[tokio::test]
async fn a_server_kind_brings_the_media_apis_its_software_documents() {
    let env = env().await;
    let (app, owner) = (&env.app, &env.owner);
    for (id, server, media) in [
        (
            "local-ai",
            "localai",
            json!(["images", "speech", "transcriptions"]),
        ),
        ("local-vllm", "vllm", json!(["transcriptions"])),
        ("local-ollama", "ollama", json!([])),
    ] {
        let r = add_provider(
            app,
            owner,
            json!({ "id": id, "name": id, "base_url": env.mock.base_url, "auth": "none", "generation": "openai_chat", "server": server }),
        )
        .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
        assert_eq!(r.body["media"], media, "{server}");
    }
    let r = add_provider(
        app,
        owner,
        json!({ "id": "picked", "name": "Picked", "base_url": env.mock.base_url, "auth": "none", "generation": "openai_chat", "server": "localai", "media": ["speech"] }),
    )
    .await;
    assert_eq!(r.body["media"], json!(["speech"]));
    let r = add_provider(
        app,
        owner,
        json!({ "id": "bad", "name": "Bad", "base_url": env.mock.base_url, "auth": "none", "generation": "openai_chat", "media": ["music"] }),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
}

fn decision_model(provider: &str, model: &str) -> Value {
    json!({
        "provider": provider,
        "model_id": model,
        "custom": true,
        "overrides": {
            "input_modalities": ["text", "image"],
            "input_price": "0.042",
            "decisions": { "only": true },
        },
    })
}

const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

fn system_one_with_image(model: &str) -> Value {
    json!({
        "model": model,
        "state": ["Is this a cat?", "<photo>"],
        "assets": { "<photo>": { "type": "image", "format": "png", "data_base64": PNG } },
        "questions": { "cat": { "type": "noul", "instructions": "A cat?" } },
    })
}

fn openai_decision(model: &str) -> Value {
    json!({
        "model": model,
        "input": "My card was charged twice.",
        "questions": [{ "type": "predicate", "name": "refund", "instructions": "A refund?" }],
    })
}

#[tokio::test]
async fn a_custom_provider_serves_decisions_once_its_admin_turns_them_on_in_the_format_path_and_placement_set()
 {
    let env = env().await;
    let (app, owner) = (&env.app, &env.owner);
    let base = env.mock.base_url.clone();
    let r = add_provider(
        app,
        owner,
        json!({ "id": "lab", "name": "Lab", "base_url": format!("{base}/v1/systemone"), "auth": "bearer", "generation": "openai_chat" }),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert_eq!(r.body["base_url"], format!("{base}/"));
    assert_eq!(
        (&r.body["media"], &r.body["decisions"]),
        (&json!([]), &Value::Null)
    );
    key(app, owner, "lab", LAB_SECRET).await;
    let r = add_model(app, owner, &env.project, decision_model("lab", "jev-local")).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(
        r.body["error"]["message"],
        "The custom provider `lab` has no decisions API turned on; turn it on first."
    );

    let lab = format!("/orgs/{}/custom-providers/lab", owner.org_id);
    let r = patch_if_match(
        app,
        &lab,
        json!({ "media": ["decisions"] }),
        &owner.cookie,
        "*",
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(
        r.body["decisions"],
        json!({ "format": "system_one", "path": "/v1/systemone", "media": "assets" })
    );
    add_model(app, owner, &env.project, decision_model("lab", "jev-local"))
        .await
        .expect_status(StatusCode::CREATED);

    let bearer = format!("Bearer {LAB_SECRET}");
    let decide = |body: Value| call(&env, "/v1/systemone", Some(&env.key), false, Some(body));
    let r = decide(system_one_with_image("lab/jev-local")).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.json()["answers"]["cat"]["noul"], 0.82);
    let sent = env.mock.last().unwrap();
    assert_eq!(sent.path, "/v1/systemone");
    assert_eq!(sent.header("authorization"), Some(bearer.as_str()));
    let body = sent.json();
    assert_eq!(body["model"], "jev-local");
    assert_eq!(body["assets"]["<photo>"]["data_base64"], PNG, "{body}");

    for (media, path) in [
        ("state", "/v1/systemone"),
        ("root", "/decisions/v1/systemone"),
        ("assets", "/providers/microsoft/v1/systemone"),
    ] {
        let r = patch_if_match(
            app,
            &lab,
            json!({ "decisions": { "format": "system_one", "path": path, "media": media } }),
            &owner.cookie,
            "*",
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        assert_eq!(r.body["media"], json!(["decisions"]));
        let r = decide(system_one_with_image("lab/jev-local")).await;
        assert_eq!(r.status, StatusCode::OK, "{media}: {}", r.text());
        let sent = env.mock.last().unwrap();
        assert_eq!(sent.path, path, "{media}");
        let body = sent.json();
        match media {
            "state" => {
                assert_eq!(body["state"][1]["type"], "image_url", "{body}");
                assert!(body.get("assets").is_none(), "{body}");
            }
            "root" => {
                assert_eq!(body["state"], json!(["Is this a cat?"]), "{body}");
                assert_eq!(
                    body["images"],
                    json!([format!("data:image/png;base64,{PNG}")])
                );
            }
            _ => assert!(body["assets"].is_object(), "{body}"),
        }
    }

    let r = patch_if_match(
        app,
        &lab,
        json!({ "decisions": { "format": "system_one", "media": "none" } }),
        &owner.cookie,
        "*",
    )
    .await;
    assert_eq!(r.body["decisions"]["path"], "/v1/systemone", "{:?}", r.body);
    let before = env.mock.received().len();
    let r = decide(system_one_with_image("lab/jev-local")).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(env.mock.received().len(), before, "nothing was sent");
    let text = json!({ "model": "lab/jev-local", "state": "Is it urgent?",
        "questions": { "urgent": { "type": "noul", "instructions": "Urgent?" } } });
    let r = decide(text).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());

    let r = patch_if_match(
        app,
        &lab,
        json!({ "decisions": { "format": "openai_decisions", "path": "/openai/v1/decisions" } }),
        &owner.cookie,
        "*",
    )
    .await;
    assert_eq!(
        r.body["decisions"],
        json!({ "format": "openai_decisions", "path": "/openai/v1/decisions", "media": null })
    );
    let r = call(
        &env,
        "/v1/decisions",
        Some(&env.key),
        false,
        Some(openai_decision("lab/jev-local")),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.json()["answers"][0]["probability"], 0.82);
    let sent = env.mock.last().unwrap();
    assert_eq!(sent.path, "/openai/v1/decisions");
    assert!(sent.json()["questions"].is_array());
    let r = decide(
        json!({ "model": "lab/jev-local", "state": "My card was charged twice.",
        "questions": { "refund": { "type": "noul", "instructions": "A refund?" } } }),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.json()["answers"]["refund"]["noul"], 0.82);
    let sent = env.mock.last().unwrap().json();
    assert_eq!(sent["input"], "My card was charged twice.", "{sent}");
    let logged = env.outcomes().await;
    assert!(
        logged
            .iter()
            .all(|o| o.custom_provider.as_deref() == Some("lab"))
    );

    let r = patch_if_match(app, &lab, json!({ "media": [] }), &owner.cookie, "*").await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    assert_eq!(r.body["decisions"], Value::Null);
    let before = env.mock.received().len();
    let r = call(
        &env,
        "/v1/decisions",
        Some(&env.key),
        false,
        Some(openai_decision("lab/jev-local")),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(
        r.json()["error"]["message"],
        "The custom provider `lab` has no Decisions API turned on; an org admin turns it on under Providers."
    );
    assert_eq!(env.mock.received().len(), before, "nothing was sent");
}

#[tokio::test]
async fn decisions_settings_kaeso_would_send_elsewhere_are_refused_with_the_field_to_fix() {
    let env = env().await;
    let (app, owner) = (&env.app, &env.owner);
    let base = env.mock.base_url.clone();
    let refused = |decisions: Value, media: Value| {
        json!({ "id": "lab", "name": "Lab", "base_url": base, "auth": "bearer", "generation": "openai_chat",
            "media": media, "decisions": decisions })
    };
    for (decisions, media, param, message) in [
        (
            json!({ "format": "system_one", "path": "v1/systemone" }),
            json!(["decisions"]),
            "decisions.path",
            "`decisions.path` must be a path such as `/v1/systemone`, without a query or `..`.",
        ),
        (
            json!({ "format": "system_one", "path": "/v1/../admin" }),
            json!(["decisions"]),
            "decisions.path",
            "`decisions.path` must be a path such as `/v1/systemone`, without a query or `..`.",
        ),
        (
            json!({ "format": "openai_decisions", "media": "root" }),
            json!(["decisions"]),
            "decisions.media",
            "`decisions.media` is only for `system_one`; leave it out for `openai_decisions`.",
        ),
        (
            json!({ "format": "system_one" }),
            json!(["images"]),
            "decisions",
            "Add `decisions` to `media` to turn decisions on, or leave `decisions` out.",
        ),
    ] {
        let r = add_provider(app, owner, refused(decisions.clone(), media)).await;
        assert_eq!(
            r.status,
            StatusCode::BAD_REQUEST,
            "{decisions}: {:?}",
            r.body
        );
        assert_eq!(r.body["error"]["param"], param, "{decisions}");
        assert_eq!(r.body["error"]["message"], message, "{decisions}");
    }
    for bad in [
        json!({ "format": "gemini_decisions" }),
        json!({ "format": "system_one", "media": "conversation" }),
        json!({ "format": "system_one", "headers": {} }),
    ] {
        let r = add_provider(app, owner, refused(bad.clone(), json!(["decisions"]))).await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{bad}: {:?}", r.body);
    }
    let r = add_provider(
        app,
        owner,
        json!({ "id": "lab", "name": "Lab", "base_url": base, "auth": "bearer", "generation": "openai_chat",
            "server": "vllm", "decisions": { "format": "system_one", "media": "root" } }),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{:?}", r.body);
    assert_eq!(r.body["error"]["param"], "decisions");
    let r = add_provider(
        app,
        owner,
        json!({ "id": "lab", "name": "Lab", "base_url": base, "auth": "bearer", "generation": "openai_chat",
            "server": "vllm", "media": ["transcriptions", "decisions"], "decisions": { "format": "system_one", "media": "root" } }),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    assert_eq!(r.body["media"], json!(["transcriptions", "decisions"]));
    assert_eq!(
        r.body["decisions"],
        json!({ "format": "system_one", "path": "/v1/systemone", "media": "root" })
    );
    let r = app
        .get(
            &format!("/orgs/{}/custom-providers/lab", owner.org_id),
            &owner.cookie,
        )
        .await;
    assert_eq!(r.body["decisions"]["media"], "root");
    let actions = audit_actions(app, owner).await;
    let created = actions
        .iter()
        .find(|a| a["action"] == "custom_provider.create")
        .unwrap();
    assert_eq!(created["after"]["decisions"]["media"], "root", "{created}");
}

#[tokio::test]
async fn metrics_count_a_custom_provider_without_its_id_when_a_step_is_retried_falls_back_or_is_skipped()
 {
    // Only this thread's recorder: the other tests of this binary can run in the same process.
    let recorder = metrics_exporter_prometheus::PrometheusBuilder::new().build_recorder();
    let handle = recorder.handle();
    let _recording = metrics::set_default_local_recorder(&recorder);
    let env = env().await;
    let (app, owner) = (&env.app, &env.owner);
    let base = env.mock.base_url.clone();
    provider(
        app,
        owner,
        "acme-vllm",
        &base,
        "anthropic_messages",
        "x_api_key",
    )
    .await;
    key(app, owner, "acme-vllm", LAB_SECRET).await;
    let own = add_model(
        app,
        owner,
        &env.project,
        custom_model("acme-vllm", "house-model", "anthropic_messages"),
    )
    .await;
    assert_eq!(own.status, StatusCode::CREATED, "{:?}", own.body);
    let project = format!("/orgs/{}/projects/{}", owner.org_id, env.project);
    let models = app.get(&format!("{project}/models"), &owner.cookie).await;
    let gpt = models.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["model_id"] == "gpt-4o")
        .unwrap()["id"]
        .clone();
    let route = json!({
        "type": "model",
        "model": own.body["id"],
        "retries": 1,
        "fallback": { "type": "model", "model": gpt },
    });
    let alias = app
        .post(
            &format!("{project}/aliases"),
            json!({ "name": "sturdy", "route": route }),
            Some(&owner.cookie),
        )
        .await;
    assert_eq!(alias.status, StatusCode::CREATED, "{:?}", alias.body);

    for (text, answered_by) in [
        ("Hi [mock:flaky=own 1 overloaded]", "house-model"),
        ("Hi [mock:fail=house-model overloaded]", "gpt-4o"),
        ("Hi, while the first step is skipped", "gpt-4o"),
    ] {
        let r = call(
            &env,
            "/v1/messages",
            Some(&env.key),
            true,
            Some(messages("sturdy", text)),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{text}: {}", r.text());
        assert_eq!(r.header("kaeso-model"), Some(answered_by), "{text}");
    }
    let text = handle.render();
    let own_name: Vec<&str> = text.lines().filter(|l| l.contains("acme-vllm")).collect();
    assert_eq!(own_name, [""; 0]);
    let counted = |metric: &str| -> u64 {
        text.lines()
            .filter(|l| l.starts_with(metric) && l.contains("provider=\"custom\""))
            .map(|l| l.rsplit(' ').next().unwrap().parse::<u64>().unwrap())
            .sum()
    };
    assert_eq!(counted("kaeso_upstream_retries_total{"), 2, "{text}");
    assert_eq!(counted("kaeso_alias_fallbacks_total{"), 2, "{text}");
}
