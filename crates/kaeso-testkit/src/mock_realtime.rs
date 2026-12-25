use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::extract::{OriginalUri, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use bytes::Bytes;
use serde_json::{Value, json};

use crate::mock_provider::{Ctx, Received};

/// The bytes the mock's speech sockets send as audio.
pub const REALTIME_AUDIO: &[u8] = b"mock-audio";

/// The transcript the mock's realtime speech to text commits.
pub const REALTIME_TRANSCRIPT: &str = "Hello from the mock.";

// What the mock's sockets hear, for tests to read back: the handshake as a `GET` and each
// message from Kaeso as a `WS` entry.
fn record(
    ctx: &Ctx,
    method: &str,
    path: &str,
    query: Option<&str>,
    headers: &HeaderMap,
    body: &str,
) {
    let headers = headers
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or_default().to_owned()))
        .collect();
    ctx.record(Received {
        method: method.to_owned(),
        path: path.to_owned(),
        query: query.map(str::to_owned),
        headers,
        body: Bytes::from(body.to_owned()),
    });
}

/// ElevenLabs' realtime sockets: speech from text in one or several contexts, dialogue, and
/// speech to text. A key named `refuse` is refused at the handshake, and a message holding
/// `[mock:error]` gets ElevenLabs' error message and a close.
pub(crate) async fn socket(
    State(ctx): State<Ctx>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Response {
    let path = uri.path().to_owned();
    record(&ctx, "GET", &path, uri.query(), &headers, "");
    let key = headers
        .get("xi-api-key")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    if key.is_empty() || key == "refuse" {
        return (
            StatusCode::UNAUTHORIZED,
            axum::Json(
                json!({"detail": {"status": "invalid_api_key", "message": "Invalid API key"}}),
            ),
        )
            .into_response();
    }
    upgrade.on_upgrade(move |ws| serve(ws, ctx, path))
}

fn audio() -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.encode(REALTIME_AUDIO)
}

async fn send(ws: &mut WebSocket, v: Value) -> bool {
    ws.send(Message::Text(v.to_string().into())).await.is_ok()
}

async fn close(ws: &mut WebSocket, code: u16, reason: &str) {
    let _ = ws
        .send(Message::Close(Some(CloseFrame {
            code,
            reason: reason.into(),
        })))
        .await;
}

async fn serve(mut ws: WebSocket, ctx: Ctx, path: String) {
    let transcribes = path.ends_with("/speech-to-text/realtime");
    let dialogue = path.contains("/text-to-dialogue/");
    let contexts = path.ends_with("/multi-stream-input");
    if transcribes
        && !send(
            &mut ws,
            json!({"message_type": "session_started", "session_id": "mock-session", "config": {}}),
        )
        .await
    {
        return;
    }
    while let Some(Ok(msg)) = ws.recv().await {
        let Message::Text(text) = msg else {
            if matches!(msg, Message::Close(_)) {
                return;
            }
            continue;
        };
        record(&ctx, "WS", &path, None, &HeaderMap::new(), text.as_str());
        let v: Value = serde_json::from_str(text.as_str()).unwrap_or(Value::Null);
        if text.as_str().contains("[mock:error]") {
            let body = if transcribes {
                json!({"message_type": "input_error", "error": "The mock refuses this message."})
            } else {
                json!({"message": "The mock refuses this message.", "error": "invalid_request", "code": 1008, "param": null})
            };
            send(&mut ws, body).await;
            close(&mut ws, 1008, "refused").await;
            return;
        }
        if transcribes {
            let reply = if v["commit"] == true {
                json!({"message_type": "committed_transcript", "text": REALTIME_TRANSCRIPT})
            } else {
                json!({"message_type": "partial_transcript", "text": "Hello"})
            };
            if !send(&mut ws, reply).await {
                return;
            }
            continue;
        }
        let ends = if contexts || dialogue {
            v["close_socket"] == true
        } else {
            v["text"] == ""
        };
        if ends {
            let last = if dialogue {
                json!({"is_final": true})
            } else {
                json!({"isFinal": true})
            };
            send(&mut ws, last).await;
            close(&mut ws, 1000, "").await;
            return;
        }
        let speaks = if dialogue {
            v["inputs"].as_array().is_some_and(|i| !i.is_empty())
        } else {
            v["text"].as_str().is_some_and(|t| !t.trim().is_empty())
        };
        if speaks {
            let mut chunk = if dialogue {
                json!({"audio": audio(), "alignment": null, "is_final_audio_for_turn": false})
            } else {
                json!({"audio": audio(), "isFinal": null, "normalizedAlignment": null, "alignment": null})
            };
            if contexts {
                chunk["contextId"] = v["context_id"].clone();
            }
            if !send(&mut ws, chunk).await {
                return;
            }
        }
    }
}

