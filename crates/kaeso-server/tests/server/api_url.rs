#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use crate::common;

use std::net::SocketAddr;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use common::v1::{Capture, Env, messages};
use futures::StreamExt;
use kaeso_testkit::services::TestServices;
use reqwest::Client;
use reqwest::redirect::Policy;
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Error as WsError;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

const PUBLIC: &str = "kaeso.test";
const API: &str = "llm.example.com";
const API_URL: &[(&str, &str)] = &[("KAESO_API_URL", "https://llm.example.com")];
const API_URL_ONLY: &[(&str, &str)] = &[
    ("KAESO_API_URL", "https://llm.example.com"),
    ("KAESO_PUBLIC_URL_SERVES_API", "false"),
];
const MODEL: &str = "anthropic/claude-haiku-4-5";

const MODEL_API: &[&str] = &[
    "/v1",
    "/v1/models",
    "/v1/chat/completions",
    "/v1beta/models",
    "/v2/voices",
];

const REST: &[(&str, StatusCode)] = &[
    ("/platform/v1/auth/methods", StatusCode::OK),
    ("/platform/v1/auth/session", StatusCode::UNAUTHORIZED),
    (
        "/platform/v1/orgs/org_00000000000000000000000000/scim/v2/Users",
        StatusCode::UNAUTHORIZED,
    ),
    ("/mcp", StatusCode::METHOD_NOT_ALLOWED),
    ("/oauth/authorize", StatusCode::SEE_OTHER),
    ("/oauth/client.json", StatusCode::OK),
    ("/ingest/v1/events", StatusCode::METHOD_NOT_ALLOWED),
    ("/.well-known/oauth-authorization-server", StatusCode::OK),
    ("/.well-known/oauth-protected-resource", StatusCode::OK),
    ("/robots.txt", StatusCode::OK),
    ("/healthz", StatusCode::OK),
];

async fn listen(router: axum::Router) -> SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await });
    addr
}

