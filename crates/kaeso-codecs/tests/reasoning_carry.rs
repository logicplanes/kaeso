#![cfg(test)]

use std::path::Path;

use kaeso_codecs::{EgressCtx, EncodeCtx, HeaderList, dispatch};
use kaeso_kpp::{DialectId, Request, RequestKind, StreamEvent, StreamMode};
use serde_json::{Value, json};

const A: DialectId = DialectId::AnthropicMessages;
const R: DialectId = DialectId::OpenAiResponses;

fn fixture(dialect: DialectId, folder: &str, name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(dialect.as_str())
        .join(folder)
        .join(name);
    std::fs::read(path).unwrap()
}

fn provider(dialect: DialectId) -> &'static str {
    match dialect {
        A => "anthropic",
        _ => "openai",
    }
}

fn reply_for_app(source: DialectId, body: &[u8], app: DialectId) -> Value {
    let ctx =
        EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off).with_provider(provider(source));
    let reply = dispatch::decode_response(source, 200, &HeaderList::new(), body, &ctx).unwrap();
    let enc = EncodeCtx::new(RequestKind::Generate, StreamMode::Off).with_created_at(1);
    serde_json::from_slice(&dispatch::encode_response(app, &reply, &enc).unwrap()).unwrap()
}

fn stream_for_app(source: DialectId, sse: &[u8], app: DialectId) -> Value {
    let mode = StreamMode::on(true);
    let ctx = EgressCtx::for_kind(RequestKind::Generate, mode).with_provider(provider(source));
    let mut dec = dispatch::stream_decoder(source, &ctx).unwrap();
    let mut events: Vec<StreamEvent> = dec.feed(sse);
    events.extend(dec.finish());
    let mut enc = dispatch::stream_encoder(
        app,
        &EncodeCtx::new(RequestKind::Generate, mode).with_created_at(1),
    )
    .unwrap();
    let mut out = Vec::new();
    for e in &events {
        out.extend(enc.encode(e).unwrap());
    }
    out.extend(enc.finish().unwrap());
    let items = kaeso_codecs::sse::parse_all(&out).unwrap();
    let datas: Vec<Value> = items
        .into_iter()
        .filter_map(|i| match i {
            kaeso_codecs::sse::SseItem::Event(e) => serde_json::from_str(&e.data).ok(),
            _ => None,
        })
        .collect();
    match app {
        R => datas
            .iter()
            .find(|d| d["type"] == "response.completed")
            .map(|d| d["response"].clone())
            .unwrap(),
        _ => {
            let mut blocks: Vec<Value> = Vec::new();
            let mut json_parts: Vec<String> = Vec::new();
            for d in &datas {
                match d["type"].as_str() {
                    Some("content_block_start") => {
                        blocks.push(d["content_block"].clone());
                        json_parts.push(String::new());
                    }
                    Some("content_block_delta") => {
                        let i = d["index"].as_u64().unwrap() as usize;
                        let delta = &d["delta"];
                        let b = &mut blocks[i];
                        match delta["type"].as_str() {
                            Some("thinking_delta") => {
                                let t = b["thinking"].as_str().unwrap().to_owned();
                                b["thinking"] = json!(t + delta["thinking"].as_str().unwrap());
                            }
                            Some("signature_delta") => b["signature"] = delta["signature"].clone(),
                            Some("text_delta") => {
                                let t = b["text"].as_str().unwrap().to_owned();
                                b["text"] = json!(t + delta["text"].as_str().unwrap());
                            }
                            Some("input_json_delta") => {
                                json_parts[i].push_str(delta["partial_json"].as_str().unwrap());
                            }
                            _ => {}
                        }
                    }
                    Some("content_block_stop") => {
                        let i = d["index"].as_u64().unwrap() as usize;
                        if blocks[i]["type"] == "tool_use" && !json_parts[i].is_empty() {
                            blocks[i]["input"] = serde_json::from_str(&json_parts[i]).unwrap();
                        }
                    }
                    _ => {}
                }
            }
            json!({ "content": blocks })
        }
    }
}

fn next_request(app: DialectId, body: &Value, target: DialectId) -> Value {
    let req = dispatch::decode_request(
        app,
        RequestKind::Generate,
        &serde_json::to_vec(body).unwrap(),
        &HeaderList::new(),
    )
    .unwrap();
    let mut ctx = EgressCtx::new(&req).with_provider(provider(target));
    if target == A {
        ctx = ctx.with_adaptive_thinking(false);
    }
    let enc = dispatch::encode_request(target, &req, &mut ctx).unwrap();
    serde_json::from_slice(&enc.body).unwrap()
}

fn responses_next_turn(output: &Value) -> Value {
    let mut input = vec![json!({"role": "user", "content": "Weather?"})];
    for item in output.as_array().unwrap() {
        input.push(item.clone());
        if item["type"] == "function_call" {
            input.push(json!({"type": "function_call_output", "call_id": item["call_id"], "output": "sunny"}));
        }
    }
    json!({"model": "claude-sonnet-4-6", "max_output_tokens": 4096, "input": input,
        "reasoning": {"effort": "medium"},
        "tools": [{"type": "function", "name": "get_weather", "parameters": {"type": "object"}}]})
}

fn anthropic_reasoning(body: &[u8]) -> Vec<Value> {
    let v: Value = serde_json::from_slice(body).unwrap();
    v["content"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b["type"] == "thinking" || b["type"] == "redacted_thinking")
        .cloned()
        .collect()
}

#[test]
fn claude_thinking_comes_back_exactly_through_a_responses_app() {
    for name in ["thinking-redacted.json", "recorded-thinking-redacted.json"] {
        let original = fixture(A, "responses", name);
        let response = reply_for_app(A, &original, R);
        let output = &response["output"];
        let first = &output[0];
        assert_eq!(first["type"], "reasoning", "{name}: {output}");
        assert!(first["summary"][0]["text"].as_str().unwrap().len() > 10);
        let body = next_request(R, &responses_next_turn(output), A);
        let assistant = &body["messages"][1]["content"];
        let want = anthropic_reasoning(&original);
        assert_eq!(
            assistant.as_array().unwrap()[..want.len()],
            want[..],
            "{name}: {body}"
        );
        assert_eq!(body["thinking"]["type"], "enabled", "{name}: {body}");
    }
}

