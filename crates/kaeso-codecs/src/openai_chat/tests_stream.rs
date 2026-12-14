use kaeso_kpp::{
    BlockDelta, BlockHeader, BlockStart, BlockStop, Delta, DialectId, ErrorKind, KppError, Opaque,
    OpaqueKind, Origin, RawItem, RawJson, ReasoningHeader, RequestKind, ResponseDelta,
    ResponseStart, ResponseStop, StopReason, StreamEvent, StreamMode, ToolCallHeader, Usage,
};
use proptest::prelude::*;
use serde_json::{Value, json};

use super::OpenAiChat;
use crate::codec::{Codec, EgressCtx, EncodeCtx, HeaderList};
use crate::test_support::{assert_sse_eq, chat_usage_in_its_own_chunk, fixtures};
use crate::testing::sse_items;

const D: &str = "openai_chat";

fn ectx() -> EgressCtx {
    EgressCtx::for_kind(RequestKind::Generate, StreamMode::on(true))
}

fn decode_in(bytes: &[u8], sizes: &[usize]) -> Vec<StreamEvent> {
    let mut decoder = OpenAiChat::stream_decoder(&ectx());
    let mut events = Vec::new();
    let mut rest = bytes;
    let mut i = 0;
    while !rest.is_empty() {
        let size = sizes[i % sizes.len()].max(1).min(rest.len());
        let (head, tail) = rest.split_at(size);
        events.extend(decoder.feed(head));
        rest = tail;
        i += 1;
    }
    events.extend(decoder.finish());
    events
}

fn decode_whole(bytes: &[u8]) -> Vec<StreamEvent> {
    decode_in(bytes, &[usize::MAX])
}

fn include_usage(bytes: &[u8]) -> bool {
    String::from_utf8_lossy(bytes).contains("\"usage\"")
}

fn encode(events: &[StreamEvent], include_usage: bool) -> Vec<u8> {
    let ctx = EncodeCtx::new(RequestKind::Generate, StreamMode::on(include_usage))
        .with_created_at(1_700_000_000);
    let mut encoder = OpenAiChat::stream_encoder(&ctx);
    let mut out = Vec::new();
    for event in events {
        out.extend(
            encoder
                .encode(event)
                .unwrap_or_else(|e| panic!("{event:?}: {e:?}")),
        );
    }
    out.extend(encoder.finish().unwrap());
    out
}

fn frames(bytes: &[u8]) -> Vec<Value> {
    sse_items(bytes)
        .unwrap()
        .into_iter()
        .map(|item| match item {
            crate::testing::ComparableItem::Event { data, .. } => data.unwrap_or(Value::Null),
            crate::testing::ComparableItem::Comment(c) => Value::String(format!(": {c}")),
        })
        .collect()
}

// OpenAI's shape for `include_usage`: one chunk carries the usage, the last before `[DONE]`,
// with empty `choices`. Clients such as LangChain add up every chunk's usage.
// `[DONE]`, where the stream has it, is last: clients stop reading there.
fn assert_done_last(name: &str, out: &[u8]) {
    let events: Vec<Value> = frames(out)
        .into_iter()
        .filter(|f| !f.as_str().is_some_and(|s| s.starts_with(": ")))
        .collect();
    if let Some(done) = events.iter().position(|f| f == "[DONE]") {
        assert_eq!(
            done,
            events.len() - 1,
            "{name}: {}",
            String::from_utf8_lossy(out)
        );
    }
}

fn assert_usage_once(name: &str, out: &[u8], total: u64) {
    assert_done_last(name, out);
    let chunks: Vec<Value> = frames(out).into_iter().filter(|c| c.is_object()).collect();
    let with: Vec<&Value> = chunks.iter().filter(|c| !c["usage"].is_null()).collect();
    let text = String::from_utf8_lossy(out);
    assert_eq!(with.len(), 1, "{name}: {text}");
    assert_eq!(Some(with[0]), chunks.last(), "{name}: {text}");
    assert_eq!(with[0]["choices"], json!([]), "{name}: {text}");
    assert_eq!(with[0]["usage"]["total_tokens"], total, "{name}: {text}");
}

#[test]
fn every_stream_fixture_with_usage_reaches_an_app_that_asked_for_it_once() {
    let mut checked = 0;
    for (name, bytes) in fixtures(D, "streams", "sse") {
        let sent = frames(&bytes);
        let Some(newest) = sent
            .iter()
            .rfind(|c| c.is_object() && !c["usage"].is_null())
        else {
            continue;
        };
        let events = decode_whole(&bytes);
        if events.iter().any(|e| matches!(e, StreamEvent::Error(_))) {
            continue;
        }
        let out = encode(&events, true);
        assert_done_last(&name, &out);
        let chunks: Vec<Value> = frames(&out).into_iter().filter(Value::is_object).collect();
        let with: Vec<&Value> = chunks.iter().filter(|c| !c["usage"].is_null()).collect();
        let text = String::from_utf8_lossy(&out);
        assert_eq!(with.len(), 1, "{name}: {text}");
        assert_eq!(Some(with[0]), chunks.last(), "{name}: {text}");
        assert_eq!(with[0]["choices"], json!([]), "{name}: {text}");
        assert_eq!(with[0]["usage"], newest["usage"], "{name}");
        checked += 1;
    }
    assert!(checked >= 10, "{checked}");
}

#[test]
fn an_empty_finish_reason_on_a_chunk_kept_whole_does_not_let_usage_out_early() {
    let frame = |data: &str| {
        StreamEvent::Extra(RawItem::new(
            DialectId::OpenAiChat,
            RawJson::from_string(format!("{{\"data\":{data}}}")).unwrap(),
        ))
    };
    let usage = r#"{"id":"c","choices":[],"usage":{"prompt_tokens":4,"completion_tokens":1,"total_tokens":5}}"#;
    let chunk = |finish: &str| {
        format!(
            r#"{{"id":"c","choices":[{{"index":0,"delta":{{"content":"Hi"}},"finish_reason":{finish}}}]}}"#
        )
    };
    let mut start = ResponseStart::new("c", "m");
    start.extras = kaeso_kpp::Extras::new(DialectId::OpenAiChat);
    let mut stop = ResponseStop::new();
    stop.extras = kaeso_kpp::Extras::new(DialectId::OpenAiChat);
    for (finish, early) in [("\"\"", true), ("\"stop\"", false)] {
        let ctx = EncodeCtx::new(RequestKind::Generate, StreamMode::on(true));
        let mut encoder = OpenAiChat::stream_encoder(&ctx);
        let mut out = encoder
            .encode(&StreamEvent::ResponseStart(start.clone()))
            .unwrap();
        out.extend(encoder.encode(&frame(&chunk(finish))).unwrap());
        let usage_out = encoder.encode(&frame(usage)).unwrap();
        assert_eq!(usage_out.is_empty(), early, "finish_reason {finish}");
        out.extend(usage_out);
        // The provider's real finish, then the end: the app gets the usage once, last.
        if early {
            out.extend(encoder.encode(&frame(&chunk("\"stop\""))).unwrap());
        }
        out.extend(
            encoder
                .encode(&StreamEvent::ResponseStop(stop.clone()))
                .unwrap(),
        );
        out.extend(encoder.finish().unwrap());
        assert_usage_once(&format!("finish_reason {finish}"), &out, 5);
        if early {
            let chunks: Vec<Value> = frames(&out).into_iter().filter(Value::is_object).collect();
            let stopped = chunks
                .iter()
                .position(|c| c["choices"][0]["finish_reason"] == "stop")
                .unwrap();
            assert_eq!(
                stopped,
                chunks.len() - 2,
                "the usage comes after the real finish"
            );
        }
    }
}

#[test]
fn every_stream_fixture_round_trips() {
    for (name, bytes) in fixtures(D, "streams", "sse") {
        let events = decode_whole(&bytes);
        let include_usage = include_usage(&bytes);
        let out = encode(&events, include_usage);
        let expected = if include_usage {
            chat_usage_in_its_own_chunk(&bytes)
        } else {
            bytes.clone()
        };
        assert_sse_eq(&name, &expected, &out);
    }
}

#[test]
fn a_finish_chunk_with_the_usage_is_followed_by_a_usage_chunk_of_its_own() {
    let moved: Vec<String> = fixtures(D, "streams", "sse")
        .into_iter()
        .filter(|(_, bytes)| include_usage(bytes) && chat_usage_in_its_own_chunk(bytes) != *bytes)
        .map(|(name, _)| name)
        .collect();
    for name in [
        "providers/deepseek/recorded-stream-include-usage",
        "providers/mistral/recorded-stream-include-usage",
    ] {
        assert!(moved.iter().any(|m| m == name), "{name} not in {moved:?}");
    }
    let (_, bytes) = fixtures(D, "streams", "sse")
        .into_iter()
        .find(|(n, _)| n == "providers/mistral/recorded-stream-include-usage")
        .unwrap();
    let out = encode(&decode_whole(&bytes), true);
    let chunks = frames(&out);
    let last = &chunks[chunks.len() - 2];
    assert_eq!(last["choices"], json!([]), "{last}");
    assert_eq!(last["usage"]["total_tokens"], 35, "{last}");
    let finish = &chunks[chunks.len() - 3];
    assert_eq!(finish["choices"][0]["finish_reason"], "stop", "{finish}");
    assert_eq!(finish["usage"], Value::Null, "{finish}");
    assert_eq!(chunks[chunks.len() - 1], json!("[DONE]"));
}

#[test]
fn chunking_never_changes_the_events() {
    for (name, bytes) in fixtures(D, "streams", "sse") {
        let whole = decode_whole(&bytes);
        for sizes in [&[1][..], &[7], &[64], &[3, 11, 1, 29]] {
            assert_eq!(
                decode_in(&bytes, sizes),
                whole,
                "{name} in pieces of {sizes:?}"
            );
        }
    }
}

proptest! {
    #[test]
    fn random_splits_give_the_same_events(
        which in 0usize..64,
        cuts in proptest::collection::vec(any::<prop::sample::Index>(), 0..12),
    ) {
        let all = fixtures(D, "streams", "sse");
        let (_, bytes) = &all[which % all.len()];
        let whole = decode_whole(bytes);
        let mut points: Vec<usize> = cuts.iter().map(|c| c.index(bytes.len() + 1)).collect();
        points.sort_unstable();
        let mut decoder = OpenAiChat::stream_decoder(&ectx());
        let mut events = Vec::new();
        let mut last = 0;
        for p in points {
            events.extend(decoder.feed(&bytes[last..p]));
            last = p;
        }
        events.extend(decoder.feed(&bytes[last..]));
        events.extend(decoder.finish());
        prop_assert_eq!(events, whole);
    }
}

fn fixture(name: &str) -> Vec<u8> {
    fixtures(D, "streams", "sse")
        .into_iter()
        .find(|(n, _)| n == name)
        .unwrap()
        .1
}

fn kinds(events: &[StreamEvent]) -> Vec<String> {
    events
        .iter()
        .map(|e| match e {
            StreamEvent::ResponseStart(_) => "start".to_owned(),
            StreamEvent::BlockStart(b) => format!("block_start {}", b.index),
            StreamEvent::BlockDelta(b) => format!("delta {}", b.index),
            StreamEvent::BlockStop(b) => format!("block_stop {}", b.index),
            StreamEvent::ResponseDelta(_) => "response_delta".to_owned(),
            StreamEvent::ResponseStop(_) => "stop".to_owned(),
            StreamEvent::Error(_) => "error".to_owned(),
            StreamEvent::Extra(_) => "extra".to_owned(),
            _ => "other".to_owned(),
        })
        .collect()
}

