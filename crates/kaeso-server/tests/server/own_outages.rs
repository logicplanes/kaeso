use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use secrecy::ExposeSecret;
use tower::ServiceExt;

use crate::common;

const OPENAI: &str = "authorization";

#[tokio::test]
async fn without_postgresql_every_format_says_to_try_again_soon() {
    let services = kaeso_testkit::services::TestServices::start().await;
    let pg = common::flaky_postgres::FlakyPostgres::start(services.pg_url.expose_secret()).await;
    let extra = [("KAESO_POSTGRES_URL", pg.url.as_str()), common::RACING];
    let env = common::v1::env_on(services, None, None, None, Some(&extra), false).await;
    pg.cut();

    let ask = |path: &'static str, header: &'static str| {
        let (router, key) = (env.app.router.clone(), env.key.clone());
        async move {
            let bearer = header == OPENAI || header == "anthropic-version";
            let mut req = Request::post(path).header("content-type", "application/json");
            if bearer {
                req = req.header("authorization", format!("Bearer {key}"));
            }
            req = match header {
                "anthropic-version" => req.header(header, "2023-06-01"),
                OPENAI => req,
                _ => req.header(header, &key),
            };
            let req = req.body(Body::from(r#"{"model":"m"}"#)).unwrap();
            let resp = router.oneshot(req).await.unwrap();
            let (status, headers) = (resp.status(), resp.headers().clone());
            let body = resp.into_body().collect().await.unwrap().to_bytes();
            (
                path,
                status,
                headers,
                String::from_utf8_lossy(&body).into_owned(),
            )
        }
    };
    let overloaded = StatusCode::from_u16(529).unwrap();
    let away = StatusCode::SERVICE_UNAVAILABLE;
    let formats = [
        ("/v1/chat/completions", OPENAI, away),
        ("/v1/responses", OPENAI, away),
        ("/v1/embeddings", OPENAI, away),
        ("/v1/images/generations", OPENAI, away),
        ("/v1/audio/speech", OPENAI, away),
        ("/v1/videos", OPENAI, away),
        ("/v1/decisions", OPENAI, away),
        ("/v1/batches", OPENAI, away),
        ("/v1/messages", "anthropic-version", overloaded),
        ("/v1beta/models/m:generateContent", "x-goog-api-key", away),
        ("/v2/rerank", OPENAI, away),
        ("/v1/systemone", OPENAI, overloaded),
        ("/v1/text-to-speech/voice", "xi-api-key", away),
    ];
    let answers =
        futures::future::join_all(formats.map(|(path, header, _)| ask(path, header))).await;
    for ((path, status, headers, body), (_, _, expected)) in answers.into_iter().zip(formats) {
        assert_eq!(status, expected, "{path}: {body}");
        assert!(
            body.contains("cannot check API keys right now"),
            "{path}: {body}"
        );
        let after = headers.get("retry-after").and_then(|v| v.to_str().ok());
        assert_eq!(after, Some("5"), "{path}: {body}");
    }
}
