#![cfg(test)]

use std::path::Path;

use kaeso_codecs::sse::{SseItem, parse_all};
use kaeso_codecs::{EgressCtx, EncodeCtx, HeaderList, dispatch};
use kaeso_kpp::{DialectId, KppError, RequestKind, StreamMode};
use serde_json::{Value, json};

const A: DialectId = DialectId::AnthropicMessages;
const C: DialectId = DialectId::OpenAiChat;
const R: DialectId = DialectId::OpenAiResponses;
const G: DialectId = DialectId::Gemini;
const B: DialectId = DialectId::BedrockConverse;

fn fixture(dialect: DialectId, path: &str) -> Vec<u8> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(dialect.as_str())
        .join(path);
    std::fs::read(file).unwrap()
}

fn try_whole(provider: DialectId, body: &[u8], app: DialectId) -> Result<Value, KppError> {
    let ctx = EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off);
    let reply = dispatch::decode_response(provider, 200, &HeaderList::new(), body, &ctx).unwrap();
    let ctx = EncodeCtx::new(RequestKind::Generate, StreamMode::Off).with_created_at(1);
    dispatch::encode_response(app, &reply, &ctx).map(|out| serde_json::from_slice(&out).unwrap())
}

fn whole(provider: DialectId, body: &[u8], app: DialectId) -> Value {
    try_whole(provider, body, app).unwrap()
}

fn streamed(provider: DialectId, sse: &[u8], app: DialectId) -> Vec<Value> {
    let ctx = EgressCtx::for_kind(RequestKind::Generate, StreamMode::on(true));
    let mut decoder = dispatch::stream_decoder(provider, &ctx).unwrap();
    let mut events = decoder.feed(sse);
    events.extend(decoder.finish());
    let ctx = EncodeCtx::new(RequestKind::Generate, StreamMode::on(true)).with_created_at(1);
    let mut encoder = dispatch::stream_encoder(app, &ctx).unwrap();
    let mut out = Vec::new();
    for event in &events {
        out.extend(encoder.encode(event).unwrap());
    }
    out.extend(encoder.finish().unwrap());
    parse_all(&out)
        .unwrap()
        .into_iter()
        .filter_map(|item| match item {
            SseItem::Event(e) => serde_json::from_str(&e.data).ok(),
            _ => None,
        })
        .collect()
}

// What the app's SDK reads as the reason the reply ended.
fn stop(app: DialectId, reply: &Value) -> Value {
    match app {
        A => reply["stop_reason"].clone(),
        C => reply["choices"][0]["finish_reason"].clone(),
        G => reply["candidates"][0]["finishReason"].clone(),
        _ => match &reply["incomplete_details"] {
            Value::Null => reply["status"].clone(),
            details => details["reason"].clone(),
        },
    }
}

fn stream_stop(app: DialectId, events: &[Value]) -> Value {
    let found = match app {
        A => events
            .iter()
            .find(|e| e["type"] == "message_delta")
            .map(|e| stop(A, &e["delta"])),
        C => events.iter().map(|e| stop(C, e)).find(|s| !s.is_null()),
        G => events.iter().map(|e| stop(G, e)).find(|s| !s.is_null()),
        _ => events.last().map(|e| stop(R, &e["response"])),
    };
    found.unwrap_or(Value::Null)
}

fn chat(message: Value, finish: &str) -> (Vec<u8>, Vec<u8>) {
    let mut delta = message.clone();
    if let Some(calls) = delta.get_mut("tool_calls").and_then(Value::as_array_mut) {
        for (i, call) in calls.iter_mut().enumerate() {
            call["index"] = i.into();
        }
    }
    let chunk = |delta: Value, finish: Value| {
        let choice = json!({"index": 0, "delta": delta, "finish_reason": finish});
        let chunk = json!({"id": "c", "object": "chat.completion.chunk", "created": 1,
            "model": "m", "choices": [choice]});
        format!("data: {chunk}\n\n")
    };
    let sse = chunk(delta, Value::Null) + &chunk(json!({}), finish.into()) + "data: [DONE]\n\n";
    let choice = json!({"index": 0, "message": message, "finish_reason": finish});
    let body = json!({"id": "c", "object": "chat.completion", "created": 1, "model": "m",
        "choices": [choice]});
    (body.to_string().into_bytes(), sse.into_bytes())
}

fn call(arguments: &str) -> Value {
    json!({"role": "assistant", "content": null, "tool_calls": [
        {"id": "c1", "type": "function", "function": {"name": "f", "arguments": arguments}}]})
}

fn gemini(finish: &str) -> (Vec<u8>, Vec<u8>) {
    let content = json!({"role": "model", "parts": [{"text": "I'll"}]});
    let body = json!({"candidates": [{"content": content, "finishReason": finish, "index": 0}],
        "modelVersion": "m", "responseId": "g"})
    .to_string();
    let sse = format!("data: {body}\n\n");
    (body.into_bytes(), sse.into_bytes())
}