#[test]
fn streamed_claude_thinking_comes_back_exactly_through_a_responses_app() {
    let sse = fixture(A, "streams", "thinking-long-tool-loop.sse");
    let response = stream_for_app(A, &sse, R);
    let output = &response["output"];
    assert_eq!(output[0]["type"], "reasoning");
    let body = next_request(R, &responses_next_turn(output), A);
    let thinking = &body["messages"][1]["content"][0];
    assert_eq!(thinking["type"], "thinking", "{body}");
    assert_eq!(thinking["thinking"].as_str().unwrap().len(), 4000);
    assert!(
        thinking["signature"]
            .as_str()
            .unwrap()
            .starts_with("EqQBCkYIBhgCKkBkZWVwLXRoaW5raW5n")
    );
    assert_eq!(body["messages"][1]["content"][1]["type"], "tool_use");
    assert_eq!(body["thinking"]["type"], "enabled", "{body}");
}

fn anthropic_next_turn(content: &Value) -> Value {
    let calls: Vec<Value> = content
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b["type"] == "tool_use")
        .map(|b| json!({"type": "tool_result", "tool_use_id": b["id"], "content": "sunny"}))
        .collect();
    let next = if calls.is_empty() {
        json!({"role": "user", "content": "And tomorrow?"})
    } else {
        json!({"role": "user", "content": calls})
    };
    json!({"model": "gpt-5.5", "max_tokens": 4096,
        "thinking": {"type": "enabled", "budget_tokens": 2048},
        "messages": [{"role": "user", "content": "Umbrella?"},
            {"role": "assistant", "content": content}, next]})
}

fn openai_reasoning(body: &[u8]) -> Vec<Value> {
    let v: Value = serde_json::from_slice(body).unwrap();
    v["output"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["type"] == "reasoning")
        .cloned()
        .collect()
}

#[test]
fn openai_reasoning_comes_back_exactly_through_an_anthropic_app() {
    let original = fixture(R, "responses", "reasoning-encrypted.json");
    let message = reply_for_app(R, &original, A);
    let content = &message["content"];
    assert_eq!(content[0]["type"], "thinking");
    assert!(
        content[0]["thinking"]
            .as_str()
            .unwrap()
            .starts_with("**Interpreting the forecast**")
    );
    let body = next_request(A, &anthropic_next_turn(content), R);
    assert_eq!(body["include"], json!(["reasoning.encrypted_content"]));
    let items: Vec<Value> = body["input"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["type"] == "reasoning")
        .cloned()
        .collect();
    assert_eq!(items, openai_reasoning(&original), "{body}");
}

#[test]
fn streamed_openai_reasoning_comes_back_exactly_through_an_anthropic_app() {
    let sse = fixture(R, "streams", "reasoning-summary-stream.sse");
    let message = stream_for_app(R, &sse, A);
    let content = &message["content"];
    assert_eq!(content[0]["type"], "thinking", "{content}");
    let body = next_request(A, &anthropic_next_turn(content), R);
    let item = body["input"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["type"] == "reasoning")
        .cloned()
        .unwrap_or_else(|| panic!("{body}"));
    let original = kaeso_codecs::sse::parse_all(&sse)
        .unwrap()
        .into_iter()
        .filter_map(|i| match i {
            kaeso_codecs::sse::SseItem::Event(e) => serde_json::from_str::<Value>(&e.data).ok(),
            _ => None,
        })
        .find(|d| d["type"] == "response.completed")
        .unwrap();
    let want = original["response"]["output"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["type"] == "reasoning")
        .cloned()
        .unwrap();
    for key in ["id", "encrypted_content", "summary"] {
        assert_eq!(item[key], want[key], "{key}: {body}");
    }
}

#[test]
fn reasoning_of_another_provider_is_never_replayed() {
    let original = fixture(A, "responses", "thinking-redacted.json");
    let response = reply_for_app(A, &original, R);
    let mut next = responses_next_turn(&response["output"]);
    next["model"] = json!("gpt-5.5");
    let body = next_request(R, &next, R);
    assert!(
        !body["input"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["type"] == "reasoning"),
        "{body}"
    );
    let req = dispatch::decode_request(
        R,
        RequestKind::Generate,
        &serde_json::to_vec(&next).unwrap(),
        &HeaderList::new(),
    )
    .unwrap();
    let Request::Generate(r) = &req else { panic!() };
    let origin = r
        .messages
        .iter()
        .flat_map(|m| &m.blocks)
        .find_map(|b| match b {
            kaeso_kpp::Block::Reasoning(r) => r.origin.clone(),
            _ => None,
        })
        .unwrap();
    assert!(origin.is(A));
    assert_eq!(origin.provider.as_deref(), Some("anthropic"));
}

fn chat_next_turn(message: &Value, model: &str) -> Value {
    let mut messages = vec![
        json!({"role": "user", "content": "Weather?"}),
        message.clone(),
    ];
    for call in message["tool_calls"]
        .as_array()
        .cloned()
        .unwrap_or_default()
    {
        messages.push(json!({"role": "tool", "tool_call_id": call["id"], "content": "sunny"}));
    }
    json!({"model": model, "max_completion_tokens": 4096, "reasoning_effort": "medium",
        "messages": messages,
        "tools": [{"type": "function", "function": {"name": "get_weather", "parameters": {"type": "object"}}}]})
}

fn chat_next_request(
    body: &Value,
    kept: &[kaeso_codecs::continuity::CarriedReasoning],
    target: DialectId,
) -> Value {
    let adaptive = (target == A).then_some(false);
    chat_next_encoded(body, kept, target, adaptive).0
}