// Every name reaches the gateway's one port, as behind a tunnel or a proxy that passes both on.
fn clients(addr: SocketAddr) -> [(&'static str, Client); 2] {
    let new = || {
        [PUBLIC, API, "gateway"].into_iter().fold(
            Client::builder().no_proxy().redirect(Policy::none()),
            |c, name| c.resolve(name, addr),
        )
    };
    [
        ("HTTP/1.1", new().http1_only().build().unwrap()),
        ("HTTP/2", new().http2_prior_knowledge().build().unwrap()),
    ]
}

async fn answer(req: reqwest::RequestBuilder) -> (StatusCode, Value) {
    let r = req.send().await.unwrap();
    let status = r.status();
    let bytes = r.bytes().await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

fn only_the_model_api() -> Value {
    json!({ "error": { "type": "not_found", "message": "This address serves only the model API." } })
}

#[tokio::test]
async fn each_host_serves_its_own_paths_over_http_1_and_http_2() {
    let s = TestServices::start().await;
    let app = common::App::start_with(&s, API_URL_ONLY).await;
    let addr = listen(app.router.clone()).await;
    let port = addr.port();
    for (version, client) in clients(addr) {
        let get =
            |host: &str, path: &str| answer(client.get(format!("http://{host}:{port}{path}")));
        for path in MODEL_API {
            let (code, _) = get(API, path).await;
            assert_ne!(code, StatusCode::MISDIRECTED_REQUEST, "{version} {path}");
            let (code, body) = get(PUBLIC, path).await;
            assert_eq!(code, StatusCode::MISDIRECTED_REQUEST, "{version} {path}");
            assert!(
                body.to_string().contains("https://llm.example.com"),
                "{body}"
            );
        }
        for (path, served) in REST {
            let (code, body) = get(API, path).await;
            assert_eq!(code, StatusCode::NOT_FOUND, "{version} {path}");
            assert_eq!(body, only_the_model_api(), "{version} {path}");
            for host in [PUBLIC, "gateway"] {
                assert_eq!(get(host, path).await.0, *served, "{version} {host}{path}");
            }
        }
        for host in [API, "gateway"] {
            let (code, _) = get(host, "/v1/models").await;
            assert_eq!(code, StatusCode::UNAUTHORIZED, "{version} {host}");
        }
    }
    s.cleanup().await;
}

#[tokio::test]
async fn a_host_is_the_same_in_any_spelling_and_another_name_is_served_as_before() {
    let s = TestServices::start().await;
    let app = common::App::start_with(&s, API_URL_ONLY).await;
    let addr = listen(app.router.clone()).await;
    let [(_, client), _] = clients(addr);
    let get = |host: &str, path: &str| {
        answer(
            client
                .get(format!("http://{addr}{path}"))
                .header("host", host),
        )
    };
    for host in ["LLM.Example.COM", "llm.example.com:443", "llm.example.com."] {
        let (code, body) = get(host, "/platform/v1/auth/methods").await;
        assert_eq!(
            (code, body),
            (StatusCode::NOT_FOUND, only_the_model_api()),
            "{host}"
        );
        assert_eq!(get(host, "/v1/models").await.0, StatusCode::UNAUTHORIZED);
    }
    for host in ["KAESO.test", "kaeso.test:443", "kaeso.test."] {
        let (code, _) = get(host, "/v1/models").await;
        assert_eq!(code, StatusCode::MISDIRECTED_REQUEST, "{host}");
        assert_eq!(
            get(host, "/platform/v1/auth/methods").await.0,
            StatusCode::OK
        );
    }
    for host in [
        "192.0.2.7",
        "kaeso-gateway:8080",
        "llm.example.com.example.net",
    ] {
        assert_eq!(
            get(host, "/platform/v1/auth/methods").await.0,
            StatusCode::OK
        );
        assert_eq!(get(host, "/v1/models").await.0, StatusCode::UNAUTHORIZED);
    }
    s.cleanup().await;
}

#[tokio::test]
async fn a_forwarded_host_changes_nothing() {
    let s = TestServices::start().await;
    let app = common::App::start_with(&s, API_URL_ONLY).await;
    for (host, forwarded, path, code) in [
        (API, PUBLIC, "/platform/v1/auth/methods", 404),
        (PUBLIC, API, "/platform/v1/auth/methods", 200),
        (PUBLIC, API, "/v1/models", 421),
        (API, PUBLIC, "/v1/models", 401),
    ] {
        let req = Request::builder()
            .uri(path)
            .header("host", host)
            .header("x-forwarded-host", forwarded)
            .body(Body::empty())
            .unwrap();
        let (status, _, _) = app.raw_bytes(req).await;
        assert_eq!(status.as_u16(), code, "{host} {forwarded} {path}");
    }
    s.cleanup().await;
}

#[tokio::test]
async fn the_installs_address_keeps_the_model_api_until_it_is_switched_off() {
    let s = TestServices::start().await;
    for settings in [&[][..], API_URL] {
        let app = common::App::start_with(&s, settings).await;
        for path in MODEL_API {
            let req = Request::builder()
                .uri(*path)
                .header("host", PUBLIC)
                .body(Body::empty())
                .unwrap();
            let (status, _, _) = app.raw_bytes(req).await;
            assert_ne!(status, StatusCode::MISDIRECTED_REQUEST, "{path}");
        }
    }
    let app = common::App::start(&s).await;
    let req = Request::builder()
        .uri("/platform/v1/auth/methods")
        .header("host", API)
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.raw_bytes(req).await.0, StatusCode::OK);
    s.cleanup().await;
}

#[tokio::test]
async fn a_switched_off_address_answers_in_the_format_of_the_api_it_was_called_with() {
    const MESSAGE: &str =
        "This address doesn't serve the model API; send requests to https://llm.example.com.";
    let s = TestServices::start().await;
    let app = common::App::start_with(&s, API_URL_ONLY).await;
    let bearer = ("authorization", "Bearer sk-kso-x");
    let anthropic = ("anthropic-version", "2023-06-01");
    let google = ("x-goog-api-key", "sk-kso-x");
    let eleven = ("xi-api-key", "sk-kso-x");
    for (method, path, header, message_at, format) in [
        (
            "POST",
            "/v1/chat/completions",
            bearer,
            "/error/message",
            ("/error/type", "invalid_request_error"),
        ),
        (
            "POST",
            "/v1/chat/completions",
            anthropic,
            "/error/message",
            ("/error/type", "invalid_request_error"),
        ),
        (
            "POST",
            "/v1/responses",
            bearer,
            "/error/message",
            ("/error/type", "invalid_request_error"),
        ),
        (
            "GET",
            "/v1/realtime?model=gpt-realtime",
            bearer,
            "/error/message",
            ("/error/type", "invalid_request_error"),
        ),
        (
            "GET",
            "/v1/models",
            bearer,
            "/error/message",
            ("/error/type", "invalid_request_error"),
        ),
        (
            "POST",
            "/v1/messages",
            bearer,
            "/error/message",
            ("/type", "error"),
        ),
        (
            "GET",
            "/v1/models",
            anthropic,
            "/error/message",
            ("/type", "error"),
        ),
        (
            "POST",
            "/v1beta/models/gemini-3.5-flash:generateContent",
            google,
            "/error/message",
            ("/error/status", "INVALID_ARGUMENT"),
        ),
        (
            "POST",
            "/v1/models/gemini-3.5-flash:generateContent",
            google,
            "/error/message",
            ("/error/status", "INVALID_ARGUMENT"),
        ),
        (
            "GET",
            "/v1/models?key=sk-kso-x",
            ("accept", "*/*"),
            "/error/message",
            ("/error/status", "INVALID_ARGUMENT"),
        ),
        (
            "POST",
            "/v1/decisions",
            google,
            "/error/message",
            ("/error/status", "INVALID_ARGUMENT"),
        ),
        (
            "POST",
            "/v1/systemone",
            bearer,
            "/detail",
            ("/detail", MESSAGE),
        ),
        (
            "POST",
            "/v2/rerank",
            bearer,
            "/message",
            ("/message", MESSAGE),
        ),
        (
            "POST",
            "/v1/text-to-speech/voice",
            eleven,
            "/detail/message",
            ("/detail/message", MESSAGE),
        ),
        (
            "GET",
            "/v2/voices",
            eleven,
            "/detail/message",
            ("/detail/message", MESSAGE),
        ),
    ] {
        let req = Request::builder()
            .method(method)
            .uri(path)
            .header("host", PUBLIC)
            .header(header.0, header.1)
            .body(Body::from("{}"))
            .unwrap();
        let (status, headers, body) = app.raw_bytes(req).await;
        assert_eq!(status, StatusCode::MISDIRECTED_REQUEST, "{path}");
        assert!(headers.contains_key("kaeso-request-id"), "{path}");
        let body: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(
            body.pointer(message_at),
            Some(&json!(MESSAGE)),
            "{path}: {body}"
        );
        assert_eq!(
            body.pointer(format.0),
            Some(&json!(format.1)),
            "{path}: {body}"
        );
    }
    s.cleanup().await;
}

#[tokio::test]
async fn a_large_request_to_a_switched_off_address_still_reads_the_refusal() {
    let s = TestServices::start().await;
    let app = common::App::start_with(&s, API_URL_ONLY).await;
    let addr = listen(app.router.clone()).await;
    let [(_, client), _] = clients(addr);
    let r = client
        .post(format!(
            "http://{PUBLIC}:{}/v1/chat/completions",
            addr.port()
        ))
        .body(vec![b' '; 8 << 20])
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::MISDIRECTED_REQUEST);
    assert!(r.text().await.unwrap().contains("https://llm.example.com"));
    s.cleanup().await;
}

