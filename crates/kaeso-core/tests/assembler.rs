#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use kaeso_codecs::{EgressCtx, EncodeCtx, HeaderList, dispatch};
use kaeso_core::assembler::Assembler;
use kaeso_kpp::{Block, DialectId, RequestKind, Response, StreamEvent, StreamMode};
use serde_json::{Value, json};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../kaeso-codecs/fixtures")
}

fn provider(d: DialectId) -> &'static str {
    match d {
        DialectId::AnthropicMessages => "anthropic",
        _ => "openai",
    }
}

fn ctx(d: DialectId, stream: bool) -> EgressCtx {
    let mode = if stream {
        StreamMode::on(true)
    } else {
        StreamMode::Off
    };
    EgressCtx::for_kind(RequestKind::Generate, mode).with_provider(provider(d))
}

fn assemble(d: DialectId, sse: &[u8]) -> kaeso_core::assembler::Assembled {
    assemble_with(Assembler::new(d), d, sse)
}

fn assemble_with(mut asm: Assembler, d: DialectId, sse: &[u8]) -> kaeso_core::assembler::Assembled {
    let mut decoder = dispatch::stream_decoder(d, &ctx(d, true)).unwrap();
    let mut events: Vec<StreamEvent> = Vec::new();
    for chunk in sse.chunks(97) {
        events.extend(decoder.feed(chunk));
    }
    events.extend(decoder.finish());
    for e in &events {
        asm.feed(e);
    }
    asm.finish()
}

fn project(r: &Response) -> Value {
    let blocks: Vec<Value> = r
        .blocks
        .iter()
        .filter(|b| !matches!(b, Block::Unknown(_)))
        .map(|b| match b {
            Block::Text(t) => json!({ "text": t.text, "citations": t.citations.len() }),
            Block::ToolCall(c) => json!({
                "tool": c.id, "name": c.name,
                "arguments": c.arguments.to_value().unwrap_or(Value::Null),
            }),
            Block::Reasoning(x) => json!({
                "reasoning": x.text.concat(),
                "summary": x.summary,
                "opaque": x.opaque.iter().map(|o| o.data.clone()).collect::<Vec<_>>(),
            }),
            Block::Refusal(x) => json!({ "refusal": x.text }),
            _ => json!("other"),
        })
        .collect();
    json!({
        "id": r.id,
        "model": r.model,
        "stop": serde_json::to_value(&r.stop).unwrap(),
        "usage": [r.usage.input_tokens, r.usage.output_tokens, r.usage.cache_read_tokens,
                  r.usage.cache_write_tokens, r.usage.reasoning_tokens],
        "blocks": blocks,
    })
}

#[test]
fn streams_assemble_to_their_paired_responses() {
    let root = fixtures();
    let mut compared = 0;
    let mut streams = 0;
    for d in [
        DialectId::AnthropicMessages,
        DialectId::OpenAiChat,
        DialectId::OpenAiResponses,
    ] {
        let dir = root.join(d.as_str());
        let Ok(entries) = std::fs::read_dir(dir.join("streams")) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("sse") {
                continue;
            }
            streams += 1;
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            let sse = std::fs::read(&path).unwrap();
            let assembled = assemble(d, &sse);
            assert!(
                assembled.complete || assembled.error.is_some(),
                "{d}/{name}: neither complete nor failed"
            );
            let response = dir.join("responses").join(format!("{name}.json"));
            let Ok(body) = std::fs::read(&response) else {
                continue;
            };
            let Ok(kaeso_kpp::Reply::Generate(expected)) =
                dispatch::decode_response(d, 200, &HeaderList::new(), &body, &ctx(d, false))
            else {
                continue;
            };
            let got = assembled
                .response
                .unwrap_or_else(|| panic!("{d}/{name}: no response"));
            let (mut a, mut b) = (project(&got), project(&expected));
            if got.id != expected.id {
                mask_ids(&mut a);
                mask_ids(&mut b);
            }
            assert_eq!(a, b, "{d}/{name}");
            compared += 1;
        }
    }
    eprintln!("{streams} streams, {compared} compared with their responses");
    assert!(streams >= 30, "only {streams} stream fixtures found");
    assert!(compared >= 10, "only {compared} paired fixtures compared");
}

#[test]
fn a_responses_stream_assembles_to_the_items_its_reply_has() {
    let d = DialectId::OpenAiResponses;
    let dir = fixtures().join(d.as_str());
    let sse = std::fs::read(dir.join("streams/recorded-web-search-stream.sse")).unwrap();
    let response = assemble(d, &sse).response.unwrap();
    let out = dispatch::encode_response(
        d,
        &kaeso_kpp::Reply::Generate(response),
        &EncodeCtx::new(RequestKind::Generate, StreamMode::Off),
    )
    .unwrap();
    let got: Value = serde_json::from_slice(&out).unwrap();
    let paired = std::fs::read(dir.join("responses/recorded-web-search.json")).unwrap();
    let want: Value = serde_json::from_slice(&paired).unwrap();
    let types = |v: &Value| -> Vec<Value> {
        v["output"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["type"].clone())
            .collect()
    };
    assert_eq!(types(&got), types(&want));
    let done = String::from_utf8(sse)
        .unwrap()
        .lines()
        .filter_map(|l| l.strip_prefix("data: "))
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .find(|e| {
            e["type"] == "response.output_item.done" && e["item"]["type"] == "web_search_call"
        })
        .unwrap();
    assert_eq!(got["output"][1], done["item"]);
}

