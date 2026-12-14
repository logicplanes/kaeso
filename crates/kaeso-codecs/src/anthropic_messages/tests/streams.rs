use super::*;

use crate::test_support::assert_sse_eq;
use kaeso_kpp::{
    BlockDelta, BlockHeader, BlockStart, BlockStop, Delta, ResponseDelta, ResponseStart,
    ResponseStop, StreamEvent, SummaryDelta, ToolCallHeader,
};

pub(super) fn stream_ctx() -> EgressCtx {
    EgressCtx::for_kind(RequestKind::Generate, StreamMode::on(true)).with_provider("anthropic")
}

pub(super) fn decode_stream_chunked(
    bytes: &[u8],
    size: usize,
    ctx: &EgressCtx,
) -> Vec<StreamEvent> {
    let mut dec = AnthropicMessages::stream_decoder(ctx);
    let mut events = Vec::new();
    if size == 0 {
        events.extend(dec.feed(bytes));
    } else {
        for chunk in bytes.chunks(size) {
            events.extend(dec.feed(chunk));
        }
    }
    events.extend(dec.finish());
    events
}

pub(super) fn encode_stream(events: &[StreamEvent]) -> Vec<u8> {
    let ctx = EncodeCtx::new(RequestKind::Generate, StreamMode::on(true));
    let mut enc = AnthropicMessages::stream_encoder(&ctx);
    let mut out = Vec::new();
    for e in events {
        out.extend(enc.encode(e).unwrap_or_else(|err| panic!("{e:?}: {err}")));
    }
    out.extend(enc.finish().unwrap());
    out
}

fn stream_fixture(name: &str) -> Vec<u8> {
    fixtures(DIALECT, "streams", "sse")
        .into_iter()
        .find(|(n, _)| n == name)
        .unwrap_or_else(|| panic!("no stream {name}"))
        .1
}

pub(super) fn accumulate(sse: &[u8]) -> Value {
    let mut message = Value::Null;
    let mut partial: std::collections::BTreeMap<u64, String> = Default::default();
    for item in crate::sse::parse_all(sse).unwrap() {
        let crate::sse::SseItem::Event(ev) = item else {
            continue;
        };
        let data: Value = serde_json::from_str(&ev.data).unwrap();
        assert_eq!(ev.event.as_deref(), data["type"].as_str(), "event name");
        match data["type"].as_str().unwrap() {
            "message_start" => message = data["message"].clone(),
            "content_block_start" => {
                let i = data["index"].as_u64().unwrap();
                let content = message["content"].as_array_mut().unwrap();
                assert_eq!(content.len() as u64, i, "indexes are sequential");
                content.push(data["content_block"].clone());
            }
            "content_block_delta" => {
                let i = data["index"].as_u64().unwrap();
                let block = &mut message["content"][i as usize];
                let d = &data["delta"];
                let append = |b: &mut Value, k: &str, s: &str| {
                    let old = b[k].as_str().unwrap_or_default().to_owned();
                    b[k] = Value::String(old + s);
                };
                match d["type"].as_str().unwrap() {
                    "text_delta" => append(block, "text", d["text"].as_str().unwrap()),
                    "thinking_delta" => append(block, "thinking", d["thinking"].as_str().unwrap()),
                    "signature_delta" => block["signature"] = d["signature"].clone(),
                    "citations_delta" => {
                        if !block["citations"].is_array() {
                            block["citations"] = json!([]);
                        }
                        block["citations"]
                            .as_array_mut()
                            .unwrap()
                            .push(d["citation"].clone());
                    }
                    "input_json_delta" => {
                        partial
                            .entry(i)
                            .or_default()
                            .push_str(d["partial_json"].as_str().unwrap());
                    }
                    _ => {}
                }
            }
            "content_block_stop" => {
                let i = data["index"].as_u64().unwrap();
                if let Some(json) = partial.remove(&i)
                    && !json.is_empty()
                {
                    message["content"][i as usize]["input"] = serde_json::from_str(&json).unwrap();
                }
            }
            "message_delta" => {
                for (k, v) in data["delta"].as_object().unwrap() {
                    message[k] = v.clone();
                }
                for (k, v) in data["usage"].as_object().unwrap() {
                    message["usage"][k] = v.clone();
                }
            }
            _ => {}
        }
    }
    message
}

// An error event whose data is not an Anthropic error reaches Anthropic apps as one, as HTTP
// errors in another shape do (`providers/vercel/errors/*.meta.json`), so it isn't replayed as sent.
const REWRITTEN_ERRORS: [&str; 4] = [
    "error-event-not-json",
    "error-event-openai-shape",
    "providers/deepseek/error-timeout-before-start",
    "providers/deepseek/error-timeout-after-start",
];

#[test]
fn every_stream_fixture_round_trips_under_every_chunking() {
    let mut n = 0;
    for (name, bytes) in fixtures(DIALECT, "streams", "sse") {
        let ctx = stream_ctx();
        let whole = decode_stream_chunked(&bytes, 0, &ctx);
        for size in [1, 7, 64] {
            assert_eq!(
                decode_stream_chunked(&bytes, size, &ctx),
                whole,
                "{name}: chunks of {size}"
            );
        }
        let errors = whole
            .iter()
            .filter(|e| matches!(e, StreamEvent::Error(_)))
            .count();
        let expect_error = name.rsplit('/').next().unwrap().starts_with("error-");
        assert_eq!(errors, usize::from(expect_error), "{name}: {whole:?}");
        if !REWRITTEN_ERRORS.contains(&name.as_str()) {
            assert_sse_eq(&name, &bytes, &encode_stream(&whole));
        }
        n += 1;
    }
    assert!(n >= 14, "{n}");
}

#[test]
fn deepseeks_bare_timeout_frame_is_its_error_with_its_message() {
    for name in ["error-timeout-before-start", "error-timeout-after-start"] {
        let bytes = std::fs::read(
            crate::test_support::fixtures_dir()
                .join(DIALECT)
                .join(format!("providers/deepseek/streams/{name}.sse")),
        )
        .unwrap();
        let events = decode_stream_chunked(&bytes, 0, &stream_ctx());
        let Some(StreamEvent::Error(e)) = events.last() else {
            panic!("{name}: {events:?}")
        };
        assert_eq!(
            e.message, "Timed out waiting for generation to start.",
            "{name}"
        );
    }
}