async fn env(settings: &[(&str, &str)]) -> (Env, SocketAddr) {
    let env = common::v1::env(Some(Arc::new(Capture::default())), Some(settings)).await;
    let addr = listen(env.app.router.clone()).await;
    (env, addr)
}

#[tokio::test]
async fn the_api_host_streams_replies() {
    let (env, addr) = env(API_URL_ONLY).await;
    for (version, client) in clients(addr) {
        let mut body = messages(MODEL, "Hello");
        body["stream"] = json!(true);
        let r = client
            .post(format!("http://{API}:{}/v1/messages", addr.port()))
            .header("x-api-key", &env.key)
            .header("anthropic-version", "2023-06-01")
            .json(&body)
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK, "{version}");
        let mut text = Vec::new();
        let mut stream = r.bytes_stream();
        while let Some(chunk) = stream.next().await {
            text.extend_from_slice(&chunk.unwrap());
        }
        let text = String::from_utf8(text).unwrap();
        assert!(text.contains("event: message_stop"), "{version}: {text}");
    }
    env.services.cleanup().await;
}

#[tokio::test]
async fn sockets_open_on_the_api_host_and_are_refused_at_a_switched_off_address() {
    let (env, addr) = env(API_URL_ONLY).await;
    let open = |host: &'static str| {
        let mut req = format!("ws://{addr}/v1/realtime?model=gpt-realtime")
            .into_client_request()
            .unwrap();
        req.headers_mut().insert("host", host.parse().unwrap());
        req.headers_mut().insert(
            "authorization",
            format!("Bearer {}", env.key).parse().unwrap(),
        );
        async move {
            match tokio_tungstenite::connect_async(req).await {
                Err(WsError::Http(resp)) => (
                    resp.status().as_u16(),
                    String::from_utf8(resp.into_body().unwrap_or_default()).unwrap(),
                ),
                Err(e) => panic!("{e:?}"),
                Ok(_) => (101, String::new()),
            }
        }
    };
    let (status, body) = open(PUBLIC).await;
    assert_eq!(status, 421, "{body}");
    // The project has no realtime model, which only the endpoint itself can say.
    let (status, body) = open(API).await;
    assert_ne!(status, 421, "{body}");
    assert!(body.contains("gpt-realtime"), "{status} {body}");
    env.services.cleanup().await;
}