#[test]
fn parallel_tool_calls_map_chat_indexes_to_blocks() {
    let events = decode_whole(&fixture("tools-parallel"));
    let mut args: [String; 2] = Default::default();
    let mut ids = Vec::new();
    for event in &events {
        match event {
            StreamEvent::BlockStart(BlockStart {
                index,
                block: BlockHeader::ToolCall(h),
                ..
            }) => {
                ids.push((*index, h.id.clone(), h.name.clone()));
            }
            StreamEvent::BlockDelta(BlockDelta {
                index,
                delta: Delta::ToolArguments(a),
                ..
            }) => {
                args[*index as usize].push_str(a);
            }
            _ => {}
        }
    }
    assert_eq!(
        ids[0],
        (
            0,
            "call_kfCAiUZI9KHN37p4VH3N0E2a".into(),
            "get_weather".into()
        )
    );
    assert_eq!(
        ids[1],
        (
            1,
            "call_kfNMlUq01JIft0lr9lKKbGMM".into(),
            "get_local_time".into()
        )
    );
    assert_eq!(args[0], r#"{"location":"Paris, France","unit":null}"#);
    assert_eq!(args[1], r#"{"timezone":"Asia/Tokyo"}"#);
    let tail = kinds(&events);
    let n = tail.len();
    assert_eq!(
        &tail[n - 5..],
        [
            "block_stop 0",
            "block_stop 1",
            "response_delta",
            "response_delta",
            "stop"
        ]
    );
    let StreamEvent::ResponseDelta(stop) = &events[n - 3] else {
        panic!()
    };
    assert_eq!(stop.stop, Some(StopReason::ToolUse));
    let StreamEvent::ResponseDelta(usage) = &events[n - 2] else {
        panic!()
    };
    assert_eq!(usage.usage.as_ref().unwrap().input_tokens, 171);
}

#[test]
fn a_call_keeps_its_index_after_calls_at_other_indexes() {
    let chunk = |delta: Value, finish: Value| {
        let chunk = json!({
            "id": "chatcmpl-1", "object": "chat.completion.chunk", "created": 1, "model": "m",
            "choices": [{ "index": 0, "delta": delta, "finish_reason": finish }]
        });
        format!("data: {chunk}\n\n")
    };
    let call = |index: u32, id: &str| {
        json!({ "tool_calls": [{
            "index": index, "id": id, "type": "function",
            "function": { "name": "lookup", "arguments": "{}" }
        }] })
    };
    for indexes in [[5, 1, 2], [1, 0, 3], [2, 3, 0], [0, 1, 2]] {
        let mut wire = String::new();
        for (index, id) in indexes.into_iter().zip(["call_a", "call_b", "call_c"]) {
            wire.push_str(&chunk(call(index, id), Value::Null));
        }
        wire.push_str(&chunk(json!({}), json!("tool_calls")));
        wire.push_str("data: [DONE]\n\n");
        let out = encode(&decode_whole(wire.as_bytes()), false);
        assert_sse_eq(&format!("{indexes:?}"), wire.as_bytes(), &out);
    }
}

#[test]
fn text_refusal_and_usage_are_typed() {
    let events = decode_whole(&fixture("stream-include-usage"));
    assert!(
        matches!(&events[0], StreamEvent::ResponseStart(s) if s.id == "chatcmpl-UL5s8yb6jcdxEOaPlRU1zPeJF5kBk")
    );
    assert!(matches!(
        &events[1],
        StreamEvent::BlockStart(BlockStart {
            index: 0,
            block: BlockHeader::Text,
            ..
        })
    ));
    let text: String = events
        .iter()
        .filter_map(|e| match e {
            StreamEvent::BlockDelta(BlockDelta {
                delta: Delta::Text(t),
                ..
            }) => Some(t.as_str()),
            _ => None,
        })
        .collect();
    assert!(text.starts_with("Hello"));
    let events = decode_whole(&fixture("refusal"));
    assert!(events.iter().any(|e| matches!(
        e,
        StreamEvent::BlockStart(BlockStart {
            block: BlockHeader::Refusal,
            ..
        })
    )));
    let events = decode_whole(&fixture("reasoning-cached-usage"));
    let usage = events
        .iter()
        .find_map(|e| match e {
            StreamEvent::ResponseDelta(d) => d.usage.clone(),
            _ => None,
        })
        .unwrap();
    assert_eq!(usage.cache_read_tokens, 1920);
    assert_eq!(usage.input_tokens, 128);
    assert_eq!(usage.reasoning_tokens, Some(1152));
    let events = decode_whole(&fixture("content-filter-partial"));
    assert!(events.iter().any(
        |e| matches!(e, StreamEvent::ResponseDelta(d) if d.stop == Some(StopReason::ContentFilter))
    ));
}

#[test]
fn a_mid_stream_error_ends_the_stream() {
    let events = decode_whole(&fixture("error-mid-stream"));
    let StreamEvent::Error(err) = events.last().unwrap() else {
        panic!("{events:?}")
    };
    assert_eq!(err.kind, ErrorKind::ProviderError);
    assert_eq!(err.status, None);
    assert!(err.message.starts_with("The server had an error"));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, StreamEvent::ResponseStop(_)))
    );
}

#[test]
fn an_openrouter_error_chunk_with_choices_ends_the_stream_as_an_error() {
    for (name, message, kind) in [
        (
            "providers/openrouter/doc-error-mid-stream",
            "Rate limit exceeded",
            ErrorKind::RateLimited,
        ),
        (
            "providers/openrouter/doc-error-mid-stream-string-code",
            "Provider disconnected unexpectedly",
            ErrorKind::ProviderError,
        ),
    ] {
        let events = decode_whole(&fixture(name));
        let StreamEvent::Error(err) = events.last().unwrap() else {
            panic!("{name}: {events:?}")
        };
        assert_eq!(
            (err.message.as_str(), &err.kind),
            (message, &kind),
            "{name}"
        );
        assert_eq!(err.status, None, "{name}");
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, StreamEvent::ResponseStop(_))),
            "{name}"
        );
    }
}

#[test]
fn a_chunk_whose_error_is_a_string_ends_the_stream_as_an_error() {
    let chunk = r#"{"id":"c","object":"chat.completion.chunk","created":1,"model":"m","choices":[{"index":0,"delta":{"role":"assistant","content":"Hi"},"finish_reason":null}]}"#;
    let sse = format!("data: {chunk}\n\ndata: {{\"error\":\"rate limited\"}}\n\n");
    let events = decode_whole(sse.as_bytes());
    let StreamEvent::Error(err) = events.last().unwrap() else {
        panic!("{events:?}")
    };
    assert_eq!(err.message, "rate limited");
    assert_eq!(err.raw, Some(json!({"error": "rate limited"})));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, StreamEvent::ResponseStop(_)))
    );
    let kept = r#"{"id":"c","object":"chat.completion.chunk","created":1,"model":"m","error":null,"choices":[{"index":0,"delta":{"content":"!"},"finish_reason":"stop"}]}"#;
    let sse = format!("data: {chunk}\n\ndata: {kept}\n\ndata: [DONE]\n\n");
    let events = decode_whole(sse.as_bytes());
    assert!(
        !events.iter().any(|e| matches!(e, StreamEvent::Error(_))),
        "{events:?}"
    );
}

#[test]
fn comments_and_unknown_fields_survive() {
    let events = decode_whole(&fixture("stream-doc"));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, StreamEvent::Extra(item) if item.raw.get().contains("comment")))
    );
    let events = decode_whole(&fixture("unknown-chunk-fields"));
    let StreamEvent::ResponseStart(start) = &events[0] else {
        panic!()
    };
    assert!(start.extras.fields.contains_key("x_future_field"));
    // The chunk that opens the text block carries its fields on the block's start.
    assert!(events.iter().any(|e| match e {
        StreamEvent::BlockStart(s) => s.extras.fields.contains_key("delta.x_future_delta"),
        StreamEvent::BlockDelta(d) => d.extras.fields.contains_key("delta.x_future_delta"),
        _ => false,
    }));
    assert!(events.iter().any(|e| matches!(e, StreamEvent::BlockDelta(d) if d.extras.fields.contains_key("choice.x_future_choice_field"))));
    let events = decode_whole(&fixture("logprobs-sdk-2024"));
    assert!(events.iter().any(|e| matches!(e, StreamEvent::BlockDelta(d) if d.extras.fields.contains_key("choice.logprobs"))));
}

#[test]
fn frames_with_sse_fields_stay_typed_and_frames_without_data_stay_dataless() {
    let sse = concat!(
        "retry: 3000\n\n",
        "event: error\n\n",
        "id: 1\nx-trace: abc\ndata: {\"id\":\"c\",\"object\":\"chat.completion.chunk\",\"created\":1,\"model\":\"m\",\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\",\"content\":\"Hi\"},\"finish_reason\":null}]}\n\n",
        "id: 2\n\n",
        "data: {\"id\":\"c\",\"object\":\"chat.completion.chunk\",\"created\":1,\"model\":\"m\",\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n",
        "data: [DONE]\n\n",
    );
    let events = decode_whole(sse.as_bytes());
    assert_eq!(
        kinds(&events)
            .iter()
            .filter(|k| k.starts_with("extra"))
            .count(),
        3,
        "{events:?}"
    );
    assert!(!events.iter().any(|e| matches!(e, StreamEvent::Error(_))));
    assert!(
        events.iter().any(
            |e| matches!(e, StreamEvent::BlockDelta(d) if d.delta == Delta::Text("Hi".into()))
        )
    );
    let out = encode(&events, false);
    assert_sse_eq("framed", sse.as_bytes(), &out);
    assert!(
        String::from_utf8(out)
            .unwrap()
            .starts_with("retry: 3000\n\nevent: error\n\n")
    );
}

#[test]
fn truncated_and_malformed_streams_end_with_an_error() {
    let bytes = fixture("tools-single");
    let cut = &bytes[..bytes.len() / 2];
    let events = decode_whole(cut);
    assert!(
        matches!(events.last(), Some(StreamEvent::Error(_))),
        "{:?}",
        kinds(&events)
    );
    let events = decode_whole(b"data: {\"id\":\"x\",\"choices\":[{\"index\":0,\"delta\":{\"content\":\"a\"}}]}\n\ndata: {not json}\n\n");
    let StreamEvent::Error(err) = events.last().unwrap() else {
        panic!()
    };
    assert_eq!(err.kind, ErrorKind::ProviderError);
    let events = decode_whole(b"data: {\"id\":\"x\",\"choices\":[{\"index\":0,\"delta\":{}},{\"index\":1,\"delta\":{}}]}\n\n");
    let StreamEvent::Error(err) = events.last().unwrap() else {
        panic!()
    };
    assert_eq!(err.kind, ErrorKind::ProviderError);
    assert_eq!(
        err.message,
        "The provider streamed several choices for one request; Kaeso carries one."
    );
    let mut decoder = OpenAiChat::stream_decoder(&ectx());
    decoder.feed(b"data: {bad\n\n");
    assert!(
        decoder.feed(b"data: [DONE]\n\n").is_empty(),
        "inert after an error"
    );
    assert!(decoder.finish().is_empty());
}

#[test]
fn a_stream_without_done_but_finished_still_stops() {
    let bytes = fixture("stream-doc");
    let text = String::from_utf8(bytes)
        .unwrap()
        .replace("data: [DONE]\n\n", "");
    let events = decode_whole(text.as_bytes());
    assert!(matches!(events.last(), Some(StreamEvent::ResponseStop(_))));
    let out = encode(&events, false);
    assert!(!String::from_utf8(out).unwrap().contains("[DONE]"));
}