#[test]
fn streams_accumulate_to_their_paired_responses() {
    let responses: std::collections::HashMap<_, _> =
        fixtures(DIALECT, "responses", "json").into_iter().collect();
    let mut n = 0;
    for (name, bytes) in fixtures(DIALECT, "streams", "sse") {
        let Some(response) = responses.get(&name) else {
            continue;
        };
        let out = encode_stream(&decode_stream_chunked(&bytes, 0, &stream_ctx()));
        let expected: Value = serde_json::from_slice(response).unwrap();
        assert_eq!(accumulate(&out), expected, "{name}");
        n += 1;
    }
    assert_eq!(n, 10);
}

#[test]
fn stream_events_are_typed() {
    let events = decode_stream_chunked(&stream_fixture("tools-single"), 0, &stream_ctx());
    let StreamEvent::ResponseStart(start) = &events[0] else {
        panic!()
    };
    assert_eq!(start.id, "msg_01aZVoMeJ4jfgoELtozyLhH2");
    assert_eq!(start.usage.as_ref().unwrap().input_tokens, 578);
    assert!(
        matches!(&events[1], StreamEvent::BlockStart(s) if s.index == 0 && s.block == BlockHeader::Text)
    );
    assert!(matches!(&events[2], StreamEvent::Extra(i) if i.raw.get().contains("ping")));
    let args: String = events
        .iter()
        .filter_map(|e| match e {
            StreamEvent::BlockDelta(d) if d.index == 1 => match &d.delta {
                Delta::ToolArguments(s) => Some(s.as_str()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(
        serde_json::from_str::<Value>(&args).unwrap(),
        json!({"location": "San Francisco, CA", "unit": "fahrenheit"})
    );
    assert!(events.iter().any(|e| matches!(e, StreamEvent::BlockStart(s)
        if s.block == BlockHeader::ToolCall(ToolCallHeader::new("toolu_01VLLqZ1bfs3WXvVeYqZPtE7", "get_weather")))));
    let StreamEvent::ResponseDelta(d) = &events[events.len() - 2] else {
        panic!()
    };
    assert_eq!(d.stop, Some(kaeso_kpp::StopReason::ToolUse));
    let u = d.usage.as_ref().unwrap();
    assert_eq!((u.input_tokens, u.output_tokens), (578, 87));
    assert_eq!(
        u.cache_write_breakdown,
        Some(kaeso_kpp::CacheWriteBreakdown::new(0, 0)),
        "completed from message_start"
    );
    assert!(matches!(events.last(), Some(StreamEvent::ResponseStop(_))));

    let events = decode_stream_chunked(&stream_fixture("thinking-redacted"), 0, &stream_ctx());
    assert!(events.iter().any(|e| matches!(e, StreamEvent::BlockDelta(d)
        if matches!(&d.delta, Delta::Opaque(o) if o.kind == OpaqueKind::AnthropicThinkingSignature))));
    assert!(events.iter().any(|e| matches!(e, StreamEvent::BlockStart(s)
        if matches!(&s.block, BlockHeader::Reasoning(h) if h.opaque.len() == 1))));
    assert!(events.iter().any(|e| matches!(e, StreamEvent::BlockDelta(d)
        if matches!(&d.delta, Delta::ReasoningText(t) if t.starts_with("Aurora")))));
    let u = events
        .iter()
        .find_map(|e| match e {
            StreamEvent::ResponseDelta(d) => d.usage.clone(),
            _ => None,
        })
        .unwrap();
    assert_eq!(u.reasoning_tokens, Some(181));

    let events =
        decode_stream_chunked(&stream_fixture("document-text-citations"), 0, &stream_ctx());
    assert!(events.iter().any(|e| matches!(e, StreamEvent::BlockDelta(d)
        if matches!(&d.delta, Delta::Citation(c) if c.origin.is(A)))));

    let events = decode_stream_chunked(&stream_fixture("web-search-server-tool"), 0, &stream_ctx());
    assert!(events.iter().any(|e| matches!(e, StreamEvent::BlockStart(s)
        if s.index == 1 && matches!(&s.block, BlockHeader::Unknown(i) if i.raw.get().contains("server_tool_use")))));
    assert!(events.iter().any(|e| matches!(e, StreamEvent::BlockDelta(d)
        if d.index == 1 && matches!(&d.delta, Delta::Unknown(i) if i.raw.get().contains("input_json_delta")))));

    let events = decode_stream_chunked(&stream_fixture("unknown-event"), 0, &stream_ctx());
    assert!(
        events
            .iter()
            .any(|e| matches!(e, StreamEvent::Extra(i) if i.raw.get().contains("x_future_event")))
    );
    let events =
        decode_stream_chunked(&stream_fixture("unknown-block-and-delta"), 0, &stream_ctx());
    assert!(events.iter().any(|e| matches!(e, StreamEvent::BlockDelta(d)
        if matches!(&d.delta, Delta::Unknown(i) if i.raw.get().contains("future_delta")))));

    let events = decode_stream_chunked(&stream_fixture("refusal-mid-stream"), 0, &stream_ctx());
    let d = events
        .iter()
        .find_map(|e| match e {
            StreamEvent::ResponseDelta(d) => Some(d),
            _ => None,
        })
        .unwrap();
    assert_eq!(d.stop, Some(kaeso_kpp::StopReason::Refusal));
    assert!(
        d.extras.fields["delta.stop_details"]
            .get()
            .contains("refusal")
    );
}

#[test]
fn mid_stream_errors_become_error_events_and_back() {
    let bytes = stream_fixture("error-overloaded-mid-stream");
    let events = decode_stream_chunked(&bytes, 0, &stream_ctx());
    let Some(StreamEvent::Error(e)) = events.last() else {
        panic!("{events:?}")
    };
    assert_eq!(e.kind, kaeso_kpp::ErrorKind::Overloaded);
    assert_eq!(e.message, "Overloaded");
    assert!(e.origin.as_ref().unwrap().is(A));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, StreamEvent::BlockStop(_) | StreamEvent::ResponseStop(_)))
    );
    let out = encode_stream(&[
        StreamEvent::ResponseStart(ResponseStart::new("x", "m")),
        StreamEvent::Error(kaeso_kpp::KppError::new(
            kaeso_kpp::ErrorKind::RateLimited,
            "slow down",
        )),
        StreamEvent::ResponseStop(ResponseStop::new()),
    ]);
    let text = String::from_utf8(out).unwrap();
    assert!(text.ends_with(
        "event: error\ndata: {\"error\":{\"message\":\"slow down\",\"type\":\"rate_limit_error\"},\"type\":\"error\"}\n\n"
    ), "{text}");
}

#[test]
fn broken_streams_end_with_one_provider_error() {
    let ctx = stream_ctx();
    let full = stream_fixture("text-simple");
    let cut = &full[..full.len() / 2];
    let events = decode_stream_chunked(cut, 0, &ctx);
    let errors: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            StreamEvent::Error(e) => Some(e),
            _ => None,
        })
        .collect();
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].kind, kaeso_kpp::ErrorKind::ProviderError);
    assert!(matches!(events.last(), Some(StreamEvent::Error(_))));

    for bad in [
        &b"event: message_start\ndata: {not json\n\n"[..],
        b"event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":3,\"delta\":{\"type\":\"text_delta\",\"text\":\"x\"}}\n\n",
        b"",
    ] {
        let events = decode_stream_chunked(bad, 0, &ctx);
        assert!(
            matches!(&events[..], [StreamEvent::Error(e)] if e.kind == kaeso_kpp::ErrorKind::ProviderError),
            "{events:?}"
        );
    }
    let mut dec = AnthropicMessages::stream_decoder(&ctx);
    assert_eq!(dec.feed(b"event: message_start\ndata: [\n\n").len(), 1);
    assert!(dec.feed(&full).is_empty());
    assert!(dec.finish().is_empty());
}