fn chat_next_encoded(
    body: &Value,
    kept: &[kaeso_codecs::continuity::CarriedReasoning],
    target: DialectId,
    adaptive: Option<bool>,
) -> (Value, HeaderList) {
    use kaeso_codecs::continuity::{restore_reasoning, tool_calls_missing_reasoning};
    let mut req = dispatch::decode_request(
        DialectId::OpenAiChat,
        RequestKind::Generate,
        &serde_json::to_vec(body).unwrap(),
        &HeaderList::new(),
    )
    .unwrap();
    let Request::Generate(r) = &mut req else {
        panic!()
    };
    let missing = tool_calls_missing_reasoning(r);
    let found: Vec<_> = kept
        .iter()
        .filter(|k| missing.contains(&k.tool_call_id))
        .cloned()
        .collect();
    if !kept.is_empty() {
        assert!(restore_reasoning(r, &found) > 0, "nothing restored");
    }
    let mut ctx = EgressCtx::new(&req).with_provider(provider(target));
    if let Some(adaptive) = adaptive {
        ctx = ctx.with_adaptive_thinking(adaptive);
    }
    dispatch::check(target, &req, &ctx).unwrap();
    let enc = dispatch::encode_request(target, &req, &mut ctx).unwrap();
    (serde_json::from_slice(&enc.body).unwrap(), enc.headers)
}

#[test]
fn a_chat_app_keeps_claude_thinking_through_the_gateway() {
    use kaeso_codecs::continuity::{ReasoningCollector, reasoning_for_tool_calls};
    let original = fixture(A, "responses", "thinking-redacted.json");
    let ctx =
        EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off).with_provider("anthropic");
    let reply = dispatch::decode_response(A, 200, &HeaderList::new(), &original, &ctx).unwrap();
    let kaeso_kpp::Reply::Generate(resp) = &reply else {
        panic!()
    };
    let kept = reasoning_for_tool_calls(&resp.blocks);
    assert_eq!(kept.len(), 1);
    let enc = EncodeCtx::new(RequestKind::Generate, StreamMode::Off).with_created_at(1);
    let chat: Value = serde_json::from_slice(
        &dispatch::encode_response(DialectId::OpenAiChat, &reply, &enc).unwrap(),
    )
    .unwrap();
    let message = &chat["choices"][0]["message"];
    assert!(message.get("reasoning").is_none());
    let body = chat_next_request(&chat_next_turn(message, "claude-haiku-4-5"), &kept, A);
    let want = anthropic_reasoning(&original);
    let content = body["messages"][1]["content"].as_array().unwrap();
    assert_eq!(content[..want.len()], want[..], "{body}");
    assert_eq!(
        body["thinking"]["type"], "enabled",
        "no reasoning is carried: {body}"
    );

    let sse = fixture(A, "streams", "thinking-long-tool-loop.sse");
    let mode = StreamMode::on(false);
    let ctx = EgressCtx::for_kind(RequestKind::Generate, mode).with_provider("anthropic");
    let mut dec = dispatch::stream_decoder(A, &ctx).unwrap();
    let mut collector = ReasoningCollector::new();
    for event in dec.feed(&sse).into_iter().chain(dec.finish()) {
        collector.observe(&event);
    }
    let kept = collector.finish();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].tool_call_id, "toolu_01KeepAliveWeatherParis01");
    assert_eq!(kept[0].blocks[0].text.concat().len(), 4000);
    let message = json!({"role": "assistant", "content": "", "tool_calls": [
        {"id": "toolu_01KeepAliveWeatherParis01", "type": "function",
         "function": {"name": "get_weather", "arguments": "{\"city\": \"Paris\"}"}}]});
    let body = chat_next_request(&chat_next_turn(&message, "claude-haiku-4-5"), &kept, A);
    let content = &body["messages"][1]["content"];
    assert_eq!(content[0]["type"], "thinking", "{body}");
    assert_eq!(content[0]["thinking"].as_str().unwrap().len(), 4000);
    assert_eq!(content[1]["type"], "tool_use", "{body}");
    assert_eq!(body["thinking"]["type"], "enabled");
}

#[test]
fn a_chat_app_keeps_openai_reasoning_through_the_gateway() {
    use kaeso_codecs::continuity::reasoning_for_tool_calls;
    let mut response: Value =
        serde_json::from_slice(&fixture(R, "responses", "reasoning-encrypted.json")).unwrap();
    let reasoning = response["output"][0].clone();
    response["output"] = json!([reasoning, {"id": "fc_1", "type": "function_call",
        "status": "completed", "call_id": "call_1", "name": "get_weather",
        "arguments": "{\"city\":\"Paris\"}"}]);
    let body = serde_json::to_vec(&response).unwrap();
    let ctx = EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off).with_provider("openai");
    let reply = dispatch::decode_response(R, 200, &HeaderList::new(), &body, &ctx).unwrap();
    let kaeso_kpp::Reply::Generate(resp) = &reply else {
        panic!()
    };
    let kept = reasoning_for_tool_calls(&resp.blocks);
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].tool_call_id, "call_1");
    let enc = EncodeCtx::new(RequestKind::Generate, StreamMode::Off).with_created_at(1);
    let chat: Value = serde_json::from_slice(
        &dispatch::encode_response(DialectId::OpenAiChat, &reply, &enc).unwrap(),
    )
    .unwrap();
    let next = chat_next_request(
        &chat_next_turn(&chat["choices"][0]["message"], "gpt-5.5"),
        &kept,
        R,
    );
    assert_eq!(next["include"], json!(["reasoning.encrypted_content"]));
    let items = next["input"].as_array().unwrap();
    let at = items.iter().position(|i| i["type"] == "reasoning").unwrap();
    for key in ["id", "summary", "encrypted_content"] {
        assert_eq!(items[at][key], reasoning[key], "{key}: {next}");
    }
    assert_eq!(items[at + 1]["type"], "function_call", "{next}");
}

