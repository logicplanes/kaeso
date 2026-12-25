use super::*;
use crate::test_support::fixtures;
use crate::testing::json_bytes_diff;

fn assert_json_eq(expected: &[u8], actual: &[u8]) {
    assert_eq!(json_bytes_diff(expected, actual), None);
}

fn fixture(folder: &str, name: &str) -> String {
    let (_, bytes) = fixtures("openai_realtime", folder, "json")
        .into_iter()
        .find(|(n, _)| n == name)
        .unwrap_or_else(|| panic!("no fixture {folder}/{name}"));
    String::from_utf8(bytes).unwrap()
}

fn turn(name: &str) -> Vec<String> {
    let (_, bytes) = fixtures("openai_realtime", "turns", "jsonl")
        .into_iter()
        .find(|(n, _)| n == name)
        .unwrap();
    String::from_utf8(bytes)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn every_client_fixture_reads_as_its_type() {
    let all = fixtures("openai_realtime", "client", "json");
    assert_eq!(all.len(), 8);
    for (name, bytes) in all {
        let text = String::from_utf8(bytes).unwrap();
        let ty = serde_json::from_str::<Value>(&text).unwrap()["type"]
            .as_str()
            .unwrap()
            .to_owned();
        match read_client_event(&text).unwrap() {
            ClientEvent::SessionUpdate(u) => {
                assert_eq!(ty, "session.update", "{name}");
                // The round trip: a typed event encodes to the JSON it was read from.
                assert_json_eq(text.as_bytes(), u.encode().as_bytes());
            }
            ClientEvent::ResponseCreate(_) => assert_eq!(ty, "response.create", "{name}"),
            ClientEvent::AudioAppend(_) => assert_eq!(ty, "input_audio_buffer.append", "{name}"),
            ClientEvent::ItemCreate(_) => assert_eq!(ty, "conversation.item.create", "{name}"),
            ClientEvent::Other(other) => assert_eq!(other, ty, "{name}"),
        }
    }
}

#[test]
fn session_update_names_its_type_model_and_formats() {
    let ClientEvent::SessionUpdate(u) =
        read_client_event(&fixture("client", "session-update")).unwrap()
    else {
        panic!("not a session.update");
    };
    assert_eq!(
        u.session,
        Session {
            session_type: Some(SessionType::Realtime),
            model: Some("gpt-realtime-2.1".into()),
            input_format: Some(AudioFormat::Pcm { rate: 24_000 }),
            output_format: Some(AudioFormat::Pcm { rate: 24_000 }),
            instructions: Some("You are a concise assistant.".into()),
            tools: None,
            transcription_model: Some("gpt-4o-mini-transcribe".into()),
        }
    );
    let renamed = u.with_model("gpt-realtime-2.1-2026-01-01");
    let sent: Value = serde_json::from_str(&renamed.encode()).unwrap();
    assert_eq!(sent["session"]["model"], "gpt-realtime-2.1-2026-01-01");
    assert_eq!(
        sent["session"]["instructions"],
        "You are a concise assistant."
    );
    assert_eq!(sent["event_id"], "event_client_001");

    let ClientEvent::SessionUpdate(u) =
        read_client_event(&fixture("client", "session-update-no-model")).unwrap()
    else {
        panic!("not a session.update");
    };
    assert_eq!(u.session.model, None);
    assert_eq!(u.session.input_format, Some(AudioFormat::Pcmu));
    assert_eq!(u.session.output_format, Some(AudioFormat::Pcma));
    let text = u.encode();
    assert_eq!(u.with_model("other").encode(), text);
    let ClientEvent::SessionUpdate(u) =
        read_client_event(r#"{"type":"session.update","session":{"model":null}}"#).unwrap()
    else {
        panic!("not a session.update");
    };
    assert_eq!(u.session.model, None);
    let written = u.encode();
    assert_eq!(
        u.with_model("other").encode(),
        written,
        "a model that is no name stays as written"
    );

    let ClientEvent::SessionUpdate(u) =
        read_client_event(&fixture("client", "session-update-transcription")).unwrap()
    else {
        panic!("not a session.update");
    };
    assert_eq!(u.session.session_type, Some(SessionType::Transcription));
    let ClientEvent::SessionUpdate(u) =
        read_client_event(r#"{"type":"session.update","session":{"type":"later"}}"#).unwrap()
    else {
        panic!("not a session.update");
    };
    assert_eq!(
        u.session.session_type,
        Some(SessionType::Other("later".into()))
    );
}

#[test]
fn response_create_and_the_measured_client_events_are_read() {
    assert_eq!(
        read_client_event(&fixture("client", "response-create")).unwrap(),
        ClientEvent::ResponseCreate(ResponseCreate {
            instructions: Some("Answer in one short sentence.".into()),
            max_output_tokens: Some(1024),
            output_modalities: vec!["audio".into()],
            input: Added {
                texts: vec!["Answer in one short sentence.".into()],
                ..Added::default()
            },
        })
    );
    assert_eq!(
        read_client_event(&fixture("client", "response-create-bare")).unwrap(),
        ClientEvent::ResponseCreate(ResponseCreate::default())
    );
    assert_eq!(
        read_client_event(r#"{"type":"response.create","response":{"max_output_tokens":"inf"}}"#)
            .unwrap(),
        ClientEvent::ResponseCreate(ResponseCreate::default())
    );
    assert_eq!(
        read_client_event(&fixture("client", "input-audio-buffer-append")).unwrap(),
        ClientEvent::AudioAppend(AudioBytes { bytes: 4800 })
    );
    assert_eq!(
        read_client_event(r#"{"type":"input_audio_buffer.append","audio":7}"#).unwrap(),
        ClientEvent::AudioAppend(AudioBytes { bytes: 0 })
    );
    assert_eq!(
        read_client_event(&fixture("client", "conversation-item-create")).unwrap(),
        ClientEvent::ItemCreate(vec![Said {
            role: "user".into(),
            text: "Say hello in one short sentence.".into(),
        }])
    );
    assert_eq!(
        added(&fixture("client", "conversation-item-create")).texts,
        ["Say hello in one short sentence."]
    );
    assert_eq!(
        added(
            r#"{"type":"conversation.item.create","item":{"type":"message","role":"user","content":[{"type":"input_audio","audio":"AAAAAAAA"},{"type":"input_image","image_url":"data:image/png;base64,AA=="}]}}"#
        ),
        Added {
            audio_bytes: 6,
            images: 1,
            ..Added::default()
        }
    );
    assert_eq!(
        read_client_event(
            r#"{"type":"conversation.item.create","item":{"type":"function_call_output","call_id":"c","output":"{}"}}"#
        )
        .unwrap(),
        ClientEvent::ItemCreate(Vec::new())
    );
    assert_eq!(
        added(
            r#"{"type":"conversation.item.create","item":{"type":"function_call_output","call_id":"c","output":"{}"}}"#
        )
        .texts,
        ["{}"]
    );
    assert_eq!(
        read_client_event(&fixture("client", "input-audio-buffer-commit")).unwrap(),
        ClientEvent::Other("input_audio_buffer.commit".into())
    );
}

#[test]
fn response_done_carries_text_audio_image_and_cached_tokens() {
    let ServerEvent::ResponseDone(done) =
        read_server_event(&fixture("server", "response-done")).unwrap()
    else {
        panic!("not a response.done");
    };
    assert_eq!(done.id.as_deref(), Some("resp_C9G5XyP8cLeWq5SnJvDhB"));
    assert_eq!(done.status.as_deref(), Some("completed"));
    let usage = done.usage.unwrap();
    // 200 input tokens, 64 of them cached; 70 audio with 20 cached, 10 image with 4 cached.
    assert_eq!(usage.input_tokens, 136);
    assert_eq!(usage.cache_read_tokens, 64);
    assert_eq!(usage.total_input_tokens(), 200);
    assert_eq!(usage.input_audio_tokens, Some(50));
    assert_eq!(usage.input_image_tokens, Some(6));
    assert_eq!(usage.cache_read_image_tokens, Some(4));
    assert_eq!(usage.cache_read_audio_tokens, Some(20));
    assert_eq!(usage.output_tokens, 53);
    assert_eq!(usage.output_audio_tokens, Some(40));
    assert_eq!(
        done.said,
        vec![Said {
            role: "assistant".into(),
            text: "Hello from the mock.".into(),
        }]
    );

    let ServerEvent::ResponseDone(failed) =
        read_server_event(&fixture("server", "response-done-failed")).unwrap()
    else {
        panic!("not a response.done");
    };
    assert_eq!(failed.status.as_deref(), Some("failed"));
    assert_eq!(failed.usage, None);
    assert!(failed.said.is_empty());

    let ServerEvent::ResponseDone(odd) = read_server_event(
        r#"{"type":"response.done","response":{"usage":{"input_tokens":5,"input_token_details":{"cached_tokens":9}}}}"#,
    )
    .unwrap() else {
        panic!("not a response.done");
    };
    let usage = odd.usage.unwrap();
    assert_eq!((usage.input_tokens, usage.cache_read_tokens), (0, 5));
}

#[test]
fn errors_sessions_audio_and_transcripts_are_read() {
    assert_eq!(
        read_server_event(&fixture("server", "error")).unwrap(),
        ServerEvent::Error(ErrorEvent {
            error_type: Some("invalid_request_error".into()),
            code: Some("invalid_value".into()),
            message: Some(
                "Invalid value: 'input_audio'. Supported values are: 'input_text', 'input_image'."
                    .into()
            ),
            param: Some("item.content[0].type".into()),
            event_id: Some("event_client_002".into()),
        })
    );
    let ServerEvent::Error(e) = read_server_event(&fixture("server", "error-key")).unwrap() else {
        panic!("not an error");
    };
    assert_eq!(e.code.as_deref(), Some("invalid_api_key"));
    assert_eq!((e.param, e.event_id), (None, None));
    for name in ["session-created", "session-updated"] {
        let ServerEvent::Session(s) = read_server_event(&fixture("server", name)).unwrap() else {
            panic!("not a session event");
        };
        assert_eq!(s.model.as_deref(), Some("gpt-realtime-2.1"));
        assert_eq!(s.session_type, Some(SessionType::Realtime));
        assert_eq!(s.output_format, Some(AudioFormat::Pcm { rate: 24_000 }));
        assert_eq!(
            s.transcription_model.as_deref(),
            (name == "session-updated").then_some("gpt-4o-mini-transcribe")
        );
    }
    assert_eq!(
        read_server_event(&fixture("server", "response-output-audio-delta")).unwrap(),
        ServerEvent::AudioDelta(AudioBytes { bytes: 9600 })
    );
    assert_eq!(
        response_id(&fixture("server", "response-output-audio-delta")),
        "resp_C9G5XyP8cLeWq5SnJvDhB"
    );
    assert_eq!(response_id("{}"), "");
    assert_eq!(
        read_server_event(
            r#"{"type":"response.function_call_arguments.delta","response_id":"r","delta":"{\"a\""}"#
        )
        .unwrap(),
        ServerEvent::TextDelta(Delta {
            response_id: "r".into(),
            text: "{\"a\"".into(),
        })
    );
    for (event, read) in [
        (
            r#"{"type":"response.created","response":{"id":"r"}}"#,
            ServerEvent::ResponseCreated("r".into()),
        ),
        (
            r#"{"type":"input_audio_buffer.speech_started","audio_start_ms":120}"#,
            ServerEvent::SpeechStarted(120),
        ),
        (
            r#"{"type":"input_audio_buffer.speech_stopped","audio_end_ms":900}"#,
            ServerEvent::SpeechStopped(900),
        ),
        (
            r#"{"type":"input_audio_buffer.committed"}"#,
            ServerEvent::InputCommitted,
        ),
    ] {
        assert_eq!(read_server_event(event).unwrap(), read);
    }
    assert_eq!(cancel_event(""), r#"{"type":"response.cancel"}"#);
    assert_eq!(
        cancel_event("r"),
        r#"{"response_id":"r","type":"response.cancel"}"#
    );
    let transcript = fixture("server", "input-audio-transcription-completed");
    assert_eq!(
        read_server_event(&transcript).unwrap(),
        ServerEvent::InputTranscript(Said {
            role: "user".into(),
            text: "Say hello in one short sentence.".into(),
        })
    );
    let took = transcribed(&transcript);
    assert_eq!(
        (
            took.usage.input_tokens,
            took.usage.input_audio_tokens,
            took.usage.output_tokens,
            took.audio_ms
        ),
        (13, Some(13), 9, 0)
    );
    let timed = transcribed(
        r#"{"type":"conversation.item.input_audio_transcription.completed","transcript":"Hi","usage":{"type":"duration","seconds":3.5}}"#,
    );
    assert_eq!((timed.audio_ms, timed.usage.input_tokens), (3500, 0));
    assert_eq!(
        read_server_event(&fixture("server", "rate-limits-updated")).unwrap(),
        ServerEvent::Other("rate_limits.updated".into())
    );
}

#[test]
fn every_event_of_a_turn_reads_and_the_last_one_bills() {
    for (name, events, tokens) in [("audio", 9, 253), ("text", 7, 37)] {
        let lines = turn(name);
        assert_eq!(lines.len(), events, "{name}");
        let mut usage = None;
        for line in &lines {
            if let ServerEvent::ResponseDone(done) = read_server_event(line).unwrap() {
                usage = done.usage;
            }
        }
        assert_eq!(usage.unwrap().total_tokens(), tokens, "{name}");
    }
    assert_json_eq(
        turn("audio").last().unwrap().as_bytes(),
        fixture("server", "response-done").as_bytes(),
    );
}

#[test]
fn events_that_are_not_objects_with_a_type_are_refused() {
    for (text, param) in [
        ("not json", None),
        ("[1]", None),
        ("\"session.update\"", None),
        ("{}", Some("type")),
        (r#"{"type":""}"#, Some("type")),
        (r#"{"type":null}"#, Some("type")),
        (r#"{"type":7}"#, None),
        (r#"{"type":"session.update"} trailing"#, None),
    ] {
        for err in [
            read_client_event(text).unwrap_err(),
            read_server_event(text).unwrap_err(),
        ] {
            assert_eq!(err.kind, ErrorKind::InvalidRequest, "{text}");
            assert_eq!(err.param.as_deref(), param, "{text}");
        }
    }
}

#[test]
fn an_event_over_the_limit_is_refused_before_it_is_parsed() {
    let fits = format!(
        r#"{{"type":"input_audio_buffer.append","audio":"{}"}}"#,
        "A".repeat(MAX_EVENT_BYTES - 47)
    );
    assert_eq!(fits.len(), MAX_EVENT_BYTES);
    assert!(read_client_event(&fits).is_ok());
    let over = format!("{fits} ");
    for err in [
        read_client_event(&over).unwrap_err(),
        read_server_event(&over).unwrap_err(),
    ] {
        assert_eq!(err.kind, ErrorKind::RequestTooLarge);
        assert_eq!(
            err.message,
            "An event may be at most 16 MiB; send audio in smaller pieces."
        );
    }
}

#[test]
fn audio_lengths_come_from_the_format() {
    assert_eq!(AudioFormat::default(), AudioFormat::Pcm { rate: 24_000 });
    assert_eq!(AudioFormat::default().milliseconds(4800), 100);
    assert_eq!(AudioFormat::default().milliseconds(1), 1);
    assert_eq!(AudioFormat::Pcmu.milliseconds(8000), 1000);
    assert_eq!(AudioFormat::Pcma.bytes_per_second(), 8000);
    assert_eq!(AudioFormat::Pcm { rate: 16_000 }.bytes_per_second(), 32_000);
    assert_eq!(
        AudioFormat::read(&json!({"type": "audio/pcm"})),
        Some(AudioFormat::default())
    );
    assert_eq!(AudioFormat::read(&json!({"type": "audio/opus"})), None);
}

#[test]
fn subprotocols_carry_the_key_and_name_the_interface() {
    let p =
        read_subprotocols(["realtime, openai-insecure-api-key.sk-kso-test", "other"].into_iter());
    assert_eq!(p.key.as_deref(), Some("sk-kso-test"));
    assert!(p.realtime && !p.beta);
    let p = read_subprotocols(
        [
            "openai-insecure-api-key.",
            "openai-insecure-api-key.first",
            "openai-insecure-api-key.second",
            "openai-beta.realtime-v1",
        ]
        .into_iter(),
    );
    assert_eq!(p.key.as_deref(), Some("first"));
    assert!(p.beta && !p.realtime);
    assert_eq!(
        read_subprotocols(std::iter::empty()),
        Subprotocols::default()
    );
    assert!(is_client_secret("ek_68af296e8e408191a1120ab6383263c2"));
    assert!(!is_client_secret("sk-kso-test"));
}

#[test]
fn unserved_parts_are_named_by_their_path_and_refused_with_a_reason() {
    for (path, part) in [
        ("/v1/realtime/calls", Some(Unserved::WebRtc)),
        ("/v1/realtime/calls/", Some(Unserved::WebRtc)),
        ("/v1/realtime/calls/rtc_1/accept", Some(Unserved::Sip)),
        ("/v1/realtime/calls/rtc_1/reject", Some(Unserved::Sip)),
        ("/v1/realtime/calls/rtc_1/refer", Some(Unserved::Sip)),
        ("/v1/realtime/calls/rtc_1/hangup", Some(Unserved::Sip)),
        ("/v1/realtime/client_secrets", Some(Unserved::ClientSecrets)),
        ("/v1/realtime/sessions", Some(Unserved::ClientSecrets)),
        (
            "/v1/realtime/transcription_sessions",
            Some(Unserved::ClientSecrets),
        ),
        ("/v1/realtime/translations", Some(Unserved::Translation)),
        (
            "/v1/realtime/translations/client_secrets",
            Some(Unserved::Translation),
        ),
        ("/v1/realtime", None),
        ("/v1/realtime/calls/rtc_1", None),
        ("/v1/realtime/other", None),
    ] {
        assert_eq!(Unserved::from_path(path), part, "{path}");
    }
    for part in [
        Unserved::WebRtc,
        Unserved::ClientSecrets,
        Unserved::Sip,
        Unserved::Transcription,
        Unserved::Translation,
        Unserved::Beta,
    ] {
        let err = part.error();
        assert!(err.unsupported_feature().unwrap().starts_with("realtime_"));
        assert!(err.message.starts_with("Kaeso ") && err.message.ends_with('.'));
    }
    assert_eq!(
        Unserved::Transcription.error().param.as_deref(),
        Some("session.type")
    );
}

#[test]
fn a_closing_error_is_an_error_event() {
    let err = KppError::new(ErrorKind::RateLimited, "The budget is used up.")
        .with_retry(kaeso_kpp::Retry::AfterReset);
    let (event, close) = error_event(&err, "event_kaeso_1", None);
    assert_eq!(close, 1008);
    assert_eq!(
        serde_json::from_str::<Value>(&event).unwrap(),
        json!({
            "type": "error",
            "event_id": "event_kaeso_1",
            "error": {
                "type": "insufficient_quota",
                "code": "insufficient_quota",
                "message": "The budget is used up.",
                "param": null,
                "event_id": null,
            },
        })
    );
    // Kaeso's own error event reads as OpenAI's does.
    let ServerEvent::Error(read) = read_server_event(&event).unwrap() else {
        panic!("not an error");
    };
    assert_eq!(read.code.as_deref(), Some("insufficient_quota"));
    let err = KppError::invalid_request("Name a model.").with_param("model");
    let (event, close) = error_event(&err, "e", Some("event_client_001"));
    assert_eq!(close, 1008);
    let event: Value = serde_json::from_str(&event).unwrap();
    assert_eq!(event["error"]["param"], "model");
    assert_eq!(event["error"]["code"], Value::Null);
    assert_eq!(
        event["error"]["event_id"], "event_client_001",
        "the error names the app's event it answers"
    );
    assert_eq!(error_event(&KppError::provider("down"), "e", None).1, 1011);
}

#[test]
fn an_events_own_id_is_read_for_the_error_about_it() {
    assert_eq!(
        event_id(&fixture("client", "session-update")).as_deref(),
        Some("event_client_001")
    );
    for text in [
        r#"{"type":"response.create"}"#,
        r#"{"type":"response.create","event_id":""}"#,
        r#"{"type":"response.create","event_id":7}"#,
        "not json",
    ] {
        assert_eq!(event_id(text), None, "{text}");
    }
}