fn openai_fixture(ctx: &Ctx, rel: &str) -> String {
    let path = ctx.fixtures().join("openai_realtime").join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

async fn send_fixture(ws: &mut WebSocket, ctx: &Ctx, rel: &str) -> bool {
    let event: Value = serde_json::from_str(&openai_fixture(ctx, rel))
        .unwrap_or_else(|e| panic!("openai_realtime/{rel}: {e}"));
    send(ws, event).await
}

/// OpenAI's Realtime API socket, `GET /v1/realtime?model=…`, replaying the `openai_realtime`
/// fixtures: `session.created` when it opens, `session.updated` for a `session.update`, the
/// transcript of the app's audio for `input_audio_buffer.commit`, and for `response.create` the
/// events of `turns/audio.jsonl`, or of `turns/text.jsonl` when the response asks for text only.
/// A key named `refuse` is refused at the handshake, a model whose name holds `refused` with 400
/// and one holding `busy` with 429. An event holding `[mock:error]` gets an
/// `error` event that quotes a key, `[mock:failed]` a failed `response.done`, `[mock:garbage]`
/// text that is no event, and `[mock:close]` a close with code 1011. A `response.create` holding
/// `[mock:slow]` gets its events without the `response.done`, which follows a `response.cancel`,
/// or never when it holds `[mock:silent]` too.
pub(crate) async fn openai_socket(
    State(ctx): State<Ctx>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Response {
    let path = uri.path().to_owned();
    record(&ctx, "GET", &path, uri.query(), &headers, "");
    let key = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or_default();
    if key.is_empty() || key == "refuse" {
        return (
            StatusCode::UNAUTHORIZED,
            axum::Json(json!({"error": {
                "message": format!("Incorrect API key provided: {key}."),
                "type": "invalid_request_error",
                "param": null,
                "code": "invalid_api_key",
            }})),
        )
            .into_response();
    }
    let model = uri
        .query()
        .and_then(|q| q.split('&').find_map(|p| p.strip_prefix("model=")))
        .unwrap_or_default();
    for (word, status) in [
        ("refused", StatusCode::BAD_REQUEST),
        ("busy", StatusCode::TOO_MANY_REQUESTS),
    ] {
        if model.contains(word) {
            return (
                status,
                axum::Json(json!({"error": {
                    "message": format!("The mock does not open `{model}`."),
                    "type": "invalid_request_error",
                    "param": "model",
                    "code": null,
                }})),
            )
                .into_response();
        }
    }
    upgrade
        .max_message_size(32 << 20)
        .max_frame_size(32 << 20)
        .on_upgrade(move |ws| serve_openai(ws, ctx, path))
}

async fn serve_openai(mut ws: WebSocket, ctx: Ctx, path: String) {
    if !send_fixture(&mut ws, &ctx, "server/session-created.json").await {
        return;
    }
    let mut held = None;
    while let Some(Ok(msg)) = ws.recv().await {
        let Message::Text(text) = msg else {
            if matches!(msg, Message::Close(_)) {
                return;
            }
            continue;
        };
        let text = text.as_str();
        // Audio is recorded by its size only, so a test's large events don't fill the list.
        if text.len() > 4096 {
            record(
                &ctx,
                "WS",
                &path,
                None,
                &HeaderMap::new(),
                &json!({"bytes": text.len()}).to_string(),
            );
        } else {
            record(&ctx, "WS", &path, None, &HeaderMap::new(), text);
        }
        if text.contains("[mock:close]") {
            close(&mut ws, 1011, "The mock closes this session.").await;
            return;
        }
        if text.contains("[mock:garbage]") {
            if ws.send(Message::Text("not an event".into())).await.is_err() {
                return;
            }
            continue;
        }
        let special = if text.contains("[mock:error]") {
            Some("server/error-key.json")
        } else if text.contains("[mock:failed]") {
            Some("server/response-done-failed.json")
        } else {
            None
        };
        if let Some(rel) = special {
            if !send_fixture(&mut ws, &ctx, rel).await {
                return;
            }
            continue;
        }
        let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        let sent = match v["type"].as_str() {
            Some("session.update") => {
                send_fixture(&mut ws, &ctx, "server/session-updated.json").await
            }
            Some("input_audio_buffer.commit") => {
                send_fixture(
                    &mut ws,
                    &ctx,
                    "server/input-audio-transcription-completed.json",
                )
                .await
            }
            Some("response.create") => {
                let text_only = v["response"]["output_modalities"] == json!(["text"]);
                let turn = if text_only {
                    "turns/text.jsonl"
                } else {
                    "turns/audio.jsonl"
                };
                let mut sent = true;
                for line in openai_fixture(&ctx, turn).lines() {
                    if text.contains("[mock:slow]") && line.contains("\"response.done\"") {
                        held = (!text.contains("[mock:silent]")).then(|| line.to_owned());
                        break;
                    }
                    sent = ws.send(Message::Text(line.to_owned().into())).await.is_ok();
                    if !sent {
                        break;
                    }
                }
                sent
            }
            Some("response.cancel") => match held.take() {
                Some(line) => ws.send(Message::Text(line.into())).await.is_ok(),
                None => true,
            },
            _ => true,
        };
        if !sent {
            return;
        }
    }
}
