#![allow(clippy::unwrap_used, clippy::panic, clippy::type_complexity)]

use axum::body::Body;
use axum::http::{Request, StatusCode};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use common::v1::Env;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::common;

const SIZE: usize = 3 << 20;
// 512 by 512 pixels, as whoever looks at a picture's size reads it: System One takes 280 to 1568 a side.
const PNG: &[u8] =
    b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR\x00\x00\x02\x00\x00\x00\x02\x00\x08\x02\x00\x00\x00";
const MP3: &[u8] = b"ID3\x04\x00";

// What a recording or a picture is to whoever doesn't know its format: any byte after any other. Small and tame files
// pass checks that stop these.
fn file(magic: &[u8]) -> Vec<u8> {
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut file = magic.to_vec();
    while file.len() < SIZE {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        file.extend_from_slice(&state.to_le_bytes());
    }
    file
}

async fn env() -> Env {
    let env = common::v1::env(None, None).await;
    let org = format!("/orgs/{}", env.owner.org_id);
    let add = async |path: String, body: Value| {
        let r = env.app.post(&path, body, Some(&env.owner.cookie)).await;
        assert!(
            matches!(r.status, StatusCode::CREATED | StatusCode::CONFLICT),
            "{path}: {:?}",
            r.body
        );
    };
    for (provider, secret) in [
        ("elevenlabs", "sk_test-elevenlabs-files-00000000000000000"),
        ("google", "AIzaSyTestGoogleFilesCredential0000000000"),
        ("typesafe", "ts-test-files-000000000000000000000000"),
        ("xai", "xai-test-files-0000000000000000000000000000"),
    ] {
        let key = json!({ "provider": provider, "name": provider, "secret": secret });
        add(format!("{org}/credentials"), key).await;
    }
    for (provider, model) in [
        ("openai", "whisper-1"),
        ("openai", "gpt-image-2"),
        ("openai", "gpt-5.4-mini"),
        ("anthropic", "claude-haiku-4-5"),
        ("google", "gemini-3.8-flash"),
        ("elevenlabs", "scribe_v2"),
        ("elevenlabs", "eleven_multilingual_sts_v2"),
        ("typesafe", "jev-latest"),
        ("xai", "grok-imagine-video-1.5"),
    ] {
        let model = json!({ "provider": provider, "model_id": model });
        add(format!("{org}/projects/{}/models", env.project), model).await;
    }
    env
}

fn form(fields: &[(&str, &str)], name: &str, media_type: &str, file: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    for (name, value) in fields {
        let part =
            format!("--kb\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n");
        body.extend_from_slice(part.as_bytes());
    }
    let part = format!(
        "--kb\r\nContent-Disposition: form-data; name=\"{name}\"; filename=\"a\"\r\nContent-Type: {media_type}\r\n\r\n"
    );
    body.extend_from_slice(part.as_bytes());
    body.extend_from_slice(file);
    body.extend_from_slice(b"\r\n--kb--\r\n");
    body
}

async fn arrives_whole(env: &Env, path: &str, content_type: &str, body: Vec<u8>, file: &[u8]) {
    env.mock.clear();
    let elevenlabs =
        path.starts_with("/v1/speech-to-text") || path.starts_with("/v1/voice-changer");
    let req = Request::post(path).header("content-type", content_type);
    let req = if elevenlabs {
        req.header("xi-api-key", &env.key)
    } else {
        req.header("authorization", format!("Bearer {}", env.key))
    };
    let resp = env
        .app
        .router
        .clone()
        .oneshot(req.body(Body::from(body)).unwrap())
        .await
        .unwrap();
    let status = resp.status();
    let answer = resp.into_body().collect().await.unwrap().to_bytes();
    let said = String::from_utf8_lossy(answer.get(..answer.len().min(300)).unwrap()).into_owned();
    assert_eq!(status, StatusCode::OK, "{path} ({content_type}): {said}");
    let received = env.mock.received();
    let sent = received
        .first()
        .unwrap_or_else(|| panic!("{path}: nothing was sent"));
    let holds = |part: &[u8]| {
        let start = part.get(..32).unwrap();
        sent.body
            .windows(start.len())
            .enumerate()
            .filter(|(_, w)| *w == start)
            .any(|(at, _)| sent.body.get(at..at + part.len()) == Some(part))
    };
    assert!(
        holds(file) || holds(STANDARD.encode(file).as_bytes()),
        "{path} ({content_type}): the provider got the file as it was"
    );
}