fn check(provider: DialectId, (body, sse): &(Vec<u8>, Vec<u8>), wants: &[(DialectId, &str)]) {
    for (app, want) in wants {
        assert_eq!(stop(*app, &whole(provider, body, *app)), *want, "{app}");
        let events = streamed(provider, sse, *app);
        assert_eq!(stream_stop(*app, &events), *want, "{app} stream");
    }
}

// OpenAI and others end a call the app forced with `stop`; an Anthropic app runs tools only on
// `tool_use`.
#[test]
fn an_anthropic_app_runs_a_call_that_a_chat_provider_ended_with_stop() {
    let forced = chat(call(r#"{"a":1}"#), "stop");
    check(
        C,
        &forced,
        &[(A, "tool_use"), (R, "completed"), (G, "STOP"), (C, "stop")],
    );
    let late = String::from_utf8(forced.1.clone()).unwrap();
    let (delta, rest) = late.split_once("\n\n").unwrap();
    let (finish, done) = rest.split_once("\n\n").unwrap();
    let late = format!("{finish}\n\n{delta}\n\n{done}");
    let events = streamed(C, late.as_bytes(), A);
    assert_eq!(stream_stop(A, &events), "tool_use", "a call after the stop");
    let recorded = fixture(C, "providers/hetzner/responses/recorded-forced-tool.json");
    assert_eq!(stop(A, &whole(C, &recorded, A)), "tool_use");
}

#[test]
fn a_refusal_from_openai_is_one_for_apps_whose_message_has_no_refusal() {
    let refusal = json!({"role": "assistant", "content": null, "refusal": "I can't help."});
    check(
        C,
        &chat(refusal, "stop"),
        &[(A, "refusal"), (G, "SAFETY"), (R, "completed"), (C, "stop")],
    );
    let empty = json!({"role": "assistant", "content": "Hi", "refusal": ""});
    check(C, &chat(empty, "stop"), &[(A, "end_turn"), (G, "STOP")]);
    let responses = fixture(R, "responses/refusal.json");
    let told = whole(R, &responses, A);
    assert_eq!(told["stop_reason"], "refusal");
    let last = told["content"].as_array().unwrap().last().unwrap();
    assert_eq!(last["type"], "text");
    assert_eq!(stop(C, &whole(R, &responses, C)), "stop");
}

#[test]
fn output_that_broke_its_schema_is_never_a_finished_reply() {
    let body = fixture(A, "responses/schema-enforcement-failed.json");
    for (app, want) in [
        (C, "length"),
        (R, "max_output_tokens"),
        (G, "MALFORMED_RESPONSE"),
        (A, "schema_enforcement_failed"),
    ] {
        assert_eq!(stop(app, &whole(A, &body, app)), want, "{app}");
    }
    for finish in [
        "MALFORMED_FUNCTION_CALL",
        "MALFORMED_RESPONSE",
        "UNEXPECTED_TOOL_CALL",
        "TOO_MANY_TOOL_CALLS",
        "MISSING_THOUGHT_SIGNATURE",
    ] {
        check(
            G,
            &gemini(finish),
            &[
                (C, "length"),
                (R, "max_output_tokens"),
                (A, "schema_enforcement_failed"),
                (G, finish),
            ],
        );
    }
    let converse = |stop: &str| {
        json!({"output": {"message": {"role": "assistant", "content": [{"text": "I'll"}]}},
            "stopReason": stop, "usage": {"inputTokens": 1, "outputTokens": 1}})
        .to_string()
    };
    for (reason, gemini) in [
        ("malformed_tool_use", "MALFORMED_FUNCTION_CALL"),
        ("malformed_model_output", "MALFORMED_RESPONSE"),
    ] {
        let body = converse(reason);
        assert_eq!(stop(C, &whole(B, body.as_bytes(), C)), "length");
        assert_eq!(stop(G, &whole(B, body.as_bytes(), G)), gemini);
    }
}

#[test]
fn a_reply_gemini_blocked_or_broke_off_is_told_as_one() {
    for finish in ["ESCALATION", "MODEL_ARMOR", "PUP_LIMITED_DISABLED"] {
        check(
            G,
            &gemini(finish),
            &[
                (C, "content_filter"),
                (R, "content_filter"),
                (A, "refusal"),
                (G, finish),
            ],
        );
    }
    check(
        G,
        &gemini("CONTINUATION"),
        &[
            (C, "length"),
            (R, "max_output_tokens"),
            (A, "max_tokens"),
            (G, "CONTINUATION"),
        ],
    );
}

#[test]
fn a_call_cut_off_by_the_output_limit_reaches_an_anthropic_app_with_its_stop_reason() {
    let (body, _) = chat(call(r#"{"city":"Os"#), "length");
    let reply = whole(C, &body, A);
    assert_eq!(reply["stop_reason"], "max_tokens");
    assert_eq!(reply["content"][0]["type"], "tool_use");
    assert_eq!(reply["content"][0]["input"], json!({}));
    for finish in ["tool_calls", "stop", "function_call", "abort"] {
        let (body, _) = chat(call(r#"{"city":"Os"#), finish);
        let err = try_whole(C, &body, A).unwrap_err();
        assert!(err.message.contains("not a JSON object"), "{}", err.message);
    }
}

#[test]
fn a_strict_call_claude_leaves_open_ends_the_stream_with_its_stop_reason() {
    for (name, chat_stop, responses_stop, calls) in [
        (
            "strict-call-left-open",
            "length",
            "max_output_tokens",
            vec![r#"{"city":"Bern"}"#, r#"{"city":"Os"#],
        ),
        (
            "strict-call-left-open-max-tokens",
            "length",
            "max_output_tokens",
            vec![r#"{"city":"Os"#],
        ),
    ] {
        let sse = fixture(A, &format!("streams/{name}.sse"));
        let events = streamed(A, &sse, C);
        assert_eq!(stream_stop(C, &events), chat_stop, "{name}");
        let mut arguments = vec![String::new(); calls.len()];
        for entry in events
            .iter()
            .filter_map(|e| e["choices"][0]["delta"]["tool_calls"].as_array())
            .flatten()
        {
            let i = usize::try_from(entry["index"].as_u64().unwrap()).unwrap();
            arguments[i].push_str(entry["function"]["arguments"].as_str().unwrap_or_default());
        }
        assert_eq!(arguments, calls, "{name}");
        let events = streamed(A, &sse, R);
        assert_eq!(stream_stop(R, &events), responses_stop, "{name}");
        assert_eq!(events.last().unwrap()["type"], "response.incomplete");
        assert!(events.iter().all(|e| e["type"] != "error"), "{name}");
        let done: Vec<&Value> = events
            .iter()
            .filter(|e| e["type"] == "response.output_item.done")
            .map(|e| &e["item"]["status"])
            .collect();
        assert_eq!(*done.last().unwrap(), "incomplete", "{name}");
        assert!(done.iter().rev().skip(1).all(|s| **s == "completed"));
    }
}

// The whole reply doesn't say whether its last call is complete, so an app that goes by an item's
// status must not run that one.
#[test]
fn a_whole_reply_that_stopped_in_a_call_does_not_call_it_completed() {
    let reply = |stop: &str| {
        let used = |id: &str, city: &str| {
            let input = json!({"city": city});
            json!({"type": "tool_use", "id": id, "name": "get_weather", "input": input})
        };
        json!({"id": "msg_1", "type": "message", "role": "assistant", "model": "m",
            "content": [{"type": "text", "text": "I'll look."}, used("a", "Bern"), used("b", "Os")],
            "stop_reason": stop, "stop_sequence": null,
            "usage": {"input_tokens": 1, "output_tokens": 1}})
        .to_string()
    };
    let statuses = |provider, body: &[u8]| -> Vec<String> {
        whole(provider, body, R)["output"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["status"].as_str().unwrap().to_owned())
            .collect()
    };
    for stop in ["max_tokens", "schema_enforcement_failed"] {
        let body = reply(stop);
        assert_eq!(
            statuses(A, body.as_bytes()),
            ["incomplete", "completed", "incomplete"],
            "{stop}"
        );
    }
    assert_eq!(
        statuses(A, reply("tool_use").as_bytes()),
        ["completed", "completed", "completed"]
    );
    let (body, _) = chat(call(r#"{"city":"Os"#), "length");
    assert_eq!(statuses(C, &body), ["incomplete"]);
    // OpenAI's own word on its items stays.
    let own = json!({"id": "resp_1", "object": "response", "created_at": 1, "model": "m",
        "status": "incomplete", "incomplete_details": {"reason": "max_output_tokens"},
        "output": [{"type": "function_call", "id": "fc_1", "call_id": "a", "name": "f",
            "arguments": "{}", "status": "completed"}]})
    .to_string();
    assert_eq!(statuses(R, own.as_bytes()), ["completed"]);
}

// A block left open under a stop reason that says the reply is whole is still a broken stream.
#[test]
fn a_block_left_open_by_a_reply_that_says_it_is_done_is_an_error() {
    let sse = String::from_utf8(fixture(A, "streams/strict-call-left-open-max-tokens.sse"))
        .unwrap()
        .replace("max_tokens", "tool_use");
    let events = streamed(A, sse.as_bytes(), A);
    assert_eq!(events.last().unwrap()["type"], "error");
}

// A server that stops a block only after `message_delta` still ends its stream well.
#[test]
fn a_block_stopped_after_the_stop_reason_is_no_error() {
    let sse = String::from_utf8(fixture(A, "streams/strict-call-left-open-max-tokens.sse"))
        .unwrap()
        .replace(
            "event: message_stop\n",
            "event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":0}\n\nevent: message_stop\n",
        );
    let own: Vec<Value> = streamed(A, sse.as_bytes(), A);
    assert_eq!(own.last().unwrap()["type"], "message_stop");
    assert!(own.iter().any(|e| e["type"] == "content_block_stop"));
    assert_eq!(
        stream_stop(C, &streamed(A, sse.as_bytes(), C)),
        json!("length")
    );
}
