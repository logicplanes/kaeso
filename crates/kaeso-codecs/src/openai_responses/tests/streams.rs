use kaeso_kpp::{
    BlockDelta, BlockHeader, BlockStart, BlockStop, Citation, Delta, ErrorKind, Opaque, OpaqueKind,
    RawItem, ReasoningHeader, ResponseDelta, ResponseStart, ResponseStop, StopReason, SummaryDelta,
    ToolCallHeader, Usage,
};
use serde_json::json;

use crate::sse::{SseItem, parse_all};

use super::*;

pub(super) fn decode_stream_chunked(bytes: &[u8], size: usize) -> Vec<StreamEvent> {
    let mut dec = OpenAiResponses::stream_decoder(&gen_ctx());
    let mut events = Vec::new();
    for chunk in bytes.chunks(size.max(1)) {
        events.extend(dec.feed(chunk));
    }
    events.extend(dec.finish());
    events
}

pub(super) fn encode_stream(events: &[StreamEvent], ctx: &EncodeCtx) -> Vec<u8> {
    let mut enc = OpenAiResponses::stream_encoder(ctx);
    let mut out = Vec::new();
    for e in events {
        out.extend(enc.encode(e).unwrap());
    }
    out.extend(enc.finish().unwrap());
    out
}

#[test]
fn every_stream_fixture_round_trips_under_every_chunking() {
    for (name, bytes) in fixtures(DIR, "streams", "sse") {
        let whole = decode_stream_chunked(&bytes, bytes.len());
        for size in [1, 7, 64] {
            assert_eq!(
                decode_stream_chunked(&bytes, size),
                whole,
                "{name} at {size}"
            );
        }
        let ctx = EncodeCtx::new(RequestKind::Generate, kaeso_kpp::StreamMode::on(true));
        let mut out = encode_stream(&whole, &ctx);
        // OpenAI may end a stream with its `error` event alone, which Codex doesn't read.
        if let Some(StreamEvent::Error(err)) = whole.last()
            && err.raw.as_ref().is_some_and(|raw| raw["type"] == "error")
        {
            let failed = b"event: response.failed\n";
            let at = out.windows(failed.len()).position(|w| w == failed);
            let added = out.split_off(at.unwrap_or_else(|| panic!("{name} ends without it")));
            let added = &datas(&added)[0]["response"];
            assert_eq!(added["status"], "failed", "{name}");
            assert_eq!(added["error"]["message"], err.message, "{name}");
        }
        assert_sse_eq(&name, &bytes, &out);
    }
}

#[test]
fn a_call_only_the_stream_lists_still_stops_for_tool_use() {
    let ev = stream("plan-function-call-stream");
    assert!(ev.iter().any(|e| matches!(e, StreamEvent::BlockStart(BlockStart { block: BlockHeader::ToolCall(h), .. }) if h.id == "call_FZvZ4z9nfBwwEojBsK1nrJcS" && h.name == "get_weather")));
    let stops: Vec<StopReason> = ev
        .iter()
        .filter_map(|e| match e {
            StreamEvent::ResponseDelta(d) => d.stop.clone(),
            _ => None,
        })
        .collect();
    assert_eq!(stops, [StopReason::ToolUse]);
    let kept: Vec<Value> = ev
        .iter()
        .filter_map(|e| match e {
            StreamEvent::Extra(item) => item.raw.to_value().ok(),
            _ => None,
        })
        .collect();
    assert_eq!(
        kept.iter()
            .map(|v| v["data"]["type"].as_str().unwrap_or_default())
            .collect::<Vec<_>>(),
        ["response.metadata"]
    );
}

pub(super) fn stream(name: &str) -> Vec<StreamEvent> {
    decode_stream_chunked(&fixture("streams", name, "sse"), usize::MAX)
}

pub(super) fn sse_ctx() -> EncodeCtx {
    EncodeCtx::new(RequestKind::Generate, kaeso_kpp::StreamMode::on(true))
        .with_created_at(1_800_000_000)
}

pub(super) fn datas(bytes: &[u8]) -> Vec<Value> {
    parse_all(bytes)
        .unwrap()
        .into_iter()
        .filter_map(|i| match i {
            SseItem::Event(e) => {
                let v: Value = serde_json::from_str(&e.data).unwrap();
                assert_eq!(
                    e.event.as_deref(),
                    v["type"].as_str(),
                    "event name equals type"
                );
                Some(v)
            }
            SseItem::Comment(_) => None,
        })
        .collect()
}

pub(super) fn types(datas: &[Value]) -> Vec<&str> {
    datas.iter().map(|d| d["type"].as_str().unwrap()).collect()
}

pub(super) fn typed(events: &[StreamEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            StreamEvent::ResponseStart(s) => Some(format!("start {}", s.model)),
            StreamEvent::BlockStart(b) => Some(format!(
                "start {} {:?}",
                b.index,
                match &b.block {
                    BlockHeader::ToolCall(h) => format!("call {} {}", h.id, h.name),
                    BlockHeader::Text => "text".into(),
                    BlockHeader::Refusal => "refusal".into(),
                    BlockHeader::Reasoning(_) => "reasoning".into(),
                    other => format!("{other:?}"),
                }
            )),
            StreamEvent::BlockDelta(d) => match &d.delta {
                Delta::Text(t)
                | Delta::ToolArguments(t)
                | Delta::Refusal(t)
                | Delta::ReasoningText(t)
                    if !t.is_empty() =>
                {
                    Some(format!("delta {} {t}", d.index))
                }
                Delta::ReasoningSummary(s) if !s.text.is_empty() => {
                    Some(format!("summary {} {}", d.index, s.text))
                }
                _ => None,
            },
            StreamEvent::BlockStop(s) => Some(format!("stop {}", s.index)),
            StreamEvent::ResponseDelta(d) => d.stop.as_ref().map(|s| format!("stop reason {s:?}")),
            StreamEvent::ResponseStop(_) => Some("end".into()),
            StreamEvent::Error(e) => Some(format!("error {:?}", e.kind)),
            _ => None,
        })
        .collect()
}

