#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

//! Every header of every kind of answer, in the order it is sent in.

use crate::common;

use std::fmt::Write;

use axum::body::Body;
use axum::http::{Method, Request, Version, header};
use common::v1::{Env, chat, messages};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

const APP_ORIGIN: &str = "https://app.example.com";

// Values that differ from run to run, or change with what an answer says.
const VARIES: [&str; 9] = [
    "content-length",
    "kaeso-cost",
    "kaeso-request-id",
    "server-timing",
    "retry-after",
    "retry-after-ms",
    "kaeso-limits",
    "set-cookie",
    "etag",
];

struct Asked {
    what: &'static str,
    request: axum::http::request::Builder,
    body: Option<Value>,
}

fn requests(env: &Env, host: &'static str) -> Vec<Asked> {
    let to = |method: Method, uri: &str| {
        Request::builder()
            .method(method)
            .uri(uri)
            .header(header::HOST, host)
    };
    let model = |uri: &str| {
        to(Method::POST, uri)
            .header("authorization", format!("Bearer {}", env.key))
            .header("anthropic-version", "2023-06-01")
            .header("content-type", "application/json")
    };
    let get = |uri: &str| to(Method::GET, uri);
    let stream = |mut body: Value| {
        body["stream"] = json!(true);
        Some(body)
    };
    let asked = |what, request, body| Asked {
        what,
        request,
        body,
    };
    vec![
        asked("health", get("/healthz"), None),
        asked("health, headers only", to(Method::HEAD, "/healthz"), None),
        asked("a static file", get("/robots.txt"), None),
        asked("no such route", get("/nowhere"), None),
        asked("no such method", to(Method::DELETE, "/v1/messages"), None),
        asked("no such route of the model API", get("/v1/nowhere"), None),
        asked(
            "a preflight for no such route",
            to(Method::OPTIONS, "/v1/nowhere").header("access-control-request-method", "POST"),
            None,
        ),
        // Sets one of the headers every answer gets itself.
        asked(
            "a refused token request",
            to(Method::POST, "/oauth/token"),
            None,
        ),
        asked("no such platform route", get("/platform/v1/nowhere"), None),
        asked("signed out", get("/platform/v1/auth/session"), None),
        asked("the platform", get("/platform/v1/auth/methods"), None),
        asked("a redirect", get("/oauth/authorize"), None),
        asked("the portal", to(Method::POST, "/mcp"), None),
        asked(
            "no key",
            to(Method::POST, "/v1/messages"),
            Some(messages("claude-haiku-4-5", "Hi")),
        ),
        asked(
            "a reply",
            model("/v1/messages"),
            Some(messages("claude-haiku-4-5", "Hi")),
        ),
        asked(
            "a stream",
            model("/v1/messages"),
            stream(messages("claude-haiku-4-5", "Hi")),
        ),
        asked(
            "a stream over HTTP/2",
            model("/v1/messages").version(Version::HTTP_2),
            stream(messages("claude-haiku-4-5", "Hi")),
        ),
        asked(
            "a stream in another format",
            model("/v1/chat/completions"),
            stream(chat("claude-haiku-4-5", "Hi")),
        ),
        asked(
            "not a request",
            model("/v1/messages"),
            Some(json!("not a request")),
        ),
        asked(
            "the provider's error",
            model("/v1/messages"),
            Some(messages("claude-haiku-4-5", "[mock:error=overloaded]")),
        ),
        asked(
            "no such model",
            model("/v1/chat/completions"),
            Some(chat("nothing-like-it", "Hi")),
        ),
        asked(
            "a preflight",
            to(Method::OPTIONS, "/v1/messages").header("access-control-request-method", "POST"),
            None,
        ),
    ]
}

async fn answers(env: &Env, host: &'static str, out: &mut String) {
    for origin in [None, Some(APP_ORIGIN), Some("https://other.example.com")] {
        for asked in requests(env, host) {
            let request = match origin {
                Some(origin) => asked.request.header(header::ORIGIN, origin),
                None => asked.request,
            };
            let body = asked
                .body
                .map_or_else(Body::empty, |b| Body::from(b.to_string()));
            answer(
                env,
                asked.what,
                host,
                origin,
                request.body(body).unwrap(),
                out,
            )
            .await;
        }
    }
}

async fn answer(
    env: &Env,
    what: &str,
    host: &str,
    origin: Option<&str>,
    request: Request<Body>,
    out: &mut String,
) {
    let from = origin.unwrap_or("no origin");
    write!(
        out,
        "{what} ({} {} at {host} from {from})",
        request.method(),
        request.uri()
    )
    .unwrap();
    let reply = env.app.router.clone().oneshot(request).await.unwrap();
    writeln!(out, " {}", reply.status().as_u16()).unwrap();
    for (name, value) in reply.headers() {
        let value = if VARIES.contains(&name.as_str()) {
            "..."
        } else {
            value.to_str().unwrap()
        };
        writeln!(out, "    {name}: {value}").unwrap();
    }
    reply.into_body().collect().await.unwrap();
}

#[tokio::test]
async fn every_answer_has_the_same_headers_in_the_same_order() {
    let mut out = String::new();
    for (title, settings) in [
        ("no web app", vec![]),
        (
            "a web app and a host of its own for the model API",
            vec![
                ("KAESO_CORS_ALLOWED_ORIGINS", APP_ORIGIN),
                ("KAESO_API_URL", "https://llm.example.com"),
            ],
        ),
    ] {
        let env = common::v1::env(None, Some(&settings)).await;
        writeln!(out, "=== {title}").unwrap();
        answers(&env, "kaeso.test", &mut out).await;
        if settings.len() > 1 {
            answers(&env, "llm.example.com", &mut out).await;
        }
        let base = format!("/orgs/{}/projects/{}/limits", env.owner.org_id, env.project);
        let limit = json!({ "level": "project", "kind": "spend_budget", "period": "month", "amount": "0.0000001", "hard": true });
        let made = env.app.post(&base, limit, Some(&env.owner.cookie)).await;
        assert_eq!(made.status, 201, "{:?}", made.body);
        for asked in requests(&env, "kaeso.test")
            .into_iter()
            .filter(|a| a.what.starts_with("a reply") || a.what == "a stream")
        {
            let body = Body::from(asked.body.unwrap().to_string());
            let request = asked.request.body(body).unwrap();
            answer(
                &env,
                "refused by a limit",
                "kaeso.test",
                None,
                request,
                &mut out,
            )
            .await;
        }
    }
    insta::assert_snapshot!("answer_headers", out);
}