#[test]
fn a_gathered_reply_counts_costs_and_says_what_its_events_do() {
    let d = DialectId::OpenAiResponses;
    let mut egress = ctx(d, true);
    egress.gathered = true;
    let mut compared = 0;
    for entry in std::fs::read_dir(fixtures().join(d.as_str()).join("streams")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("sse") {
            continue;
        }
        let sse = std::fs::read(&path).unwrap();
        let mut decoder = dispatch::stream_decoder(d, &egress).unwrap();
        decoder.feed(&sse);
        let Some(whole) = decoder.whole() else {
            continue;
        };
        let events = assemble(d, &sse).response.unwrap();
        let name = path.display();
        assert_eq!(whole.usage, events.usage, "{name}");
        // OpenAI may encrypt its reasoning anew for the last event.
        let told = |reply: &Response| {
            let mut told = project(reply);
            for block in told["blocks"].as_array_mut().unwrap() {
                if let Some(opaque) = block.get_mut("opaque") {
                    *opaque = opaque.as_array().unwrap().len().into();
                }
            }
            told
        };
        assert_eq!(told(&whole), told(&events), "{name}");
        let said = kaeso_core::agent_protection::reply_fingerprint;
        assert_eq!(said(&whole.blocks), said(&events.blocks), "{name}");
        compared += 1;
    }
    assert!(compared >= 15, "only {compared} streams compared");
}