#[test]
fn unusual_framing_and_start_content_round_trip() {
    let stream = b": hello\n\
event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"id\":\"m\",\"model\":\"x\",\"usage\":{\"input_tokens\":1,\"output_tokens\":1},\"extra\":true}}\n\n\
event: content_block_start\nid: 7\ndata: {\"type\":\"content_block_start\",\"index\":5,\"content_block\":{\"type\":\"text\",\"text\":\"Hi\",\"citations\":[]}}\n\n\
event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":5,\"delta\":{\"type\":\"text_delta\",\"text\":\" there\",\"x\":1}}\n\n\
event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":5}\n\n\
event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":6,\"content_block\":{\"type\":\"tool_use\",\"id\":\"t\",\"name\":\"f\",\"input\":{\"a\":1}}}\n\n\
event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":6}\n\n\
data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":3}}\n\n\
event: custom\ndata: plain text\n\n\
event: ping\n\n\
retry: 2000\nx-trace: abc\n\n\
event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n";
    let events = decode_stream_chunked(stream, 0, &stream_ctx());
    assert!(
        !events.iter().any(|e| matches!(e, StreamEvent::Error(_))),
        "{events:?}"
    );
    assert!(events.iter().any(|e| matches!(e, StreamEvent::BlockDelta(d)
        if d.index == 0 && d.delta == Delta::Text("Hi".into()))));
    assert!(events.iter().any(|e| matches!(e, StreamEvent::BlockDelta(d)
        if d.index == 1 && d.delta == Delta::ToolArguments("{\"a\":1}".into()))));
    let out = encode_stream(&events);
    assert_sse_eq("framing", stream, &out);
    assert!(
        String::from_utf8(out)
            .unwrap()
            .contains("event: ping\n\nretry: 2000\nx-trace: abc\n\n")
    );
}

#[test]
fn rewritten_tool_names_map_back_in_streams() {
    let mut ctx = stream_ctx();
    ctx.tool_names
        .insert("files_read_x".into(), "files.read".into());
    ctx.tool_ids.insert("toolu_9".into(), "call:9".into());
    let stream = b"event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"id\":\"m\",\"model\":\"x\",\"usage\":{\"input_tokens\":1,\"output_tokens\":1}}}\n\n\
event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"tool_use\",\"id\":\"toolu_9\",\"name\":\"files_read_x\",\"input\":{}}}\n\n";
    let events = decode_stream_chunked(stream, 0, &ctx);
    assert!(matches!(&events[1], StreamEvent::BlockStart(s)
        if s.block == BlockHeader::ToolCall(ToolCallHeader::new("call:9", "files.read"))));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, StreamEvent::BlockStart(s) if !s.extras.form.is_empty()))
    );
}