fn gemini_next_request(
    reply: &Value,
    kept: &[kaeso_codecs::continuity::CarriedReasoning],
    target: DialectId,
) -> Value {
    use kaeso_codecs::continuity::{restore_reasoning, tool_calls_missing_reasoning};
    use kaeso_codecs::gemini::GeminiAction;
    let model = reply["candidates"][0]["content"].clone();
    let responses: Vec<Value> = model["parts"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|p| p.get("functionCall"))
        .map(|c| json!({"functionResponse": {"id": c["id"], "name": c["name"], "response": {"output": "sunny"}}}))
        .collect();
    let body = json!({
        "contents": [
            {"role": "user", "parts": [{"text": "Weather?"}]},
            model,
            {"role": "user", "parts": responses}
        ],
        "tools": [{"functionDeclarations": [{"name": "get_weather", "parametersJsonSchema": {"type": "object"}}]}],
        "generationConfig": {"maxOutputTokens": 4096, "thinkingConfig": {"thinkingLevel": "MEDIUM"}}
    });
    let mut req = dispatch::decode_gemini_request(
        "gpt-5.5",
        GeminiAction::GenerateContent,
        &serde_json::to_vec(&body).unwrap(),
        &HeaderList::new(),
    )
    .unwrap();
    let Request::Generate(r) = &mut req else {
        panic!()
    };
    let missing = tool_calls_missing_reasoning(r);
    let found: Vec<_> = kept
        .iter()
        .filter(|k| missing.contains(&k.tool_call_id))
        .cloned()
        .collect();
    assert!(restore_reasoning(r, &found) > 0, "nothing restored");
    let mut ctx = EgressCtx::new(&req).with_provider(provider(target));
    dispatch::check(target, &req, &ctx).unwrap();
    let enc = dispatch::encode_request(target, &req, &mut ctx).unwrap();
    serde_json::from_slice(&enc.body).unwrap()
}

#[test]
fn a_gemini_app_keeps_openai_reasoning_through_the_gateway() {
    use kaeso_codecs::continuity::reasoning_for_tool_calls;
    let mut response: Value =
        serde_json::from_slice(&fixture(R, "responses", "reasoning-encrypted.json")).unwrap();
    let reasoning = response["output"][0].clone();
    response["output"] = json!([reasoning, {"id": "fc_1", "type": "function_call",
        "status": "completed", "call_id": "call_1", "name": "get_weather",
        "arguments": "{\"city\":\"Paris\"}"}]);
    let body = serde_json::to_vec(&response).unwrap();
    let ctx = EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off).with_provider("openai");
    let reply = dispatch::decode_response(R, 200, &HeaderList::new(), &body, &ctx).unwrap();
    let kaeso_kpp::Reply::Generate(resp) = &reply else {
        panic!()
    };
    let kept = reasoning_for_tool_calls(&resp.blocks);
    assert_eq!(kept.len(), 1);
    let enc = EncodeCtx::new(RequestKind::Generate, StreamMode::Off).with_created_at(1);
    let gemini: Value = serde_json::from_slice(
        &dispatch::encode_response(DialectId::Gemini, &reply, &enc).unwrap(),
    )
    .unwrap();
    assert!(
        !gemini.to_string().contains("encrypted"),
        "a Gemini app gets no blob: {gemini}"
    );
    let call = &gemini["candidates"][0]["content"]["parts"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|p| p.get("functionCall"))
        .unwrap();
    assert_eq!(call["id"], "call_1");
    let next = gemini_next_request(&gemini, &kept, R);
    let items = next["input"].as_array().unwrap();
    let at = items.iter().position(|i| i["type"] == "reasoning").unwrap();
    for key in ["id", "summary", "encrypted_content"] {
        assert_eq!(items[at][key], reasoning[key], "{key}: {next}");
    }
    assert_eq!(items[at + 1]["type"], "function_call", "{next}");
    assert_eq!(items[at + 1]["call_id"], "call_1", "{next}");
}

#[test]
fn a_gemini_app_keeps_claude_thinking_through_the_gateway() {
    use kaeso_codecs::continuity::reasoning_for_tool_calls;
    let original = fixture(A, "responses", "thinking-interleaved-tools.json");
    let ctx =
        EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off).with_provider("anthropic");
    let reply = dispatch::decode_response(A, 200, &HeaderList::new(), &original, &ctx).unwrap();
    let kaeso_kpp::Reply::Generate(resp) = &reply else {
        panic!()
    };
    let kept = reasoning_for_tool_calls(&resp.blocks);
    assert_eq!(kept.len(), 1);
    let enc = EncodeCtx::new(RequestKind::Generate, StreamMode::Off).with_created_at(1);
    let gemini: Value = serde_json::from_slice(
        &dispatch::encode_response(DialectId::Gemini, &reply, &enc).unwrap(),
    )
    .unwrap();
    assert!(!gemini.to_string().contains("EqEvMLy0"), "{gemini}");
    let next = gemini_next_request(&gemini, &kept, A);
    let want = anthropic_reasoning(&original);
    let content = next["messages"][1]["content"].as_array().unwrap();
    assert_eq!(content[..want.len()], want[..], "{next}");
    assert_eq!(content.last().unwrap()["type"], "tool_use", "{next}");
}

const BINDING_BETA: &str = "thinking-binding-controls-2026-08-01";

fn drop_block() -> Value {
    json!({"prefix_mismatch_behavior": "drop_block"})
}

fn carried_claude_thinking() -> (Value, Vec<kaeso_codecs::continuity::CarriedReasoning>) {
    use kaeso_codecs::continuity::reasoning_for_tool_calls;
    let original = fixture(A, "responses", "thinking-redacted.json");
    let ctx =
        EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off).with_provider("anthropic");
    let reply = dispatch::decode_response(A, 200, &HeaderList::new(), &original, &ctx).unwrap();
    let kaeso_kpp::Reply::Generate(resp) = &reply else {
        panic!()
    };
    let enc = EncodeCtx::new(RequestKind::Generate, StreamMode::Off).with_created_at(1);
    let chat: Value = serde_json::from_slice(
        &dispatch::encode_response(DialectId::OpenAiChat, &reply, &enc).unwrap(),
    )
    .unwrap();
    (
        chat["choices"][0]["message"].clone(),
        reasoning_for_tool_calls(&resp.blocks),
    )
}