#[tokio::test]
async fn a_file_sent_as_an_upload_arrives_whole_whatever_its_bytes() {
    let env = env().await;
    let (recording, picture) = (file(MP3), file(PNG));
    let door = json!({
        "model": "jev-latest",
        "state": { "door": "d1" },
        "assets": { "d1": { "type": "image", "part": "p" } },
        "questions": { "q": { "type": "noul", "instructions": "Is there a person in `door`?" } }
    })
    .to_string();
    let whisper = [("model", "whisper-1")];
    let hat = [("model", "gpt-image-2"), ("prompt", "Put a hat on it")];
    let video = [
        ("model", "grok-imagine-video-1.5"),
        ("prompt", "Put a hat on it"),
        ("size", "1280x720"),
        ("seconds", "8"),
    ];
    let changer = "/v1/voice-changer/JBFqnCBsd6RMkjVDRZzb";
    let uploads: [(&str, &[(&str, &str)], &str, &[u8]); 7] = [
        ("/v1/audio/transcriptions", &whisper, "file", &recording),
        ("/v1/audio/translations", &whisper, "file", &recording),
        ("/v1/images/edits", &hat, "image", &picture),
        ("/v1/videos", &video, "input_reference", &picture),
        (
            "/v1/speech-to-text",
            &[("model_id", "scribe_v2")],
            "file",
            &recording,
        ),
        (
            changer,
            &[("model_id", "eleven_multilingual_sts_v2")],
            "audio",
            &recording,
        ),
        ("/v1/systemone", &[("request", &door)], "p", &picture),
    ];
    for (path, fields, name, file) in uploads {
        let media_type = if file.starts_with(PNG) {
            "image/png"
        } else {
            "audio/mpeg"
        };
        let body = form(fields, name, media_type, file);
        arrives_whole(&env, path, "multipart/form-data; boundary=kb", body, file).await;
    }
}

#[tokio::test]
async fn a_picture_in_a_json_body_arrives_whole_whatever_its_bytes() {
    let env = env().await;
    let picture = file(PNG);
    let data = STANDARD.encode(&picture);
    let url = format!("data:image/png;base64,{data}");
    let source = json!({ "type": "base64", "media_type": "image/png", "data": data });
    let messages = |model: &str| {
        json!({ "model": model, "max_tokens": 50, "messages": [
            { "role": "user", "content": [{ "type": "image", "source": source }, { "type": "text", "text": "What is it?" }] },
        ] })
    };
    let chat = |model: &str| {
        json!({ "model": model, "messages": [
            { "role": "user", "content": [{ "type": "text", "text": "What is it?" }, { "type": "image_url", "image_url": { "url": url } }] },
        ] })
    };
    let responses = json!({ "model": "gpt-5.4-mini", "input": [
        { "role": "user", "content": [{ "type": "input_text", "text": "What is it?" }, { "type": "input_image", "image_url": url }] },
    ] });
    let gemini = json!({ "contents": [
        { "role": "user", "parts": [{ "inlineData": { "mimeType": "image/png", "data": data } }, { "text": "What is it?" }] },
    ] });
    let edit = json!({ "model": "gpt-image-2", "prompt": "Put a hat on it", "images": [{ "image_url": url }] });
    for (path, body) in [
        ("/v1/messages", messages("claude-haiku-4-5")),
        ("/v1/messages", messages("gpt-5.4-mini")),
        ("/v1/chat/completions", chat("gpt-5.4-mini")),
        ("/v1/chat/completions", chat("claude-haiku-4-5")),
        ("/v1/responses", responses),
        ("/v1beta/models/gemini-3.8-flash:generateContent", gemini),
        ("/v1/images/edits", edit),
    ] {
        let body = serde_json::to_vec(&body).unwrap();
        arrives_whole(&env, path, "application/json", body, &picture).await;
    }
}