#[test]
fn a_reply_kaeso_ends_has_nothing_of_the_streams_events() {
    let d = DialectId::OpenAiResponses;
    let dir = fixtures().join(d.as_str()).join("streams");
    for (name, output) in [
        ("plan-function-call-stream", "function_call"),
        ("function-call-added-arguments", "function_call"),
        ("recorded-text-basic-stream", "message"),
    ] {
        let sse = std::fs::read_to_string(dir.join(format!("{name}.sse"))).unwrap();
        // A call says whose tool it is, as OpenAI does in its events.
        let named = r#""name":"get_weather""#;
        let sse = sse.replace(named, &format!(r#"{named},"namespace":"weather""#));
        let asm = assemble_with(Assembler::new(d).without_events(), d, sse.as_bytes());
        let out = dispatch::encode_response(
            d,
            &kaeso_kpp::Reply::Generate(asm.response.unwrap()),
            &EncodeCtx::new(RequestKind::Generate, StreamMode::Off),
        )
        .unwrap();
        let got: Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(got["response"], Value::Null, "{name}");
        assert_eq!(got["output"].as_array().unwrap().len(), 1, "{name}: {got}");
        let item = &got["output"][0];
        assert_eq!(item["type"], output, "{name}");
        assert_eq!(item.get("namespace").is_some(), output == "function_call");
        for part in [item, &item["content"][0]] {
            for of_an_event in ["item", "part", "obfuscation", "sequence_number"] {
                assert_eq!(part[of_an_event], Value::Null, "{name}: {got}");
            }
        }
    }
}

#[test]
fn an_outline_keeps_everything_but_the_blocks() {
    let root = fixtures();
    let mut seen = 0;
    for d in [
        DialectId::AnthropicMessages,
        DialectId::OpenAiChat,
        DialectId::OpenAiResponses,
    ] {
        let Ok(entries) = std::fs::read_dir(root.join(d.as_str()).join("streams")) else {
            continue;
        };
        for path in entries.flatten().map(|e| e.path()) {
            if path.extension().and_then(|e| e.to_str()) != Some("sse") {
                continue;
            }
            let sse = std::fs::read(&path).unwrap();
            for cut in [sse.len(), sse.len() / 2] {
                let full = assemble(d, &sse[..cut]);
                let outline = assemble_with(Assembler::without_blocks(d), d, &sse[..cut]);
                let expected = full.response.map(|mut r| {
                    r.blocks.clear();
                    r
                });
                assert_eq!(outline.response, expected, "{}", path.display());
                assert_eq!(outline.complete, full.complete, "{}", path.display());
                assert_eq!(outline.error, full.error, "{}", path.display());
                seen += 1;
            }
        }
    }
    assert!(seen >= 60, "only {seen} streams compared");
}

#[test]
fn a_stream_cut_off_keeps_what_arrived() {
    let root = fixtures();
    let sse = std::fs::read(root.join("anthropic_messages/streams/text-simple.sse")).unwrap();
    let half = &sse[..sse.len() / 2];
    let assembled = assemble(DialectId::AnthropicMessages, half);
    assert!(!assembled.complete);
    assert!(assembled.error.is_some());
    let r = assembled.response.unwrap();
    assert!(!r.id.is_empty());
    assert!(assembled_usage_is_known(&r));
}

fn mask_ids(v: &mut Value) {
    v["id"] = json!("*");
    for b in v["blocks"].as_array_mut().into_iter().flatten() {
        if b.get("tool").is_some() {
            b["tool"] = json!("*");
        }
    }
}

fn assembled_usage_is_known(r: &Response) -> bool {
    r.usage.input_tokens > 0
}

#[test]
fn streamed_reasoning_of_chat_providers_is_logged_as_one_reasoning_block() {
    let cases = [
        ("alibaba", "recorded-thinking-stream"),
        ("cerebras", "recorded-stream"),
        ("cerebras", "recorded-stream-json-object"),
        ("cerebras", "recorded-stream-reasoning"),
        ("cerebras", "recorded-stream-tools"),
        ("deepseek", "recorded-thinking-stream"),
        ("deepseek", "recorded-thinking-tools-stream"),
        ("groq", "recorded-stream-doc"),
        ("groq", "recorded-stream-reasoning-parsed"),
        ("moonshotai", "recorded-reasoning-stream"),
        ("moonshotai", "recorded-reasoning-tools-stream"),
        ("ollama-cloud", "recorded-reasoning-stream"),
        ("ollama-cloud", "recorded-reasoning-tools-stream"),
        ("openrouter", "recorded-free-reasoning-stream"),
        ("togetherai", "recorded-reasoning-stream"),
        ("xai", "recorded-reasoning-content-stream"),
    ];
    for (id, name) in cases {
        let path = fixtures().join(format!("openai_chat/providers/{id}/streams/{name}.sse"));
        let sse = std::fs::read(&path).unwrap();
        let profile = kaeso_core::provider::provider(id).unwrap().chat;
        let ctx = EgressCtx::for_kind(RequestKind::Generate, StreamMode::on(true))
            .with_provider(id)
            .with_chat_profile(profile);
        let mut decoder = dispatch::stream_decoder(DialectId::OpenAiChat, &ctx).unwrap();
        let mut asm = Assembler::new(DialectId::OpenAiChat);
        for chunk in sse.chunks(97) {
            for e in decoder.feed(chunk) {
                asm.feed(&e);
            }
        }
        for e in decoder.finish() {
            asm.feed(&e);
        }
        let reply = asm.finish().response.unwrap();
        let unknown: Vec<&Block> = reply
            .blocks
            .iter()
            .filter(|b| matches!(b, Block::Unknown(_)))
            .collect();
        assert!(unknown.is_empty(), "{id}/{name}: {unknown:?}");
        assert!(
            matches!(&reply.blocks[0], Block::Reasoning(r) if !r.text.concat().is_empty()),
            "{id}/{name}: {:?}",
            reply.blocks
        );
        let reasoning = reply
            .blocks
            .iter()
            .filter(|b| matches!(b, Block::Reasoning(_)))
            .count();
        assert_eq!(reasoning, 1, "{id}/{name}");
    }
}

#[test]
fn tool_calls_are_counted_whether_or_not_blocks_are_kept() {
    let root = fixtures();
    let mut with_calls = 0;
    for d in [
        DialectId::AnthropicMessages,
        DialectId::OpenAiChat,
        DialectId::OpenAiResponses,
    ] {
        let Ok(entries) = std::fs::read_dir(root.join(d.as_str()).join("streams")) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("sse") {
                continue;
            }
            let sse = std::fs::read(&path).unwrap();
            let kept = assemble(d, &sse);
            let blocks = kept.response.as_ref().map_or(0, |r| {
                r.blocks
                    .iter()
                    .filter(|b| matches!(b, Block::ToolCall(_)))
                    .count()
            });
            let counted = assemble_with(Assembler::without_blocks(d), d, &sse);
            assert_eq!(kept.tool_calls as usize, blocks, "{}", path.display());
            assert_eq!(counted.tool_calls, kept.tool_calls, "{}", path.display());
            with_calls += usize::from(blocks > 0);
        }
    }
    assert!(with_calls >= 3, "only {with_calls} streams with tool calls");
}

#[test]
fn a_streamed_reply_says_what_the_whole_reply_says() {
    let root = fixtures();
    let mut compared = 0;
    for d in [
        DialectId::AnthropicMessages,
        DialectId::OpenAiChat,
        DialectId::OpenAiResponses,
    ] {
        let Ok(entries) = std::fs::read_dir(root.join(d.as_str()).join("streams")) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("sse") {
                continue;
            }
            let sse = std::fs::read(&path).unwrap();
            let kept = assemble(d, &sse);
            let Some(response) = kept.response.as_ref() else {
                continue;
            };
            let blocks = kaeso_core::agent_protection::reply_fingerprint(&response.blocks);
            let streamed = assemble_with(Assembler::without_blocks(d).fingerprinting(), d, &sse);
            assert_eq!(streamed.said, Some(blocks), "{}", path.display());
            compared += usize::from(blocks.is_some());
        }
    }
    assert!(compared >= 10, "only {compared} streams compared");
    assert_eq!(assemble(DialectId::AnthropicMessages, b"").said, None);
}