fn binding_ctx(
    body: &Value,
    kept: &[kaeso_codecs::continuity::CarriedReasoning],
) -> (Value, HeaderList) {
    use kaeso_codecs::continuity::{restore_reasoning, tool_calls_missing_reasoning};
    let mut req = dispatch::decode_request(
        DialectId::OpenAiChat,
        RequestKind::Generate,
        &serde_json::to_vec(body).unwrap(),
        &HeaderList::new(),
    )
    .unwrap();
    let Request::Generate(r) = &mut req else {
        panic!()
    };
    let missing = tool_calls_missing_reasoning(r);
    let found: Vec<_> = kept
        .iter()
        .filter(|k| missing.contains(&k.tool_call_id))
        .cloned()
        .collect();
    restore_reasoning(r, &found);
    let mut ctx = EgressCtx::new(&req)
        .with_provider("anthropic")
        .with_adaptive_thinking(true)
        .with_thinking_binding(true);
    dispatch::check(A, &req, &ctx).unwrap();
    let enc = dispatch::encode_request(A, &req, &mut ctx).unwrap();
    (serde_json::from_slice(&enc.body).unwrap(), enc.headers)
}

fn thinking_sent(body: &Value) -> bool {
    body["messages"][1]["content"][0]["type"] == "thinking"
}

#[test]
fn rebuilt_claude_thinking_is_bound_to_be_dropped_when_its_conversation_changed() {
    let (message, kept) = carried_claude_thinking();
    let (body, headers) = binding_ctx(&chat_next_turn(&message, "claude-sonnet-5-5"), &kept);
    assert!(thinking_sent(&body), "{body}");
    assert_eq!(body["thinking"]["type"], "adaptive", "{body}");
    assert_eq!(body["thinking"]["block_binding"], drop_block(), "{body}");
    assert_eq!(headers.get("anthropic-beta"), Some(BINDING_BETA));

    let original = fixture(A, "responses", "thinking-redacted.json");
    let response = reply_for_app(A, &original, R);
    let next = responses_next_turn(&response["output"]);
    let req = dispatch::decode_request(
        R,
        RequestKind::Generate,
        &serde_json::to_vec(&next).unwrap(),
        &HeaderList::new(),
    )
    .unwrap();
    let mut ctx = EgressCtx::new(&req)
        .with_provider("anthropic")
        .with_adaptive_thinking(true)
        .with_thinking_binding(true);
    let enc = dispatch::encode_request(A, &req, &mut ctx).unwrap();
    let body: Value = serde_json::from_slice(&enc.body).unwrap();
    assert_eq!(body["thinking"]["block_binding"], drop_block(), "{body}");
    assert_eq!(enc.headers.get("anthropic-beta"), Some(BINDING_BETA));
}

#[test]
fn thinking_kaeso_adds_for_the_binding_goes_out_without_sampling_settings() {
    let (message, kept) = carried_claude_thinking();
    let mut next = chat_next_turn(&message, "claude-sonnet-5-5");
    let next = next.as_object_mut().unwrap();
    next.remove("reasoning_effort");
    next.insert("temperature".into(), json!(0.2));
    next.insert("top_p".into(), json!(0.5));
    let (body, _) = binding_ctx(&Value::Object(next.clone()), &kept);
    assert_eq!(
        body["thinking"],
        json!({"type": "adaptive", "block_binding": drop_block()}),
        "{body}"
    );
    assert!(
        body.get("temperature").is_none() && body.get("top_p").is_none(),
        "{body}"
    );
}

#[test]
fn the_binding_does_not_depend_on_whether_the_last_tool_turn_thought() {
    let (message, kept) = carried_claude_thinking();
    let mut next = chat_next_turn(&message, "claude-sonnet-5-5");
    next.as_object_mut().unwrap().remove("reasoning_effort");
    let messages = next["messages"].as_array_mut().unwrap();
    messages.push(
        json!({"role": "assistant", "content": "", "tool_calls": [{"id": "call_late",
        "type": "function", "function": {"name": "get_weather", "arguments": "{}"}}]}),
    );
    messages.push(json!({"role": "tool", "tool_call_id": "call_late", "content": "rain"}));
    let (body, headers) = binding_ctx(&next, &kept);
    assert!(thinking_sent(&body), "{body}");
    assert_eq!(body["thinking"]["block_binding"], drop_block(), "{body}");
    assert_eq!(headers.get("anthropic-beta"), Some(BINDING_BETA));
}

#[test]
fn rebuilt_thinking_that_cannot_be_bound_is_left_out() {
    let (message, kept) = carried_claude_thinking();
    let mut off = chat_next_turn(&message, "claude-sonnet-5-5");
    off["reasoning_effort"] = json!("none");
    let mut forced = chat_next_turn(&message, "claude-sonnet-5-5");
    forced.as_object_mut().unwrap().remove("reasoning_effort");
    forced["tool_choice"] = json!("required");
    for next in [off, forced] {
        let (body, headers) = binding_ctx(&next, &kept);
        assert!(!thinking_sent(&body), "{body}");
        assert!(body.get("thinking").is_none(), "{body}");
        assert_eq!(headers.get("anthropic-beta"), None);
        assert_eq!(
            body["messages"][1]["content"][0]["type"], "tool_use",
            "{body}"
        );
    }
}

#[test]
fn enabled_thinking_goes_with_the_rebuilt_blocks_it_needs_on_a_tool_continuation() {
    let (message, kept) = carried_claude_thinking();
    let mut next = chat_next_turn(&message, "claude-sonnet-5-5");
    next.as_object_mut().unwrap().remove("reasoning_effort");
    let mut req = dispatch::decode_request(
        DialectId::OpenAiChat,
        RequestKind::Generate,
        &serde_json::to_vec(&next).unwrap(),
        &HeaderList::new(),
    )
    .unwrap();
    let Request::Generate(r) = &mut req else {
        panic!()
    };
    let mut budget = kaeso_kpp::ReasoningConfig::default();
    budget.budget_tokens = Some(2048);
    budget.extras = kaeso_kpp::Extras::new(DialectId::OpenAiChat);
    r.reasoning = Some(budget);
    let missing = kaeso_codecs::continuity::tool_calls_missing_reasoning(r);
    let found: Vec<_> = kept
        .iter()
        .filter(|k| missing.contains(&k.tool_call_id))
        .cloned()
        .collect();
    assert!(kaeso_codecs::continuity::restore_reasoning(r, &found) > 0);
    let mut ctx = EgressCtx::new(&req)
        .with_provider("anthropic")
        .with_thinking_binding(true);
    let enc = dispatch::encode_request(A, &req, &mut ctx).unwrap();
    let body: Value = serde_json::from_slice(&enc.body).unwrap();
    assert!(!thinking_sent(&body), "{body}");
    assert!(body.get("thinking").is_none(), "{body}");
    assert_eq!(enc.headers.get("anthropic-beta"), None);
}