#[tokio::test]
async fn a_browser_app_calls_the_api_host_and_can_read_the_refusal_of_the_other() {
    let s = TestServices::start().await;
    let settings: Vec<(&str, &str)> = API_URL_ONLY
        .iter()
        .copied()
        .chain([("KAESO_CORS_ALLOWED_ORIGINS", "https://app.example.com")])
        .collect();
    let app = common::App::start_with(&s, &settings).await;
    let send = |method: Method, host: &'static str| {
        let req = Request::builder()
            .method(method)
            .uri("/v1/chat/completions")
            .header("host", host)
            .header("origin", "https://app.example.com")
            .header("access-control-request-method", "POST")
            .body(Body::empty())
            .unwrap();
        app.raw_bytes(req)
    };
    let (status, headers, _) = send(Method::OPTIONS, API).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(
        headers["access-control-allow-origin"],
        "https://app.example.com"
    );
    let (status, headers, _) = send(Method::POST, PUBLIC).await;
    assert_eq!(status, StatusCode::MISDIRECTED_REQUEST);
    assert_eq!(
        headers["access-control-allow-origin"],
        "https://app.example.com"
    );
    s.cleanup().await;
}

#[tokio::test]
async fn links_into_the_model_api_name_its_address_and_every_other_link_the_installs() {
    let (env, _) = env(API_URL).await;
    let app = &env.app;
    let send = |method: &'static str, path: String, body: Value| {
        let req = Request::builder()
            .method(method)
            .uri(path)
            .header("host", "elsewhere.example.net")
            .header("x-api-key", &env.key)
            .header("anthropic-version", "2023-06-01")
            .header("content-type", "application/json")
            .body(if body.is_null() {
                Body::empty()
            } else {
                Body::from(body.to_string())
            })
            .unwrap();
        app.raw(req)
    };
    let batch = json!({ "requests": [{ "custom_id": "a", "params": messages(MODEL, "Hello") }] });
    let made = send("POST", "/v1/messages/batches".into(), batch).await;
    assert_eq!(made.status, StatusCode::OK, "{}", made.body);
    let id = made.body["id"].as_str().unwrap();
    let done = send("GET", format!("/v1/messages/batches/{id}"), Value::Null).await;
    assert_eq!(
        done.body["results_url"],
        format!("https://llm.example.com/v1/messages/batches/{id}/results")
    );

    let methods = app.call(Method::GET, "/auth/methods", None, None).await;
    assert_eq!(methods.body["api_url"], "https://llm.example.com");
    let session = app.get("/auth/session", &env.owner.cookie).await;
    assert_eq!(session.body["api_url"], "https://llm.example.com");

    for (path, field) in [
        ("/.well-known/oauth-authorization-server", "/issuer"),
        (
            "/.well-known/oauth-authorization-server",
            "/authorization_endpoint",
        ),
        ("/.well-known/oauth-protected-resource", "/resource"),
        ("/oauth/client.json", "/client_id"),
    ] {
        let req = Request::builder().uri(path).body(Body::empty()).unwrap();
        let doc = app.raw(req).await.body;
        let url = doc.pointer(field).and_then(Value::as_str).unwrap();
        assert!(url.starts_with("https://kaeso.test"), "{path}: {doc}");
    }
    let r = app
        .post(
            &format!("/orgs/{}/invites", env.owner.org_id),
            json!({ "email": "grace@example.com", "preset": "member" }),
            Some(&env.owner.cookie),
        )
        .await;
    assert!(r.status.is_success(), "{:?}", r.body);
    app.wait_for_mail("grace@example.com", 1).await;
    let mails = format!("{:?}", app.mail.all());
    assert!(mails.contains("https://kaeso.test/invite"), "{mails}");
    assert!(!mails.contains(API), "{mails}");
    env.services.cleanup().await;
}

#[tokio::test]
async fn an_install_with_one_address_names_no_other_for_the_model_api() {
    let (env, _) = env(&[]).await;
    let methods = env.app.call(Method::GET, "/auth/methods", None, None).await;
    assert_eq!(methods.body.get("api_url"), Some(&Value::Null));
    let session = env.app.get("/auth/session", &env.owner.cookie).await;
    assert_eq!(session.body.get("api_url"), Some(&Value::Null));
    env.services.cleanup().await;
}