#[test]
fn a_start_block_kept_whole_carries_the_apps_tool_name_and_id() {
    let mut ctx = stream_ctx();
    ctx.tool_names
        .insert("get_weather".into(), "weather.get".into());
    ctx.tool_ids.insert(
        "toolu_01NRLabsLyVHZPKxbKvkfSMn".into(),
        "call:weather".into(),
    );
    let wire = stream_fixture("tools-caller");
    let events = decode_stream_chunked(&wire, 0, &ctx);
    let start = events
        .iter()
        .find_map(|e| match e {
            StreamEvent::BlockStart(s) if matches!(s.block, BlockHeader::ToolCall(_)) => Some(s),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        start.block,
        BlockHeader::ToolCall(ToolCallHeader::new("call:weather", "weather.get"))
    );
    assert_eq!(
        start.extras.form_value(A, "content_block"),
        Some(
            &json!({"type": "tool_use", "id": "call:weather", "name": "weather.get", "caller": {"type": "direct"}, "input": {}})
        )
    );
    let out = String::from_utf8(encode_stream(&events)).unwrap();
    let want = String::from_utf8(wire)
        .unwrap()
        .replace("\"toolu_01NRLabsLyVHZPKxbKvkfSMn\"", "\"call:weather\"")
        .replace("\"get_weather\"", "\"weather.get\"");
    assert_sse_eq("tools-caller", want.as_bytes(), out.as_bytes());

    let events = decode_stream_chunked(&stream_fixture("tools-caller"), 0, &stream_ctx());
    assert_sse_eq(
        "tools-caller",
        &stream_fixture("tools-caller"),
        &encode_stream(&events),
    );
}

fn error_of(events: &[StreamEvent]) -> &kaeso_kpp::KppError {
    match events.last() {
        Some(StreamEvent::Error(e)) => e,
        other => panic!("{other:?}"),
    }
}

fn error_frame(out: &[u8]) -> Value {
    let items = crate::sse::parse_all(out).unwrap();
    let Some(crate::sse::SseItem::Event(ev)) = items.last() else {
        panic!("{items:?}")
    };
    assert_eq!(ev.event.as_deref(), Some("error"));
    serde_json::from_str(&ev.data).unwrap()
}

#[test]
fn an_error_event_in_another_shape_keeps_the_providers_message() {
    let vercel = "Rate limit exceeded for nvidia/nemotron-3.5-lightning-free for provider nvidia: this team's limit of 5 requests per minute (per region) was reached. Retry after 48s.";
    let events = decode_stream_chunked(
        &stream_fixture("error-event-openai-shape"),
        0,
        &stream_ctx(),
    );
    let err = error_of(&events);
    assert_eq!(err.message, vercel);
    assert_eq!(
        err.kind,
        kaeso_kpp::ErrorKind::ProviderError,
        "`rate_limit_exceeded` is not an Anthropic type"
    );
    assert_eq!(
        error_frame(&encode_stream(&events)),
        json!({"type": "error", "error": {"type": "api_error", "message": vercel}})
    );

    let events = decode_stream_chunked(&stream_fixture("error-event-not-json"), 0, &stream_ctx());
    let err = error_of(&events);
    assert_eq!(err.kind, kaeso_kpp::ErrorKind::ProviderError);
    assert!(
        err.message.ends_with("upstream request timeout"),
        "{}",
        err.message
    );
    assert_eq!(
        error_frame(&encode_stream(&events))["error"]["message"],
        err.message.as_str()
    );

    let anthropic_type = b"event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"id\":\"m\",\"model\":\"x\",\"usage\":{\"input_tokens\":1,\"output_tokens\":1}}}\n\n\
event: error\ndata: {\"error\":{\"type\":\"overloaded_error\",\"message\":\"Overloaded\"}}\n\n";
    let events = decode_stream_chunked(anthropic_type, 0, &stream_ctx());
    let err = error_of(&events);
    assert_eq!(
        (err.kind.clone(), err.message.as_str()),
        (kaeso_kpp::ErrorKind::Overloaded, "Overloaded")
    );
}

#[test]
fn an_anthropic_stream_holds_nothing_back_for_a_flush() {
    let half: String = String::from_utf8(stream_fixture("tools-single"))
        .unwrap()
        .split_inclusive("\n\n")
        .take(6)
        .collect();
    let mut dec = AnthropicMessages::stream_decoder(&stream_ctx());
    assert!(!dec.feed(half.as_bytes()).is_empty());
    assert!(dec.flush().is_empty());
}

fn chat_like_stream() -> Vec<StreamEvent> {
    let ex = || Extras::new(CHAT).with_field("system_fingerprint", raw("\"fp\""));
    let mut start = ResponseStart::new("chatcmpl-1", "gpt-5");
    start.extras = ex();
    let delta = |i: u32, d: Delta| {
        let mut bd = BlockDelta::new(i, d);
        bd.extras = Extras::new(CHAT).with_form("chunk", json!(1));
        StreamEvent::BlockDelta(bd)
    };
    let mut usage = kaeso_kpp::Usage::new(20, 9);
    usage.cache_read_tokens = 100;
    usage.raw = Some(kaeso_kpp::RawUsage::new(
        CHAT,
        json!({"prompt_tokens": 120}),
    ));
    vec![
        StreamEvent::ResponseStart(start),
        StreamEvent::BlockStart(BlockStart::new(0, BlockHeader::Text)),
        delta(0, Delta::Text("Checking ".into())),
        delta(0, Delta::Text("both.".into())),
        StreamEvent::BlockStart(BlockStart::new(
            1,
            BlockHeader::ToolCall(ToolCallHeader::new("call_a", "get_weather")),
        )),
        delta(1, Delta::ToolArguments("{\"location\":".into())),
        StreamEvent::BlockStart(BlockStart::new(
            2,
            BlockHeader::ToolCall(ToolCallHeader::new("call_b", "get_time")),
        )),
        delta(2, Delta::ToolArguments("{\"timezone\":\"UTC\"}".into())),
        delta(1, Delta::ToolArguments("\"Oslo\"}".into())),
        StreamEvent::Extra(kaeso_kpp::RawItem::new(
            CHAT,
            raw(r#"{"event":null,"data":"[DONE]"}"#),
        )),
        StreamEvent::BlockStop(BlockStop::new(0)),
        StreamEvent::BlockStop(BlockStop::new(1)),
        StreamEvent::BlockStop(BlockStop::new(2)),
        StreamEvent::ResponseDelta(ResponseDelta::new(
            Some(kaeso_kpp::StopReason::ToolUse),
            None,
        )),
        StreamEvent::ResponseDelta(ResponseDelta::new(None, Some(usage))),
        StreamEvent::ResponseStop(ResponseStop::new()),
    ]
}

#[test]
fn a_foreign_stream_becomes_a_valid_sequential_anthropic_stream() {
    let out = encode_stream(&chat_like_stream());
    let names: Vec<String> = crate::sse::parse_all(&out)
        .unwrap()
        .into_iter()
        .filter_map(|i| match i {
            crate::sse::SseItem::Event(e) => e.event,
            _ => None,
        })
        .collect();
    assert_eq!(
        names,
        [
            "message_start",
            "content_block_start",
            "content_block_delta",
            "content_block_delta",
            "content_block_stop",
            "content_block_start",
            "content_block_delta",
            "content_block_delta",
            "content_block_stop",
            "content_block_start",
            "content_block_delta",
            "content_block_stop",
            "message_delta",
            "message_stop",
        ]
    );
    assert_eq!(
        accumulate(&out),
        json!({
            "id": "chatcmpl-1", "type": "message", "role": "assistant", "model": "gpt-5",
            "content": [
                {"type": "text", "text": "Checking both."},
                {"type": "tool_use", "id": "call_a", "name": "get_weather", "input": {"location": "Oslo"}},
                {"type": "tool_use", "id": "call_b", "name": "get_time", "input": {"timezone": "UTC"}},
            ],
            "stop_reason": "tool_use", "stop_sequence": null, "stop_details": null,
            "usage": {"input_tokens": 20, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 100,
                "cache_creation": null, "output_tokens": 9},
        })
    );
}

#[test]
fn foreign_reasoning_is_carried_unknown_blocks_left_out_and_refusals_mapped() {
    let origin = DialectId::OpenAiResponses;
    let mut header = kaeso_kpp::ReasoningHeader::new(origin);
    header.opaque.push(kaeso_kpp::Opaque::new(
        origin,
        OpaqueKind::OpenAiReasoningItemId,
        "rs_1",
    ));
    let mut carried = ReasoningBlock::new(origin);
    carried.summary = vec!["First.".into(), "Second.".into()];
    carried.opaque = header.opaque.clone();
    carried.opaque.push(kaeso_kpp::Opaque::new(
        origin,
        OpaqueKind::OpenAiEncryptedReasoning,
        "gAAA",
    ));
    let events = vec![
        StreamEvent::ResponseStart(ResponseStart::new("resp_1", "o4")),
        StreamEvent::BlockStart(BlockStart::new(0, BlockHeader::Reasoning(header))),
        StreamEvent::BlockDelta(BlockDelta::new(
            0,
            Delta::ReasoningSummary(SummaryDelta::new(0, "First.")),
        )),
        StreamEvent::BlockDelta(BlockDelta::new(
            0,
            Delta::ReasoningSummary(SummaryDelta::new(1, "Second.")),
        )),
        StreamEvent::BlockDelta(BlockDelta::new(
            0,
            Delta::Opaque(kaeso_kpp::Opaque::new(
                origin,
                OpaqueKind::OpenAiEncryptedReasoning,
                "gAAA",
            )),
        )),
        StreamEvent::BlockStop(BlockStop::new(0)),
        StreamEvent::BlockStart(BlockStart::new(
            1,
            BlockHeader::Unknown(kaeso_kpp::RawItem::new(
                origin,
                raw(r#"{"type":"web_search_call"}"#),
            )),
        )),
        StreamEvent::BlockDelta(BlockDelta::new(
            1,
            Delta::Unknown(kaeso_kpp::RawItem::new(origin, raw(r#"{"type":"x"}"#))),
        )),
        StreamEvent::BlockStop(BlockStop::new(1)),
        StreamEvent::BlockStart(BlockStart::new(2, BlockHeader::Refusal)),
        StreamEvent::BlockDelta(BlockDelta::new(2, Delta::Refusal("No.".into()))),
        StreamEvent::BlockDelta(BlockDelta::new(
            2,
            Delta::Citation(kaeso_kpp::Citation::new(
                origin,
                raw(r#"{"type":"url_citation"}"#),
            )),
        )),
        StreamEvent::BlockStop(BlockStop::new(2)),
        StreamEvent::ResponseDelta(ResponseDelta::new(
            Some(kaeso_kpp::StopReason::ContentFilter),
            Some(kaeso_kpp::Usage::new(3, 4)),
        )),
        StreamEvent::ResponseStop(ResponseStop::new()),
    ];
    let out = encode_stream(&events);
    assert_eq!(
        accumulate(&out),
        json!({
            "id": "resp_1", "type": "message", "role": "assistant", "model": "o4",
            "content": [
                {"type": "thinking", "thinking": "First.\n\nSecond.",
                    "signature": crate::continuity::wrap_reasoning(&carried)},
                {"type": "text", "text": "No."},
            ],
            "stop_reason": "refusal", "stop_sequence": null, "stop_details": null,
            "usage": {"input_tokens": 3, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0,
                "cache_creation": null, "output_tokens": 4},
        })
    );
}

#[test]
fn a_stream_without_response_start_gets_one() {
    let ctx = EncodeCtx::for_request(Request::Generate(chat_request()));
    let mut enc = AnthropicMessages::stream_encoder(&ctx);
    let mut out = Vec::new();
    for e in [
        StreamEvent::BlockStart(BlockStart::new(0, BlockHeader::Text)),
        StreamEvent::BlockDelta(BlockDelta::new(0, Delta::Text("x".into()))),
        StreamEvent::ResponseStop(ResponseStop::new()),
    ] {
        out.extend(enc.encode(&e).unwrap());
    }
    let msg = accumulate(&out);
    assert_eq!(msg["model"], "claude-sonnet-4-6");
    assert_eq!(msg["content"], json!([{"type": "text", "text": "x"}]));
    assert_eq!(msg["stop_reason"], Value::Null);
    let mut enc = AnthropicMessages::stream_encoder(&ctx);
    assert!(
        enc.encode(&StreamEvent::BlockDelta(BlockDelta::new(
            4,
            Delta::Text("x".into())
        )))
        .is_err()
    );
}

#[test]
fn a_second_response_start_is_refused() {
    let ctx = EncodeCtx::for_request(Request::Generate(chat_request()));
    let start = StreamEvent::ResponseStart(ResponseStart::new("msg_1", "claude-sonnet-4-6"));
    let mut enc = AnthropicMessages::stream_encoder(&ctx);
    let out = enc.encode(&start).unwrap();
    assert_eq!(
        String::from_utf8(out)
            .unwrap()
            .matches("message_start")
            .count(),
        2
    );
    let err = enc.encode(&start).unwrap_err();
    assert!(err.message.contains("started twice"), "{}", err.message);
    let mut enc = AnthropicMessages::stream_encoder(&ctx);
    enc.encode(&StreamEvent::BlockStart(BlockStart::new(
        0,
        BlockHeader::Text,
    )))
    .unwrap();
    assert!(enc.encode(&start).is_err());
}

mod stream_props {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]
        #[test]
        fn random_splits_decode_to_the_same_events(
            pick in 0usize..14,
            cuts in proptest::collection::vec(any::<prop::sample::Index>(), 0..12),
        ) {
            let all = fixtures(DIALECT, "streams", "sse");
            let (name, bytes) = &all[pick % all.len()];
            let ctx = stream_ctx();
            let whole = decode_stream_chunked(bytes, 0, &ctx);
            let mut points: Vec<usize> = cuts.iter().map(|c| c.index(bytes.len() + 1)).collect();
            points.sort_unstable();
            let mut dec = AnthropicMessages::stream_decoder(&ctx);
            let mut events = Vec::new();
            let mut last = 0;
            for p in points {
                events.extend(dec.feed(&bytes[last..p]));
                last = p;
            }
            events.extend(dec.feed(&bytes[last..]));
            events.extend(dec.finish());
            prop_assert_eq!(&events, &whole, "{}", name);
        }
    }
}

#[test]
fn running_usage_from_chat_keeps_blocks_open_and_reaches_message_delta() {
    let bytes = fixtures("openai_chat", "streams", "sse")
        .into_iter()
        .find(|(n, _)| n == "usage-every-chunk")
        .unwrap()
        .1;
    let ctx = EgressCtx::for_kind(RequestKind::Generate, StreamMode::on(true));
    let mut dec = crate::openai_chat::OpenAiChat::stream_decoder(&ctx);
    let mut events = dec.feed(&bytes);
    events.extend(dec.finish());
    let out = encode_stream(&events);
    let message = accumulate(&out);
    assert_eq!(
        message["content"],
        json!([{"type": "text", "text": "Hello! How can I help?"}])
    );
    assert_eq!(message["stop_reason"], "end_turn");
    assert_eq!(message["usage"]["input_tokens"], 12);
    assert_eq!(message["usage"]["output_tokens"], 5);
    let names: Vec<String> = crate::sse::parse_all(&out)
        .unwrap()
        .into_iter()
        .filter_map(|i| match i {
            crate::sse::SseItem::Event(e) => e.event,
            _ => None,
        })
        .collect();
    assert_eq!(names.iter().filter(|n| *n == "message_delta").count(), 1);
    assert_eq!(
        names.iter().filter(|n| *n == "content_block_stop").count(),
        1
    );
}

#[test]
fn a_foreign_usage_report_between_deltas_only_updates_the_final_usage() {
    let text = |d: &str| StreamEvent::BlockDelta(BlockDelta::new(0, Delta::Text(d.into())));
    let usage = |output: u64| {
        let mut d = ResponseDelta::new(None, Some(kaeso_kpp::Usage::new(5, output)));
        d.extras = Extras::new(CHAT);
        StreamEvent::ResponseDelta(d)
    };
    let events = [
        StreamEvent::ResponseStart(ResponseStart::new("c", "m")),
        StreamEvent::BlockStart(BlockStart::new(0, BlockHeader::Text)),
        text("Hel"),
        usage(1),
        text("lo"),
        usage(2),
        StreamEvent::BlockStop(BlockStop::new(0)),
        StreamEvent::ResponseDelta(ResponseDelta::new(
            Some(kaeso_kpp::StopReason::EndTurn),
            None,
        )),
        StreamEvent::ResponseStop(ResponseStop::new()),
    ];
    let message = accumulate(&encode_stream(&events));
    assert_eq!(
        message["content"],
        json!([{"type": "text", "text": "Hello"}])
    );
    assert_eq!(message["stop_reason"], "end_turn");
    assert_eq!(message["usage"]["output_tokens"], 2);
}

mod plain_deltas {
    use proptest::prelude::*;

    use super::*;

    fn encoded(block: BlockHeader, delta: Delta, form: Option<&str>) -> Vec<u8> {
        let ctx = EncodeCtx::new(RequestKind::Generate, StreamMode::on(true));
        let mut enc = AnthropicMessages::stream_encoder(&ctx);
        let mut start = ResponseStart::new("msg_1", "claude-x");
        start.extras = Extras::new(A);
        let mut d = BlockDelta::new(0, delta);
        d.extras = Extras::new(A);
        if let Some(key) = form {
            d.extras.form.insert(key.to_owned(), json!(true));
        }
        let mut out = Vec::new();
        for e in [
            StreamEvent::ResponseStart(start),
            StreamEvent::BlockStart(BlockStart::new(0, block)),
            StreamEvent::BlockDelta(d),
        ] {
            out.extend(enc.encode(&e).unwrap());
        }
        out
    }

    proptest! {
        #[test]
        fn a_delta_without_extras_is_written_as_the_full_path_writes_it(text in "\\PC*|[\\x00-\\x1f\"\\\\\u{2028}\u{1f600}a]{0,24}") {
            for (block, delta) in [
                (BlockHeader::Text, Delta::Text(text.clone())),
                (BlockHeader::Refusal, Delta::Refusal(text.clone())),
                (BlockHeader::ToolCall(ToolCallHeader::new("toolu_1", "f")), Delta::ToolArguments(text.clone())),
                (BlockHeader::Reasoning(kaeso_kpp::ReasoningHeader::new(A)), Delta::ReasoningText(text.clone())),
            ] {
                prop_assert_eq!(
                    encoded(block.clone(), delta.clone(), None),
                    encoded(block, delta, Some("unrelated"))
                );
            }
        }
    }
}

fn decode_both_ways(bytes: &[u8], size: usize) -> (Vec<StreamEvent>, Vec<StreamEvent>) {
    decode_both_ways_counted(bytes, size).0
}

// The events of both readings, and how many frames the one-pass reading took.
fn decode_both_ways_counted(
    bytes: &[u8],
    size: usize,
) -> ((Vec<StreamEvent>, Vec<StreamEvent>), usize) {
    let ctx = stream_ctx();
    let mut fast = crate::anthropic_messages::stream::Decoder::new(&ctx);
    let mut full = crate::anthropic_messages::stream::Decoder::without_fast_deltas(&ctx);
    let (mut a, mut b) = (Vec::new(), Vec::new());
    for chunk in bytes.chunks(size.max(1)) {
        a.extend(fast.feed(chunk));
        b.extend(full.feed(chunk));
    }
    a.extend(fast.finish());
    b.extend(full.finish());
    ((a, b), fast.plain_deltas)
}

#[test]
fn plain_deltas_read_in_one_pass_give_the_events_of_the_full_reading() {
    let mut taken = 0;
    for (name, bytes) in fixtures(DIALECT, "streams", "sse") {
        for size in [bytes.len(), 7] {
            let ((fast, full), plain) = decode_both_ways_counted(&bytes, size);
            assert_eq!(fast, full, "{name} in chunks of {size}");
            taken += plain;
        }
    }
    assert!(taken > 100, "the one-pass reading took {taken} frames");
}

#[test]
fn deltas_the_one_pass_reading_leaves_alone_still_read_as_before() {
    let start = concat!(
        "event: message_start\n",
        r#"data: {"type":"message_start","message":{"id":"msg_1","type":"message","role":"assistant","model":"claude-haiku-4-5","content":[],"stop_reason":null,"stop_sequence":null,"usage":{"input_tokens":3,"output_tokens":1}}}"#,
        "\n\n",
        "event: content_block_start\n",
        r#"data: {"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}"#,
        "\n\n",
        "event: content_block_start\n",
        r#"data: {"type":"content_block_start","index":1,"content_block":{"type":"tool_use","id":"toolu_1","name":"get","input":{}}}"#,
        "\n\n",
        "event: content_block_start\n",
        r#"data: {"type":"content_block_start","index":2,"content_block":{"type":"server_tool_use","id":"srvtoolu_1","name":"web_search","input":{}}}"#,
        "\n\n",
    );
    let end = concat!(
        "event: content_block_stop\n",
        r#"data: {"type":"content_block_stop","index":0}"#,
        "\n\n",
        "event: content_block_stop\n",
        r#"data: {"type":"content_block_stop","index":1}"#,
        "\n\n",
        "event: content_block_stop\n",
        r#"data: {"type":"content_block_stop","index":2}"#,
        "\n\n",
        "event: message_delta\n",
        r#"data: {"type":"message_delta","delta":{"stop_reason":"end_turn","stop_sequence":null},"usage":{"output_tokens":5}}"#,
        "\n\n",
        "event: message_stop\n",
        r#"data: {"type":"message_stop"}"#,
        "\n\n",
    );
    let frames = [
        r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"plain"}}"#,
        r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"esc\"aped é\n"}}"#,
        r#"{"index":0,"delta":{"text":"keys in another order","type":"text_delta"},"type":"content_block_delta"}"#,
        r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"more","extra":1}}"#,
        r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"x"},"extra":{"a":[1]}}"#,
        r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":null}}"#,
        r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta"}}"#,
        r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"a","text":"b"}}"#,
        r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"a","thinking":"b"}}"#,
        r#"{"type":"content_block_delta","index":0,"delta":{"type":"text\u005fdelta","text":"escaped type"}}"#,
        r#"{"type":"content\u005fblock_delta","index":0,"delta":{"type":"text_delta","text":"escaped frame type"}}"#,
        r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"a","thinking":null}}"#,
        r#"{"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"{","text":null}}"#,
        r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"a","partial_json":null}}"#,
        r#"{"type":"content_block_delta","index":0,"delta":{"type":"citations_delta","citation":{"type":"char_location","cited_text":"c"}}}"#,
        r#"{"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{"}}"#,
        r#"{"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"{\"q\":"}}"#,
        r#"{"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"wrong block"}}"#,
        r#"{"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":"{}"}}"#,
        r#"{"type":"content_block_delta","index":9,"delta":{"type":"text_delta","text":"never started"}}"#,
        r#"{"type":"content_block_delta","index":-1,"delta":{"type":"text_delta","text":"negative"}}"#,
        r#"{"type":"content_block_delta","index":0.0,"delta":{"type":"text_delta","text":"float"}}"#,
        r#"{"type":"message_delta","index":0,"delta":{"type":"text_delta","text":"another type"}}"#,
    ];
    for (i, frame) in frames.iter().enumerate() {
        for framing in [
            "event: content_block_delta\n",
            "event: content_block_delta\nid: 7\n",
            "",
        ] {
            let body = format!("{start}{framing}data: {frame}\n\n{end}");
            let ((fast, full), plain) = decode_both_ways_counted(body.as_bytes(), body.len());
            assert_eq!(fast, full, "{framing}{frame}");
            if i < 3 && !framing.is_empty() {
                assert_eq!(plain, 1, "{framing}{frame} is read in one pass");
            }
        }
    }
    let after_stop = format!(
        "{start}{end}event: content_block_delta\ndata: {}\n\n",
        frames[0]
    );
    let (fast, full) = decode_both_ways(after_stop.as_bytes(), after_stop.len());
    assert_eq!(fast, full, "a delta after message_stop");
    let before_start = format!("event: content_block_delta\ndata: {}\n\n", frames[0]);
    let (fast, full) = decode_both_ways(before_start.as_bytes(), before_start.len());
    assert_eq!(fast, full, "a delta before message_start");
}