#[test]
fn models_that_do_not_check_the_binding_get_rebuilt_thinking_as_before() {
    let (message, kept) = carried_claude_thinking();
    let (body, headers) = chat_next_encoded(
        &chat_next_turn(&message, "claude-haiku-4-5"),
        &kept,
        A,
        Some(false),
    );
    assert!(thinking_sent(&body), "{body}");
    assert_eq!(body["thinking"]["type"], "enabled", "{body}");
    assert!(body["thinking"].get("block_binding").is_none(), "{body}");
    assert_eq!(headers.get("anthropic-beta"), None);
}

#[test]
fn anthropic_apps_and_requests_without_claude_thinking_keep_their_thinking_setting() {
    for name in [
        "thinking-interleaved-tools",
        "thinking-redacted-replay",
        "thinking-adaptive-interleaved-tools",
        "grok-build-tui-model-switch",
    ] {
        let body = fixture(A, "requests", &format!("{name}.json"));
        let req =
            dispatch::decode_request(A, RequestKind::Generate, &body, &HeaderList::new()).unwrap();
        let mut ctx = EgressCtx::new(&req)
            .with_provider("anthropic")
            .with_thinking_binding(true);
        let enc = dispatch::encode_request(A, &req, &mut ctx).unwrap();
        let sent: Value = serde_json::from_slice(&enc.body).unwrap();
        let original: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(sent["thinking"], original["thinking"], "{name}");
        assert_eq!(enc.headers.get("anthropic-beta"), None, "{name}");
    }

    let (message, _) = carried_claude_thinking();
    let (body, headers) = binding_ctx(&chat_next_turn(&message, "claude-sonnet-5-5"), &[]);
    assert!(body["thinking"].get("block_binding").is_none(), "{body}");
    assert_eq!(headers.get("anthropic-beta"), None);
}

const SIGNATURE: &str = "EqQBCkYIBxgCKkBsaWtlLWEtcmVhbC1zaWduYXR1cmUtYnV0LW1hZGUtdXA=";

fn tools() -> Value {
    json!([
        {"name": "run_terminal_command", "description": "Run a shell command.",
         "input_schema": {"type": "object", "properties": {"command": {"type": "string"}}}},
        {"name": "search_replace", "description": "Replace text in a file.",
         "input_schema": {"type": "object", "properties": {"path": {"type": "string"}}}}
    ])
}

// The shape of the Grok Build TUI's side request after a few turns on Claude: the whole
// conversation, Claude's signed thinking in it, the app's thinking settings, and no `tools`.
fn side_request(tools: Option<Value>, thinking: Option<Value>) -> Value {
    let mut body = json!({
        "model": "claude-sonnet-5-5",
        "max_tokens": 128000,
        "stream": true,
        "system": [{"type": "text", "text": "You are a coding agent in the user's repository."}],
        "messages": [
            {"role": "user", "content": [{"type": "text", "text": "Find why the discount test fails."}]},
            {"role": "assistant", "content": [{"type": "tool_use", "id": "toolu_01A",
                "name": "run_terminal_command", "input": {"command": "python -m unittest"}}]},
            {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "toolu_01A",
                "content": "FAILED (failures=1)"}]},
            {"role": "assistant", "content": [
                {"type": "thinking", "thinking": "The loop stops one item short.", "signature": SIGNATURE},
                {"type": "text", "text": "The loop in `discount` skips the last item."}]},
            {"role": "user", "content": [{"type": "text", "text": "Fix it."}]},
            {"role": "assistant", "content": [{"type": "tool_use", "id": "toolu_01B",
                "name": "search_replace", "input": {"path": "shop.py"}}]},
            {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "toolu_01B",
                "content": "ok"}]},
            {"role": "assistant", "content": [{"type": "text", "text": "Fixed; the tests pass."}]},
            {"role": "user", "content": [{"type": "text", "text": "Summarize this session in one paragraph."}]}
        ]
    });
    if let Some(tools) = tools {
        body["tools"] = tools;
    }
    if let Some(thinking) = thinking {
        body["thinking"] = thinking;
        body["output_config"] = json!({"effort": "medium"});
    }
    body
}

fn adaptive() -> Value {
    json!({"type": "adaptive", "display": "summarized"})
}

fn sent_to_claude(
    body: &Value,
    kind: RequestKind,
    headers: HeaderList,
) -> (Value, HeaderList, EgressCtx) {
    let req =
        dispatch::decode_request(A, kind, &serde_json::to_vec(body).unwrap(), &headers).unwrap();
    let mut ctx = EgressCtx::new(&req)
        .with_provider("anthropic")
        .with_adaptive_thinking(true)
        .with_thinking_binding(true);
    let enc = dispatch::encode_request(A, &req, &mut ctx).unwrap();
    (serde_json::from_slice(&enc.body).unwrap(), enc.headers, ctx)
}

fn sent_thinking_blocks(body: &Value) -> usize {
    body["messages"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|m| m["content"].as_array().cloned().unwrap_or_default())
        .filter(|b| b["type"] == "thinking")
        .count()
}