#[test]
fn rewritten_tool_names_are_mapped_back() {
    let mut ctx = ectx();
    ctx.tool_names
        .insert("get_weather".into(), "weather.get".into());
    let mut decoder = OpenAiChat::stream_decoder(&ctx);
    let events = decoder.feed(&fixture("tools-single"));
    assert!(events.iter().any(|e| matches!(e, StreamEvent::BlockStart(BlockStart { block: BlockHeader::ToolCall(h), .. }) if h.name == "weather.get")));
}

fn first_events(bytes: &[u8], n: usize) -> Vec<u8> {
    String::from_utf8(bytes.to_vec())
        .unwrap()
        .split_inclusive("\n\n")
        .take(n)
        .collect::<String>()
        .into_bytes()
}

#[test]
fn a_stream_cut_while_a_call_is_held_releases_the_call_on_flush() {
    let wire = fixture("tool-header-after-arguments");
    let mut decoder = OpenAiChat::stream_decoder(&ectx());
    let fed = decoder.feed(&first_events(&wire, 4));
    assert_eq!(kinds(&fed), ["start"], "the call waits for its id and name");
    let held = decoder.flush();
    assert_eq!(
        kinds(&held),
        ["block_start 0", "delta 0", "delta 0", "delta 0"]
    );
    let StreamEvent::BlockStart(BlockStart {
        block: BlockHeader::ToolCall(call),
        ..
    }) = &held[0]
    else {
        panic!("{held:?}")
    };
    assert_eq!(call.id, "call_kaeso_chatcmpl6TnHeldToolCall0x1_0");
    let args: String = held
        .iter()
        .filter_map(|e| match e {
            StreamEvent::BlockDelta(BlockDelta {
                delta: Delta::ToolArguments(a),
                ..
            }) => Some(a.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(args, "{\"location\":");
    assert!(decoder.flush().is_empty());
    assert!(decoder.feed(&wire).is_empty(), "nothing after a flush");
    assert!(decoder.finish().is_empty());

    let mut decoder = OpenAiChat::stream_decoder(&ectx());
    decoder.feed(&wire);
    assert!(
        decoder
            .finish()
            .iter()
            .all(|e| !matches!(e, StreamEvent::Error(_)))
    );
    assert!(decoder.flush().is_empty(), "nothing is held after the end");
}

#[test]
fn an_empty_chunk_after_the_finish_opens_no_block() {
    let events = decode_whole(&fixture("providers/openrouter/recorded-free-stream"));
    let first_stop = events
        .iter()
        .position(|e| matches!(e, StreamEvent::ResponseDelta(d) if d.stop.is_some()))
        .unwrap();
    let after: Vec<String> = kinds(&events[first_stop..])
        .into_iter()
        .filter(|k| k != "extra")
        .collect();
    assert_eq!(
        after,
        ["response_delta", "response_delta", "stop"],
        "{events:?}"
    );
    let starts = events
        .iter()
        .filter(|e| matches!(e, StreamEvent::BlockStart(_)))
        .count();
    assert_eq!(starts, 1);
}

#[test]
fn a_long_call_that_never_gets_an_id_is_released_whole_with_a_kaeso_id() {
    let chunk = |delta: &str| {
        format!(
            "data: {{\"id\":\"c\",\"object\":\"chat.completion.chunk\",\"created\":1,\"model\":\"m\",\"choices\":[{{\"index\":0,\"delta\":{delta},\"finish_reason\":null}}]}}\n\n"
        )
    };
    let mut sse = chunk(
        r#"{"role":"assistant","tool_calls":[{"index":0,"type":"function","function":{"name":"get_weather","arguments":""}}]}"#,
    );
    for _ in 0..3_000 {
        sse.push_str(&chunk(
            r#"{"tool_calls":[{"index":0,"function":{"arguments":"x"}}]}"#,
        ));
    }
    let mut decoder = OpenAiChat::stream_decoder(&ectx());
    let mut events = Vec::new();
    for piece in sse.as_bytes().chunks(4096) {
        events.extend(decoder.feed(piece));
    }
    events.extend(decoder.finish());
    let calls: Vec<&ToolCallHeader> = events
        .iter()
        .filter_map(|e| match e {
            StreamEvent::BlockStart(BlockStart {
                block: BlockHeader::ToolCall(call),
                ..
            }) => Some(call),
            _ => None,
        })
        .collect();
    assert_eq!(
        calls,
        [&ToolCallHeader::new("call_kaeso_c_0", "get_weather")]
    );
    let args: String = events
        .iter()
        .filter_map(|e| match e {
            StreamEvent::BlockDelta(BlockDelta {
                delta: Delta::ToolArguments(a),
                ..
            }) => Some(a.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(args.len(), 3_000);
    assert!(
        matches!(events.last(), Some(StreamEvent::Error(_))),
        "the stream was cut"
    );
}

#[test]
fn a_rewritten_name_in_a_later_chunk_reaches_chat_apps_as_the_apps_name() {
    let mut ctx = ectx();
    ctx.tool_names
        .insert("get_weather".into(), "weather.get".into());
    let wire = fixture("late-envelope-and-tool-header");
    let mut decoder = OpenAiChat::stream_decoder(&ctx);
    let mut events = decoder.feed(&wire);
    events.extend(decoder.finish());
    let out = encode(&events, false);
    let want = String::from_utf8(wire)
        .unwrap()
        .replace("\"get_weather\"", "\"weather.get\"");
    assert_sse_eq("late-envelope-and-tool-header", want.as_bytes(), &out);

    let repeated = "data: {\"id\":\"c1\",\"object\":\"chat.completion.chunk\",\"created\":1,\"model\":\"m\",\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\",\"tool_calls\":[{\"index\":0,\"id\":\"call_1\",\"type\":\"function\",\"function\":{\"name\":\"get_weather\",\"arguments\":\"\"}}]},\"finish_reason\":null}]}\n\n\
data: {\"id\":\"c1\",\"object\":\"chat.completion.chunk\",\"created\":1,\"model\":\"m\",\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"name\":\"get_weather\",\"arguments\":\"{}\"}}]},\"finish_reason\":null}]}\n\n\
data: {\"id\":\"c1\",\"object\":\"chat.completion.chunk\",\"created\":1,\"model\":\"m\",\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"tool_calls\"}]}\n\n\
data: [DONE]\n\n";
    let mut decoder = OpenAiChat::stream_decoder(&ctx);
    let mut events = decoder.feed(repeated.as_bytes());
    events.extend(decoder.finish());
    let out = encode(&events, false);
    let want = repeated.replace("\"get_weather\"", "\"weather.get\"");
    assert_sse_eq("repeated name", want.as_bytes(), &out);
}

#[test]
fn usage_is_hidden_when_the_app_did_not_ask() {
    let bytes = fixture("tools-single");
    let events = decode_whole(&bytes);
    let out = encode(&events, false);
    let frames = frames(&out);
    assert!(
        frames.iter().all(|f| f.get("usage").is_none()),
        "{frames:?}"
    );
    assert_eq!(frames.last(), Some(&json!("[DONE]")));
    let with = frames.len();
    assert_eq!(
        with + 1,
        self::frames(&bytes).len(),
        "only the usage chunk is gone"
    );
}

// Perplexity's default `stream_mode: "full"` repeats the message so far, the citations and a
// running usage in every chunk and ends without `[DONE]`; the last usage is the request's.
#[test]
fn a_perplexity_stream_gives_the_answer_once_and_its_last_usage() {
    let events = decode_whole(&fixture("providers/perplexity/full-mode-doc"));
    let text: String = events
        .iter()
        .filter_map(|e| match e {
            StreamEvent::BlockDelta(BlockDelta {
                delta: Delta::Text(t),
                ..
            }) => Some(t.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        text,
        "The IPCC's AR6 Synthesis Report concludes that sea level rise is unavoidable for centuries to millennia [1]."
    );
    let usages: Vec<&Usage> = events
        .iter()
        .filter_map(|e| match e {
            StreamEvent::ResponseDelta(d) => d.usage.as_ref(),
            _ => None,
        })
        .collect();
    assert_eq!(usages.len(), 1, "{events:?}");
    assert_eq!((usages[0].input_tokens, usages[0].output_tokens), (31, 24));
    assert!(events.iter().any(
        |e| matches!(e, StreamEvent::ResponseDelta(d) if d.stop == Some(StopReason::EndTurn))
    ));
    assert!(matches!(events.last(), Some(StreamEvent::ResponseStop(_))));
}

#[test]
fn provider_origin_is_stamped_on_events() {
    let ctx = ectx().with_provider("openai");
    let mut decoder = OpenAiChat::stream_decoder(&ctx);
    let events = decoder.feed(&fixture("stream-include-usage"));
    let expected = Origin::new(DialectId::OpenAiChat).with_provider("openai");
    let StreamEvent::ResponseStart(start) = &events[0] else {
        panic!()
    };
    assert_eq!(start.extras.origin.as_ref(), Some(&expected));
}

fn anthropic() -> Origin {
    Origin::new(DialectId::AnthropicMessages)
}

fn raw(s: &str) -> RawJson {
    RawJson::from_string(s.to_owned()).unwrap()
}

fn anthropic_events() -> Vec<StreamEvent> {
    let mut start = ResponseStart::new("msg_01", "claude-x");
    start.usage = Some(Usage::new(25, 1));
    start.extras = kaeso_kpp::Extras::new(anthropic()).with_field("type", raw("\"message\""));
    let mut usage = Usage::new(0, 40);
    usage.reasoning_tokens = None;
    vec![
        StreamEvent::ResponseStart(start),
        StreamEvent::Extra(RawItem::new(
            anthropic(),
            raw(r#"{"event":"ping","data":{"type":"ping"}}"#),
        )),
        StreamEvent::BlockStart(BlockStart::new(
            0,
            BlockHeader::Reasoning(ReasoningHeader::new(anthropic())),
        )),
        StreamEvent::BlockDelta(BlockDelta::new(
            0,
            Delta::ReasoningText("Let me think".into()),
        )),
        StreamEvent::BlockDelta(BlockDelta::new(
            0,
            Delta::Opaque(Opaque::new(
                anthropic(),
                OpaqueKind::AnthropicThinkingSignature,
                "sig",
            )),
        )),
        StreamEvent::BlockStop(BlockStop::new(0)),
        StreamEvent::BlockStart(BlockStart::new(1, BlockHeader::Text)),
        StreamEvent::BlockDelta(BlockDelta::new(1, Delta::Text("Checking".into()))),
        StreamEvent::BlockDelta(BlockDelta::new(1, Delta::Text(" now.".into()))),
        StreamEvent::BlockDelta(BlockDelta::new(
            1,
            Delta::Citation(kaeso_kpp::Citation::new(
                anthropic(),
                raw(r#"{"type":"char_location"}"#),
            )),
        )),
        StreamEvent::BlockStop(BlockStop::new(1)),
        StreamEvent::BlockStart(BlockStart::new(
            2,
            BlockHeader::ToolCall(ToolCallHeader::new("toolu_01", "get_weather")),
        )),
        StreamEvent::BlockDelta(BlockDelta::new(
            2,
            Delta::ToolArguments("{\"city\":".into()),
        )),
        StreamEvent::BlockDelta(BlockDelta::new(
            2,
            Delta::ToolArguments("\"Paris\"}".into()),
        )),
        StreamEvent::BlockStop(BlockStop::new(2)),
        StreamEvent::BlockStart(BlockStart::new(
            3,
            BlockHeader::ToolCall(ToolCallHeader::new("toolu_02", "get_time")),
        )),
        StreamEvent::BlockDelta(BlockDelta::new(3, Delta::ToolArguments("{}".into()))),
        StreamEvent::BlockStop(BlockStop::new(3)),
        StreamEvent::ResponseDelta(ResponseDelta::new(Some(StopReason::ToolUse), Some(usage))),
        StreamEvent::ResponseStop(ResponseStop::new()),
    ]
}

fn chunk(delta: Value, finish: Value) -> Value {
    json!({
        "id": "msg_01", "object": "chat.completion.chunk", "created": 1_700_000_000, "model": "claude-x",
        "choices": [{"index": 0, "delta": delta, "logprobs": null, "finish_reason": finish}]
    })
}

#[test]
fn an_anthropic_stream_becomes_a_chat_stream() {
    let out = encode(&anthropic_events(), false);
    let tool = |index: u32, id: &str, name: &str| {
        json!({"tool_calls": [{"index": index, "id": id, "type": "function",
            "function": {"name": name, "arguments": ""}}]})
    };
    let args = |index: u32, a: &str| json!({"tool_calls": [{"index": index, "function": {"arguments": a}}]});
    assert_eq!(
        frames(&out),
        vec![
            chunk(
                json!({"role": "assistant", "content": "", "refusal": null}),
                Value::Null
            ),
            chunk(json!({"content": "Checking"}), Value::Null),
            chunk(json!({"content": " now."}), Value::Null),
            chunk(tool(0, "toolu_01", "get_weather"), Value::Null),
            chunk(args(0, "{\"city\":"), Value::Null),
            chunk(args(0, "\"Paris\"}"), Value::Null),
            chunk(tool(1, "toolu_02", "get_time"), Value::Null),
            chunk(args(1, "{}"), Value::Null),
            chunk(json!({}), json!("tool_calls")),
            json!("[DONE]"),
        ]
    );
    let events = decode_whole(&out);
    assert!(matches!(events.last(), Some(StreamEvent::ResponseStop(_))));
}

#[test]
fn an_anthropic_stream_reports_usage_when_asked() {
    let out = encode(&anthropic_events(), true);
    let frames = frames(&out);
    assert!(
        frames[..frames.len() - 2]
            .iter()
            .all(|f| f["usage"].is_null())
    );
    let usage_chunk = &frames[frames.len() - 2];
    assert_eq!(usage_chunk["choices"], json!([]));
    assert_eq!(
        usage_chunk["usage"],
        json!({"prompt_tokens": 25, "completion_tokens": 40, "total_tokens": 65,
            "prompt_tokens_details": {"cached_tokens": 0}})
    );
    let events = decode_whole(&out);
    let usage = events
        .iter()
        .find_map(|e| match e {
            StreamEvent::ResponseDelta(d) => d.usage.clone(),
            _ => None,
        })
        .unwrap();
    assert_eq!((usage.input_tokens, usage.output_tokens), (25, 40));
}

#[test]
fn a_foreign_refusal_and_error_stream_is_valid_chat() {
    let events = vec![
        StreamEvent::ResponseStart(ResponseStart::new("resp_1", "gpt-x")),
        StreamEvent::BlockStart(BlockStart::new(0, BlockHeader::Refusal)),
        StreamEvent::BlockDelta(BlockDelta::new(0, Delta::Refusal("No.".into()))),
        StreamEvent::Error(
            KppError::new(ErrorKind::Overloaded, "busy").with_origin(DialectId::AnthropicMessages),
        ),
        StreamEvent::ResponseStop(ResponseStop::new()),
    ];
    let out = encode(&events, false);
    assert_eq!(
        frames(&out),
        vec![
            json!({
                "id": "resp_1", "object": "chat.completion.chunk", "created": 1_700_000_000, "model": "gpt-x",
                "choices": [{"index": 0, "delta": {"role": "assistant", "content": "", "refusal": null},
                    "logprobs": null, "finish_reason": null}]
            }),
            json!({
                "id": "resp_1", "object": "chat.completion.chunk", "created": 1_700_000_000, "model": "gpt-x",
                "choices": [{"index": 0, "delta": {"refusal": "No."},
                    "logprobs": null, "finish_reason": null}]
            }),
            json!({"error": {"message": "busy", "type": "service_unavailable_error", "param": null, "code": "server_is_overloaded"}}),
        ]
    );
}

#[test]
fn a_foreign_stream_without_stop_is_closed_by_finish() {
    let events = vec![
        StreamEvent::ResponseStart(ResponseStart::new("x", "m")),
        StreamEvent::BlockDelta(BlockDelta::new(0, Delta::Text("hi".into()))),
    ];
    let out = encode(&events, false);
    assert_eq!(frames(&out).last(), Some(&json!("[DONE]")));
    let unknown = StreamEvent::BlockStart(BlockStart::new(
        1,
        BlockHeader::Unknown(RawItem::new(
            anthropic(),
            raw(r#"{"type":"server_tool_use"}"#),
        )),
    ));
    let ctx = EncodeCtx::new(RequestKind::Generate, StreamMode::Off);
    let mut encoder = OpenAiChat::stream_encoder(&ctx);
    assert!(encoder.encode(&unknown).unwrap().is_empty());
    let args = StreamEvent::BlockDelta(BlockDelta::new(1, Delta::ToolArguments("{}".into())));
    assert!(encoder.encode(&args).unwrap().is_empty());
}

#[test]
fn items_before_a_bad_line_are_kept_whatever_the_chunking() {
    let mut bytes = fixture("stream-include-usage");
    let cut = bytes.len() / 2;
    let at = cut + bytes[cut..].windows(2).position(|w| w == b"\n\n").unwrap() + 2;
    bytes.truncate(at);
    bytes.extend_from_slice(b"data: \xFF\n\n");
    let whole = decode_whole(&bytes);
    assert!(matches!(whole.last(), Some(StreamEvent::Error(_))));
    assert!(whole.len() > 3, "events before the bad line are kept");
    for sizes in [&[1][..], &[7], &[64]] {
        assert_eq!(decode_in(&bytes, sizes), whole, "pieces of {sizes:?}");
    }
}

#[test]
fn anthropic_fixture_streams_become_valid_chat_streams() {
    use crate::anthropic_messages::AnthropicMessages;
    for (name, bytes) in fixtures("anthropic_messages", "streams", "sse") {
        let mut decoder = AnthropicMessages::stream_decoder(&ectx());
        let mut events = decoder.feed(&bytes);
        events.extend(decoder.finish());
        let source_failed = events.iter().any(|e| matches!(e, StreamEvent::Error(_)));
        let out = encode(&events, true);
        let back = decode_whole(&out);
        let failed = back.iter().any(|e| matches!(e, StreamEvent::Error(_)));
        assert_eq!(
            failed,
            source_failed,
            "{name}: {}",
            String::from_utf8_lossy(&out)
        );
        if !source_failed {
            assert!(
                matches!(back.last(), Some(StreamEvent::ResponseStop(_))),
                "{name}"
            );
        }
    }
}

fn tool_headers(events: &[StreamEvent]) -> Vec<(String, String)> {
    events
        .iter()
        .filter_map(|e| match e {
            StreamEvent::BlockStart(BlockStart {
                block: BlockHeader::ToolCall(h),
                ..
            }) => Some((h.id.clone(), h.name.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn id_model_and_tool_headers_that_arrive_late_reach_kpp() {
    let bytes = fixture("late-envelope-and-tool-header");
    let events = decode_whole(&bytes);
    let StreamEvent::ResponseStart(start) = &events[0] else {
        panic!("{events:?}")
    };
    assert_eq!(start.id, "chatcmpl-6TnLateEnvelope0x1");
    assert_eq!(start.model, "gpt-4.1-2025-04-14");
    assert_eq!(
        tool_headers(&events),
        [(
            "call_Lt7aQe2mVb9xRc4nWk1pZs8y".to_owned(),
            "get_weather".to_owned()
        )]
    );
    let mut ctx = EncodeCtx::new(RequestKind::Generate, StreamMode::on(false));
    ctx.created_at = Some(1);
    let mut encoder = crate::anthropic_messages::AnthropicMessages::stream_encoder(&ctx);
    let mut out = Vec::new();
    for event in &events {
        out.extend(encoder.encode(event).unwrap());
    }
    out.extend(encoder.finish().unwrap());
    let text = String::from_utf8(out).unwrap();
    assert!(
        text.contains("\"id\":\"chatcmpl-6TnLateEnvelope0x1\""),
        "{text}"
    );
    assert!(
        text.contains(
            "\"id\":\"call_Lt7aQe2mVb9xRc4nWk1pZs8y\",\"input\":{},\"name\":\"get_weather\""
        ),
        "{text}"
    );
}

#[test]
fn empty_ids_and_missing_ids_are_written_back_as_they_came() {
    let chunk = |delta: Value, finish: Value| {
        let c = json!({"id":"c","object":"chat.completion.chunk","created":1,"model":"m",
            "choices":[{"index":0,"delta":delta,"finish_reason":finish}]});
        format!("data: {c}\n\n")
    };
    let sse = [
        chunk(
            json!({"role":"assistant","tool_calls":[{"index":0,"id":"","type":"function","function":{"name":"","arguments":""}}]}),
            Value::Null,
        ),
        chunk(
            json!({"tool_calls":[{"index":0,"id":"call_1","function":{"name":"f","arguments":"{}"}}]}),
            Value::Null,
        ),
        chunk(
            json!({"tool_calls":[{"index":1,"type":"function","function":{"name":"g","arguments":"{}"}}]}),
            Value::Null,
        ),
        chunk(json!({"content":"after"}), Value::Null),
        chunk(json!({}), json!("tool_calls")),
        "data: [DONE]\n\n".to_owned(),
    ]
    .concat();
    let events = decode_whole(sse.as_bytes());
    assert_eq!(
        tool_headers(&events),
        [
            ("call_1".to_owned(), "f".to_owned()),
            ("call_kaeso_c_1".to_owned(), "g".to_owned())
        ]
    );
    for sizes in [&[1][..], &[5], &[3, 17]] {
        assert_eq!(decode_in(sse.as_bytes(), sizes), events, "{sizes:?}");
    }
    assert_sse_eq("late", sse.as_bytes(), &encode(&events, false));
}

#[test]
fn a_held_tool_call_is_released_when_the_stream_breaks() {
    let sse = concat!(
        "data: {\"id\":\"c\",\"object\":\"chat.completion.chunk\",\"created\":1,\"model\":\"m\",\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"{\"}}]},\"finish_reason\":null}]}\n\n",
        "data: {not json\n\n",
    );
    let events = decode_whole(sse.as_bytes());
    assert_eq!(
        kinds(&events),
        ["start", "block_start 0", "delta 0", "error"],
        "{events:?}"
    );
    let cut = &sse.as_bytes()[..sse.find("data: {not").unwrap()];
    let events = decode_whole(cut);
    assert_eq!(
        kinds(&events),
        ["start", "block_start 0", "delta 0", "error"]
    );
}

fn running_usage_stream(final_usage: bool) -> String {
    let chunk = |delta: Value, finish: Value, completion: Option<u64>| {
        let mut c = json!({"id":"c","object":"chat.completion.chunk","created":1,"model":"m",
            "choices":[{"index":0,"delta":delta,"finish_reason":finish}]});
        if let Some(n) = completion {
            c["usage"] = json!({"prompt_tokens":5,"completion_tokens":n,"total_tokens":5 + n});
        }
        format!("data: {c}\n\n")
    };
    [
        chunk(
            json!({"role":"assistant","content":"Hel"}),
            Value::Null,
            Some(1),
        ),
        chunk(json!({"content":"lo"}), Value::Null, Some(2)),
        chunk(json!({}), json!("stop"), final_usage.then_some(3)),
        "data: [DONE]\n\n".to_owned(),
    ]
    .concat()
}

fn usage_deltas(events: &[StreamEvent]) -> Vec<(Option<StopReason>, u64)> {
    events
        .iter()
        .filter_map(|e| match e {
            StreamEvent::ResponseDelta(d) => {
                Some((d.stop.clone(), d.usage.as_ref()?.output_tokens))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn running_usage_is_reported_once_after_the_last_block_stops() {
    let sse = running_usage_stream(true);
    let events = decode_whole(sse.as_bytes());
    assert_eq!(
        kinds(&events),
        [
            "start",
            "block_start 0",
            "delta 0",
            "delta 0",
            "block_stop 0",
            "response_delta",
            "stop"
        ]
    );
    assert_eq!(usage_deltas(&events), [(Some(StopReason::EndTurn), 3)]);
    assert_sse_eq(
        "replay",
        &chat_usage_in_its_own_chunk(sse.as_bytes()),
        &encode(&events, true),
    );
}

#[test]
fn running_usage_without_a_final_report_goes_out_before_the_stream_stops() {
    let sse = running_usage_stream(false);
    let events = decode_whole(sse.as_bytes());
    assert_eq!(
        kinds(&events),
        [
            "start",
            "block_start 0",
            "delta 0",
            "delta 0",
            "block_stop 0",
            "response_delta",
            "response_delta",
            "stop"
        ]
    );
    let stops: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            StreamEvent::ResponseDelta(d) => Some(d.stop.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(stops, [Some(StopReason::EndTurn), None]);
    assert_eq!(usage_deltas(&events), [(None, 2)]);
    let out = encode(&events, true);
    assert_sse_eq("replay", &chat_usage_in_its_own_chunk(sse.as_bytes()), &out);
    assert_usage_once("running usage", &out, 7);
}

#[test]
fn running_usage_reaches_the_app_once_unless_it_asked_for_it_on_every_chunk() {
    let bytes = fixture("usage-every-chunk");
    let events = decode_whole(&bytes);
    let last_block_stop = events
        .iter()
        .rposition(|e| matches!(e, StreamEvent::BlockStop(_)))
        .unwrap();
    let with_usage: Vec<usize> = events
        .iter()
        .enumerate()
        .filter(|(_, e)| matches!(e, StreamEvent::ResponseDelta(d) if d.usage.is_some()))
        .map(|(i, _)| i)
        .collect();
    assert!(
        with_usage.iter().all(|i| *i > last_block_stop),
        "{events:?}"
    );
    let out = encode(&events, true);
    assert_sse_eq(
        "usage-every-chunk",
        &chat_usage_in_its_own_chunk(&bytes),
        &out,
    );
    assert_usage_once("usage-every-chunk", &out, 17);
    // vLLM's `continuous_usage_stats` asks for it on every chunk: the stream replays as sent.
    let body = br#"{"model":"m","messages":[{"role":"user","content":"Hi"}],"stream":true,
        "stream_options":{"include_usage":true,"continuous_usage_stats":true}}"#;
    let req = OpenAiChat::decode_request(RequestKind::Generate, body, &HeaderList::new()).unwrap();
    let ctx = EncodeCtx::for_request(req).with_created_at(1_700_000_000);
    let mut encoder = OpenAiChat::stream_encoder(&ctx);
    let mut asked = Vec::new();
    for event in &events {
        asked.extend(encoder.encode(event).unwrap());
    }
    asked.extend(encoder.finish().unwrap());
    assert_sse_eq("continuous_usage_stats", &bytes, &asked);
    let hidden = String::from_utf8(encode(&events, false)).unwrap();
    assert!(!hidden.contains("usage"), "{hidden}");
    assert!(hidden.contains("help?"), "{hidden}");
}

#[test]
fn running_usage_on_a_chunk_without_content_is_held_and_hidden_from_apps_that_did_not_ask() {
    let sse = [
        "data: {\"id\":\"c\",\"object\":\"chat.completion.chunk\",\"created\":1,\"model\":\"m\",\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\",\"content\":\"Hi\"},\"finish_reason\":null}]}\n\n",
        "data: {\"id\":\"c\",\"object\":\"chat.completion.chunk\",\"created\":1,\"model\":\"m\",\"choices\":[],\"usage\":{\"prompt_tokens\":4,\"completion_tokens\":1,\"total_tokens\":5}}\n\n",
        "data: {\"id\":\"c\",\"object\":\"chat.completion.chunk\",\"created\":1,\"model\":\"m\",\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n",
        "data: [DONE]\n\n",
    ]
    .concat();
    let events = decode_whole(sse.as_bytes());
    assert_eq!(usage_deltas(&events), [(None, 1)]);
    // An app that asked for usage gets it once, after the finish chunk.
    let out = encode(&events, true);
    assert_sse_eq("replay", &chat_usage_in_its_own_chunk(sse.as_bytes()), &out);
    assert_usage_once("early usage chunk", &out, 5);
    let hidden = encode(&events, false);
    let text = String::from_utf8(hidden.clone()).unwrap();
    assert!(!text.contains("usage"), "{text}");
    let chunks: Vec<Value> = frames(&hidden)
        .into_iter()
        .filter(Value::is_object)
        .collect();
    assert_eq!(chunks.len(), 2, "{text}");
    assert!(
        chunks
            .iter()
            .all(|c| c["choices"].as_array().is_some_and(|a| !a.is_empty())),
        "{text}"
    );
}

#[test]
fn an_error_inside_a_chunk_with_choices_ends_the_stream_with_an_error() {
    let bytes = fixture("error-in-chunk");
    let events = decode_whole(&bytes);
    assert_eq!(
        kinds(&events),
        ["start", "block_start 0", "delta 0", "delta 0", "error"]
    );
    let StreamEvent::Error(err) = events.last().unwrap() else {
        unreachable!()
    };
    assert_eq!(err.message, "Rate limit exceeded");
    assert!(!events.iter().any(|e| matches!(
        e,
        StreamEvent::ResponseDelta(_) | StreamEvent::ResponseStop(_)
    )));
    assert_sse_eq("error-in-chunk", &bytes, &encode(&events, false));
}

#[test]
fn finish_reason_error_without_details_is_a_provider_error() {
    let sse = concat!(
        "data: {\"id\":\"c\",\"object\":\"chat.completion.chunk\",\"created\":1,\"model\":\"m\",\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\",\"content\":\"Hi\"},\"finish_reason\":null}]}\n\n",
        "data: {\"id\":\"c\",\"object\":\"chat.completion.chunk\",\"created\":1,\"model\":\"m\",\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"error\"}]}\n\n",
    );
    let events = decode_whole(sse.as_bytes());
    assert_eq!(
        kinds(&events),
        ["start", "block_start 0", "delta 0", "error"]
    );
    let StreamEvent::Error(err) = events.last().unwrap() else {
        unreachable!()
    };
    assert_eq!(err.kind, ErrorKind::ProviderError);
    assert!(err.message.contains("finish_reason"), "{}", err.message);
    assert_sse_eq("finish-error", sse.as_bytes(), &encode(&events, false));
}

#[test]
fn a_second_tool_call_at_the_same_index_starts_a_block_of_its_own() {
    let chunk = |delta: Value, finish: Value| {
        let c = json!({"id":"c","object":"chat.completion.chunk","created":1,"model":"m",
            "choices":[{"index":0,"delta":delta,"finish_reason":finish}]});
        format!("data: {c}\n\n")
    };
    let call = |id: &str, name: &str, args: &str| json!({"tool_calls":[{"index":0,"id":id,"type":"function","function":{"name":name,"arguments":args}}]});
    let sse = [
        chunk(json!({"role":"assistant","content":null}), Value::Null),
        chunk(call("call_1", "get_weather", "{\"city\":"), Value::Null),
        chunk(
            json!({"tool_calls":[{"index":0,"function":{"arguments":"\"Oslo\"}"}}]}),
            Value::Null,
        ),
        chunk(
            call("call_2", "get_time", "{\"zone\":\"UTC\"}"),
            Value::Null,
        ),
        chunk(json!({}), json!("tool_calls")),
        "data: [DONE]\n\n".to_owned(),
    ]
    .concat();
    let events = decode_whole(sse.as_bytes());
    assert_eq!(
        tool_headers(&events),
        [
            ("call_1".to_owned(), "get_weather".to_owned()),
            ("call_2".to_owned(), "get_time".to_owned())
        ]
    );
    let first_stop = events
        .iter()
        .position(|e| matches!(e, StreamEvent::BlockStop(s) if s.index == 0))
        .unwrap();
    let second_start = events
        .iter()
        .position(|e| matches!(e, StreamEvent::BlockStart(s) if s.index == 1))
        .unwrap();
    assert!(first_stop < second_start, "{events:?}");
    assert_sse_eq("same-index", sse.as_bytes(), &encode(&events, false));
    let ctx = EncodeCtx::new(RequestKind::Generate, StreamMode::on(true));
    let mut enc = crate::anthropic_messages::AnthropicMessages::stream_encoder(&ctx);
    let mut out = Vec::new();
    for e in &events {
        out.extend(enc.encode(e).unwrap());
    }
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("\"id\":\"call_1\""), "{text}");
    assert!(text.contains("\"id\":\"call_2\""), "{text}");
    assert!(
        text.contains("\"partial_json\":\"{\\\"city\\\":\"}")
            && text.contains("\"partial_json\":\"\\\"Oslo\\\"}\"}"),
        "{text}"
    );
}

#[test]
fn a_stream_that_ends_without_a_finish_reason_is_not_a_finished_reply() {
    let chunk = |finish: Value| {
        let c = json!({"id":"c","object":"chat.completion.chunk","created":1,"model":"m",
            "choices":[{"index":0,"delta":{"content":"Hi"},"finish_reason":finish}]});
        format!("data: {c}\n\n")
    };
    let truncated = [chunk(Value::Null), "data: [DONE]\n\n".to_owned()].concat();
    let events = decode_whole(truncated.as_bytes());
    assert_eq!(
        kinds(&events),
        ["start", "block_start 0", "delta 0", "error"]
    );
    let empty = [
        chunk(json!("")),
        chunk(json!("")),
        "data: [DONE]\n\n".to_owned(),
    ]
    .concat();
    let events = decode_whole(empty.as_bytes());
    assert_eq!(
        kinds(&events),
        ["start", "block_start 0", "delta 0", "delta 0", "error"]
    );
    let finished = [
        chunk(json!("")),
        chunk(json!("stop")),
        "data: [DONE]\n\n".to_owned(),
    ]
    .concat();
    let events = decode_whole(finished.as_bytes());
    assert_eq!(
        kinds(&events),
        [
            "start",
            "block_start 0",
            "delta 0",
            "delta 0",
            "block_stop 0",
            "response_delta",
            "stop"
        ]
    );
    assert_sse_eq("empty finish", finished.as_bytes(), &encode(&events, false));
}

#[test]
fn text_parts_of_a_streamed_content_array_are_text_and_the_rest_stays_with_the_chunk() {
    let (_, bytes) = fixtures("openai_chat", "streams", "sse")
        .into_iter()
        .find(|(n, _)| n == "providers/mistral/recorded-reasoning-effort-high-stream")
        .unwrap();
    let events = decode_whole(&bytes);
    let text: String = events
        .iter()
        .filter_map(|e| match e {
            StreamEvent::BlockDelta(d) => match &d.delta {
                kaeso_kpp::Delta::Text(t) => Some(t.as_str()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(
        text,
        "No, 91 is not a prime number because it can be divided evenly by 7 and 13."
    );
    let mixed = br#"data: {"id":"x","object":"chat.completion.chunk","created":1,"model":"m","choices":[{"index":0,"delta":{"content":[{"type":"thinking","thinking":[]},{"type":"text","text":"No"},{"type":"text","text":", 91"}]},"finish_reason":null}]}

data: {"id":"x","object":"chat.completion.chunk","created":1,"model":"m","choices":[{"index":0,"delta":{},"finish_reason":"stop"}]}

data: [DONE]

"#;
    let out = encode(&decode_whole(mixed), false);
    assert_sse_eq("mixed content array", mixed, &out);
}

#[test]
fn a_chunk_split_across_data_lines_reaches_chat_apps_as_whole_lines() {
    let split = "data: {\"id\":\"c1\",\"object\":\"chat.completion.chunk\",\"created\":1,\"model\":\"m\",\"x_meta\":{\"a\":1,\n\
data: \"b\":[2,\n\
data: 3]},\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\",\"content\":\"Hi\"},\"finish_reason\":null}]}\n\n\
data: {\"id\":\"c1\",\"object\":\"chat.completion.chunk\",\"created\":1,\"model\":\"m\",\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n\
data: [DONE]\n\n";
    let events = decode_whole(split.as_bytes());
    assert!(
        !events.iter().any(|e| matches!(e, StreamEvent::Error(_))),
        "{events:?}"
    );
    let out = String::from_utf8(encode(&events, false)).unwrap();
    assert!(
        out.lines().all(|l| l.is_empty() || l.starts_with("data: ")),
        "{out}"
    );
    assert_eq!(frames(&out.into_bytes()), frames(split.as_bytes()));
}

#[test]
fn a_comment_between_the_finish_and_the_usage_chunk_ends_both_paths_alike() {
    let stream = concat!(
        "data: {\"id\":\"c\",\"object\":\"chat.completion.chunk\",\"created\":1,\"model\":\"m\",\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\",\"content\":\"Hi\"},\"finish_reason\":null}]}\n\n",
        "data: {\"id\":\"c\",\"object\":\"chat.completion.chunk\",\"created\":1,\"model\":\"m\",\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":5,\"completion_tokens\":2,\"total_tokens\":7}}\n\n",
        ": keepalive\n\n",
        "data: {\"id\":\"c\",\"object\":\"chat.completion.chunk\",\"created\":1,\"model\":\"m\",\"choices\":[],\"usage\":{\"prompt_tokens\":5,\"completion_tokens\":2,\"total_tokens\":7}}\n\n",
        "data: [DONE]\n\n",
    );
    let out = encode(&decode_whole(stream.as_bytes()), true);
    let expected = chat_usage_in_its_own_chunk(stream.as_bytes());
    assert_sse_eq("comment", &expected, &out);
    let usage: Vec<Value> = frames(&out)
        .into_iter()
        .filter(|f| f.get("usage").is_some_and(|u| !u.is_null()))
        .collect();
    assert_eq!(usage.len(), 1, "{}", String::from_utf8_lossy(&out));
    assert_eq!(usage[0]["choices"], json!([]));
}

#[test]
fn an_error_after_a_held_finish_chunk_keeps_the_newest_usage_before_it() {
    let head = "data: {\"id\":\"c\",\"object\":\"chat.completion.chunk\",\"created\":1,\"model\":\"m\",\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\",\"content\":\"Hi\"},\"finish_reason\":null}]}\n\n";
    let finish = |total: u64| {
        format!(
            "data: {{\"id\":\"c\",\"object\":\"chat.completion.chunk\",\"created\":1,\"model\":\"m\",\"choices\":[{{\"index\":0,\"delta\":{{}},\"finish_reason\":\"stop\"}}],\"usage\":{{\"prompt_tokens\":5,\"completion_tokens\":2,\"total_tokens\":{total}}}}}\n\n"
        )
    };
    let failed = |stream: &str| {
        let mut events = decode_whole(stream.as_bytes());
        events.retain(|e| !matches!(e, StreamEvent::ResponseStop(_)));
        events.push(StreamEvent::Error(KppError::provider(
            "The connection broke.",
        )));
        String::from_utf8(encode(&events, true)).unwrap()
    };
    let usage_then_error = |out: &str| -> Vec<Value> {
        frames(out.as_bytes())
            .into_iter()
            .filter(|f| f.get("usage").is_some_and(|u| !u.is_null()) || f.get("error").is_some())
            .collect()
    };

    let out = failed(&format!("{head}{}: keepalive\n\n", finish(7)));
    let tail = usage_then_error(&out);
    assert_eq!(tail.len(), 2, "{out}");
    assert_eq!(tail[0]["choices"], json!([]), "{out}");
    assert_eq!(tail[0]["usage"]["total_tokens"], 7, "{out}");
    assert!(tail[1].get("error").is_some(), "{out}");

    let out = failed(&format!("{head}{}{}", finish(0), finish(7)));
    let totals: Vec<Value> = usage_then_error(&out)
        .into_iter()
        .filter_map(|f| f.get("usage").map(|u| u["total_tokens"].clone()))
        .collect();
    assert_eq!(totals, [json!(7)], "{out}");
}

#[test]
fn a_recorded_stream_cut_by_an_error_after_its_usage_keeps_the_newest_counts() {
    let (_, bytes) = fixtures(D, "streams", "sse")
        .into_iter()
        .find(|(n, _)| n == "providers/cloudflare-ai-gateway/recorded-stream-include-usage")
        .unwrap();
    let mut events = decode_whole(&bytes);
    events.retain(|e| !matches!(e, StreamEvent::ResponseStop(_)));
    events.push(StreamEvent::Error(KppError::provider(
        "The connection broke.",
    )));
    let out = encode(&events, true);
    let finishing: Vec<Value> = frames(&out)
        .into_iter()
        .filter(|c| c["choices"][0]["finish_reason"].is_string() || c["choices"] == json!([]))
        .collect();
    let last = finishing.last().unwrap();
    assert_eq!(last["usage"]["total_tokens"], 24, "{last}");
    let with_usage = finishing.iter().filter(|c| !c["usage"].is_null()).count();
    assert_eq!(with_usage, 1, "{}", String::from_utf8_lossy(&out));
    assert!(frames(&out).last().unwrap().get("error").is_some());
    let mut before_error = frames(&out);
    before_error.pop();
    let anywhere: Vec<&Value> = before_error
        .iter()
        .filter(|c| !c["usage"].is_null())
        .collect();
    assert_eq!(anywhere.len(), 1, "{}", String::from_utf8_lossy(&out));
    assert_eq!(Some(anywhere[0]), before_error.last());
    assert_eq!(anywhere[0]["choices"], json!([]));
}

fn decode_with(ctx: &EgressCtx, bytes: &[u8]) -> Vec<StreamEvent> {
    let mut decoder = OpenAiChat::stream_decoder(ctx);
    let mut events = decoder.feed(bytes);
    events.extend(decoder.finish());
    events
}

fn counts(usage: &Value) -> (Value, Value, Value) {
    (
        usage["prompt_tokens"].clone(),
        usage["completion_tokens"].clone(),
        usage["total_tokens"].clone(),
    )
}

#[test]
fn cloudflare_counts_add_up_wherever_its_stream_is_cut() {
    use crate::test_support::{CLOUDFLARE_SO_FAR, cloudflare_egress, cloudflare_frames};
    let frames = cloudflare_frames();
    for (cut, &(prompt, completion)) in CLOUDFLARE_SO_FAR.iter().enumerate() {
        let events = decode_with(&cloudflare_egress(), frames[..=cut].concat().as_bytes());
        let failed = events.iter().any(|e| matches!(e, StreamEvent::Error(_)));
        // Chunk 7 finishes: a stream cut after it ends without `[DONE]`, still complete.
        assert_eq!(failed, cut < 6, "{cut}: {events:?}");
        let reported = events
            .iter()
            .rev()
            .find_map(|e| match e {
                StreamEvent::ResponseDelta(d) => d.usage.as_ref(),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{cut}: every stream reports its usage so far: {events:?}"));
        assert_eq!(
            (reported.total_input_tokens(), reported.output_tokens),
            (prompt, completion),
            "{cut}"
        );
        if failed {
            assert!(
                matches!(
                    &events[events.len() - 2..],
                    [StreamEvent::ResponseDelta(d), StreamEvent::Error(_)]
                        if d.stop.is_none() && d.usage.is_some()
                ),
                "{cut}: the count so far comes right before the error: {events:?}"
            );
        }

        let out = encode(&events, true);
        let text = String::from_utf8_lossy(&out);
        let chunks: Vec<Value> = frames_of(&out);
        let with: Vec<&Value> = chunks.iter().filter(|c| !c["usage"].is_null()).collect();
        assert_eq!(with.len(), 1, "{cut}: {text}");
        assert_eq!(with[0]["choices"], json!([]), "{cut}: {text}");
        assert_eq!(
            counts(&with[0]["usage"]),
            (json!(prompt), json!(completion), json!(prompt + completion)),
            "{cut}: {text}"
        );
        let after = chunks.iter().skip_while(|c| c["usage"].is_null()).count();
        assert_eq!(
            after,
            if failed { 2 } else { 1 },
            "only an error follows: {text}"
        );
    }

    let whole = frames.concat();
    let events = decode_with(&cloudflare_egress(), whole.as_bytes());
    let totals: Vec<(u64, u64)> = events
        .iter()
        .filter_map(|e| match e {
            StreamEvent::ResponseDelta(d) => d.usage.as_ref(),
            _ => None,
        })
        .map(|u| (u.total_input_tokens(), u.output_tokens))
        .collect();
    assert_eq!(
        totals,
        [(13, 11); 3],
        "each finish chunk reports the count so far"
    );
    assert_sse_eq(
        "whole",
        &chat_usage_in_its_own_chunk(whole.as_bytes()),
        &encode(&events, true),
    );
    let hidden = String::from_utf8(encode(&events, false)).unwrap();
    assert!(!hidden.contains("usage"), "{hidden}");
}

// However a reply breaks before its finish, the decoder reports the provider's newest running
// count: the connection breaks (`flush`), the provider sends an error, or `[DONE]` comes early.
#[test]
fn a_stream_that_breaks_reports_the_count_so_far() {
    use crate::test_support::{CLOUDFLARE_SO_FAR, cloudflare_egress, cloudflare_frames};
    let frames = cloudflare_frames();
    let counted = |events: &[StreamEvent]| match events {
        [.., StreamEvent::ResponseDelta(d)]
        | [.., StreamEvent::ResponseDelta(d), StreamEvent::Error(_)]
            if d.stop.is_none() =>
        {
            d.usage
                .as_ref()
                .map(|u| (u.total_input_tokens(), u.output_tokens))
        }
        _ => None,
    };
    let error = "data: {\"error\":{\"message\":\"overloaded\",\"type\":\"server_error\"}}\n\n";
    for (cut, &so_far) in CLOUDFLARE_SO_FAR.iter().enumerate().take(6) {
        let sent = frames[..=cut].concat();
        let mut decoder = OpenAiChat::stream_decoder(&cloudflare_egress());
        let mut events = decoder.feed(sent.as_bytes());
        let flushed = decoder.flush();
        assert!(
            !flushed.iter().any(|e| matches!(e, StreamEvent::Error(_))),
            "{cut}: {flushed:?}"
        );
        events.extend(flushed);
        assert_eq!(counted(&events), Some(so_far), "{cut}: broken: {events:?}");
        assert!(decoder.flush().is_empty() && decoder.finish().is_empty());

        for end in [error, "data: [DONE]\n\n"] {
            let events = decode_with(&cloudflare_egress(), format!("{sent}{end}").as_bytes());
            assert!(matches!(events.last(), Some(StreamEvent::Error(_))));
            assert_eq!(counted(&events), Some(so_far), "{cut}: {end}{events:?}");
        }
    }

    let plain = "data: {\"id\":\"c\",\"object\":\"chat.completion.chunk\",\"created\":1,\"model\":\"m\",\
        \"choices\":[{\"index\":0,\"delta\":{\"content\":\"Hi\"},\"finish_reason\":null}]}\n\n";
    let mut decoder = OpenAiChat::stream_decoder(&ectx());
    let mut events = decoder.feed(plain.as_bytes());
    events.extend(decoder.flush());
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, StreamEvent::ResponseDelta(_))),
        "a stream without running usage reports none: {events:?}"
    );
}

#[test]
fn a_cloudflare_chunk_kept_whole_carries_the_count_so_far() {
    use crate::test_support::{cloudflare_egress, cloudflare_frames};
    let frames = cloudflare_frames();
    let own = |usage: Value| {
        format!(
            "data: {}\n\n",
            json!({"id":"c","object":"chat.completion.chunk","created":1,"model":"m",
                "choices":[],"usage":usage})
        )
    };
    let sent = [
        frames[0].clone(),
        frames[1].clone(),
        own(json!({"prompt_tokens":0,"completion_tokens":4,"total_tokens":4})),
    ]
    .concat();
    let events = decode_with(&cloudflare_egress(), sent.as_bytes());
    assert!(events.iter().any(|e| matches!(e, StreamEvent::Extra(_))));
    let out = encode(&events, true);
    let usage: Vec<Value> = frames_of(&out)
        .into_iter()
        .filter(|c| !c["usage"].is_null())
        .map(|c| c["usage"].clone())
        .collect();
    assert_eq!(usage.len(), 1, "{}", String::from_utf8_lossy(&out));
    assert_eq!(counts(&usage[0]), (json!(13), json!(5), json!(18)));
}

#[test]
fn running_cloudflare_usage_an_app_asked_for_counts_everything_so_far() {
    use crate::test_support::{CLOUDFLARE_SO_FAR, cloudflare_egress, cloudflare_frames};
    let events = decode_with(
        &cloudflare_egress(),
        cloudflare_frames().concat().as_bytes(),
    );
    let body = br#"{"model":"m","messages":[{"role":"user","content":"Hi"}],"stream":true,
        "stream_options":{"include_usage":true,"continuous_usage_stats":true}}"#;
    let req = OpenAiChat::decode_request(RequestKind::Generate, body, &HeaderList::new()).unwrap();
    let mut encoder = OpenAiChat::stream_encoder(&EncodeCtx::for_request(req));
    let mut out = Vec::new();
    for event in &events {
        out.extend(encoder.encode(event).unwrap());
    }
    out.extend(encoder.finish().unwrap());
    let counted: Vec<(Value, Value)> = frames_of(&out)
        .iter()
        .take(CLOUDFLARE_SO_FAR.len())
        .map(|c| {
            (
                c["usage"]["prompt_tokens"].clone(),
                c["usage"]["completion_tokens"].clone(),
            )
        })
        .collect();
    let expected: Vec<(Value, Value)> = CLOUDFLARE_SO_FAR
        .iter()
        .map(|&(p, c)| (json!(p), json!(c)))
        .collect();
    assert_eq!(counted, expected, "{}", String::from_utf8_lossy(&out));
}

fn frames_of(bytes: &[u8]) -> Vec<Value> {
    frames(bytes).into_iter().filter(Value::is_object).collect()
}

// Every other recorded stream decodes to the same events under Cloudflare's profile; Cloudflare's
// own end with the same total and reach apps alike.
#[test]
fn every_stream_fixture_reads_the_same_when_its_usage_may_count_each_chunk_alone() {
    use crate::test_support::cloudflare_egress;
    let mut checked = 0;
    for (name, bytes) in fixtures(D, "streams", "sse") {
        if !include_usage(&bytes) {
            continue;
        }
        let as_sent = decode_whole(&bytes);
        let added = decode_with(&cloudflare_egress(), &bytes);
        if !name.starts_with("providers/cloudflare-ai-gateway/") {
            assert_eq!(added, as_sent, "{name}");
        }
        let last = |events: &[StreamEvent]| {
            events.iter().rev().find_map(|e| match e {
                StreamEvent::ResponseDelta(d) => d
                    .usage
                    .as_ref()
                    .map(|u| (u.total_input_tokens(), u.output_tokens)),
                _ => None,
            })
        };
        assert_eq!(last(&added), last(&as_sent), "{name}");
        assert_sse_eq(&name, &encode(&as_sent, true), &encode(&added, true));
        checked += 1;
    }
    assert!(checked >= 10, "{checked}");
}

#[test]
fn a_model_named_only_on_a_chunk_without_usage_still_adds_its_counts_up() {
    use crate::test_support::{cloudflare_egress, workers_ai_named_once};
    let events = decode_with(&cloudflare_egress(), workers_ai_named_once().as_bytes());
    assert!(events.iter().any(|e| matches!(e, StreamEvent::Error(_))));
    let out = encode(&events, true);
    let usage: Vec<Value> = frames_of(&out)
        .into_iter()
        .filter(|c| !c["usage"].is_null())
        .map(|c| c["usage"].clone())
        .collect();
    assert_eq!(usage.len(), 1, "{}", String::from_utf8_lossy(&out));
    assert_eq!(counts(&usage[0]), (json!(13), json!(3), json!(16)));
}

#[test]
fn a_call_without_an_id_is_held_only_until_the_hold_is_full() {
    let chunk = |delta: &str| {
        format!(
            "data: {{\"id\":\"c\",\"object\":\"chat.completion.chunk\",\"created\":1,\"model\":\"m\",\"choices\":[{{\"index\":0,\"delta\":{delta},\"finish_reason\":null}}]}}\n\n"
        )
    };
    let mut decoder = OpenAiChat::stream_decoder(&ectx());
    let opened = decoder.feed(
        chunk(r#"{"role":"assistant","tool_calls":[{"index":0,"type":"function","function":{"name":"get_weather","arguments":""}}]}"#)
            .as_bytes(),
    );
    assert!(opened.is_empty(), "a call without an id waits for it");
    let delta = chunk(r#"{"tool_calls":[{"index":0,"function":{"arguments":"x"}}]}"#);
    let mut released = Vec::new();
    let mut fed = 1;
    while released.is_empty() {
        released = decoder.feed(delta.as_bytes());
        fed += 1;
        assert!(fed <= 1_024, "the hold is released by its 1,024th chunk");
    }
    let header = released.iter().find_map(|e| match e {
        StreamEvent::BlockStart(BlockStart {
            block: BlockHeader::ToolCall(call),
            ..
        }) => Some(call),
        _ => None,
    });
    assert_eq!(
        header,
        Some(&ToolCallHeader::new("call_kaeso_c_0", "get_weather"))
    );
    let after = decoder.feed(delta.as_bytes());
    assert!(
        matches!(
            after.as_slice(),
            [StreamEvent::BlockDelta(BlockDelta {
                delta: Delta::ToolArguments(_),
                ..
            })]
        ),
        "later pieces pass straight through: {after:?}"
    );
}

#[test]
fn a_chunk_with_many_entries_fills_the_hold_by_its_events() {
    let chunk = |delta: &str| {
        format!(
            "data: {{\"id\":\"c\",\"object\":\"chat.completion.chunk\",\"created\":1,\"model\":\"m\",\"choices\":[{{\"index\":0,\"delta\":{delta},\"finish_reason\":null}}]}}\n\n"
        )
    };
    let mut decoder = OpenAiChat::stream_decoder(&ectx());
    let opened = decoder.feed(
        chunk(r#"{"role":"assistant","tool_calls":[{"index":0,"type":"function","function":{"name":"get_weather","arguments":""}}]}"#)
            .as_bytes(),
    );
    assert!(opened.is_empty(), "a call without an id waits for it");
    let entries = std::iter::repeat_n(r#"{"index":0,"function":{"arguments":"x"}}"#, 128)
        .collect::<Vec<_>>()
        .join(",");
    let delta = chunk(&format!("{{\"tool_calls\":[{entries}]}}"));
    let mut released = Vec::new();
    let mut fed = 1;
    while released.is_empty() {
        released = decoder.feed(delta.as_bytes());
        fed += 1;
        assert!(fed <= 9, "eight chunks of 128 entries fill the hold");
    }
    assert_eq!(fed, 9, "seven chunks of 128 entries don't fill it");
    let header = released.iter().find_map(|e| match e {
        StreamEvent::BlockStart(BlockStart {
            block: BlockHeader::ToolCall(call),
            ..
        }) => Some(call),
        _ => None,
    });
    assert_eq!(
        header,
        Some(&ToolCallHeader::new("call_kaeso_c_0", "get_weather"))
    );
    let arguments = released
        .iter()
        .filter(|e| {
            matches!(
                e,
                StreamEvent::BlockDelta(BlockDelta {
                    delta: Delta::ToolArguments(_),
                    ..
                })
            )
        })
        .count();
    assert_eq!(
        arguments,
        1 + 8 * 128,
        "every held piece is released, the first chunk's empty one too"
    );
}

mod plain_deltas {
    use super::*;
    use crate::codec::StreamDecoder;
    use crate::openai_chat::ChatProfile;
    use crate::openai_chat::stream::ChatStreamDecoder;

    fn contexts() -> Vec<(&'static str, EgressCtx)> {
        let with = |profile: ChatProfile| {
            let mut ctx = ectx();
            ctx.chat_profile = profile;
            ctx
        };
        vec![
            ("default", ectx()),
            (
                "reasoning_content",
                with(ChatProfile::compatible("A").reasoning_fields(&["reasoning_content"])),
            ),
            (
                "reasoning",
                with(ChatProfile::compatible("B").reasoning_fields(&["reasoning"])),
            ),
            (
                "both",
                with(
                    ChatProfile::compatible("C")
                        .reasoning_fields(&["reasoning_content", "reasoning"]),
                ),
            ),
            (
                "thinking parts",
                with(
                    ChatProfile::compatible("D")
                        .thinking_parts()
                        .reasoning_fields(&["reasoning_content"]),
                ),
            ),
            (
                "encrypted",
                with(
                    ChatProfile::compatible("E")
                        .reasoning_fields(&["reasoning_content"])
                        .encrypted_reasoning_field("encrypted_content"),
                ),
            ),
        ]
    }

    fn context(name: &str) -> EgressCtx {
        contexts()
            .into_iter()
            .find(|(n, _)| *n == name)
            .map(|(_, ctx)| ctx)
            .unwrap()
    }

    // The events of both readings, and how many chunks the one-pass reading took.
    fn both_ways(
        bytes: &[u8],
        size: usize,
        ctx: &EgressCtx,
    ) -> (Vec<StreamEvent>, Vec<StreamEvent>, usize) {
        let mut fast = ChatStreamDecoder::new(ctx);
        let mut full = ChatStreamDecoder::without_fast_deltas(ctx);
        let (mut a, mut b) = (Vec::new(), Vec::new());
        for chunk in bytes.chunks(size.max(1)) {
            a.extend(fast.feed(chunk));
            b.extend(full.feed(chunk));
        }
        a.extend(fast.finish());
        b.extend(full.finish());
        assert_eq!(
            serde_json::to_string(&a).unwrap(),
            serde_json::to_string(&b).unwrap(),
            "the extras keep their order"
        );
        (a, b, fast.plain_deltas)
    }

    #[test]
    fn every_stream_fixture_reads_the_same_with_and_without_the_one_pass_reading() {
        let mut taken = 0;
        for (name, bytes) in fixtures(D, "streams", "sse") {
            for (profile, ctx) in contexts() {
                for size in [bytes.len(), 7] {
                    let (fast, full, plain) = both_ways(&bytes, size, &ctx);
                    assert_eq!(fast, full, "{name}, {profile}, chunks of {size}");
                    taken += plain;
                }
            }
        }
        assert!(taken > 500, "the one-pass reading took {taken} chunks");
    }

    fn data(frames: &[String]) -> String {
        frames.iter().map(|f| format!("data: {f}\n\n")).collect()
    }

    const ENV: &str = r#""id":"c1","object":"chat.completion.chunk","created":1,"model":"m""#;

    fn chunk(delta: &str) -> String {
        format!(r#"{{{ENV},"choices":[{{"index":0,"delta":{delta},"finish_reason":null}}]}}"#)
    }

    fn check(prefix: &[String], frames: &[String], plain: usize, ctx: &EgressCtx) {
        let end = [
            format!(r#"{{{ENV},"choices":[{{"index":0,"delta":{{}},"finish_reason":"stop"}}]}}"#),
            "[DONE]".to_owned(),
        ];
        let mut prefix_and_end = prefix.to_vec();
        prefix_and_end.extend(end.clone());
        let (_, _, before) = both_ways(data(&prefix_and_end).as_bytes(), usize::MAX, ctx);
        for (i, frame) in frames.iter().enumerate() {
            for framing in ["", "id: 7\n", "event: chunk\n"] {
                let mut body = data(prefix);
                body.push_str(&format!("{framing}data: {frame}\n\n"));
                body.push_str(&data(&end));
                let (fast, full, taken) = both_ways(body.as_bytes(), usize::MAX, ctx);
                assert_eq!(fast, full, "{framing}{frame}");
                if i < plain && framing.is_empty() {
                    assert_eq!(taken - before, 1, "{frame} is read in one pass");
                }
            }
        }
    }

    #[test]
    fn text_chunks_the_one_pass_reading_takes_or_leaves_read_as_before() {
        let prefix = [
            chunk(r#"{"role":"assistant","content":""}"#),
            chunk(r#"{"content":"Hi"}"#),
        ];
        let frames = [
            r#"{ "id" : "c1" , "object":"chat.completion.chunk","created":1,"model":"m", "choices" : [ { "index" : 0 , "delta" : { "cont\u0065nt" : "x" , "role" : null } , "finish_reason" : null } ] }"#.to_owned(),
            format!(r#"{{{ENV},"error":null,"obfuscation":null,"choices":[{{"index":0,"delta":{{"content":"x"}},"finish_reason":null}}]}}"#),
            chunk(r#"{"content":"x","logProbs":null,"X-y":null,"":null}"#),
            chunk(r#"{"content":" there"}"#),
            format!(
                r#"{{"choices":[{{"delta":{{"content":"x","refusal":null}},"logprobs":null,"finish_reason":null,"index":0}}],{ENV},"system_fingerprint":"fp","service_tier":null,"usage":null,"obfuscation":"ab","citations":null}}"#
            ),
            r#"{"id":"c2","object":"chat.completion.chunk","model":"other","choices":[{"index":0,"delta":{"content":"\"escé\n"},"finish_reason":null}]}"#.to_owned(),
            chunk(r#"{"content":""}"#),
            chunk(r#"{"role":"assistant","content":"r","tool_calls":null}"#),
            chunk(r#"{"content":"x","role":null}"#),
            format!(r#"{{{ENV},"choices":[{{"index":0,"delta":{{"content":"x"}}}}]}}"#),
            format!(r#"{{{ENV},"choices":[{{"index":0,"delta":{{"content":"x"}},"finish_reason":null}}],"x":1}}"#),
            format!(r#"{{{ENV},"choices":[{{"index":0,"delta":{{"content":"x"}},"native_finish_reason":"y"}}]}}"#),
            chunk(r#"{"content":"x","x":1}"#),
            format!(r#"{{{ENV},"usage":null,"usage":null,"choices":[{{"index":0,"delta":{{"content":"x"}},"finish_reason":null}}]}}"#),
            format!(r#"{{{ENV},"choices":[{{"index":0,"index":0,"delta":{{"content":"x"}},"finish_reason":null}}]}}"#),
            chunk(r#"{"content":null,"content":"x"}"#),
            format!("{} x", chunk(r#"{"content":"x"}"#)),
            chunk(r#"{"content":5}"#),
            chunk(r#"{"role":1,"content":"x"}"#),
            chunk(r#"{"content":"x","a.b":null}"#),
            chunk(r#"{"content":"x","header:x":null}"#),
            format!(r#"{{{ENV},"a.b":null,"choices":[{{"index":0,"delta":{{"content":"x"}},"finish_reason":null}}]}}"#),
            format!(r#"{{{ENV},"error":{{"message":"x"}},"choices":[{{"index":0,"delta":{{"content":"x"}},"finish_reason":null}}]}}"#),
            format!(r#"{{{ENV},"choices":[{{"index":-0,"delta":{{"content":"x"}},"finish_reason":null}}]}}"#),
            format!(r#"{{{ENV},"choices":[{{"index":0e0,"delta":{{"content":"x"}},"finish_reason":null}}]}}"#),
            chunk(r#"{"reasoning_content":"y"}"#),
            chunk(r#"{"content":"x","content":"y"}"#),
            format!(r#"{{{ENV},"choices":[{{"index":1,"delta":{{"content":"x"}},"finish_reason":null}}]}}"#),
            format!(r#"{{{ENV},"choices":[{{"index":0.0,"delta":{{"content":"x"}},"finish_reason":null}}]}}"#),
            format!(r#"{{{ENV},"choices":[{{"index":0,"delta":{{"content":"x"}},"finish_reason":"length"}}]}}"#),
            chunk(r#"{"content":"x","reasoning_content":"y"}"#),
            format!(r#"{{{ENV},"choices":[]}}"#),
            format!(r#"{{{ENV},"choices":[{{"index":0,"delta":{{"content":"x"}}}},{{"index":1,"delta":{{"content":"y"}}}}]}}"#),
            format!(r#"{{{ENV},"choices":[{{"index":0,"delta":{{"content":"x"}},"finish_reason":null}}],"usage":{{"prompt_tokens":1,"completion_tokens":1,"total_tokens":2}}}}"#),
            format!(r#"{{{ENV},"choices":[{{"index":0,"delta":null,"finish_reason":null}}]}}"#),
            format!(r#"{{{ENV},"choices":[{{"index":0,"finish_reason":null}}]}}"#),
            chunk(r#"{"content":[{"type":"text","text":"x"}]}"#),
            chunk(r#"{"refusal":"no"}"#),
            chunk(r#"{"audio":{"data":"AA"}}"#),
            r#"{"error":{"message":"boom"}}"#.to_owned(),
            r#"not json"#.to_owned(),
        ];
        for (_, ctx) in contexts() {
            check(&prefix, &frames, 10, &ctx);
        }
    }

    #[test]
    fn reasoning_chunks_the_one_pass_reading_takes_or_leaves_read_as_before() {
        let ctx = &context("both");
        let prefix = [chunk(r#"{"role":"assistant","reasoning_content":"Let"}"#)];
        let frames = [
            chunk(r#"{"reasoning_content":" me think"}"#),
            chunk(r#"{"reasoning_content":"a\nb \u00e9"}"#),
            chunk(r#"{"reasoning":" me think","content":null}"#),
            chunk(r#"{"reasoning_content":" a","reasoning":null}"#),
            chunk(r#"{"reasoning_content":""}"#),
            chunk(r#"{"reasoning_content":"a","reasoning":"b"}"#),
            chunk(r#"{"reasoning_content":"a","content":"b"}"#),
            chunk(r#"{"reasoning_content":"a","encrypted_content":"e"}"#),
            chunk(r#"{"reasoning_content":"a","encrypted_content":null}"#),
            chunk(r#"{"reasoning_content":5}"#),
            chunk(r#"{"reasoning_content":"a\nb","reasoning_content":null}"#),
            chunk(r#"{"content":"done thinking"}"#),
        ];
        check(&prefix, &frames, 4, ctx);
        for (_, other) in contexts() {
            check(&prefix, &frames, 0, &other);
        }
        let encrypted = [
            chunk(r#"{"reasoning_content":"a","encrypted_content":null}"#),
            chunk(r#"{"reasoning_content":"a","encrypted_content":"e"}"#),
        ];
        check(&prefix, &encrypted, 1, &context("encrypted"));
    }

    #[test]
    fn tool_call_chunks_the_one_pass_reading_takes_or_leaves_read_as_before() {
        let prefix = [
            chunk(r#"{"role":"assistant","content":null}"#),
            chunk(
                r#"{"tool_calls":[{"index":0,"id":"call_1","type":"function","function":{"name":"get","arguments":""}}]}"#,
            ),
        ];
        let frames = [
            chunk(r#"{"tool_calls":[{"index":0,"type":"custom","function":{"arguments":"x"}}]}"#),
            chunk(r#"{"tool_calls":[{"index":0,"function":{"arguments":"{\"q\":"}}]}"#),
            chunk(
                r#"{"tool_calls":[{"index":0,"type":"function","id":null,"function":{"name":null,"arguments":"1"}}],"content":null}"#,
            ),
            chunk(r#"{"tool_calls":[{"index":0,"type":null,"function":{"arguments":"}"}}]}"#),
            chunk(r#"{"tool_calls":[{"index":0,"function":{"arguments":null}}]}"#),
            chunk(r#"{"tool_calls":[{"index":0,"function":{}}]}"#),
            chunk(r#"{"tool_calls":[{"index":0,"id":"call_1","function":{"arguments":"x"}}]}"#),
            chunk(r#"{"tool_calls":[{"index":0,"id":"call_2","function":{"arguments":"x"}}]}"#),
            chunk(r#"{"tool_calls":[{"index":0,"function":{"name":"get","arguments":"x"}}]}"#),
            chunk(r#"{"tool_calls":[{"index":1,"function":{"arguments":"x"}}]}"#),
            chunk(
                r#"{"tool_calls":[{"index":0,"function":{"arguments":"x"}},{"index":0,"function":{"arguments":"y"}}]}"#,
            ),
            chunk(r#"{"tool_calls":[{"index":0,"function":{"arguments":"x","extra":1}}]}"#),
            chunk(r#"{"tool_calls":[{"index":0,"note":null,"function":{"arguments":"x"}}]}"#),
            chunk(r#"{"tool_calls":[{"index":0}]}"#),
            chunk(r#"{"tool_calls":[]}"#),
            chunk(r#"{"tool_calls":[{"index":0.0,"function":{"arguments":"x"}}]}"#),
            chunk(
                r#"{"tool_calls":[{"index":0,"id":null,"id":null,"function":{"arguments":"x"}}]}"#,
            ),
            chunk(
                r#"{"tool_calls":[{"index":0,"function":{"name":null,"name":null,"arguments":"x"}}]}"#,
            ),
            chunk(r#"{"tool_calls":[{"index":0,"type":1,"function":{"arguments":"x"}}]}"#),
            chunk(r#"{"tool_calls":[{"index":0,"function":{"arguments":{}}}]}"#),
        ];
        for (_, ctx) in contexts() {
            check(&prefix, &frames, 4, &ctx);
        }
        let unnamed = [
            chunk(r#"{"role":"assistant","content":null}"#),
            chunk(r#"{"tool_calls":[{"index":0,"type":"function","function":{"arguments":""}}]}"#),
        ];
        check(&unnamed, &frames, 0, &ectx());
        let unknown = [
            chunk(r#"{"role":"assistant","content":null}"#),
            chunk(
                r#"{"tool_calls":[{"index":0,"id":"call_1","type":"mcp","function":{"name":"get","arguments":""}}]}"#,
            ),
        ];
        check(&unknown, &frames, 0, &ectx());
        let mut thinking = prefix.to_vec();
        thinking.push(chunk(r#"{"reasoning_content":"r"}"#));
        check(&thinking, &frames, 0, &context("reasoning_content"));
    }
}