mod plain_delta_props {
    use super::*;
    use proptest::prelude::*;
    use proptest::strategy::ValueTree;

    const START: &str = concat!(
        "event: message_start\n",
        r#"data: {"type":"message_start","message":{"id":"msg_1","type":"message","role":"assistant","model":"claude-haiku-4-5","content":[],"stop_reason":null,"stop_sequence":null,"usage":{"input_tokens":3,"output_tokens":1}}}"#,
        "\n\n",
        "event: content_block_start\n",
        r#"data: {"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}"#,
        "\n\n",
        "event: content_block_start\n",
        r#"data: {"type":"content_block_start","index":1,"content_block":{"type":"tool_use","id":"toolu_1","name":"get","input":{}}}"#,
        "\n\n",
        "event: content_block_start\n",
        r#"data: {"type":"content_block_start","index":2,"content_block":{"type":"server_tool_use","id":"srvtoolu_1","name":"web_search","input":{}}}"#,
        "\n\n",
        "event: content_block_start\n",
        r#"data: {"type":"content_block_start","index":3,"content_block":{"type":"thinking","thinking":""}}"#,
        "\n\n",
    );
    const END: &str = concat!(
        "event: content_block_stop\n",
        r#"data: {"type":"content_block_stop","index":0}"#,
        "\n\n",
        "event: message_delta\n",
        r#"data: {"type":"message_delta","delta":{"stop_reason":"end_turn","stop_sequence":null},"usage":{"output_tokens":5}}"#,
        "\n\n",
        "event: message_stop\n",
        r#"data: {"type":"message_stop"}"#,
        "\n\n",
    );