#[test]
fn an_anthropic_app_that_leaves_out_its_tools_has_claude_drop_the_thinking_they_bound() {
    for kind in [RequestKind::Generate, RequestKind::CountTokens] {
        let mut body = side_request(None, Some(adaptive()));
        if kind == RequestKind::CountTokens {
            for field in ["max_tokens", "stream"] {
                body.as_object_mut().unwrap().remove(field);
            }
        }
        let (sent, headers, ctx) = sent_to_claude(&body, kind, HeaderList::new());
        assert_eq!(
            sent["thinking"],
            json!({"type": "adaptive", "display": "summarized", "block_binding": drop_block()}),
            "{sent}"
        );
        assert_eq!(
            headers.get("anthropic-beta"),
            Some(BINDING_BETA),
            "{kind:?}"
        );
        assert_eq!(sent["messages"], body["messages"], "{kind:?}");
        assert!(sent.get("tools").is_none(), "{sent}");
        assert_eq!(ctx.adapted, ["thinking"], "{kind:?}");
        assert!(ctx.left_out.is_empty(), "{:?}", ctx.left_out);
    }

    let mut fewer = tools();
    fewer.as_array_mut().unwrap().pop();
    let (sent, headers, _) = sent_to_claude(
        &side_request(Some(fewer), Some(adaptive())),
        RequestKind::Generate,
        HeaderList::new(),
    );
    assert_eq!(sent["thinking"]["block_binding"], drop_block(), "{sent}");
    assert_eq!(headers.get("anthropic-beta"), Some(BINDING_BETA));
}

#[test]
fn an_anthropic_app_that_keeps_its_tools_sends_its_thinking_as_written() {
    let mut more = tools();
    more.as_array_mut()
        .unwrap()
        .push(json!({"name": "web_search", "type": "web_search_20250305"}));
    for tools in [tools(), more] {
        let body = side_request(Some(tools), Some(adaptive()));
        let (sent, headers, ctx) = sent_to_claude(&body, RequestKind::Generate, HeaderList::new());
        assert_eq!(sent["thinking"], adaptive(), "{sent}");
        assert_eq!(headers.get("anthropic-beta"), None);
        assert!(ctx.adapted.is_empty(), "{:?}", ctx.adapted);
    }

    let mut inline = side_request(None, Some(adaptive()));
    let messages = inline["messages"].as_array_mut().unwrap();
    let defined: Vec<Value> = tools()
        .as_array()
        .unwrap()
        .iter()
        .map(|definition| {
            json!({"type": "tool_addition",
                "tool": {"type": "tool_definition", "definition": definition}})
        })
        .collect();
    messages.insert(1, json!({"role": "system", "content": defined}));
    let (sent, headers, _) = sent_to_claude(&inline, RequestKind::Generate, HeaderList::new());
    assert_eq!(sent["thinking"], adaptive(), "{sent}");
    assert_eq!(headers.get("anthropic-beta"), None);
}

#[test]
fn an_anthropic_apps_own_binding_and_beta_are_kept() {
    let mut chose = adaptive();
    chose["block_binding"] = json!({"prefix_mismatch_behavior": "error"});
    let beta = format!("{BINDING_BETA},interleaved-thinking-2025-05-14");
    let headers = HeaderList::new().with("anthropic-beta", beta.clone());
    let (sent, sent_headers, ctx) = sent_to_claude(
        &side_request(None, Some(chose.clone())),
        RequestKind::Generate,
        headers.clone(),
    );
    assert_eq!(sent["thinking"], chose, "{sent}");
    assert_eq!(sent_headers.get("anthropic-beta"), Some(beta.as_str()));
    assert!(ctx.adapted.is_empty(), "{:?}", ctx.adapted);

    let (sent, sent_headers, _) = sent_to_claude(
        &side_request(None, Some(adaptive())),
        RequestKind::Generate,
        headers,
    );
    assert_eq!(sent["thinking"]["block_binding"], drop_block(), "{sent}");
    assert_eq!(sent_headers.get("anthropic-beta"), Some(beta.as_str()));
}

#[test]
fn an_anthropic_app_without_thinking_settings_gets_adaptive_thinking_with_the_binding() {
    let mut body = side_request(None, None);
    body["temperature"] = json!(0.2);
    let (sent, headers, ctx) = sent_to_claude(&body, RequestKind::Generate, HeaderList::new());
    assert_eq!(
        sent["thinking"],
        json!({"type": "adaptive", "block_binding": drop_block()}),
        "{sent}"
    );
    assert!(sent.get("temperature").is_none(), "{sent}");
    assert_eq!(headers.get("anthropic-beta"), Some(BINDING_BETA));
    assert_eq!(ctx.adapted, ["thinking"]);
    assert_eq!(ctx.left_out, ["temperature"]);
    assert_eq!(sent_thinking_blocks(&sent), 1, "{sent}");
}

#[test]
fn thinking_that_cannot_take_the_binding_leaves_the_apps_signed_thinking_out() {
    let mut forced = side_request(None, None);
    forced["tools"] = json!([{"name": "session_title", "input_schema": {"type": "object"}}]);
    forced["tool_choice"] = json!({"type": "tool", "name": "session_title"});
    for body in [
        side_request(None, Some(json!({"type": "disabled"}))),
        forced,
    ] {
        let (sent, headers, ctx) = sent_to_claude(&body, RequestKind::Generate, HeaderList::new());
        assert_eq!(sent_thinking_blocks(&sent), 0, "{sent}");
        assert_eq!(sent["thinking"], body["thinking"], "{sent}");
        assert_eq!(headers.get("anthropic-beta"), None);
        assert_eq!(ctx.left_out, ["messages[3].content[0]"]);
        assert_eq!(
            sent["messages"][3]["content"],
            json!([{"type": "text", "text": "The loop in `discount` skips the last item."}])
        );
    }
}

#[test]
fn models_that_do_not_check_the_binding_get_an_anthropic_apps_thinking_as_written() {
    let body = side_request(None, Some(adaptive()));
    let req = dispatch::decode_request(
        A,
        RequestKind::Generate,
        &serde_json::to_vec(&body).unwrap(),
        &HeaderList::new(),
    )
    .unwrap();
    for ctx in [
        EgressCtx::new(&req).with_provider("amazon-bedrock"),
        EgressCtx::new(&req)
            .with_provider("anthropic")
            .with_thinking_binding(false),
    ] {
        let mut ctx = ctx;
        let enc = dispatch::encode_request(A, &req, &mut ctx).unwrap();
        let sent: Value = serde_json::from_slice(&enc.body).unwrap();
        assert_eq!(sent["thinking"], adaptive(), "{sent}");
        assert_eq!(enc.headers.get("anthropic-beta"), None);
    }
}

