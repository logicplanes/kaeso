#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use crate::common;

use axum::http::StatusCode;
use common::v1::{Env, OPENAI_SECRET};
use futures::{SinkExt, StreamExt};
use kaeso_server::model_api::hooks::Outcome;
use rust_decimal::Decimal;
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::{Error as WsError, Message};

const MODEL: &str = "gpt-realtime-2.1";
const PATH: &str = "/v1/realtime";

type Client =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

fn fixture(rel: &str) -> Value {
    let path = kaeso_testkit::mock_provider::kpp_fixtures()
        .join("openai_realtime")
        .join(rel);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn projects(env: &Env) -> String {
    format!("/orgs/{}/projects/{}", env.owner.org_id, env.project)
}

// A realtime model KPMR doesn't list, with the realtime model's prices and small limits, so one
// response's worst case is a fraction of a cent and a budget test can tell a session's spend
// from its reservation.
const SMALL: &str = "gpt-realtime-small";

// The model the session's fixtures have transcribe what the app says.
const TRANSCRIBER: &str = "gpt-4o-mini-transcribe";

fn unlisted(model: &str) -> Value {
    json!({
        "provider": "openai",
        "model_id": model,
        "custom": true,
        "overrides": {
            "input_modalities": ["text", "audio"],
            "output_modalities": ["text", "audio"],
            "context_limit": 100,
            "output_limit": 50,
            "input_price": "4",
            "output_price": "24",
            "cache_read_price": "0.4",
            "input_audio_price": "32",
            "output_audio_price": "64",
            "cache_read_audio_price": "0.4",
            "egress_dialect": "openai_responses",
        },
    })
}

async fn env() -> (Env, String) {
    let capture = std::sync::Arc::new(common::v1::Capture::default());
    serve(common::v1::env(Some(capture), None).await).await
}

async fn serve(env: Env) -> (Env, String) {
    for model in [
        json!({ "provider": "openai", "model_id": MODEL }),
        unlisted(SMALL),
        unlisted("gpt-realtime-refused"),
        unlisted("gpt-realtime-busy"),
        unlisted("gpt-realtime-exact"),
    ] {
        let r = env
            .app
            .post(
                &format!("{}/models", projects(&env)),
                model,
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let router = env.app.router.clone();
    tokio::spawn(async move { axum::serve(listener, router).await });
    (env, format!("ws://{addr}"))
}

struct Opened {
    ws: Client,
    id: String,
    subprotocol: Option<String>,
}

async fn open_with(base: &str, path: &str, headers: &[(&str, &str)]) -> Result<Opened, WsError> {
    let mut req = format!("{base}{path}").into_client_request().unwrap();
    for (name, value) in headers {
        req.headers_mut().insert(
            axum::http::HeaderName::from_bytes(name.as_bytes()).unwrap(),
            value.parse().unwrap(),
        );
    }
    let (ws, resp) = tokio_tungstenite::connect_async(req).await?;
    let header = |name: &str| {
        resp.headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
    };
    Ok(Opened {
        ws,
        id: header("kaeso-request-id").unwrap_or_default(),
        subprotocol: header("sec-websocket-protocol"),
    })
}

async fn open(base: &str, model: &str, key: &str) -> Result<Opened, WsError> {
    open_with(
        base,
        &format!("{PATH}?model={model}"),
        &[("authorization", &format!("Bearer {key}"))],
    )
    .await
}

fn refusal(err: WsError) -> (u16, Value) {
    let WsError::Http(resp) = err else {
        panic!("{err:?}")
    };
    let status = resp.status().as_u16();
    let body = resp.into_body().unwrap_or_default();
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

async fn send(ws: &mut Client, v: Value) {
    ws.send(Message::text(v.to_string())).await.unwrap();
}

async fn next(ws: &mut Client) -> Value {
    loop {
        match tokio::time::timeout(std::time::Duration::from_secs(10), ws.next())
            .await
            .expect("an event arrives")
            .expect("the session is open")
            .unwrap()
        {
            Message::Text(t) => return serde_json::from_str(t.as_str()).unwrap(),
            Message::Close(frame) => panic!("closed: {frame:?}"),
            _ => {}
        }
    }
}

async fn until(ws: &mut Client, ty: &str) -> Vec<Value> {
    let mut got = Vec::new();
    loop {
        let event = next(ws).await;
        let done = event["type"] == ty;
        got.push(event);
        if done {
            return got;
        }
    }
}

async fn until_closed(ws: &mut Client) -> (Vec<Value>, Option<u16>) {
    let mut got = Vec::new();
    let mut code = None;
    while let Some(Ok(msg)) = ws.next().await {
        match msg {
            Message::Text(t) => got.push(serde_json::from_str(t.as_str()).unwrap()),
            Message::Close(frame) => {
                code = frame.map(|f| u16::from(f.code));
                break;
            }
            _ => {}
        }
    }
    (got, code)
}

async fn outcome(env: &Env, id: &str) -> Outcome {
    tokio::time::timeout(std::time::Duration::from_secs(10), env.capture.recorded(id))
        .await
        .expect("the session was logged")
}

fn handshakes(env: &Env) -> Vec<kaeso_testkit::mock_provider::Received> {
    env.mock
        .received()
        .into_iter()
        .filter(|r| r.method == "GET" && r.path == PATH)
        .collect()
}

fn sent_events(env: &Env) -> Vec<Value> {
    env.mock
        .received()
        .into_iter()
        .filter(|r| r.method == "WS" && r.path == PATH)
        .map(|r| r.json())
        .collect()
}

async fn key_with(env: &Env, body: Value) -> Value {
    let r = env
        .app
        .post(
            &format!("{}/keys", projects(env)),
            body,
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    r.body
}

async fn catalogue_id(env: &Env, model: &str) -> String {
    let models = env
        .app
        .get(&format!("{}/models", projects(env)), &env.owner.cookie)
        .await;
    models.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["model_id"] == model)
        .unwrap_or_else(|| panic!("{model} is in the catalogue"))["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn alias(env: &Env, name: &str, route: Value) {
    let r = env
        .app
        .post(
            &format!("{}/aliases", projects(env)),
            json!({ "name": name, "route": route }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
}

#[tokio::test]
async fn a_session_runs_on_the_projects_key_and_is_logged_once_with_tokens_audio_and_cost() {
    let (env, base) = env().await;
    let Opened { mut ws, id, .. } = open(&base, MODEL, &env.key).await.unwrap();
    assert_eq!(next(&mut ws).await, fixture("server/session-created.json"));
    send(&mut ws, fixture("client/session-update.json")).await;
    assert_eq!(next(&mut ws).await["type"], "session.updated");
    send(&mut ws, fixture("client/conversation-item-create.json")).await;
    send(&mut ws, fixture("client/input-audio-buffer-append.json")).await;
    send(&mut ws, fixture("client/input-audio-buffer-commit.json")).await;
    assert_eq!(
        next(&mut ws).await["type"],
        "conversation.item.input_audio_transcription.completed"
    );
    send(&mut ws, fixture("client/response-create.json")).await;
    let turn = until(&mut ws, "response.done").await;
    assert_eq!(turn.len(), 9);
    assert_eq!(turn.last().unwrap(), &fixture("server/response-done.json"));
    ws.close(None).await.unwrap();

    let handshake = handshakes(&env).pop().unwrap();
    assert_eq!(
        handshake.header("authorization"),
        Some(format!("Bearer {OPENAI_SECRET}").as_str())
    );
    assert_eq!(handshake.query.as_deref(), Some("model=gpt-realtime-2.1"));
    let sent = sent_events(&env);
    assert_eq!(sent.len(), 5);
    assert_eq!(sent[0], fixture("client/session-update.json"));
    assert_eq!(sent[4], fixture("client/response-create.json"));
    assert!(
        !env.mock
            .received()
            .iter()
            .any(|r| format!("{:?}", r.headers).contains(&env.key)
                || String::from_utf8_lossy(&r.body).contains(&env.key)),
        "the Kaeso key never reaches OpenAI"
    );

    let o = outcome(&env, &id).await;
    assert_eq!(kaeso_server::services::logs::endpoint(&o), "realtime");
    assert!(
        o.credential_id.is_some(),
        "the log names the provider key that paid"
    );
    assert_eq!(o.status, 101);
    assert_eq!(o.error_kind, None);
    assert_eq!(o.requested_model.as_deref(), Some(MODEL));
    let usage = o.usage.clone().unwrap();
    assert_eq!(
        (
            usage.input_tokens,
            usage.cache_read_tokens,
            usage.output_tokens
        ),
        (136, 64, 53)
    );
    assert_eq!(
        (usage.input_audio_tokens, usage.output_audio_tokens),
        (Some(50), Some(40))
    );
    let media = o.media.clone().unwrap();
    assert_eq!(
        (media.input_ms, media.output_ms),
        (100, 200),
        "4800 and 9600 bytes of 24 kHz PCM"
    );
    assert!(o.duration > std::time::Duration::ZERO);
    // 80 text and 6 image tokens in at $4 and $5, 60 cached text and audio and 4 cached image
    // tokens at $0.40 and $0.50, 50 audio tokens in at $32, 13 text tokens out at $24 and 40
    // audio tokens out at $64, per million; and the transcript's 13 audio tokens in at $3 and 9
    // out at $5 of gpt-4o-mini-transcribe.
    assert_eq!(
        kaeso_server::services::usage::costed(&o).1,
        "0.004932".parse::<Decimal>().unwrap()
    );
    assert!(o.content_kept);
    // What was typed and what the audio said, as an OpenAI Responses request the console shows
    // as a conversation; never the audio.
    let body: Value = serde_json::from_slice(o.request_body.as_ref().unwrap()).unwrap();
    assert_eq!(body["model"], MODEL);
    let said = body.to_string();
    assert!(said.contains("You are a concise assistant."), "{said}");
    let input = body["input"].as_array().unwrap();
    assert_eq!(input.len(), 2, "{said}");
    for item in input {
        assert_eq!(item["role"], "user", "{said}");
        assert!(
            item.to_string()
                .contains("Say hello in one short sentence.")
        );
    }
    assert!(!said.contains("AAAA"), "no audio in the log: {said}");
    let reply = o.reply.unwrap();
    assert_eq!(reply.id, "resp_C9G5XyP8cLeWq5SnJvDhB");
    let reply = serde_json::to_string(&reply).unwrap();
    assert!(reply.contains("Hello from the mock."), "{reply}");
}

#[tokio::test]
async fn a_model_priced_per_second_of_session_is_billed_for_how_long_the_session_lasted() {
    let (env, base) = env().await;
    let r = env
        .app
        .post(
            &format!("{}/models", projects(&env)),
            json!({
                "provider": "openai",
                "model_id": "gpt-live-small",
                "custom": true,
                "overrides": {
                    "input_modalities": ["text", "audio"],
                    "output_modalities": ["text", "audio"],
                    "context_limit": 100,
                    "output_limit": 50,
                    "unit_prices": [{ "per": "second", "of": "session", "usd": "0.0008334" }],
                    "egress_dialect": "openai_responses",
                },
            }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let Opened { mut ws, id, .. } = open(&base, "gpt-live-small", &env.key).await.unwrap();
    assert_eq!(next(&mut ws).await["type"], "session.created");
    env.app.clock.advance(time::Duration::seconds(90));
    send(&mut ws, fixture("client/response-create.json")).await;
    until(&mut ws, "response.done").await;
    ws.close(None).await.unwrap();
    let o = outcome(&env, &id).await;
    assert_eq!(o.media.as_ref().unwrap().session_ms, 90_000);
    assert!(o.usage.as_ref().unwrap().output_tokens > 0);
    assert_eq!(
        kaeso_server::services::usage::costed(&o).1,
        "0.075006".parse::<Decimal>().unwrap(),
        "90 s at $0.0008334, and the tokens of a model priced by its session cost nothing"
    );
    assert!(kaeso_server::services::usage::cost_known(&o));
}

#[tokio::test]
async fn kaeso_log_content_off_keeps_a_sessions_words_out_of_the_log() {
    let (env, base) = env().await;
    let bearer = format!("Bearer {}", env.key);
    let path = format!("{PATH}?model={MODEL}");
    let Opened { mut ws, id, .. } = open_with(
        &base,
        &path,
        &[("authorization", &bearer), ("kaeso-log-content", "off")],
    )
    .await
    .unwrap();
    next(&mut ws).await;
    send(&mut ws, fixture("client/conversation-item-create.json")).await;
    send(&mut ws, fixture("client/response-create-bare.json")).await;
    until(&mut ws, "response.done").await;
    ws.close(None).await.unwrap();
    let o = outcome(&env, &id).await;
    assert!(!o.content_kept);
    assert_eq!(o.request_body, None);
    assert!(o.reply.is_none());
    assert_eq!(o.usage.unwrap().output_tokens, 53);

    let err = open_with(
        &base,
        &path,
        &[("authorization", &bearer), ("kaeso-log-content", "on")],
    )
    .await
    .err()
    .unwrap();
    let (status, body) = refusal(err);
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["error"]["param"], "kaeso-log-content");
    assert!(
        handshakes(&env).len() == 1,
        "OpenAI never heard of the refused one"
    );
}

#[tokio::test]
async fn a_project_without_content_logging_keeps_no_transcripts() {
    let (env, base) = env().await;
    let r = env
        .app
        .call(
            axum::http::Method::PATCH,
            &format!("{}/logs/settings", projects(&env)),
            Some(json!({ "content_logging": false })),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    let Opened { mut ws, id, .. } = open(&base, MODEL, &env.key).await.unwrap();
    next(&mut ws).await;
    send(&mut ws, fixture("client/conversation-item-create.json")).await;
    send(&mut ws, fixture("client/response-create-bare.json")).await;
    until(&mut ws, "response.done").await;
    ws.close(None).await.unwrap();
    let o = outcome(&env, &id).await;
    assert!(!o.content_kept);
    assert_eq!(o.request_body, None);
    assert!(o.reply.is_none());
    assert_eq!(o.usage.unwrap().output_tokens, 53);
}

#[tokio::test]
async fn a_browser_sends_its_key_in_a_subprotocol_that_is_never_echoed_or_passed_on() {
    let (env, base) = env().await;
    let offered = format!("realtime, openai-insecure-api-key.{}", env.key);
    let Opened {
        mut ws,
        subprotocol,
        ..
    } = open_with(
        &base,
        &format!("{PATH}?model={MODEL}"),
        &[("sec-websocket-protocol", &offered)],
    )
    .await
    .unwrap();
    assert_eq!(subprotocol.as_deref(), Some("realtime"));
    assert_eq!(next(&mut ws).await["type"], "session.created");
    ws.close(None).await.unwrap();
    let handshake = handshakes(&env).pop().unwrap();
    assert_eq!(handshake.header("sec-websocket-protocol"), None);
    assert_eq!(
        handshake.header("authorization"),
        Some(format!("Bearer {OPENAI_SECRET}").as_str())
    );
}

#[tokio::test]
async fn what_kaeso_cannot_open_is_refused_in_openais_format_before_the_upgrade() {
    let (env, base) = env().await;
    let bearer = format!("Bearer {}", env.key);
    let with_model = format!("{PATH}?model={MODEL}");
    type Refusal<'a> = (String, Vec<(&'a str, &'a str)>, u16, Option<&'a str>);
    let cases: Vec<Refusal> = vec![
        (with_model.clone(), vec![], 401, None),
        (
            with_model.clone(),
            vec![("authorization", "Bearer sk-kso-wrong")],
            401,
            None,
        ),
        (
            with_model.clone(),
            vec![(
                "sec-websocket-protocol",
                "realtime, openai-insecure-api-key.sk-kso-wrong",
            )],
            401,
            None,
        ),
        (
            with_model.clone(),
            vec![(
                "authorization",
                "Bearer ek_68af296e8e408191a1120ab6383263c2",
            )],
            400,
            Some("ephemeral client secrets"),
        ),
        (
            with_model.clone(),
            vec![("authorization", &bearer), ("openai-beta", "realtime=v1")],
            400,
            Some("beta"),
        ),
        (
            with_model.clone(),
            vec![(
                "sec-websocket-protocol",
                "realtime, openai-beta.realtime-v1",
            )],
            400,
            Some("beta"),
        ),
        (
            format!("{PATH}?call_id=rtc_u1_9c6574da8b8a41a18da9308f4ad974ce"),
            vec![("authorization", &bearer)],
            400,
            Some("SIP"),
        ),
        (
            PATH.to_owned(),
            vec![("authorization", &bearer)],
            400,
            Some("`model`"),
        ),
        (
            format!("{PATH}?model=gpt-4o"),
            vec![("authorization", &bearer)],
            400,
            Some("not an OpenAI realtime model"),
        ),
        (
            format!("{PATH}?model=claude-haiku-4-5"),
            vec![("authorization", &bearer)],
            400,
            Some("not an OpenAI realtime model"),
        ),
        (
            format!("{PATH}?model=nope"),
            vec![("authorization", &bearer)],
            404,
            Some("does not exist"),
        ),
    ];
    for (path, headers, status, says) in cases {
        let err = open_with(&base, &path, &headers).await.err().unwrap();
        let (got, body) = refusal(err);
        assert_eq!(got, status, "{path} {headers:?}: {body}");
        let message = body["error"]["message"].as_str().unwrap_or_default();
        assert!(!message.is_empty(), "{path}: {body}");
        assert!(body["error"]["type"].is_string(), "{path}: {body}");
        if let Some(says) = says {
            assert!(message.contains(says), "{path}: {message}");
        }
    }
    assert!(handshakes(&env).is_empty(), "OpenAI was never asked");
}

#[tokio::test]
async fn webrtc_client_secrets_sip_and_translations_are_refused_in_openais_format() {
    let (env, _) = env().await;
    for (method, path, status, says) in [
        ("POST", "/v1/realtime/calls", 400, "WebRTC"),
        ("POST", "/v1/realtime/client_secrets", 400, "client secrets"),
        ("POST", "/v1/realtime/sessions", 400, "client secrets"),
        (
            "POST",
            "/v1/realtime/transcription_sessions",
            400,
            "client secrets",
        ),
        ("POST", "/v1/realtime/calls/rtc_1/accept", 400, "SIP"),
        ("POST", "/v1/realtime/calls/rtc_1/hangup", 400, "SIP"),
        ("GET", "/v1/realtime/translations", 400, "translation"),
        ("GET", "/v1/realtime/unknown", 404, "does not serve"),
        (
            "GET",
            "/v1/realtime?model=gpt-realtime-2.1",
            400,
            "WebSocket",
        ),
    ] {
        let req = axum::http::Request::builder()
            .uri(path)
            .method(method)
            .header("authorization", format!("Bearer {}", env.key))
            .body(axum::body::Body::empty())
            .unwrap();
        let resp = tower::ServiceExt::oneshot(env.app.router.clone(), req)
            .await
            .unwrap();
        assert_eq!(resp.status().as_u16(), status, "{method} {path}");
        let body = axum::body::to_bytes(resp.into_body(), 1 << 20)
            .await
            .unwrap();
        let body: Value = serde_json::from_slice(&body).unwrap();
        let message = body["error"]["message"].as_str().unwrap();
        assert!(message.contains(says), "{path}: {message}");
        assert_eq!(body["error"]["type"], "invalid_request_error", "{path}");
    }
    assert!(handshakes(&env).is_empty());
}

#[tokio::test]
async fn the_model_that_transcribes_is_held_to_a_keys_list_and_passes_without_one() {
    let (env, base) = env().await;
    let own = catalogue_id(&env, MODEL).await;
    let narrow = key_with(&env, json!({ "name": "narrow", "models": [own] })).await;
    let update = |model: &str| json!({"type": "session.update", "session": {"type": "realtime", "audio": {"input": {"transcription": {"model": model}}}}});
    let key = narrow["secret"].as_str().unwrap();
    let Opened { mut ws, .. } = open(&base, MODEL, key).await.unwrap();
    assert_eq!(next(&mut ws).await["type"], "session.created");
    send(&mut ws, update(TRANSCRIBER)).await;
    let event = next(&mut ws).await;
    assert_eq!(event["type"], "error", "{event}");
    let field = "session.audio.input.transcription.model";
    assert_eq!(event["error"]["param"], field);
    assert_eq!(
        event["error"]["message"],
        format!(
            "You can't use `{TRANSCRIBER}` in `{field}`; an admin can add it to the project or your models."
        )
    );
    assert!(sent_events(&env).is_empty(), "it went out");

    // The project doesn't have the model either; a key without a list goes on as before.
    let Opened { mut ws, .. } = open(&base, MODEL, &env.key).await.unwrap();
    assert_eq!(next(&mut ws).await["type"], "session.created");
    send(&mut ws, update(TRANSCRIBER)).await;
    assert_eq!(next(&mut ws).await["type"], "session.updated");
}

#[tokio::test]
async fn the_model_is_held_to_the_keys_model_access_at_open_and_in_session_update() {
    let (env, base) = env().await;
    let gpt = catalogue_id(&env, "gpt-4o").await;
    let narrow = key_with(&env, json!({ "name": "narrow", "models": [gpt] })).await;
    let err = open(&base, MODEL, narrow["secret"].as_str().unwrap())
        .await
        .err()
        .unwrap();
    let (status, body) = refusal(err);
    assert_eq!(status, 404, "{body}");
    assert_eq!(
        body["error"]["message"],
        "The model `gpt-realtime-2.1` does not exist or this key may not use it."
    );
    assert!(handshakes(&env).is_empty());

    let Opened { mut ws, .. } = open(&base, MODEL, &env.key).await.unwrap();
    next(&mut ws).await;
    for (session, param, says) in [
        (
            json!({"type": "realtime", "model": "gpt-4o"}),
            "session.model",
            "keeps the model it opened with",
        ),
        (
            json!({"type": "realtime", "model": "nope"}),
            "session.model",
            "does not exist or this key may not use it",
        ),
        (
            json!({"type": "transcription"}),
            "session.type",
            "transcription-only",
        ),
    ] {
        send(
            &mut ws,
            json!({"type": "session.update", "event_id": format!("event_{param}"), "session": session}),
        )
        .await;
        let event = next(&mut ws).await;
        assert_eq!(event["type"], "error", "{event}");
        assert_eq!(event["error"]["type"], "invalid_request_error");
        assert_eq!(event["error"]["param"], param);
        assert_eq!(
            event["error"]["event_id"],
            format!("event_{param}"),
            "the error names the event it answers"
        );
        assert!(
            event["error"]["message"].as_str().unwrap().contains(says),
            "{event}"
        );
    }
    assert!(sent_events(&env).is_empty(), "none of them reached OpenAI");
    send(
        &mut ws,
        json!({"type": "session.update", "session": {"type": "realtime", "model": format!("openai/{MODEL}")}}),
    )
    .await;
    assert_eq!(next(&mut ws).await["type"], "session.updated");
    assert_eq!(
        sent_events(&env)[0]["session"]["model"],
        MODEL,
        "OpenAI gets its own name for the model"
    );
    ws.close(None).await.unwrap();
}

#[tokio::test]
async fn an_alias_chooses_its_model_before_the_socket_opens_and_keeps_it() {
    let (env, base) = env().await;
    let realtime = catalogue_id(&env, MODEL).await;
    let claude = catalogue_id(&env, "claude-haiku-4-5").await;
    alias(&env, "voice", json!({ "type": "model", "model": realtime })).await;
    alias(
        &env,
        "voice-second",
        json!({
            "type": "model",
            "model": claude,
            "fall_back_on": ["unsupported"],
            "fallback": { "type": "model", "model": realtime },
        }),
    )
    .await;
    alias(
        &env,
        "voice-stuck",
        json!({
            "type": "model",
            "model": claude,
            "fall_back_on": ["limited"],
            "fallback": { "type": "model", "model": realtime },
        }),
    )
    .await;

    let Opened { mut ws, id, .. } = open(&base, "voice", &env.key).await.unwrap();
    next(&mut ws).await;
    send(
        &mut ws,
        json!({"type": "session.update", "session": {"type": "realtime", "model": "voice"}}),
    )
    .await;
    assert_eq!(next(&mut ws).await["type"], "session.updated");
    ws.close(None).await.unwrap();
    assert_eq!(
        handshakes(&env).pop().unwrap().query.as_deref(),
        Some("model=gpt-realtime-2.1")
    );
    assert_eq!(sent_events(&env)[0]["session"]["model"], MODEL);
    let o = outcome(&env, &id).await;
    assert_eq!(o.requested_model.as_deref(), Some("voice"));
    assert_eq!(o.model_id.as_deref(), Some(MODEL));
    assert!(o.fallbacks.is_empty());

    let Opened { mut ws, id, .. } = open(&base, "voice-second", &env.key).await.unwrap();
    assert_eq!(next(&mut ws).await["type"], "session.created");
    ws.close(None).await.unwrap();
    let o = outcome(&env, &id).await;
    assert_eq!(o.model_id.as_deref(), Some(MODEL));
    assert_eq!(o.fallbacks.len(), 1);
    assert_eq!(o.fallbacks[0].model, "anthropic/claude-haiku-4-5");

    let before = handshakes(&env).len();
    let err = open(&base, "voice-stuck", &env.key).await.err().unwrap();
    let (status, body) = refusal(err);
    assert_eq!(status, 400, "{body}");
    assert_eq!(handshakes(&env).len(), before);
}

// Sessions aren't measured, so a `best` step takes its branches in the route's order, and its
// own `fall_back_on` decides whether a failed branch moves on to the next.
#[tokio::test]
async fn a_best_step_takes_its_branches_in_the_routes_order_and_falls_back_as_it_says() {
    let (env, base) = env().await;
    let realtime = catalogue_id(&env, MODEL).await;
    let claude = catalogue_id(&env, "claude-haiku-4-5").await;
    let best = |fall_back_on: Value| {
        json!({
            "type": "best",
            "by": "latency",
            "branches": [
                { "step": { "type": "model", "model": claude } },
                { "step": { "type": "model", "model": realtime } },
            ],
            "fall_back_on": fall_back_on,
        })
    };
    alias(&env, "voice-best", best(json!(["unsupported"]))).await;
    alias(&env, "voice-best-stuck", best(json!(["limited"]))).await;

    let Opened { mut ws, id, .. } = open(&base, "voice-best", &env.key).await.unwrap();
    assert_eq!(next(&mut ws).await["type"], "session.created");
    ws.close(None).await.unwrap();
    let o = outcome(&env, &id).await;
    assert_eq!(o.model_id.as_deref(), Some(MODEL));
    assert_eq!(o.fallbacks.len(), 1);
    assert_eq!(o.fallbacks[0].model, "anthropic/claude-haiku-4-5");
    assert_eq!(o.fallbacks[0].path, "route.branches.0.step");
    assert_eq!(o.chose.len(), 1, "{:?}", o.chose);
    assert_eq!(o.chose[0].path, "route");
    assert_eq!(o.chose[0].branch, 0);
    assert_eq!(
        o.chose[0].branches[1].model.as_deref(),
        Some(format!("openai/{MODEL}").as_str())
    );
    assert!(o.chose[0].branches.iter().all(|b| b.value.is_none()));

    let before = handshakes(&env).len();
    let err = open(&base, "voice-best-stuck", &env.key)
        .await
        .err()
        .unwrap();
    let (status, body) = refusal(err);
    assert_eq!(status, 400, "{body}");
    assert_eq!(
        handshakes(&env).len(),
        before,
        "the next branch was never dialed"
    );
}

#[tokio::test]
async fn a_session_that_runs_out_of_budget_gets_an_error_event_and_is_closed() {
    let (env, base) = env().await;
    let key = key_with(&env, json!({ "name": "budgeted" })).await;
    let limit = |amount: &str| json!({ "level": "key", "key": key["id"], "kind": "spend_budget", "period": "day", "amount": amount, "hard": true });
    let limits = format!("{}/limits", projects(&env));
    let r = env
        .app
        .post(&limits, limit("0.007"), Some(&env.owner.cookie))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let budgeted = key["secret"].as_str().unwrap();

    // One response of this model may cost $0.0048 (50 tokens in at $32 and 50 out at $64 per
    // million), which the budget has room for; each response of the mock costs $0.0048416, so
    // the second one uses the budget up.
    let Opened { mut ws, id, .. } = open(&base, SMALL, budgeted).await.unwrap();
    next(&mut ws).await;
    send(&mut ws, fixture("client/response-create-bare.json")).await;
    until(&mut ws, "response.done").await;
    send(&mut ws, fixture("client/response-create-bare.json")).await;
    let (got, code) = until_closed(&mut ws).await;
    assert_eq!(code, Some(1008));
    let last = got.last().unwrap();
    assert_eq!(last["type"], "error", "{last}");
    assert_eq!(last["error"]["type"], "insufficient_quota");
    assert_eq!(last["error"]["code"], "insufficient_quota");
    assert!(
        last["error"]["message"]
            .as_str()
            .unwrap()
            .contains("budget"),
        "{last}"
    );
    assert_eq!(
        got[got.len() - 2]["type"],
        "response.done",
        "the response that used the budget up still arrives"
    );
    let o = outcome(&env, &id).await;
    assert_eq!(o.error_kind.as_deref(), Some("rate_limited"));
    assert_eq!(
        kaeso_server::services::usage::costed(&o).1,
        "0.0096832".parse::<Decimal>().unwrap(),
        "both responses are billed"
    );

    // A budget with less room than one response may cost opens no session.
    let small = key_with(&env, json!({ "name": "small" })).await;
    let r = env
        .app
        .post(
            &limits,
            json!({ "level": "key", "key": small["id"], "kind": "spend_budget", "period": "day", "amount": "0.001", "hard": true }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let before = handshakes(&env).len();
    let err = open(&base, SMALL, small["secret"].as_str().unwrap())
        .await
        .err()
        .unwrap();
    let (status, body) = refusal(err);
    assert_eq!(status, 429, "{body}");
    assert_eq!(handshakes(&env).len(), before);

    // A project that lowers a model's limits doesn't lower what a session reserves: OpenAI
    // isn't held to them, so KPMR's limits count.
    let listed = catalogue_id(&env, MODEL).await;
    env.app
        .call(
            axum::http::Method::PATCH,
            &format!("{}/models/{listed}", projects(&env)),
            Some(json!({ "overrides": { "context_limit": 100, "output_limit": 50 } })),
            Some(&env.owner.cookie),
        )
        .await
        .expect_status(StatusCode::OK);
    let roomy = key_with(&env, json!({ "name": "roomy" })).await;
    let r = env
        .app
        .post(
            &limits,
            json!({ "level": "key", "key": roomy["id"], "kind": "spend_budget", "period": "day", "amount": "1", "hard": true }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let err = open(&base, MODEL, roomy["secret"].as_str().unwrap())
        .await
        .err()
        .unwrap();
    let (status, body) = refusal(err);
    assert_eq!(
        status, 429,
        "a response may cost $5.12 at KPMR's limits: {body}"
    );
    assert_eq!(handshakes(&env).len(), before);
}

// Two sessions under one budget each see what the other has spent, not only their own spend.
#[tokio::test]
async fn sessions_under_one_budget_see_each_others_spend_while_they_run() {
    let (env, base) = env().await;
    let key = key_with(&env, json!({ "name": "shared" })).await;
    let r = env
        .app
        .post(
            &format!("{}/limits", projects(&env)),
            json!({ "level": "key", "key": key["id"], "kind": "spend_budget", "period": "day", "amount": "0.012", "hard": true }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let secret = key["secret"].as_str().unwrap();
    let Opened {
        ws: mut a,
        id: a_id,
        ..
    } = open(&base, SMALL, secret).await.unwrap();
    let Opened { ws: mut b, .. } = open(&base, SMALL, secret).await.unwrap();
    next(&mut a).await;
    next(&mut b).await;
    send(&mut a, fixture("client/response-create-bare.json")).await;
    until(&mut a, "response.done").await;
    send(&mut b, fixture("client/response-create-bare.json")).await;
    until(&mut b, "response.done").await;
    // $0.0096832 spent by the two together; A's second response passes $0.012.
    send(&mut a, fixture("client/response-create-bare.json")).await;
    let (got, code) = until_closed(&mut a).await;
    assert_eq!(code, Some(1008));
    assert_eq!(got.last().unwrap()["error"]["code"], "insufficient_quota");
    assert_eq!(
        outcome(&env, &a_id).await.error_kind.as_deref(),
        Some("rate_limited")
    );
    send(&mut b, fixture("client/response-create-bare.json")).await;
    let (got, code) = until_closed(&mut b).await;
    assert_eq!(code, Some(1008));
    assert_eq!(got.last().unwrap()["error"]["code"], "insufficient_quota");
}

async fn hard_budget(env: &Env, scope: Value) -> String {
    let mut body = json!({ "kind": "spend_budget", "period": "day", "hard": true });
    if let (Some(b), Some(s)) = (body.as_object_mut(), scope.as_object()) {
        b.extend(s.clone());
    }
    let r = env
        .app
        .post(
            &format!("{}/limits", projects(env)),
            body,
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    r.body["id"].as_str().unwrap().to_owned()
}

fn asks(instructions: &str) -> Value {
    json!({ "type": "response.create", "response": { "instructions": instructions } })
}

// OpenAI bills what it made of a response its session cut short, and says how much once Kaeso
// cancels it.
#[tokio::test]
async fn a_response_the_session_cuts_short_costs_what_openai_counts() {
    let (env, base) = env().await;
    let key = key_with(&env, json!({ "name": "leaves" })).await;
    let budget = hard_budget(
        &env,
        json!({ "level": "key", "key": key["id"], "amount": "1" }),
    )
    .await;
    let secret = key["secret"].as_str().unwrap();
    let Opened { mut ws, id, .. } = open(&base, SMALL, secret).await.unwrap();
    next(&mut ws).await;
    send(&mut ws, asks("[mock:slow]")).await;
    until(&mut ws, "response.output_audio.delta").await;
    ws.close(None).await.unwrap();
    until_closed(&mut ws).await;
    let o = outcome(&env, &id).await;
    assert_eq!(
        sent_events(&env).last().unwrap(),
        &json!({ "type": "response.cancel", "response_id": "resp_C9G5XyP8cLeWq5SnJvDhB" })
    );
    let usage = o.usage.clone().unwrap();
    assert_eq!(
        (
            usage.input_tokens,
            usage.cache_read_tokens,
            usage.output_tokens
        ),
        (136, 64, 53)
    );
    assert!(!o.usage_estimated);
    assert!(kaeso_server::services::usage::cost_known(&o));
    env.app.state.in_flight.settled().await;
    crate::limits::used(&env, &budget, "0.0048416").await;
}

// A provider that never says what it made of it still bills it, so Kaeso counts it itself.
#[tokio::test]
async fn a_response_openai_never_counts_costs_an_estimate() {
    let (env, base) = env().await;
    let key = key_with(&env, json!({ "name": "leaves" })).await;
    let budget = hard_budget(
        &env,
        json!({ "level": "key", "key": key["id"], "amount": "1" }),
    )
    .await;
    let secret = key["secret"].as_str().unwrap();
    let Opened { mut ws, id, .. } = open(&base, SMALL, secret).await.unwrap();
    next(&mut ws).await;
    send(&mut ws, fixture("client/response-create-bare.json")).await;
    until(&mut ws, "response.done").await;
    send(&mut ws, asks("[mock:slow][mock:silent]")).await;
    until(&mut ws, "response.output_audio.done").await;
    drop(ws);
    let o = outcome(&env, &id).await;
    assert!(o.usage_estimated);
    assert_eq!(kaeso_server::services::logs::cost_basis(&o), "estimated");
    let usage = o.usage.clone().unwrap();
    // The first response's 253 tokens are read again from the cache; the second's 200 ms of
    // speech are 4 tokens beside the words of it.
    assert_eq!(usage.cache_read_tokens, 64 + 253);
    assert_eq!(usage.output_audio_tokens, Some(40 + 4));
    assert!(usage.output_tokens > 53 + 4, "{usage:?}");
    assert!(usage.input_tokens > 136, "{usage:?}");
    env.app.state.in_flight.settled().await;
    let (_, cost) = kaeso_server::services::usage::costed(&o);
    assert!(cost > "0.0048416".parse::<Decimal>().unwrap());
    crate::limits::used(&env, &budget, &cost.to_string()).await;
}

#[tokio::test]
async fn a_transcript_kpmr_has_no_price_for_leaves_the_sessions_cost_unknown() {
    let (env, base) = env().await;
    let Opened { mut ws, id, .. } = open(&base, SMALL, &env.key).await.unwrap();
    next(&mut ws).await;
    // No `session.updated` named the transcription model.
    send(&mut ws, fixture("client/input-audio-buffer-commit.json")).await;
    next(&mut ws).await;
    ws.close(None).await.unwrap();
    let o = outcome(&env, &id).await;
    assert!(!kaeso_server::services::usage::cost_known(&o));
}

// After a budget period ends, a running session counts in the new one, which other requests may
// already have used up.
#[tokio::test]
async fn a_running_session_counts_in_the_budget_period_it_is_in() {
    let (env, base) = env().await;
    let key = key_with(&env, json!({ "name": "overnight" })).await;
    hard_budget(
        &env,
        json!({ "level": "key", "key": key["id"], "amount": "0.012" }),
    )
    .await;
    let secret = key["secret"].as_str().unwrap();
    let Opened { ws: mut a, .. } = open(&base, SMALL, secret).await.unwrap();
    next(&mut a).await;
    send(&mut a, fixture("client/response-create-bare.json")).await;
    until(&mut a, "response.done").await;
    env.app.clock.advance(time::Duration::days(1));
    let Opened { ws: mut b, .. } = open(&base, SMALL, secret).await.unwrap();
    next(&mut b).await;
    for _ in 0..2 {
        send(&mut b, fixture("client/response-create-bare.json")).await;
        until(&mut b, "response.done").await;
    }
    // The new day holds $0.0096832; A's next response passes $0.012 there, though the day it
    // opened in has room.
    send(&mut a, fixture("client/response-create-bare.json")).await;
    let (got, code) = until_closed(&mut a).await;
    assert_eq!(code, Some(1008));
    assert_eq!(got.last().unwrap()["error"]["code"], "insufficient_quota");
}

// A budget made while a session runs sees the session's spend at once, also what it spent
// before the budget existed in this period.
#[tokio::test]
async fn a_budget_made_during_a_session_counts_what_the_session_spent() {
    let (env, base) = env().await;
    let key = key_with(&env, json!({ "name": "late-budget" })).await;
    let Opened { mut ws, .. } = open(&base, SMALL, key["secret"].as_str().unwrap())
        .await
        .unwrap();
    next(&mut ws).await;
    send(&mut ws, fixture("client/response-create-bare.json")).await;
    until(&mut ws, "response.done").await;
    hard_budget(
        &env,
        json!({ "level": "key", "key": key["id"], "amount": "0.007" }),
    )
    .await;
    send(&mut ws, fixture("client/response-create-bare.json")).await;
    let (got, code) = until_closed(&mut ws).await;
    assert_eq!(code, Some(1008));
    assert_eq!(got.last().unwrap()["error"]["code"], "insufficient_quota");
}

// A route's later step goes on under the first step's reservation, but a budget of its own
// model must still have room for it.
#[tokio::test]
async fn a_route_falls_back_only_to_a_model_its_budgets_have_room_for() {
    let (env, base) = env().await;
    let refused = catalogue_id(&env, "gpt-realtime-refused").await;
    let small = catalogue_id(&env, SMALL).await;
    alias(
        &env,
        "voice-budgeted",
        json!({
            "type": "model",
            "model": refused,
            "fall_back_on": ["rejected"],
            "fallback": { "type": "model", "model": small },
        }),
    )
    .await;
    hard_budget(
        &env,
        json!({ "level": "project", "models": [small], "amount": "0.001" }),
    )
    .await;
    let before = handshakes(&env).len();
    let (status, body) = refusal(open(&base, "voice-budgeted", &env.key).await.err().unwrap());
    assert_eq!(status, 429, "{body}");
    let opened: Vec<_> = handshakes(&env)[before..]
        .iter()
        .map(|h| h.query.clone().unwrap_or_default())
        .collect();
    assert_eq!(
        opened,
        ["model=gpt-realtime-refused"],
        "the fallback was never dialed"
    );

    // A budget its worst case fits exactly has room, as it has for a session opened directly.
    let exact = catalogue_id(&env, "gpt-realtime-exact").await;
    alias(
        &env,
        "voice-exact",
        json!({
            "type": "model",
            "model": refused,
            "fall_back_on": ["rejected"],
            "fallback": { "type": "model", "model": exact },
        }),
    )
    .await;
    hard_budget(
        &env,
        json!({ "level": "project", "models": [exact], "amount": "0.0048" }),
    )
    .await;
    let Opened { mut ws, .. } = open(&base, "voice-exact", &env.key).await.unwrap();
    assert_eq!(next(&mut ws).await["type"], "session.created");
    ws.close(None).await.unwrap();
}

// A session counts as a request in the budget period its admission reserved it in, even when it
// ends in the next one.
#[tokio::test]
async fn a_session_counts_its_request_in_the_period_it_opened_in() {
    let capture = std::sync::Arc::new(common::v1::Capture::default());
    let (env, base) = serve(common::v1::env_charged(capture).await).await;
    let key = key_with(&env, json!({ "name": "one-a-day" })).await;
    let r = env
        .app
        .post(
            &format!("{}/limits", projects(&env)),
            json!({ "level": "key", "key": key["id"], "kind": "request_budget", "period": "day", "amount": 1 }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let budget = r.body["id"].as_str().unwrap().to_owned();
    let secret = key["secret"].as_str().unwrap();
    let Opened {
        ws: mut a,
        id: a_id,
        ..
    } = open(&base, SMALL, secret).await.unwrap();
    next(&mut a).await;
    env.app.clock.advance(time::Duration::days(1));
    let Opened {
        ws: mut b,
        id: b_id,
        ..
    } = open(&base, SMALL, secret).await.unwrap();
    next(&mut b).await;
    for (ws, id) in [(&mut a, &a_id), (&mut b, &b_id)] {
        send(ws, fixture("client/response-create-bare.json")).await;
        until(ws, "response.done").await;
        ws.close(None).await.unwrap();
        outcome(&env, id).await;
    }
    env.app.state.in_flight.settled().await;
    crate::limits::used(&env, &budget, "1").await;
}

// A session's usage reaches the day's usage and its budgets as it runs; its log entry adds only
// the rest, so nothing counts twice, also once the counters are rebuilt from the database.
#[tokio::test]
async fn a_sessions_usage_counts_once_in_its_budgets_and_the_days_usage() {
    let capture = std::sync::Arc::new(common::v1::Capture::default());
    let (env, base) = serve(common::v1::env_charged(capture).await).await;
    let key = key_with(&env, json!({ "name": "counted" })).await;
    let mut ids = Vec::new();
    for (kind, amount) in [("spend_budget", "100"), ("token_budget", "1000000")] {
        let r = env
            .app
            .post(
                &format!("{}/limits", projects(&env)),
                json!({ "level": "key", "key": key["id"], "kind": kind, "period": "day", "amount": amount }),
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
        ids.push(r.body["id"].as_str().unwrap().to_owned());
    }
    let Opened { mut ws, id, .. } = open(&base, SMALL, key["secret"].as_str().unwrap())
        .await
        .unwrap();
    next(&mut ws).await;
    for _ in 0..2 {
        send(&mut ws, fixture("client/response-create-bare.json")).await;
        until(&mut ws, "response.done").await;
    }
    // Both responses are in the budgets while the session is still open.
    crate::limits::used(&env, &ids[0], "0.0096832").await;
    crate::limits::used(&env, &ids[1], "506").await;
    ws.close(None).await.unwrap();
    let o = outcome(&env, &id).await;
    assert_eq!(o.settled.unwrap().tokens(), 506);
    env.app.state.in_flight.settled().await;
    crate::limits::used(&env, &ids[0], "0.0096832").await;
    crate::limits::used(&env, &ids[1], "506").await;

    kaeso_server::services::usage::flush(&env.app.state)
        .await
        .unwrap();
    let (requests, input, output, audio, cost): (i64, i64, i64, i64, Decimal) = sqlx::query_as(
        "SELECT sum(requests)::bigint, sum(input_tokens)::bigint, sum(output_tokens)::bigint, sum(audio_ms)::bigint, sum(cost) FROM usage_daily WHERE model_id = $1",
    )
    .bind(SMALL)
    .fetch_one(&env.app.state.pg)
    .await
    .unwrap();
    assert_eq!(
        (requests, input, output, audio),
        (1, 272, 106, 400),
        "one request, both responses and their 200 ms of audio each"
    );
    assert_eq!(cost, "0.0096832".parse::<Decimal>().unwrap());
    crate::limits::lose_valkey(&env).await;
    crate::limits::used(&env, &ids[0], "0.0096832").await;
    crate::limits::used(&env, &ids[1], "506").await;
}

#[tokio::test]
async fn a_session_counts_against_the_keys_request_rate() {
    let (env, base) = env().await;
    let key = key_with(&env, json!({ "name": "rated" })).await;
    let r = env
        .app
        .post(
            &format!("{}/limits", projects(&env)),
            json!({ "level": "key", "key": key["id"], "kind": "request_rate", "period": "minute", "amount": 1 }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let rated = key["secret"].as_str().unwrap();
    let Opened { mut ws, .. } = open(&base, MODEL, rated).await.unwrap();
    next(&mut ws).await;
    ws.close(None).await.unwrap();
    until_closed(&mut ws).await;
    let (status, body) = refusal(open(&base, MODEL, rated).await.err().unwrap());
    assert_eq!(status, 429, "{body}");
    assert_eq!(body["error"]["type"], "rate_limit_error");
}

// A route that falls back after OpenAI refused its first model's socket is still one request
// to the key's request rate, as any request that falls back is.
#[tokio::test]
async fn a_route_falls_back_after_a_refused_socket_within_one_request_of_the_rate() {
    let (env, base) = env().await;
    let refused = catalogue_id(&env, "gpt-realtime-refused").await;
    let realtime = catalogue_id(&env, MODEL).await;
    alias(
        &env,
        "voice-fallback",
        json!({
            "type": "model",
            "model": refused,
            "fall_back_on": ["rejected"],
            "fallback": { "type": "model", "model": realtime },
        }),
    )
    .await;
    let key = key_with(&env, json!({ "name": "rated" })).await;
    let r = env
        .app
        .post(
            &format!("{}/limits", projects(&env)),
            json!({ "level": "key", "key": key["id"], "kind": "request_rate", "period": "minute", "amount": 1 }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let rated = key["secret"].as_str().unwrap();
    let Opened { mut ws, id, .. } = open(&base, "voice-fallback", rated).await.unwrap();
    assert_eq!(next(&mut ws).await["type"], "session.created");
    ws.close(None).await.unwrap();
    let o = outcome(&env, &id).await;
    assert_eq!(o.model_id.as_deref(), Some(MODEL));
    assert_eq!(o.fallbacks.len(), 1);
    assert_eq!(o.fallbacks[0].status, 400);
    assert!(
        o.fallbacks[0]
            .error_message
            .contains("refused to open a session"),
        "{:?}",
        o.fallbacks[0]
    );
    let (status, _) = refusal(open(&base, MODEL, rated).await.err().unwrap());
    assert_eq!(status, 429, "the session counted once");

    // OpenAI's own limit on sessions comes back as a 429 that says so.
    let (status, body) = refusal(
        open(&base, "gpt-realtime-busy", &env.key)
            .await
            .err()
            .unwrap(),
    );
    assert_eq!(status, 429, "{body}");
    assert_eq!(
        body["error"]["message"],
        "OpenAI is limiting this project's realtime sessions; try again shortly."
    );
}

// A key disabled while its session runs stops the session at its next check.
#[tokio::test]
async fn a_key_disabled_during_a_session_ends_it() {
    let (env, base) = env().await;
    let key = key_with(&env, json!({ "name": "short-lived" })).await;
    let Opened { mut ws, id, .. } = open(&base, MODEL, key["secret"].as_str().unwrap())
        .await
        .unwrap();
    next(&mut ws).await;
    let r = env
        .app
        .post(
            &format!(
                "{}/keys/{}/disable",
                projects(&env),
                key["id"].as_str().unwrap()
            ),
            json!({}),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.body["state"], "disabled", "{:?}", r.body);
    // Other instances hear of a disabled key through Valkey; wait until this one refuses it.
    let secret = key["secret"].as_str().unwrap();
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(5);
    while common::v1::call_app(&env.app, "/v1/models", Some(secret), false, None)
        .await
        .status
        != StatusCode::UNAUTHORIZED
    {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the key still works"
        );
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    send(&mut ws, fixture("client/response-create-bare.json")).await;
    let (got, code) = until_closed(&mut ws).await;
    assert_eq!(code, Some(1008));
    let last = got.last().unwrap();
    assert_eq!(last["type"], "error", "{last}");
    assert!(
        last["error"]["message"].as_str().unwrap().contains("key"),
        "{last}"
    );
    assert_eq!(
        got[got.len() - 2]["type"],
        "response.done",
        "the response already asked for still arrives"
    );
    let o = outcome(&env, &id).await;
    assert_eq!(o.error_kind.as_deref(), Some("authentication"));
}

#[tokio::test]
async fn a_session_opens_only_from_the_allowed_networks_and_ends_when_a_list_leaves_it_out() {
    let (env, _) = env().await;
    // Unlike `serve`, this server hands the gateway each connection's address, as its own does.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("ws://{}", listener.local_addr().unwrap());
    let service = env
        .app
        .router
        .clone()
        .into_make_service_with_connect_info::<std::net::SocketAddr>();
    tokio::spawn(async move { axum::serve(listener, service).await });
    let allow = async |networks: Value| {
        let r = env
            .app
            .call(
                axum::http::Method::PUT,
                &format!("/orgs/{}/security/allowed-networks", env.owner.org_id),
                Some(json!({ "allowed_networks": networks })),
                Some(&env.owner.cookie),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
    };
    let refused = "This API key is not allowed from `127.0.0.1`; ask an admin to add it.";

    allow(json!(["203.0.113.0/24", "2001:db8::/32"])).await;
    let (status, body) = refusal(open(&base, MODEL, &env.key).await.err().unwrap());
    assert_eq!(status, 403, "{body}");
    assert_eq!(body["error"]["message"], refused, "{body}");
    assert!(handshakes(&env).is_empty(), "OpenAI was never asked");

    allow(json!(["127.0.0.0/8"])).await;
    let Opened { mut ws, id, .. } = open(&base, MODEL, &env.key).await.unwrap();
    next(&mut ws).await;

    allow(json!(["203.0.113.0/24"])).await;
    let here = Some(std::net::IpAddr::from([127, 0, 0, 1]));
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(5);
    while kaeso_server::model_api::auth::authenticate_secret(&env.app.state, &env.key, here)
        .await
        .is_ok()
    {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the key still works from 127.0.0.1"
        );
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    send(&mut ws, fixture("client/response-create-bare.json")).await;
    let (got, code) = until_closed(&mut ws).await;
    assert_eq!(code, Some(1008));
    let last = got.last().unwrap();
    assert_eq!(last["type"], "error", "{last}");
    assert_eq!(last["error"]["message"], refused, "{last}");
    let o = outcome(&env, &id).await;
    assert_eq!(o.error_kind.as_deref(), Some("permission_denied"));
}

#[tokio::test]
async fn openais_error_events_reach_the_app_without_key_fragments() {
    let (env, base) = env().await;
    let Opened { mut ws, id, .. } = open(&base, MODEL, &env.key).await.unwrap();
    next(&mut ws).await;
    send(
        &mut ws,
        json!({"type": "conversation.item.create", "item": {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "[mock:error]"}]}}),
    )
    .await;
    let event = next(&mut ws).await;
    let sent = fixture("server/error-key.json");
    assert_eq!(event["type"], "error");
    assert_eq!(event["event_id"], sent["event_id"]);
    assert_eq!(event["error"]["code"], "invalid_api_key");
    let text = event.to_string();
    assert!(!text.contains("sk-proj"), "{text}");
    assert!(!text.contains("0000"), "{text}");
    assert!(
        sent.to_string().contains("sk-proj"),
        "the mock did quote a key"
    );

    // The session stays open after an error event, as OpenAI's does.
    send(
        &mut ws,
        json!({"type": "response.create", "response": {"instructions": "[mock:failed]"}}),
    )
    .await;
    let failed = next(&mut ws).await;
    assert_eq!(failed["response"]["status"], "failed");

    send(
        &mut ws,
        json!({"type": "response.cancel", "event_id": "[mock:close]"}),
    )
    .await;
    let (_, code) = until_closed(&mut ws).await;
    assert_eq!(code, Some(1011));
    let o = outcome(&env, &id).await;
    assert_eq!(o.status, 101);
    assert_eq!(o.error_kind.as_deref(), Some("provider_error"));
    let message = o.error_message.unwrap();
    assert!(message.contains("1011"), "{message}");
    assert!(!message.contains(OPENAI_SECRET));
}

#[tokio::test]
async fn text_that_is_no_event_closes_the_session_from_either_side() {
    let (env, base) = env().await;
    let Opened { mut ws, id, .. } = open(&base, MODEL, &env.key).await.unwrap();
    next(&mut ws).await;
    ws.send(Message::text("not json")).await.unwrap();
    let (got, code) = until_closed(&mut ws).await;
    assert_eq!(code, Some(1008));
    assert_eq!(got[0]["type"], "error");
    assert_eq!(got[0]["error"]["type"], "invalid_request_error");
    assert_eq!(
        outcome(&env, &id).await.error_kind.as_deref(),
        Some("invalid_request")
    );

    let Opened { mut ws, .. } = open(&base, MODEL, &env.key).await.unwrap();
    next(&mut ws).await;
    ws.send(Message::binary(vec![0u8; 8])).await.unwrap();
    let (got, code) = until_closed(&mut ws).await;
    assert_eq!(code, Some(1008));
    assert!(
        got[0]["error"]["message"]
            .as_str()
            .unwrap()
            .contains("binary")
    );

    let Opened { mut ws, .. } = open(&base, MODEL, &env.key).await.unwrap();
    next(&mut ws).await;
    send(
        &mut ws,
        json!({"type": "response.cancel", "event_id": "[mock:garbage]"}),
    )
    .await;
    let (got, code) = until_closed(&mut ws).await;
    assert_eq!(code, Some(1011));
    assert_eq!(got[0]["error"]["type"], "server_error");
    assert!(sent_events(&env).iter().all(|e| e["type"].is_string()));
}

#[tokio::test]
async fn an_event_over_the_size_limit_is_refused_and_never_reaches_openai() {
    let (env, base) = env().await;
    let limit = kaeso_codecs::openai_realtime::MAX_EVENT_BYTES;
    let Opened { mut ws, id, .. } = open(&base, MODEL, &env.key).await.unwrap();
    next(&mut ws).await;
    let frame = r#"{"type":"input_audio_buffer.append","audio":""}"#.len();
    let fits = format!(
        r#"{{"type":"input_audio_buffer.append","audio":"{}"}}"#,
        "A".repeat(limit - frame)
    );
    assert_eq!(fits.len(), limit);
    ws.send(Message::text(fits)).await.unwrap();
    let over = format!(
        r#"{{"type":"input_audio_buffer.append","audio":"{}"}}"#,
        "A".repeat(limit - frame + 1)
    );
    ws.send(Message::text(over)).await.unwrap();
    let (got, code) = until_closed(&mut ws).await;
    assert_eq!(code, Some(1008));
    assert_eq!(got[0]["type"], "error");
    assert_eq!(
        got[0]["error"]["message"],
        "An event may be at most 16 MiB; send audio in smaller pieces."
    );
    let sent = sent_events(&env);
    assert_eq!(
        sent,
        vec![json!({"bytes": limit})],
        "only the one that fits"
    );
    let o = outcome(&env, &id).await;
    assert_eq!(o.error_kind.as_deref(), Some("request_too_large"));
    assert!(o.media.unwrap().input_ms > 0);
}