#[test]
fn stream_events_are_typed() {
    let ev = stream("text-basic-stream");
    assert!(
        matches!(&ev[0], StreamEvent::ResponseStart(s) if s.id.starts_with("resp_67c9") && s.model == "gpt-6-astra")
    );
    let text: String = ev
        .iter()
        .filter_map(|e| match e {
            StreamEvent::BlockDelta(BlockDelta {
                delta: Delta::Text(t),
                ..
            }) => Some(t.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(text, "Hi there! How can I assist you today?");
    assert!(matches!(ev.last(), Some(StreamEvent::ResponseStop(_))));
    let ev = stream("tools-parallel-stream");
    assert!(ev.iter().any(|e| matches!(e, StreamEvent::BlockStart(BlockStart { block: BlockHeader::ToolCall(h), .. }) if h.id == "call_UwyDtaR1hYwdz52RLMC9zTpI")));
    assert!(ev.iter().any(
        |e| matches!(e, StreamEvent::ResponseDelta(d) if d.stop == Some(StopReason::ToolUse))
    ));
    let ev = stream("reasoning-summary-stream");
    let summaries: Vec<&SummaryDelta> = ev
        .iter()
        .filter_map(|e| match e {
            StreamEvent::BlockDelta(BlockDelta {
                delta: Delta::ReasoningSummary(s),
                ..
            }) => Some(s),
            _ => None,
        })
        .collect();
    assert_eq!(
        summaries.iter().filter(|s| s.text.is_empty()).count(),
        2,
        "two summary parts"
    );
    assert!(ev.iter().any(|e| matches!(e, StreamEvent::BlockDelta(BlockDelta { delta: Delta::Opaque(o), .. }) if o.kind == OpaqueKind::OpenAiEncryptedReasoning)));
    let ev = stream("max-output-tokens-incomplete-stream");
    assert!(ev.iter().any(|e| matches!(e, StreamEvent::ResponseDelta(d) if d.stop == Some(StopReason::MaxTokens) && d.usage.as_ref().is_some_and(|u| u.output_tokens == 16))));
    let ev = stream("web-search-stream");
    assert!(ev.iter().any(|e| matches!(
        e,
        StreamEvent::BlockDelta(BlockDelta {
            delta: Delta::Citation(_),
            ..
        })
    )));
    assert!(ev.iter().any(|e| matches!(
        e,
        StreamEvent::BlockStart(BlockStart {
            block: BlockHeader::Unknown(_),
            ..
        })
    )));
    assert_eq!(
        ev.iter()
            .filter(|e| matches!(e, StreamEvent::Extra(_)))
            .count(),
        3
    );
    let ev = stream("reasoning-text-stream");
    let reasoning: String = ev
        .iter()
        .filter_map(|e| match e {
            StreamEvent::BlockDelta(BlockDelta {
                delta: Delta::ReasoningText(t),
                ..
            }) => Some(t.as_str()),
            _ => None,
        })
        .collect();
    assert!(reasoning.starts_with("The user wants"));
    let ev = stream("refusal-stream");
    assert!(ev.iter().any(|e| matches!(
        e,
        StreamEvent::BlockStart(BlockStart {
            block: BlockHeader::Refusal,
            ..
        })
    )));
}

#[test]
fn vercels_reasoning_events_are_reasoning_text_as_its_done_event_and_item_say() {
    let name = "providers/vercel/recorded-reasoning-stream";
    let bytes = fixture("streams", name, "sse");
    let done: String = parse_all(&bytes)
        .unwrap()
        .into_iter()
        .filter_map(|item| match item {
            SseItem::Event(e) if e.data.contains("\"response.reasoning.done\"") => {
                serde_json::from_str::<Value>(&e.data).ok()
            }
            _ => None,
        })
        .map(|v| v["text"].as_str().unwrap().to_owned())
        .collect();
    assert!(done.starts_with("Here's a thinking process"), "{done}");
    let reasoning: String = stream(name)
        .iter()
        .filter_map(|e| match e {
            StreamEvent::BlockDelta(BlockDelta {
                delta: Delta::ReasoningText(t),
                ..
            }) => Some(t.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(reasoning, done);
}

#[test]
fn provider_errors_in_the_stream() {
    let ev = stream("error-mid-stream");
    let Some(StreamEvent::Error(e)) = ev.last() else {
        panic!("{ev:?}")
    };
    assert_eq!(e.kind, ErrorKind::ProviderError);
    assert!(e.message.starts_with("An error occurred"));
    let ev = stream("failed-stream");
    let Some(StreamEvent::Error(e)) = ev.last() else {
        panic!()
    };
    assert_eq!(e.message, "The model failed to generate a response.");
    let ev = stream("recorded-refusal-stream");
    let Some(StreamEvent::Error(e)) = ev.last() else {
        panic!("{ev:?}")
    };
    assert_eq!(e.kind, ErrorKind::ContentFiltered);
    assert!(
        e.message
            .starts_with("This content was flagged for possible cybersecurity risk."),
        "{}",
        e.message
    );
    let mut enc = OpenAiResponses::stream_encoder(&sse_ctx());
    let out = enc
        .encode(&StreamEvent::Error(
            KppError::new(ErrorKind::Overloaded, "Overloaded")
                .with_origin(DialectId::AnthropicMessages),
        ))
        .unwrap();
    let sent = datas(&out);
    assert_eq!(
        sent[0],
        json!({"type": "error", "code": "server_is_overloaded", "message": "Overloaded", "param": null, "sequence_number": 0})
    );
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert_eq!(sent[1]["type"], "response.failed");
    assert_eq!(sent[1]["sequence_number"], 1);
    let response = &sent[1]["response"];
    assert_eq!(response["id"], "resp_kaeso_1800000000");
    assert_eq!(response["created_at"], 1_800_000_000);
    assert_eq!(response["status"], "failed");
    assert_eq!(
        response["error"],
        json!({"code": "server_is_overloaded", "message": "Overloaded"})
    );
}

// Codex reads only `response.failed`; an `error` alone ends as "stream closed before
// response.completed", and it sends the request again.
#[test]
fn a_stream_that_breaks_ends_with_the_failed_response_it_started() {
    let mut enc = OpenAiResponses::stream_encoder(&sse_ctx());
    let mut out = enc
        .encode(&StreamEvent::ResponseStart(ResponseStart::new(
            "resp_1", "m",
        )))
        .unwrap();
    out.extend(
        enc.encode(&StreamEvent::Error(KppError::new(
            ErrorKind::ContextTooLong,
            "Too long.",
        )))
        .unwrap(),
    );
    let sent = datas(&out);
    let types: Vec<_> = sent.iter().map(|e| e["type"].as_str().unwrap()).collect();
    assert_eq!(
        types,
        [
            "response.created",
            "response.in_progress",
            "error",
            "response.failed"
        ]
    );
    let numbers: Vec<_> = sent
        .iter()
        .map(|e| e["sequence_number"].as_i64().unwrap())
        .collect();
    assert_eq!(numbers, [0, 1, 2, 3]);
    let mut expected = sent[0]["response"].clone();
    expected["status"] = json!("failed");
    expected["error"] = json!({"code": "context_length_exceeded", "message": "Too long."});
    assert_eq!(sent[3]["response"], expected);
    let decoded = decode_stream_chunked(&out, 7);
    let errors: Vec<_> = decoded
        .iter()
        .filter_map(|e| match e {
            StreamEvent::Error(e) => Some((e.kind.clone(), e.message.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(errors, [(ErrorKind::ContextTooLong, "Too long.")]);
}

#[test]
fn broken_streams_end_with_one_provider_error() {
    let created = b"event: response.created\ndata: {\"type\":\"response.created\",\"sequence_number\":0,\"response\":{\"id\":\"r\",\"model\":\"m\",\"status\":\"in_progress\",\"output\":[]}}\n\n";
    let ev = decode_stream_chunked(created, 5);
    assert!(matches!(&ev[0], StreamEvent::ResponseStart(_)));
    assert!(matches!(ev.last(), Some(StreamEvent::Error(e)) if e.kind == ErrorKind::ProviderError));
    assert_eq!(
        ev.iter()
            .filter(|e| matches!(e, StreamEvent::Error(_)))
            .count(),
        1
    );
    let mut bad = created.to_vec();
    bad.extend_from_slice(b"data: {not json\n\n");
    let ev = decode_stream_chunked(&bad, 3);
    assert!(matches!(ev.last(), Some(StreamEvent::Error(_))));
    assert_eq!(
        ev.iter()
            .filter(|e| matches!(e, StreamEvent::Error(_)))
            .count(),
        1
    );
    let mut cut = created.to_vec();
    cut.extend_from_slice(b"data: {\"type\":\"resp");
    let ev = decode_stream_chunked(&cut, 7);
    assert!(matches!(ev.last(), Some(StreamEvent::Error(_))));
    assert_eq!(
        ev.iter()
            .filter(|e| matches!(e, StreamEvent::Error(_)))
            .count(),
        1
    );
}

#[test]
fn unusual_framing_and_orders_still_round_trip() {
    let sse = concat!(
        "data: {\"type\":\"response.created\",\"sequence_number\":0,\"response\":{\"id\":\"r\",\"model\":\"m\",\"status\":\"in_progress\",\"output\":[]}}\n\n",
        "event: response.output_item.added\ndata: {\"type\":\"response.output_item.added\",\"sequence_number\":1,\"output_index\":0,\"item\":{\"id\":\"msg_1\",\"type\":\"message\",\"status\":\"in_progress\",\"content\":[],\"role\":\"assistant\"}}\n\n",
        ": ping\n\n",
        "event: response.content_part.added\ndata: {\"type\":\"response.content_part.added\",\"sequence_number\":2,\"item_id\":\"msg_1\",\"output_index\":0,\"content_index\":0,\"part\":{\"type\":\"output_text\",\"annotations\":[],\"logprobs\":[],\"text\":\"\"}}\n\n",
        "id: 9\nevent: response.output_text.delta\ndata: {\"type\":\"response.output_text.delta\",\"sequence_number\":3,\"item_id\":\"msg_1\",\"output_index\":0,\"content_index\":0,\"delta\":\"Hi\",\"logprobs\":[]}\n\n",
        "event: lonely\n\n",
        "event: response.content_part.done\ndata: {\"type\":\"response.content_part.done\",\"sequence_number\":4,\"item_id\":\"msg_1\",\"output_index\":0,\"content_index\":0,\"part\":{\"type\":\"output_text\",\"annotations\":[],\"logprobs\":[],\"text\":\"Hi\"}}\n\n",
        "event: response.output_text.done\ndata: {\"type\":\"response.output_text.done\",\"sequence_number\":5,\"item_id\":\"msg_1\",\"output_index\":0,\"content_index\":0,\"text\":\"Hi\",\"logprobs\":[]}\n\n",
        "event: response.completed\ndata: {\"type\":\"response.completed\",\"sequence_number\":7,\"response\":{\"id\":\"r\",\"model\":\"m\",\"status\":\"completed\",\"output\":[]}}\n\n",
    );
    let whole = decode_stream_chunked(sse.as_bytes(), usize::MAX);
    for size in [1, 2, 3, 5, 11] {
        assert_eq!(decode_stream_chunked(sse.as_bytes(), size), whole, "{size}");
    }
    let out = encode_stream(&whole, &sse_ctx());
    assert_sse_eq("unusual", sse.as_bytes(), &out);
    assert!(
        typed(&whole).contains(&"delta 0 Hi".to_owned()),
        "{whole:?}"
    );
}

#[test]
fn frames_with_id_retry_or_unknown_fields_are_read_and_written_back() {
    let sse = concat!(
        "retry: 3000\n\n",
        "id: 1\nretry: 500\nevent: response.created\ndata: {\"type\":\"response.created\",\"sequence_number\":0,\"response\":{\"id\":\"r\",\"model\":\"m\",\"status\":\"in_progress\",\"output\":[]}}\n\n",
        "id: 2\nevent: response.output_item.added\ndata: {\"type\":\"response.output_item.added\",\"sequence_number\":1,\"output_index\":0,\"item\":{\"id\":\"msg_1\",\"type\":\"message\",\"status\":\"in_progress\",\"content\":[],\"role\":\"assistant\"}}\n\n",
        "id: 3\nevent: response.content_part.added\ndata: {\"type\":\"response.content_part.added\",\"sequence_number\":2,\"item_id\":\"msg_1\",\"output_index\":0,\"content_index\":0,\"part\":{\"type\":\"output_text\",\"annotations\":[],\"logprobs\":[],\"text\":\"\"}}\n\n",
        "id: 4\nx-trace: abc\nevent: response.output_text.delta\ndata: {\"type\":\"response.output_text.delta\",\"sequence_number\":3,\"item_id\":\"msg_1\",\"output_index\":0,\"content_index\":0,\"delta\":\"Hi\",\"logprobs\":[]}\n\n",
        "id: 5\n\n",
        "event: response.output_text.done\ndata: {\"type\":\"response.output_text.done\",\"sequence_number\":4,\"item_id\":\"msg_1\",\"output_index\":0,\"content_index\":0,\"text\":\"Hi\",\"logprobs\":[]}\n\n",
        "event: response.content_part.done\ndata: {\"type\":\"response.content_part.done\",\"sequence_number\":5,\"item_id\":\"msg_1\",\"output_index\":0,\"content_index\":0,\"part\":{\"type\":\"output_text\",\"annotations\":[],\"logprobs\":[],\"text\":\"Hi\"}}\n\n",
        "event: response.output_item.done\ndata: {\"type\":\"response.output_item.done\",\"sequence_number\":6,\"output_index\":0,\"item\":{\"id\":\"msg_1\",\"type\":\"message\",\"status\":\"completed\",\"content\":[{\"type\":\"output_text\",\"annotations\":[],\"logprobs\":[],\"text\":\"Hi\"}],\"role\":\"assistant\"}}\n\n",
        "id: 9\nevent: response.completed\ndata: {\"type\":\"response.completed\",\"sequence_number\":7,\"response\":{\"id\":\"r\",\"model\":\"m\",\"status\":\"completed\",\"output\":[{\"id\":\"msg_1\",\"type\":\"message\",\"status\":\"completed\",\"content\":[{\"type\":\"output_text\",\"annotations\":[],\"logprobs\":[],\"text\":\"Hi\"}],\"role\":\"assistant\"}]}}\n\n",
    );
    let whole = decode_stream_chunked(sse.as_bytes(), usize::MAX);
    for size in [1, 3, 7] {
        assert_eq!(decode_stream_chunked(sse.as_bytes(), size), whole, "{size}");
    }
    let kinds = typed(&whole);
    assert!(kinds.contains(&"start m".to_owned()), "{kinds:?}");
    assert!(kinds.contains(&"delta 0 Hi".to_owned()), "{kinds:?}");
    let extras = whole
        .iter()
        .filter(|e| matches!(e, StreamEvent::Extra(_)))
        .count();
    assert_eq!(extras, 2, "only the two frames without data are extras");
    let out = encode_stream(&whole, &sse_ctx());
    assert_sse_eq("framed", sse.as_bytes(), &out);
    assert!(
        String::from_utf8(out)
            .unwrap()
            .starts_with("retry: 3000\n\n")
    );
}

pub(super) fn start(id: &str, model: &str) -> StreamEvent {
    let mut s = ResponseStart::new(id, model);
    s.usage = Some(Usage::new(12, 0));
    StreamEvent::ResponseStart(s)
}

fn anthropic_like() -> Vec<StreamEvent> {
    let a = DialectId::AnthropicMessages;
    let mut usage = Usage::new(12, 34);
    usage.cache_read_tokens = 3;
    vec![
        start("msg_01XYZ", "claude-sonnet-4-6"),
        StreamEvent::Extra(RawItem::new(
            a,
            raw(r#"{"event":"ping","data":{"type":"ping"}}"#),
        )),
        StreamEvent::BlockStart(BlockStart::new(
            0,
            BlockHeader::Reasoning(ReasoningHeader::new(a)),
        )),
        StreamEvent::BlockDelta(BlockDelta::new(0, Delta::ReasoningText("Think".into()))),
        StreamEvent::BlockDelta(BlockDelta::new(0, Delta::ReasoningText("ing.".into()))),
        StreamEvent::BlockDelta(BlockDelta::new(
            0,
            Delta::Opaque(Opaque::new(
                a,
                OpaqueKind::AnthropicThinkingSignature,
                "sig",
            )),
        )),
        StreamEvent::BlockStop(BlockStop::new(0)),
        StreamEvent::BlockStart(BlockStart::new(1, BlockHeader::Text)),
        StreamEvent::BlockDelta(BlockDelta::new(1, Delta::Text("Hello".into()))),
        StreamEvent::BlockDelta(BlockDelta::new(
            1,
            Delta::Citation(Citation::new(a, raw(r#"{"type":"char_location"}"#))),
        )),
        StreamEvent::BlockDelta(BlockDelta::new(1, Delta::Text(" world".into()))),
        StreamEvent::BlockStop(BlockStop::new(1)),
        StreamEvent::BlockStart(BlockStart::new(2, BlockHeader::Text)),
        StreamEvent::BlockDelta(BlockDelta::new(2, Delta::Text("!".into()))),
        StreamEvent::BlockStop(BlockStop::new(2)),
        StreamEvent::BlockStart(BlockStart::new(
            3,
            BlockHeader::Unknown(RawItem::new(a, raw(r#"{"type":"server_tool_use"}"#))),
        )),
        StreamEvent::BlockStop(BlockStop::new(3)),
        StreamEvent::BlockStart(BlockStart::new(
            4,
            BlockHeader::ToolCall(ToolCallHeader::new("toolu_1", "get_weather")),
        )),
        StreamEvent::BlockDelta(BlockDelta::new(
            4,
            Delta::ToolArguments("{\"city\":".into()),
        )),
        StreamEvent::BlockDelta(BlockDelta::new(
            4,
            Delta::ToolArguments("\"Paris\"}".into()),
        )),
        StreamEvent::BlockStop(BlockStop::new(4)),
        StreamEvent::ResponseDelta(ResponseDelta::new(Some(StopReason::ToolUse), Some(usage))),
        StreamEvent::ResponseStop(ResponseStop::new()),
    ]
}

#[test]
fn an_anthropic_like_stream_becomes_a_valid_responses_stream() {
    let out = encode_stream(&anthropic_like(), &sse_ctx());
    let d = datas(&out);
    assert_eq!(
        types(&d),
        [
            "response.created",
            "response.in_progress",
            "response.output_item.added",
            "response.reasoning_summary_part.added",
            "response.reasoning_summary_text.delta",
            "response.reasoning_summary_text.delta",
            "response.reasoning_summary_text.done",
            "response.reasoning_summary_part.done",
            "response.output_item.done",
            "response.output_item.added",
            "response.content_part.added",
            "response.output_text.delta",
            "response.output_text.delta",
            "response.output_text.done",
            "response.content_part.done",
            "response.content_part.added",
            "response.output_text.delta",
            "response.output_text.done",
            "response.content_part.done",
            "response.output_item.done",
            "response.output_item.added",
            "response.function_call_arguments.delta",
            "response.function_call_arguments.delta",
            "response.function_call_arguments.done",
            "response.output_item.done",
            "response.completed",
        ]
    );
    for (i, e) in d.iter().enumerate() {
        assert_eq!(e["sequence_number"], i, "{e}");
    }
    assert_eq!(d[0]["response"]["id"], "msg_01XYZ");
    assert_eq!(d[0]["response"]["usage"], Value::Null);
    assert_eq!(d[0]["response"]["created_at"], 1_800_000_000);
    let done = &d[25]["response"];
    assert_eq!(done["status"], "completed");
    let output = done["output"].as_array().unwrap();
    assert_eq!(output.len(), 3, "{output:?}");
    assert_eq!(
        output[0]["summary"],
        json!([{"type": "summary_text", "text": "Thinking."}])
    );
    assert!(output[0]["id"].as_str().unwrap().starts_with("rs_kaeso_"));
    let a = DialectId::AnthropicMessages;
    let mut thinking = kaeso_kpp::ReasoningBlock::new(a);
    thinking.text.push("Thinking.".into());
    thinking.opaque.push(Opaque::new(
        a,
        OpaqueKind::AnthropicThinkingSignature,
        "sig",
    ));
    assert_eq!(
        crate::continuity::unwrap_reasoning(output[0]["encrypted_content"].as_str().unwrap()),
        Some(thinking)
    );
    let output = &output[1..];
    assert_eq!(output[0]["content"][0]["text"], "Hello world");
    assert_eq!(output[0]["content"][1]["text"], "!");
    assert!(output[0]["id"].as_str().unwrap().starts_with("msg_kaeso_"));
    assert!(output[1]["id"].as_str().unwrap().starts_with("fc_kaeso_"));
    assert_eq!(
        output[0]["content"][0]["annotations"],
        json!([]),
        "foreign citations are left out"
    );
    assert_eq!(output[1]["arguments"], r#"{"city":"Paris"}"#);
    assert_eq!(output[1]["call_id"], "toolu_1");
    assert_eq!(done["usage"]["input_tokens"], 15);
    assert_eq!(done["usage"]["input_tokens_details"]["cached_tokens"], 3);
    assert_eq!(d[4]["item_id"], d[2]["item"]["id"]);
    assert_eq!(d[11]["item_id"], d[9]["item"]["id"]);
    assert_eq!(d[21]["item_id"], d[20]["item"]["id"]);

    let decoded = decode_stream_chunked(&out, 13);
    let got = typed(&decoded);
    let expect = [
        "start claude-sonnet-4-6",
        "start 0 \"reasoning\"",
        "summary 0 Think",
        "summary 0 ing.",
        "stop 0",
        "start 1 \"text\"",
        "delta 1 Hello",
        "delta 1  world",
        "stop 1",
        "start 2 \"text\"",
        "delta 2 !",
        "stop 2",
        "start 3 \"call toolu_1 get_weather\"",
        "delta 3 {\"city\":",
        "delta 3 \"Paris\"}",
        "stop 3",
        "stop reason ToolUse",
        "end",
    ];
    assert_eq!(got, expect);
    assert_sse_eq("re-encode", &out, &encode_stream(&decoded, &sse_ctx()));
}

#[test]
fn a_chat_like_stream_with_interleaved_tool_calls_and_late_usage() {
    let c = DialectId::OpenAiChat;
    let mut s = ResponseStart::new("chatcmpl-1", "gpt-4.1");
    s.extras = Extras::new(c).with_form("x", json!(1));
    let events = vec![
        StreamEvent::ResponseStart(s),
        StreamEvent::BlockStart(BlockStart::new(0, BlockHeader::Text)),
        StreamEvent::BlockDelta(BlockDelta::new(0, Delta::Text("Let me check.".into()))),
        StreamEvent::BlockStart(BlockStart::new(
            1,
            BlockHeader::ToolCall(ToolCallHeader::new("call_a", "f")),
        )),
        StreamEvent::BlockStart(BlockStart::new(
            2,
            BlockHeader::ToolCall(ToolCallHeader::new("call_b", "g")),
        )),
        StreamEvent::BlockDelta(BlockDelta::new(1, Delta::ToolArguments("{}".into()))),
        StreamEvent::BlockDelta(BlockDelta::new(2, Delta::ToolArguments("{\"x\":1}".into()))),
        StreamEvent::ResponseDelta(ResponseDelta::new(Some(StopReason::ToolUse), None)),
        StreamEvent::ResponseDelta(ResponseDelta::new(None, Some(Usage::new(5, 6)))),
        StreamEvent::ResponseStop(ResponseStop::new()),
    ];
    let out = encode_stream(&events, &sse_ctx());
    let d = datas(&out);
    for (i, e) in d.iter().enumerate() {
        assert_eq!(e["sequence_number"], i);
    }
    let last = d.last().unwrap();
    assert_eq!(last["type"], "response.completed");
    let output = last["response"]["output"].as_array().unwrap();
    assert_eq!(output.len(), 3, "{output:?}");
    assert_eq!(output[0]["content"][0]["text"], "Let me check.");
    assert_eq!(output[1]["arguments"], "{}");
    assert_eq!(output[2]["arguments"], r#"{"x":1}"#);
    assert_eq!(last["response"]["usage"]["total_tokens"], 11);
    assert_eq!(
        types(&d)
            .iter()
            .filter(|t| **t == "response.output_item.done")
            .count(),
        3
    );
    assert_eq!(
        types(&d)
            .iter()
            .filter(|t| **t == "response.function_call_arguments.done")
            .count(),
        2
    );
    let decoded = decode_stream_chunked(&out, 9);
    assert!(decoded.iter().any(
        |e| matches!(e, StreamEvent::ResponseDelta(d) if d.stop == Some(StopReason::ToolUse))
    ));
}

#[test]
fn a_stream_without_response_start_gets_one_and_max_tokens_is_incomplete() {
    let events = vec![
        StreamEvent::BlockStart(BlockStart::new(0, BlockHeader::Text)),
        StreamEvent::BlockDelta(BlockDelta::new(0, Delta::Text("cut".into()))),
        StreamEvent::BlockStop(BlockStop::new(0)),
        StreamEvent::ResponseDelta(ResponseDelta::new(Some(StopReason::MaxTokens), None)),
        StreamEvent::ResponseStop(ResponseStop::new()),
    ];
    let d = datas(&encode_stream(&events, &sse_ctx()));
    assert_eq!(d[0]["type"], "response.created");
    let last = d.last().unwrap();
    assert_eq!(last["type"], "response.incomplete");
    assert_eq!(
        last["response"]["incomplete_details"]["reason"],
        "max_output_tokens"
    );
    assert_eq!(last["response"]["output"][0]["status"], "incomplete");
}

#[test]
fn summaries_refusals_and_hidden_foreign_reasoning() {
    let events = vec![
        start("r", "m"),
        StreamEvent::BlockStart(BlockStart::new(
            0,
            BlockHeader::Reasoning(ReasoningHeader::new(R)),
        )),
        StreamEvent::BlockDelta(BlockDelta::new(
            0,
            Delta::ReasoningSummary(SummaryDelta::new(0, "a")),
        )),
        StreamEvent::BlockDelta(BlockDelta::new(
            0,
            Delta::ReasoningSummary(SummaryDelta::new(1, "b")),
        )),
        StreamEvent::BlockStop(BlockStop::new(0)),
        StreamEvent::BlockStart(BlockStart::new(1, BlockHeader::Refusal)),
        StreamEvent::BlockDelta(BlockDelta::new(1, Delta::Refusal("no".into()))),
        StreamEvent::BlockStop(BlockStop::new(1)),
        StreamEvent::ResponseStop(ResponseStop::new()),
    ];
    let out = encode_stream(&events, &sse_ctx());
    let d = datas(&out);
    assert_eq!(
        types(&d)[2..13],
        [
            "response.output_item.added",
            "response.reasoning_summary_part.added",
            "response.reasoning_summary_text.delta",
            "response.reasoning_summary_text.done",
            "response.reasoning_summary_part.done",
            "response.reasoning_summary_part.added",
            "response.reasoning_summary_text.delta",
            "response.reasoning_summary_text.done",
            "response.reasoning_summary_part.done",
            "response.output_item.done",
            "response.output_item.added",
        ]
    );
    let last = d.last().unwrap();
    assert_eq!(last["response"]["output"][0]["summary"][1]["text"], "b");
    assert_eq!(
        last["response"]["output"][1]["content"][0],
        json!({"type": "refusal", "refusal": "no"})
    );
    assert_eq!(last["response"]["usage"], Value::Null);
    let mut foreign = events.clone();
    foreign[1] = StreamEvent::BlockStart(BlockStart::new(
        0,
        BlockHeader::Reasoning(ReasoningHeader::new(DialectId::AnthropicMessages)),
    ));
    let fd = datas(&encode_stream(&foreign, &sse_ctx()));
    assert_eq!(types(&fd), types(&d));
    let item = &fd.last().unwrap()["response"]["output"][0];
    assert!(item["id"].as_str().unwrap().starts_with("rs_kaeso_"));
    assert_eq!(item["summary"][1]["text"], "b");
    let carried =
        crate::continuity::unwrap_reasoning(item["encrypted_content"].as_str().unwrap()).unwrap();
    assert_eq!(carried.summary, ["a", "b"]);
    assert_sse_eq(
        "summaries",
        &out,
        &encode_stream(&decode_stream_chunked(&out, 4), &sse_ctx()),
    );
}

#[test]
fn rewritten_tool_names_map_back_in_streams() {
    let mut ctx = gen_ctx();
    ctx.tool_names
        .insert("weather_lookup_1234abcd".into(), "weather.lookup".into());
    let mut events = anthropic_like();
    events[17] = StreamEvent::BlockStart(BlockStart::new(
        4,
        BlockHeader::ToolCall(ToolCallHeader::new("toolu_1", "weather_lookup_1234abcd")),
    ));
    let out = encode_stream(&events, &sse_ctx());
    let mut dec = OpenAiResponses::stream_decoder(&ctx);
    let mut got = dec.feed(&out);
    got.extend(dec.finish());
    assert!(got.iter().any(|e| matches!(e, StreamEvent::BlockStart(BlockStart { block: BlockHeader::ToolCall(h), .. }) if h.name == "weather.lookup")));
}

#[test]
fn responses_apps_get_their_own_tool_name_back_in_every_event() {
    let mut ctx = gen_ctx();
    ctx.tool_names
        .insert("get_weather".into(), "weather.get".into());
    let wire = fixture("streams", "function-call-stream", "sse");
    let mut dec = OpenAiResponses::stream_decoder(&ctx);
    let mut events = dec.feed(&wire);
    events.extend(dec.finish());
    let out = encode_stream(
        &events,
        &EncodeCtx::new(RequestKind::Generate, kaeso_kpp::StreamMode::on(true)),
    );
    let want = String::from_utf8(wire).unwrap().replace(
        "\"type\":\"function_call\",\"status\":\"in_progress\",\"arguments\":\"\",\"call_id\":\"call_J1ojIrg6A5EKQZfjmjiTGjQV\",\"name\":\"get_weather\"",
        "\"type\":\"function_call\",\"status\":\"in_progress\",\"arguments\":\"\",\"call_id\":\"call_J1ojIrg6A5EKQZfjmjiTGjQV\",\"name\":\"weather.get\"",
    );
    let want = want.replace(
        "\"call_id\":\"call_J1ojIrg6A5EKQZfjmjiTGjQV\",\"name\":\"get_weather\"}",
        "\"call_id\":\"call_J1ojIrg6A5EKQZfjmjiTGjQV\",\"name\":\"weather.get\"}",
    );
    assert_sse_eq("function-call-stream", want.as_bytes(), &out);
}

#[test]
fn a_stream_cut_after_response_created_releases_the_start_on_flush() {
    let wire = String::from_utf8(fixture("streams", "text-basic-stream", "sse")).unwrap();
    let created: String = wire.split_inclusive("\n\n").take(1).collect();
    let mut dec = OpenAiResponses::stream_decoder(&gen_ctx());
    assert!(
        dec.feed(created.as_bytes()).is_empty(),
        "the start waits for `response.in_progress`"
    );
    let held = dec.flush();
    assert!(
        matches!(held.as_slice(), [StreamEvent::ResponseStart(s)] if s.id == "resp_67c9fdcecf488190bdd9a0409de3a1ec07b8b0ad4e5eb654"),
        "{held:?}"
    );
    assert!(dec.flush().is_empty());
    assert!(dec.finish().is_empty(), "no error after a flush");

    let mut dec = OpenAiResponses::stream_decoder(&gen_ctx());
    dec.feed(wire.as_bytes());
    assert!(
        dec.flush().is_empty(),
        "nothing is held after the last event"
    );
}

mod split {
    use proptest::prelude::*;

    use super::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(48))]
        #[test]
        fn random_splits_decode_to_the_same_events(
            which in 0usize..12,
            cuts in proptest::collection::vec(any::<prop::sample::Index>(), 0..16),
        ) {
            let all = fixtures(DIR, "streams", "sse");
            let (_, bytes) = &all[which % all.len()];
            let whole = decode_stream_chunked(bytes, usize::MAX);
            let mut points: Vec<usize> = cuts.iter().map(|i| i.index(bytes.len() + 1)).collect();
            points.sort_unstable();
            let mut dec = OpenAiResponses::stream_decoder(&gen_ctx());
            let mut events = Vec::new();
            let mut last = 0;
            for p in points {
                events.extend(dec.feed(&bytes[last..p]));
                last = p;
            }
            events.extend(dec.feed(&bytes[last..]));
            events.extend(dec.finish());
            prop_assert_eq!(events, whole);
        }
    }
}

#[test]
fn content_that_arrives_only_in_done_events_reaches_kpp() {
    let text = String::from_utf8(fixture("streams", "function-call-stream", "sse")).unwrap();
    let without_deltas: String = text
        .split_inclusive("\n\n")
        .filter(|f| !f.contains("response.function_call_arguments.delta"))
        .collect();
    let streamed: String = decode_stream_chunked(text.as_bytes(), usize::MAX)
        .iter()
        .filter_map(|e| match e {
            StreamEvent::BlockDelta(d) => match &d.delta {
                Delta::ToolArguments(a) => Some(a.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    let events = decode_stream_chunked(without_deltas.as_bytes(), 11);
    let arguments: Vec<&str> = events
        .iter()
        .filter_map(|e| match e {
            StreamEvent::BlockDelta(d) => match &d.delta {
                Delta::ToolArguments(a) => Some(a.as_str()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(arguments, [streamed.as_str()]);
    let ctx = EncodeCtx::new(RequestKind::Generate, kaeso_kpp::StreamMode::on(true));
    assert_sse_eq(
        "done-only arguments",
        without_deltas.as_bytes(),
        &encode_stream(&events, &ctx),
    );
    let texts: Vec<String> = stream("text-done-only")
        .iter()
        .filter_map(|e| match e {
            StreamEvent::BlockDelta(d) => match &d.delta {
                Delta::Text(t) => Some(t.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(texts, ["Hi there! How can I assist you today?"]);
}

fn tool_arguments(events: &[StreamEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            StreamEvent::BlockDelta(BlockDelta {
                delta: Delta::ToolArguments(a),
                ..
            }) => Some(a.clone()),
            _ => None,
        })
        .collect()
}

fn round_trips(name: &str, wire: &[u8]) -> Vec<StreamEvent> {
    let events = decode_stream_chunked(wire, 13);
    assert_eq!(events, decode_stream_chunked(wire, usize::MAX), "{name}");
    let ctx = EncodeCtx::new(RequestKind::Generate, kaeso_kpp::StreamMode::on(true));
    assert_sse_eq(name, wire, &encode_stream(&events, &ctx));
    events
}

#[test]
fn call_arguments_that_arrive_only_in_the_item_reach_kpp_once() {
    let boston = "{\"city\":\"Boston\",\"unit\":\"fahrenheit\"}";
    for name in ["function-call-item-only", "function-call-added-arguments"] {
        let wire = fixture("streams", name, "sse");
        let events = round_trips(name, &wire);
        assert_eq!(tool_arguments(&events), [boston], "{name}");
    }
    let wire = String::from_utf8(fixture("streams", "function-call-added-arguments", "sse"))
        .unwrap()
        .replacen(
            "\"status\":\"completed\",\"arguments\":\"{\\\"city\\\":\\\"Boston\\\",\\\"unit\\\":\\\"fahrenheit\\\"}\"",
            "\"status\":\"completed\",\"arguments\":\"\"",
            1,
        );
    let events = round_trips("arguments only in the added item", wire.as_bytes());
    assert_eq!(tool_arguments(&events), [boston]);
}

#[test]
fn a_message_that_arrives_only_as_an_item_keeps_its_citations_and_unknown_parts() {
    let wire = fixture("streams", "text-item-only-annotations", "sse");
    let events = round_trips("text-item-only-annotations", &wire);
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
    assert!(
        text.starts_with("The Lisbon Oceanarium is open every day"),
        "{text}"
    );
    let citations: Vec<Value> = events
        .iter()
        .filter_map(|e| match e {
            StreamEvent::BlockDelta(BlockDelta {
                delta: Delta::Citation(c),
                ..
            }) => Some(c.raw.to_value().unwrap()),
            _ => None,
        })
        .collect();
    assert_eq!(citations.len(), 1, "{events:?}");
    assert_eq!(citations[0]["type"], "url_citation");
    assert_eq!(citations[0]["start_index"], 87);

    let wire = fixture("streams", "unknown-part-item-only", "sse");
    let events = round_trips("unknown-part-item-only", &wire);
    assert!(events.iter().any(|e| matches!(e, StreamEvent::BlockDelta(BlockDelta { delta: Delta::Text(t), .. }) if t == "Hi there! How can I assist you today?")), "{events:?}");
    let unknown: Vec<Value> = events
        .iter()
        .filter_map(|e| match e {
            StreamEvent::BlockStart(BlockStart {
                block: BlockHeader::Unknown(item),
                ..
            }) => Some(item.raw.to_value().unwrap()),
            _ => None,
        })
        .collect();
    assert_eq!(
        unknown,
        [json!({"type": "x_future_part", "x_future_field": true})]
    );
}

#[test]
fn a_stream_whose_usage_cannot_be_read_ends_with_a_provider_error() {
    let bytes = fixture("streams", "text-basic-stream", "sse");
    let text = String::from_utf8(bytes).unwrap();
    let completed = text
        .split("\n\n")
        .find(|f| f.contains("\"type\":\"response.completed\""))
        .unwrap()
        .to_owned();
    let (head, _) = completed.split_once("\"usage\":").unwrap();
    let broken = format!("{head}\"usage\":{{\"input_tokens\":-1}}}}}}");
    let events = decode_stream_chunked(text.replace(&completed, &broken).as_bytes(), 9);
    assert!(
        matches!(events.last(), Some(StreamEvent::Error(e)) if e.kind == ErrorKind::ProviderError && e.message.contains("usage object")),
        "{:?}",
        events.last()
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, StreamEvent::ResponseDelta(_))),
        "{events:?}"
    );
    let created = "event: response.created\ndata: {\"type\":\"response.created\",\"sequence_number\":0,\"response\":{\"id\":\"r\",\"model\":\"m\",\"status\":\"in_progress\",\"output\":[],\"usage\":{\"output_tokens\":\"x\"}}}\n\n";
    let events = decode_stream_chunked(created.as_bytes(), 4);
    assert!(
        matches!(events.as_slice(), [StreamEvent::Error(e)] if e.message.contains("usage object")),
        "{events:?}"
    );
}

#[test]
fn the_reasoning_a_stream_keeps_is_the_same_whether_or_not_its_wire_form_is_kept() {
    use crate::continuity::ReasoningCollector;
    fn without_extras(v: &mut Value) {
        match v {
            Value::Object(m) => {
                m.remove("extras");
                m.values_mut().for_each(without_extras);
            }
            Value::Array(a) => a.iter_mut().for_each(without_extras),
            _ => {}
        }
    }
    let mut carrying = 0;
    for (name, bytes) in fixtures(DIR, "streams", "sse") {
        let read = |preserve_wire: bool| {
            let mut ctx = gen_ctx();
            ctx.preserve_wire = preserve_wire;
            let mut dec = OpenAiResponses::stream_decoder(&ctx);
            let mut events = Vec::new();
            for chunk in bytes.chunks(64) {
                events.extend(dec.feed(chunk));
            }
            events.extend(dec.finish());
            events
        };
        let (wire, plain) = (read(true), read(false));
        let blocks = |events: &[StreamEvent]| -> Vec<Value> {
            events
                .iter()
                .filter(|e| {
                    matches!(
                        e,
                        StreamEvent::BlockStart(_)
                            | StreamEvent::BlockDelta(_)
                            | StreamEvent::BlockStop(_)
                    )
                })
                .map(|e| {
                    let mut v = serde_json::to_value(e).unwrap();
                    without_extras(&mut v);
                    v
                })
                .collect()
        };
        assert_eq!(blocks(&wire), blocks(&plain), "{name}");
        for every in [true, false] {
            let carried = |events: &[StreamEvent]| {
                let mut collector = if every {
                    ReasoningCollector::every()
                } else {
                    ReasoningCollector::new()
                };
                events.iter().for_each(|e| collector.observe(e));
                serde_json::to_value(collector.finish()).unwrap()
            };
            let kept = carried(&wire);
            assert_eq!(kept, carried(&plain), "{name}, every: {every}");
            if every && kept != json!([]) {
                carrying += 1;
            }
        }
    }
    assert!(carrying >= 2, "only {carrying} streams keep reasoning");
}

mod kept_reasoning_props {
    use proptest::prelude::*;
    use serde_json::Value;

    use super::*;
    use crate::continuity::ReasoningCollector;

    // A change to one `data:` line that a provider could make: members the decoder doesn't know,
    // a key or a type written with an escape, a repeated id.
    fn mutate(data: &str, how: u8) -> String {
        let once = |from: &str, to: &str| data.replacen(from, to, 1);
        match how % 8 {
            0 => data.to_owned(),
            1 => once("{", r#"{"x_extra":{"a":[1,"b"]},"#),
            2 => once(r#""item":{"#, r#""item":{"x_extra":1,"#),
            3 => once(r#""part":{"#, r#""part":{"x_extra":null,"#),
            4 => once(r#""type":""#, r#""t\u0079pe":""#),
            5 => once(r#""item":{"#, r#""item":{"id":"rs_other","#),
            6 => once(r#""type":"reasoning""#, r#""type":"re\u0061soning""#),
            _ => once(r#""delta":""#, r#""delta":"\u00e9\ud83d\ude00\/"#),
        }
    }

    #[test]
    fn every_change_changes_a_line_it_applies_to() {
        let line = r#"{"type":"response.output_item.added","item":{"type":"reasoning","id":"rs_1"},"part":{"type":"x"},"delta":"d"}"#;
        for how in 1..8 {
            assert_ne!(mutate(line, how), line, "change {how}");
        }
    }

    fn without_extras(v: &mut Value) {
        match v {
            Value::Object(m) => {
                m.remove("extras");
                m.values_mut().for_each(without_extras);
            }
            Value::Array(a) => a.iter_mut().for_each(without_extras),
            _ => {}
        }
    }

    fn read(bytes: &[u8], size: usize, preserve_wire: bool) -> Vec<StreamEvent> {
        let mut ctx = gen_ctx();
        ctx.preserve_wire = preserve_wire;
        let mut dec = OpenAiResponses::stream_decoder(&ctx);
        let mut events = Vec::new();
        for chunk in bytes.chunks(size.max(1)) {
            events.extend(dec.feed(chunk));
        }
        events.extend(dec.finish());
        events
    }

    fn blocks(events: &[StreamEvent]) -> Vec<Value> {
        events
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    StreamEvent::BlockStart(_)
                        | StreamEvent::BlockDelta(_)
                        | StreamEvent::BlockStop(_)
                )
            })
            .map(|e| {
                let mut v = serde_json::to_value(e).unwrap();
                without_extras(&mut v);
                v
            })
            .collect()
    }

    fn kept(events: &[StreamEvent], every: bool) -> Value {
        let mut collector = if every {
            ReasoningCollector::every()
        } else {
            ReasoningCollector::new()
        };
        events.iter().for_each(|e| collector.observe(e));
        serde_json::to_value(collector.finish()).unwrap()
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(512))]
        #[test]
        fn a_provider_cannot_make_the_kept_reasoning_differ_from_the_full_reading(
            pick in any::<prop::sample::Index>(),
            changes in proptest::collection::vec(any::<u8>(), 1..48),
            size in prop_oneof![Just(usize::MAX), 1usize..96],
        ) {
            let all = fixtures(DIR, "streams", "sse");
            let (name, bytes) = &all[pick.index(all.len())];
            let text = String::from_utf8(bytes.clone()).unwrap();
            let mut line = 0;
            let body: String = text
                .split_inclusive('\n')
                .map(|l| match l.strip_prefix("data: ") {
                    Some(data) => {
                        line += 1;
                        format!("data: {}", mutate(data, changes[line % changes.len()]))
                    }
                    None => l.to_owned(),
                })
                .collect();
            let size = size.min(body.len());
            let (wire, plain) = (read(body.as_bytes(), size, true), read(body.as_bytes(), size, false));
            prop_assert_eq!(blocks(&wire), blocks(&plain), "{}: {}", name, body);
            for every in [true, false] {
                prop_assert_eq!(kept(&wire, every), kept(&plain, every), "{} (every: {}): {}", name, every, body);
            }
        }
    }
}

mod logged_deltas {
    use super::*;
    use crate::openai_responses::stream::{FAST_DELTAS, FULL_PATH_ONLY};

    const DELTAS: [&str; 2] = [
        "response.output_text.delta",
        "response.function_call_arguments.delta",
    ];

    // A delta event changed in one of the ways a provider's event can differ from the one the
    // engine would write, or in a way only a full read of its JSON refuses.
    fn changed(data: &str, how: usize) -> Option<String> {
        let close = data.rfind('}')?;
        let (head, tail) = data.split_at(close);
        Some(match how {
            0 => format!("{head},\"obfuscation\":\"x1\"{tail}"),
            1 => data.replacen(
                "\"logprobs\":[]",
                "\"logprobs\":[{\"token\":\"a\",\"logprob\":-0.5,\"top_logprobs\":[]}]",
                1,
            ),
            2 => data.replacen("\"item_id\":\"", "\"item_id\":\"other_", 1),
            3 => data.replacen("\"sequence_number\":", "\"sequence_number\":10", 1),
            4 => data
                .replacen("\"logprobs\":[],", "", 1)
                .replacen(",\"logprobs\":[]", "", 1),
            5 => data.replacen("\"delta\":\"", "\"delta\":\"\\u00e9\\n\\\"", 1),
            6 => data.replacen("\"output_index\":", "\"output_index\":0.0,\"x\":", 1),
            7 => data.replacen("\"delta\":\"", "\"delta\":\"\\ud800", 1),
            8 => format!("{head},\"delta\":\"again\"{tail}"),
            9 => data
                .replacen("\"type\":\"response.output_text.delta\",", "", 1)
                .replacen(
                    '{',
                    "{\"type\":\"response.output_text.delta\",\"a.b\":1,",
                    1,
                ),
            10 => data.replacen("\"logprobs\":[]", "\"logprobs\":null", 1),
            11 => data.replacen("\"content_index\":", "\"content_index\":1", 1),
            12 => format!("{head},\"meta\":{{\"k\":[1,{{\"x\":\"}}]\"}}]}}{tail}"),
            13..=15 => {
                let mut v: Value = serde_json::from_str(data).ok()?;
                let key = ["sequence_number", "item_id", "logprobs"][how - 13];
                v.as_object_mut()?.remove(key);
                v.to_string()
            }
            16 => format!("{head},\"zz\":\"\\ud800\"{tail}"),
            17 => format!("{head},\"zz\":1e999{tail}"),
            18 => data.replacen(
                "\"sequence_number\":",
                "\"sequence_number\":1e999,\"sn\":",
                1,
            ),
            19 => data.replacen(
                "\"logprobs\":[]",
                "\"logprobs\":[{\"token\":\"\\udc00\",\"logprob\":-0.5,\"top_logprobs\":[]}]",
                1,
            ),
            20 => format!("{head},\"zz\":{}{}{tail}", "[".repeat(127), "]".repeat(127)),
            21 => format!("{head},\"zz\":{}{}{tail}", "[".repeat(126), "]".repeat(126)),
            24 => format!("{head},\"zz\":{}{}{tail}", "[".repeat(128), "]".repeat(128)),
            25 => format!("{head},\"meta\":{{\"$serde_json::private::RawValue\":1}}{tail}"),
            26 => format!("{head},\"meta\":[{{\"$serde_json::private::RawValue\":\"1\"}}]{tail}"),
            27 => format!(
                "{{\"$serde_json::private::RawValue\":\"x\",{}",
                data.strip_prefix('{')?
            ),
            22 | 23 => {
                let mut v: Value = serde_json::from_str(data).ok()?;
                let delta = if how == 22 {
                    String::new()
                } else {
                    "x\u{e9}\"".repeat(3_000)
                };
                v.as_object_mut()?
                    .insert("delta".into(), Value::String(delta));
                v.to_string()
            }
            _ => return None,
        })
    }

    fn changed_stream(sse: &str, how: usize, event_line: bool, id_line: bool) -> String {
        sse.split("\n\n")
            .map(|frame| {
                if !DELTAS.iter().any(|d| frame.contains(&format!("\"{d}\""))) {
                    return frame.to_owned();
                }
                let mut out = Vec::new();
                for line in frame.lines() {
                    if let Some(data) = line.strip_prefix("data: ") {
                        if id_line {
                            out.push("id: 7".to_owned());
                        }
                        out.push(format!(
                            "data: {}",
                            changed(data, how).unwrap_or_else(|| data.to_owned())
                        ));
                    } else if event_line && line.starts_with("event: ") {
                        out.push("event: delta".to_owned());
                    } else {
                        out.push(line.to_owned());
                    }
                }
                out.join("\n")
            })
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    // The whole stream numbered from other output and part indexes than the engine's.
    fn renumbered(sse: &str, by: i64) -> String {
        sse.lines()
            .map(|line| {
                let Some(mut v) = line
                    .strip_prefix("data: ")
                    .and_then(|d| serde_json::from_str::<Value>(d).ok())
                else {
                    return line.to_owned();
                };
                if let Some(o) = v.as_object_mut() {
                    for (key, by) in [("output_index", by), ("content_index", by - 1)] {
                        if let Some(n) = o.get(key).and_then(Value::as_i64) {
                            o.insert(key.into(), Value::from(n + by));
                        }
                    }
                }
                format!("data: {v}")
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn read(bytes: &[u8], size: usize, full_path_only: bool) -> String {
        FULL_PATH_ONLY.with(|f| f.set(full_path_only));
        let mut ctx = gen_ctx();
        ctx.preserve_wire = true;
        let mut dec = OpenAiResponses::stream_decoder(&ctx);
        let mut events = Vec::new();
        for chunk in bytes.chunks(size) {
            events.extend(dec.feed(chunk));
        }
        events.extend(dec.finish());
        FULL_PATH_ONLY.with(|f| f.set(false));
        serde_json::to_string(&events).unwrap()
    }

    #[test]
    fn a_logged_streams_deltas_decode_alike_with_or_without_their_fast_path() {
        let mut checked = 0;
        for (name, bytes) in fixtures(DIR, "streams", "sse") {
            let text = String::from_utf8(bytes).unwrap();
            let mut variants = vec![text.clone()];
            if DELTAS.iter().any(|d| text.contains(&format!("\"{d}\""))) {
                checked += 1;
                for how in 0..28 {
                    variants.push(changed_stream(&text, how, false, false));
                }
                variants.push(renumbered(&text, 3));
                variants.push(renumbered(&text, 1));
                variants.push(changed_stream(&text, 99, true, false));
                variants.push(changed_stream(&text, 99, false, true));
            }
            for (i, v) in variants.iter().enumerate() {
                for size in [1, 7, 64, v.len().max(1)] {
                    assert_eq!(
                        read(v.as_bytes(), size, false),
                        read(v.as_bytes(), size, true),
                        "{name}, variant {i}, chunks of {size}"
                    );
                }
            }
        }
        assert!(checked >= 5, "{checked} fixtures with text deltas");
    }

    #[test]
    fn plain_text_and_argument_deltas_take_the_fast_path() {
        for (name, kind) in [
            ("text-basic-stream", DELTAS[0]),
            ("function-call-stream", DELTAS[1]),
        ] {
            let bytes = fixtures(DIR, "streams", "sse")
                .into_iter()
                .find(|(n, _)| n == name)
                .unwrap()
                .1;
            FAST_DELTAS.with(|n| n.set(0));
            read(&bytes, bytes.len(), false);
            let deltas = String::from_utf8(bytes)
                .unwrap()
                .matches(&format!("data: {{\"type\":\"{kind}\""))
                .count();
            assert!(deltas > 0, "{name}");
            assert_eq!(FAST_DELTAS.with(std::cell::Cell::get), deltas, "{name}");
        }
    }

    fn fast_deltas(sse: &str) -> usize {
        FAST_DELTAS.with(|n| n.set(0));
        read(sse.as_bytes(), sse.len(), false);
        FAST_DELTAS.with(std::cell::Cell::get)
    }

    // The changes the differential test relies on reach the fast path where a full read of the
    // event takes it, and stay off it where a full read refuses it or the numbering differs.
    #[test]
    fn deltas_a_full_read_refuses_or_numbers_otherwise_take_the_full_path() {
        let text = String::from_utf8(
            fixtures(DIR, "streams", "sse")
                .into_iter()
                .find(|(n, _)| n == "text-basic-stream")
                .unwrap()
                .1,
        )
        .unwrap();
        let deltas = text
            .matches(&format!("data: {{\"type\":\"{}\"", DELTAS[0]))
            .count();
        assert!(deltas > 0);
        for how in [0, 1, 2, 3, 5, 21, 22, 23] {
            let v = changed_stream(&text, how, false, false);
            assert_eq!(fast_deltas(&v), deltas, "change {how}");
        }
        let deepest = (20..=24)
            .filter(|how| [20, 21, 24].contains(how))
            .filter(|&how| fast_deltas(&changed_stream(&text, how, false, false)) == 0)
            .count();
        assert!(
            deepest >= 1,
            "nesting past serde_json's limit stays off the fast path"
        );
        for how in [7, 16, 17, 18, 19, 25, 26, 27] {
            let v = changed_stream(&text, how, false, false);
            assert_eq!(fast_deltas(&v), 0, "change {how}");
        }
        assert_eq!(fast_deltas(&renumbered(&text, 3)), 0);
    }
}