#[test]
fn a_reply_that_reports_a_dropped_block_reaches_every_app() {
    let original = fixture(A, "responses", "thinking-dropped-block.json");
    let chat = reply_for_app(A, &original, DialectId::OpenAiChat);
    assert_eq!(
        chat["choices"][0]["message"]["content"],
        "proof.txt contains OK."
    );
    assert!(chat.get("input_transformations").is_none(), "{chat}");
    let responses = reply_for_app(A, &original, R);
    assert_eq!(responses["status"], "completed", "{responses}");
}

#[test]
fn qwen_code_turns_get_claude_thinking_back_only_where_claude_wrote_it() {
    use kaeso_codecs::continuity::{CarriedReasoning, restore_reasoning};
    let body: Value = serde_json::from_slice(&fixture(
        DialectId::OpenAiChat,
        "requests",
        "qwen-code-tool-loop.json",
    ))
    .unwrap();
    let write = "toolu_01L2nFMSBTMgp3v3ZF3Y1t1E";
    let read = "toolu_01RVmKP3fRAvjjbjhPBio6BY";
    let thinking = |text: &str| {
        let origin = kaeso_kpp::Origin::new(A).with_provider("anthropic");
        let mut block = kaeso_kpp::ReasoningBlock::new(origin.clone());
        block.text.push(text.into());
        block.opaque.push(kaeso_kpp::Opaque::new(
            origin,
            kaeso_kpp::OpaqueKind::AnthropicThinkingSignature,
            format!("sig-{text}"),
        ));
        block
    };
    let kept = [
        CarriedReasoning::new(write, vec![thinking("write")]).with_turn_calls(vec![write.into()]),
        CarriedReasoning::new(read, vec![thinking("read")]).with_turn_calls(vec![read.into()]),
    ];
    let restored = |body: &Value| {
        let mut req = dispatch::decode_request(
            DialectId::OpenAiChat,
            RequestKind::Generate,
            &serde_json::to_vec(body).unwrap(),
            &HeaderList::new(),
        )
        .unwrap();
        let Request::Generate(r) = &mut req else {
            panic!()
        };
        let n = restore_reasoning(r, &kept);
        (n, req)
    };
    let (n, req) = restored(&body);
    assert_eq!(n, 2);
    let mut ctx = EgressCtx::new(&req)
        .with_provider("anthropic")
        .with_thinking_binding(true);
    let enc = dispatch::encode_request(A, &req, &mut ctx).unwrap();
    let sent: Value = serde_json::from_slice(&enc.body).unwrap();
    for (i, text) in [(1, "write"), (3, "read")] {
        assert_eq!(
            sent["messages"][i]["content"][0]["thinking"], text,
            "{sent}"
        );
        assert_eq!(
            sent["messages"][i]["content"][1]["type"], "tool_use",
            "{sent}"
        );
    }

    let mut merged = body.clone();
    let messages = merged["messages"].as_array_mut().unwrap();
    let second = messages[4]["tool_calls"][0].clone();
    messages[2]["tool_calls"]
        .as_array_mut()
        .unwrap()
        .push(second);
    messages.remove(4);
    let (n, _) = restored(&merged);
    assert_eq!(n, 0, "a turn the app merged gets no thinking back");
}

#[test]
fn a_model_without_adaptive_thinking_gets_no_binding_whatever_its_catalogue_says() {
    let (message, kept) = carried_claude_thinking();
    let effort = chat_next_turn(&message, "claude-sonnet-5-5");
    let mut req = dispatch::decode_request(
        DialectId::OpenAiChat,
        RequestKind::Generate,
        &serde_json::to_vec(&effort).unwrap(),
        &HeaderList::new(),
    )
    .unwrap();
    let Request::Generate(r) = &mut req else {
        panic!()
    };
    let missing = kaeso_codecs::continuity::tool_calls_missing_reasoning(r);
    let found: Vec<_> = kept
        .iter()
        .filter(|k| missing.contains(&k.tool_call_id))
        .cloned()
        .collect();
    kaeso_codecs::continuity::restore_reasoning(r, &found);
    let mut ctx = EgressCtx::new(&req)
        .with_provider("anthropic")
        .with_adaptive_thinking(false)
        .with_thinking_binding(true);
    let enc = dispatch::encode_request(A, &req, &mut ctx).unwrap();
    let body: Value = serde_json::from_slice(&enc.body).unwrap();
    assert!(thinking_sent(&body), "{body}");
    assert_eq!(body["thinking"]["type"], "enabled", "{body}");
    assert!(body["thinking"].get("block_binding").is_none(), "{body}");
    assert_eq!(enc.headers.get("anthropic-beta"), None);
}

#[test]
fn token_counts_that_replay_claude_thinking_go_out_unbound() {
    let original = fixture(A, "responses", "thinking-redacted.json");
    let response = reply_for_app(A, &original, R);
    let mut next = responses_next_turn(&response["output"]);
    next.as_object_mut().unwrap().remove("max_output_tokens");
    let req = dispatch::decode_request(
        R,
        RequestKind::CountTokens,
        &serde_json::to_vec(&next).unwrap(),
        &HeaderList::new(),
    )
    .unwrap();
    let mut ctx = EgressCtx::new(&req)
        .with_provider("anthropic")
        .with_adaptive_thinking(true)
        .with_thinking_binding(true);
    let enc = dispatch::encode_request(A, &req, &mut ctx).unwrap();
    let body: Value = serde_json::from_slice(&enc.body).unwrap();
    assert_eq!(
        body["messages"][1]["content"][0]["type"], "thinking",
        "{body}"
    );
    assert!(
        body.get("thinking")
            .is_none_or(|t| t.get("block_binding").is_none()),
        "{body}"
    );
    assert_eq!(enc.headers.get("anthropic-beta"), None);
}