    fn text() -> impl Strategy<Value = String> {
        prop_oneof![
            4 => "[a-z {}\\[\\]:,]{0,12}".prop_map(|s| format!("\"{s}\"")),
            1 => Just(r#""esc\"aped é\n""#.to_owned()),
            1 => Just(r#""\ud83d\ude00""#.to_owned()),
            1 => Just(r#""\ud800""#.to_owned()),
            1 => Just(r#""\u0000""#.to_owned()),
            1 => Just("null".to_owned()),
            1 => Just("5".to_owned()),
            1 => Just(r#"{"a":1}"#.to_owned()),
        ]
    }

    // One member of a frame's `delta`, or of the frame: a known key, the same key written with an
    // escape, or another key; any of them may repeat.
    fn delta_member() -> impl Strategy<Value = String> {
        prop_oneof![
            4 => text().prop_map(|v| format!(r#""text":{v}"#)),
            3 => text().prop_map(|v| format!(r#""partial_json":{v}"#)),
            3 => text().prop_map(|v| format!(r#""thinking":{v}"#)),
            1 => text().prop_map(|v| format!(r#""signature":{v}"#)),
            1 => Just(r#""citation":{"type":"char_location","cited_text":"c"}"#.to_owned()),
            1 => text().prop_map(|v| format!(r#""t\u0065xt":{v}"#)),
            1 => Just(r#""extra":1"#.to_owned()),
            1 => Just(r#""type":"text_delta""#.to_owned()),
        ]
    }

    fn delta_type() -> impl Strategy<Value = String> {
        prop_oneof![
            3 => Just(r#""text_delta""#.to_owned()),
            3 => Just(r#""input_json_delta""#.to_owned()),
            3 => Just(r#""thinking_delta""#.to_owned()),
            1 => Just(r#""signature_delta""#.to_owned()),
            1 => Just(r#""citations_delta""#.to_owned()),
            1 => Just(r#""text\u005fdelta""#.to_owned()),
            1 => Just("null".to_owned()),
            1 => Just("7".to_owned()),
        ]
    }

    fn index() -> impl Strategy<Value = String> {
        prop_oneof![
            8 => (0u32..4).prop_map(|i| i.to_string()),
            1 => Just("9".to_owned()),
            1 => Just("-1".to_owned()),
            1 => Just("0.0".to_owned()),
            1 => Just("1e0".to_owned()),
            1 => Just("4294967296".to_owned()),
            1 => Just(r#""0""#.to_owned()),
        ]
    }

    fn string() -> impl Strategy<Value = String> {
        prop_oneof![
            4 => "[a-z {}\\[\\]:,]{0,12}".prop_map(|s| format!("\"{s}\"")),
            1 => Just(r#""esc\"aped é\n""#.to_owned()),
            1 => Just(r#""\ud83d\ude00""#.to_owned()),
            1 => Just(r#""\u0000""#.to_owned()),
            1 => Just(r#""""#.to_owned()),
        ]
    }

    // A frame as a provider writes it when nothing is off: the one-pass reading's own case, in
    // any member order.
    fn well_formed() -> impl Strategy<Value = String> {
        let kind = prop_oneof![
            Just(("text_delta", "text", 0)),
            Just(("input_json_delta", "partial_json", 1)),
            Just(("thinking_delta", "thinking", 3)),
        ];
        (kind, string())
            .prop_flat_map(|((ty, field, index), value)| {
                let inner = Just(vec![
                    format!(r#""type":"{ty}""#),
                    format!(r#""{field}":{value}"#),
                ])
                .prop_shuffle()
                .prop_map(|m| format!("{{{}}}", m.join(",")));
                inner.prop_flat_map(move |inner| {
                    Just(vec![
                        r#""type":"content_block_delta""#.to_owned(),
                        format!(r#""index":{index}"#),
                        format!(r#""delta":{inner}"#),
                    ])
                    .prop_shuffle()
                })
            })
            .prop_map(|m| format!("{{{}}}", m.join(",")))
    }

    fn frame() -> impl Strategy<Value = String> {
        prop_oneof![1 => well_formed(), 2 => hostile()]
    }

    fn hostile() -> impl Strategy<Value = String> {
        let inner = (
            delta_type(),
            proptest::collection::vec(delta_member(), 0..3),
        )
            .prop_flat_map(|(ty, rest)| {
                let mut members = vec![format!(r#""type":{ty}"#)];
                members.extend(rest);
                Just(members).prop_shuffle()
            })
            .prop_map(|m| format!("{{{}}}", m.join(",")));
        let ty = prop_oneof![
            8 => Just(r#""content_block_delta""#.to_owned()),
            1 => Just(r#""content\u005fblock_delta""#.to_owned()),
            1 => Just(r#""message_delta""#.to_owned()),
        ];
        let extra = prop_oneof![
            Just(r#""extra":{"a":[1]}"#.to_owned()),
            Just(r#""index":0"#.to_owned()),
            Just(r#""t\u0079pe":"content_block_delta""#.to_owned()),
            Just(r#""delta":{"type":"text_delta","text":"again"}"#.to_owned()),
        ];
        (ty, index(), inner, proptest::collection::vec(extra, 0..2))
            .prop_flat_map(|(ty, index, inner, extra)| {
                let mut members = vec![
                    format!(r#""type":{ty}"#),
                    format!(r#""index":{index}"#),
                    format!(r#""delta":{inner}"#),
                ];
                members.extend(extra);
                Just(members).prop_shuffle()
            })
            .prop_map(|m| format!("{{{}}}", m.join(",")))
    }

    fn framing() -> impl Strategy<Value = &'static str> {
        prop_oneof![
            6 => Just("event: content_block_delta\n"),
            1 => Just("event: content_block_delta\nid: 7\n"),
            1 => Just(""),
        ]
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(512))]
        #[test]
        fn any_delta_frames_read_in_one_pass_give_the_events_of_the_full_reading(
            frames in proptest::collection::vec((framing(), frame()), 1..8),
            size in prop_oneof![Just(usize::MAX), 1usize..64],
        ) {
            let mut body = START.to_owned();
            for (framing, frame) in &frames {
                body.push_str(&format!("{framing}data: {frame}\n\n"));
            }
            body.push_str(END);
            let (fast, full) = decode_both_ways(body.as_bytes(), size.min(body.len()));
            prop_assert_eq!(fast, full, "{}", body);
        }
    }

    #[test]
    fn deeply_nested_deltas_are_read_alike_without_running_out_of_stack() {
        for depth in [129, 200_000] {
            let nested = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
            for frame in [
                format!(
                    r#"{{"type":"content_block_delta","index":0,"delta":{{"type":"text_delta","text":{nested}}}}}"#
                ),
                format!(
                    r#"{{"type":"content_block_delta","index":0,"delta":{{"type":"text_delta","text":"a","x":{nested}}}}}"#
                ),
                format!(
                    r#"{{"type":"content_block_delta","index":0,"x":{nested},"delta":{{"type":"text_delta","text":"a"}}}}"#
                ),
            ] {
                let body = format!("{START}event: content_block_delta\ndata: {frame}\n\n{END}");
                let (fast, full) = decode_both_ways(body.as_bytes(), body.len());
                assert_eq!(fast, full, "depth {depth}");
                assert!(
                    fast.iter().any(|e| matches!(e, StreamEvent::Error(_))),
                    "depth {depth}: the stream ends in an error"
                );
            }
        }
    }

    #[test]
    fn the_generated_frames_reach_the_one_pass_reading() {
        let mut runner = proptest::test_runner::TestRunner::deterministic();
        let mut taken = 0;
        for _ in 0..256 {
            let frame = frame().new_tree(&mut runner).unwrap().current();
            let body = format!("{START}event: content_block_delta\ndata: {frame}\n\n{END}");
            taken += decode_both_ways_counted(body.as_bytes(), body.len()).1;
        }
        assert!(
            taken > 20,
            "only {taken} of 256 frames took the one-pass reading"
        );
    }
}
