use super::streams::{accumulate, encode_stream};
use super::*;
use crate::continuity::{REASONING_BLOB_PREFIX, unwrap_reasoning};
use crate::openai_responses::OpenAiResponses;
use crate::test_support::assert_sse_eq;
use kaeso_kpp::{BlockHeader, BlockStart, Delta, Opaque, ReasoningHeader, Reply, StreamEvent};

fn decode_stream_chunked(bytes: &[u8], size: usize, ctx: &EgressCtx) -> Vec<StreamEvent> {
    let mut dec = crate::dispatch::stream_decoder(A, ctx).unwrap();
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

fn provider_file(path: &str) -> Vec<u8> {
    std::fs::read(crate::test_support::fixtures_dir().join(path))
        .unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn ctx_for(provider: &str, family: &str, stream: StreamMode) -> EgressCtx {
    EgressCtx::for_kind(RequestKind::Generate, stream)
        .with_provider(provider)
        .with_family(family)
}

fn reply_for_app(body: &[u8], ctx: &EgressCtx) -> Value {
    let reply = crate::dispatch::decode_response(A, 200, &HeaderList::new(), body, ctx).unwrap();
    let out = AnthropicMessages::encode_response(
        &reply,
        &EncodeCtx::new(RequestKind::Generate, StreamMode::Off),
    )
    .unwrap();
    serde_json::from_slice(&out).unwrap()
}

fn sent_to(req: &Request, ctx: EgressCtx) -> Value {
    let mut ctx = ctx;
    let enc = AnthropicMessages::encode_request(req, &mut ctx).unwrap();
    serde_json::from_slice(&enc.body).unwrap()
}

fn thinking_blocks(body: &Value) -> Vec<Value> {
    body["messages"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|m| m["content"].as_array().cloned().unwrap_or_default())
        .filter(|b| matches!(b["type"].as_str(), Some("thinking" | "redacted_thinking")))
        .collect()
}

fn next_turn(assistant: &Value) -> Request {
    let body = json!({
        "model": "deepseek-v4-pro",
        "max_tokens": 1024,
        "thinking": {"type": "adaptive"},
        "messages": [
            {"role": "user", "content": "Hi, how are you?"},
            {"role": "assistant", "content": assistant},
            {"role": "user", "content": "Tell me a joke."}
        ]
    });
    decode(RequestKind::Generate, &serde_json::to_vec(&body).unwrap())
}

#[test]
fn deepseek_thinking_reaches_an_anthropic_app_sealed_and_goes_back_only_to_deepseek() {
    let fixture =
        provider_file("anthropic_messages/providers/deepseek/responses/thinking-cache-hit.json");
    let original: Value = serde_json::from_slice(&fixture).unwrap();
    let signature = original["content"][0]["signature"].as_str().unwrap();
    let deepseek = || ctx_for("deepseek", "deepseek-pro", StreamMode::Off);

    let reply = reply_for_app(&fixture, &deepseek());
    let thinking = &reply["content"][0];
    assert_eq!(thinking["type"], "thinking");
    assert_eq!(thinking["thinking"], original["content"][0]["thinking"]);
    let sealed = thinking["signature"].as_str().unwrap();
    assert!(sealed.starts_with(REASONING_BLOB_PREFIX), "{sealed}");
    assert!(!reply.to_string().contains(signature), "{reply}");
    let carried = unwrap_reasoning(sealed).unwrap();
    let origin = carried.origin.clone().unwrap();
    assert_eq!(
        (origin.provider.as_deref(), origin.family.as_deref()),
        (Some("deepseek"), Some("deepseek-pro"))
    );
    assert_eq!(reply["content"][1], original["content"][1]);

    let req = next_turn(&reply["content"]);
    let back = sent_to(&req, deepseek());
    assert_eq!(
        thinking_blocks(&back),
        vec![original["content"][0].clone()],
        "DeepSeek gets its own thinking back as it wrote it"
    );
    for (provider, family) in [
        ("anthropic", "claude-haiku"),
        ("amazon-bedrock", "claude-sonnet"),
        ("openrouter", "claude-opus"),
        ("moonshotai", "kimi"),
    ] {
        let body = sent_to(&req, ctx_for(provider, family, StreamMode::Off));
        assert!(thinking_blocks(&body).is_empty(), "{provider}: {body}");
        assert_eq!(
            body["messages"][1]["content"],
            json!([original["content"][1]])
        );
    }
}

#[test]
fn only_reasoning_records_the_model_family_so_logged_replies_stay_as_they_were() {
    let fixture =
        provider_file("anthropic_messages/providers/deepseek/responses/thinking-cache-hit.json");
    let ctx = ctx_for("deepseek", "deepseek-pro", StreamMode::Off);
    let Reply::Generate(r) =
        crate::dispatch::decode_response(A, 200, &HeaderList::new(), &fixture, &ctx).unwrap()
    else {
        panic!("not a generation");
    };
    let family = |o: Option<&Origin>| o.and_then(|o| o.family.clone());
    let Block::Reasoning(thinking) = &r.blocks[0] else {
        panic!("{:?}", r.blocks[0]);
    };
    assert_eq!(
        family(thinking.origin.as_ref()).as_deref(),
        Some("deepseek-pro")
    );
    assert_eq!(
        thinking.opaque[0].origin.family.as_deref(),
        Some("deepseek-pro")
    );
    assert_eq!(
        family(r.blocks[1].extras().and_then(|e| e.origin.as_ref())),
        None
    );
    assert_eq!(family(r.extras.origin.as_ref()), None);
}

#[test]
fn unsigned_thinking_of_another_model_has_nothing_to_seal_and_reaches_the_app_as_sent() {
    let vercel = |stream| ctx_for("vercel", "nemotron", stream);
    let path = "anthropic_messages/providers/vercel/responses/recorded-thinking.json";
    let fixture = provider_file(path);
    let original: Value = serde_json::from_slice(&fixture).unwrap();
    let reply = reply_for_app(&fixture, &vercel(StreamMode::Off));
    assert_eq!(reply["content"], original["content"]);

    let path = "anthropic_messages/providers/vercel/streams/recorded-thinking-stream.sse";
    let fixture = provider_file(path);
    let events = decode_stream_chunked(&fixture, 0, &vercel(StreamMode::on(true)));
    assert_sse_eq(path, &fixture, &encode_stream(&events));
}

#[test]
fn claude_thinking_stays_raw_and_replays_on_every_platform_that_serves_claude() {
    let body = json!({
        "id": "msg_01", "type": "message", "role": "assistant", "model": "claude-opus-5-5",
        "content": [
            {"type": "thinking", "thinking": "Short answer.", "signature": "EqQBCkgIBhABGAIiQsig"},
            {"type": "text", "text": "Fine, thanks."}
        ],
        "stop_reason": "end_turn", "stop_sequence": null,
        "usage": {"input_tokens": 9, "output_tokens": 12}
    });
    let fixture = serde_json::to_vec(&body).unwrap();
    let reply = reply_for_app(
        &fixture,
        &ctx_for("anthropic", "claude-opus", StreamMode::Off),
    );
    assert_eq!(reply["content"], body["content"]);

    let req = next_turn(&reply["content"]);
    for (provider, family) in [
        ("anthropic", "claude-opus"),
        ("amazon-bedrock", "claude-sonnet"),
        ("gemini-agent-platform", "claude-haiku"),
    ] {
        let sent = sent_to(&req, ctx_for(provider, family, StreamMode::Off));
        assert_eq!(
            thinking_blocks(&sent),
            vec![body["content"][0].clone()],
            "{provider}"
        );
    }

    let mut kept = ReasoningBlock::new(
        Origin::new(A)
            .with_provider("anthropic")
            .with_family("claude-opus"),
    );
    kept.text.push("Short answer.".into());
    kept.opaque.push(Opaque::new(
        Origin::new(A)
            .with_provider("anthropic")
            .with_family("claude-opus"),
        OpaqueKind::AnthropicThinkingSignature,
        "EqQBCkgIBhABGAIiQsig",
    ));
    let target = |p: &str, f: &str| Origin::new(A).with_provider(p).with_family(f);
    assert!(crate::cross::reasoning_replayable(
        &kept,
        &target("amazon-bedrock", "claude-sonnet")
    ));
    assert!(!crate::cross::reasoning_replayable(
        &kept,
        &target("deepseek", "deepseek-flash")
    ));
    assert!(!crate::cross::reasoning_replayable(
        &kept,
        &target("openrouter", "deepseek-flash")
    ));
}

#[test]
fn a_stream_from_a_model_that_isnt_claude_seals_its_signature_once_the_block_stops() {
    let path = "anthropic_messages/providers/moonshotai/streams/tools-stream.sse";
    let fixture = provider_file(path);
    let original = accumulate(&fixture);
    let signature = original["content"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|b| b["signature"].as_str())
        .unwrap()
        .to_owned();
    assert!(!signature.is_empty());

    let ctx = ctx_for("moonshotai", "kimi", StreamMode::on(true));
    let events = decode_stream_chunked(&fixture, 7, &ctx);
    let out = encode_stream(&events);
    let text = String::from_utf8(out.clone()).unwrap();
    assert!(
        !text.contains(&signature),
        "the raw signature leaked: {text}"
    );
    let shown = accumulate(&out);
    for (sent, got) in original["content"]
        .as_array()
        .unwrap()
        .iter()
        .zip(shown["content"].as_array().unwrap())
    {
        if sent["type"] != "thinking" {
            assert_eq!(got, sent);
            continue;
        }
        assert_eq!(got["thinking"], sent["thinking"]);
        let carried = unwrap_reasoning(got["signature"].as_str().unwrap()).unwrap();
        assert_eq!(
            carried
                .opaque_of(OpaqueKind::AnthropicThinkingSignature)
                .map(|o| o.data.as_str()),
            sent["signature"].as_str()
        );
        assert_eq!(carried.text.concat(), sent["thinking"].as_str().unwrap());
    }

    let claude = ctx_for("anthropic", "claude-opus", StreamMode::on(true));
    let raw_again = encode_stream(&decode_stream_chunked(&fixture, 0, &claude));
    assert_sse_eq(path, &fixture, &raw_again);
}

#[test]
fn a_sealed_block_starts_without_the_providers_signature() {
    let origin = Origin::new(A)
        .with_provider("deepseek")
        .with_family("deepseek-flash");
    let mut header = ReasoningHeader::new(origin.clone());
    header.opaque.push(Opaque::new(
        origin.clone(),
        OpaqueKind::AnthropicThinkingSignature,
        "uuid-sig",
    ));
    let mut start = BlockStart::new(0, BlockHeader::Reasoning(header));
    start.extras = Extras::new(origin.clone());
    start.extras.form.insert(
        super::super::stream::CONTENT_BLOCK_FORM.into(),
        json!({"type": "thinking", "thinking": "", "signature": "uuid-sig"}),
    );
    let events = vec![
        StreamEvent::ResponseStart(kaeso_kpp::ResponseStart::new("msg_1", "deepseek-flash")),
        StreamEvent::BlockStart(start),
        StreamEvent::BlockDelta(kaeso_kpp::BlockDelta::new(
            0,
            Delta::ReasoningText("Think.".into()),
        )),
        StreamEvent::BlockStop(kaeso_kpp::BlockStop::new(0)),
        StreamEvent::ResponseDelta(kaeso_kpp::ResponseDelta::new(
            Some(kaeso_kpp::StopReason::EndTurn),
            None,
        )),
        StreamEvent::ResponseStop(kaeso_kpp::ResponseStop::new()),
    ];
    let out = String::from_utf8(encode_stream(&events)).unwrap();
    assert!(!out.contains("uuid-sig"), "{out}");
    let shown = accumulate(out.as_bytes());
    assert_eq!(shown["content"][0]["thinking"], "Think.");
    let carried = unwrap_reasoning(shown["content"][0]["signature"].as_str().unwrap()).unwrap();
    assert_eq!(carried.opaque[0].data, "uuid-sig");
}

// The chain a Grok Build TUI session takes when it switches from Grok over OpenAI Responses to
// Claude: the TUI copies each reasoning item's `encrypted_content` into a thinking signature.
#[test]
fn grok_reasoning_a_grok_build_tui_turns_into_thinking_never_reaches_claude() {
    let stream = provider_file(
        "openai_responses/providers/xai/streams/recorded-reasoning-summary-stream.sse",
    );
    let xai = ctx_for("xai", "grok", StreamMode::on(true));
    let mut dec = crate::dispatch::stream_decoder(DialectId::OpenAiResponses, &xai).unwrap();
    let mut events = dec.feed(&stream);
    events.extend(dec.finish());
    let mut enc = OpenAiResponses::stream_encoder(&EncodeCtx::new(
        RequestKind::Generate,
        StreamMode::on(true),
    ));
    let mut out = Vec::new();
    for e in &events {
        out.extend(enc.encode(e).unwrap());
    }
    out.extend(enc.finish().unwrap());
    let item = crate::sse::parse_all(&out)
        .unwrap()
        .into_iter()
        .find_map(|i| match i {
            crate::sse::SseItem::Event(ev) => {
                let data: Value = serde_json::from_str(&ev.data).ok()?;
                (data["type"] == "response.output_item.done" && data["item"]["type"] == "reasoning")
                    .then(|| data["item"].clone())
            }
            _ => None,
        })
        .unwrap();
    let blob = item["encrypted_content"].as_str().unwrap().to_owned();
    assert!(blob.starts_with(REASONING_BLOB_PREFIX), "{item}");
    let summary = item["summary"][0]["text"].as_str().unwrap().to_owned();

    let mut tui: Value = serde_json::from_slice(&provider_file(
        "anthropic_messages/requests/grok-build-tui-model-switch.json",
    ))
    .unwrap();
    for m in tui["messages"].as_array_mut().unwrap() {
        for b in m["content"].as_array_mut().unwrap() {
            if b["type"] == "thinking" {
                b["signature"] = json!(blob);
                b["thinking"] = json!(summary);
            }
        }
    }
    let req = decode(RequestKind::Generate, &serde_json::to_vec(&tui).unwrap());
    let claude = ctx_for("anthropic", "claude-opus", StreamMode::on(true))
        .with_adaptive_thinking(true)
        .with_thinking_binding(true);
    let body = sent_to(&req, claude);
    assert!(thinking_blocks(&body).is_empty(), "{body}");
    assert_eq!(body["thinking"]["type"], "adaptive");
    let uses = body["messages"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|m| m["content"].as_array().cloned().unwrap_or_default())
        .filter(|b| b["type"] == "tool_use" || b["type"] == "tool_result")
        .count();
    assert_eq!(uses, 4, "{body}");

    let mut back = xai.clone();
    let enc = OpenAiResponses::encode_request(&req, &mut back).unwrap();
    let sent: Value = serde_json::from_slice(&enc.body).unwrap();
    let original = events
        .iter()
        .find_map(|e| match e {
            StreamEvent::BlockDelta(d) => match &d.delta {
                Delta::Opaque(o) if o.kind == OpaqueKind::OpenAiEncryptedReasoning => {
                    Some(o.data.clone())
                }
                _ => None,
            },
            _ => None,
        })
        .unwrap();
    let restored: Vec<&Value> = sent["input"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["type"] == "reasoning")
        .collect();
    assert_eq!(restored.len(), 3, "{sent}");
    assert!(
        restored
            .iter()
            .all(|i| i["encrypted_content"] == original.as_str())
    );
}

#[test]
fn unsigned_thinking_is_left_out_for_claude_and_kept_for_other_models() {
    let req = Request::Generate(fixture_request("grok-build-tui-unsigned-thinking"));
    let body = sent_to(&req, ctx_for("anthropic", "claude-haiku", StreamMode::Off));
    assert!(thinking_blocks(&body).is_empty(), "{body}");
    assert_eq!(body["thinking"]["type"], "adaptive");
    for ctx in [
        ctx_for("deepseek", "deepseek-flash", StreamMode::Off),
        EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off).with_provider("anthropic"),
    ] {
        let body = sent_to(&req, ctx);
        let kept = thinking_blocks(&body);
        assert_eq!(kept.len(), 2, "{body}");
        assert!(kept.iter().all(|b| b["signature"] == ""), "{body}");
    }
}

#[test]
fn openai_encrypted_reasoning_moved_into_a_signature_is_left_out() {
    let req = next_turn(&json!([
        {"type": "thinking", "thinking": "Plan.", "signature": "gAAAAABpZ2VuY3J5cHRlZA=="},
        {"type": "text", "text": "Done."}
    ]));
    for ctx in [
        ctx_for("anthropic", "claude-opus", StreamMode::Off),
        EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off).with_provider("anthropic"),
    ] {
        let body = sent_to(&req, ctx);
        assert!(thinking_blocks(&body).is_empty(), "{body}");
        assert_eq!(
            body["messages"][1]["content"],
            json!([{"type": "text", "text": "Done."}])
        );
    }
}

// A model the catalogue gives no family, on a provider that never serves Claude.
fn unlisted(provider: &str, stream: StreamMode) -> EgressCtx {
    EgressCtx::for_kind(RequestKind::Generate, stream)
        .with_provider(provider)
        .with_messages_profile(MessagesProfile::compatible("Test").without_claude())
}

#[test]
fn a_model_without_a_family_never_sends_its_signature_to_claude() {
    let fixture =
        provider_file("anthropic_messages/providers/hetzner/responses/recorded-thinking.json");
    let original: Value = serde_json::from_slice(&fixture).unwrap();
    let raw = original["content"][0]["signature"].as_str().unwrap();
    let reply = reply_for_app(&fixture, &unlisted("hetzner", StreamMode::Off));
    let sealed = reply["content"][0]["signature"].as_str().unwrap();
    assert!(sealed.starts_with(REASONING_BLOB_PREFIX), "{sealed}");
    assert!(!reply.to_string().contains(raw), "{reply}");

    let req = next_turn(&reply["content"]);
    for (ctx, name) in [
        (unlisted("hetzner", StreamMode::Off), "itself"),
        (ctx_for("hetzner", "glm", StreamMode::Off), "with a family"),
    ] {
        let back = thinking_blocks(&sent_to(&req, ctx));
        assert_eq!(back, [original["content"][0].clone()], "{name}");
    }
    let claude = sent_to(&req, ctx_for("anthropic", "claude-opus", StreamMode::Off));
    assert!(thinking_blocks(&claude).is_empty(), "{claude}");

    let gateway = EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off)
        .with_provider("openrouter")
        .with_messages_profile(MessagesProfile::compatible("OpenRouter"));
    let reply = reply_for_app(&fixture, &gateway);
    assert_eq!(reply["content"], original["content"], "it may be Claude's");
}

// Claude refuses `enabled` thinking after a tool call whose turn doesn't start with thinking.
#[test]
fn claude_goes_on_after_the_tool_call_of_a_model_without_a_family() {
    let fixture =
        provider_file("anthropic_messages/providers/hetzner/responses/recorded-thinking.json");
    let reply = reply_for_app(&fixture, &unlisted("hetzner", StreamMode::Off));
    let call = json!({"type": "tool_use", "id": "toolu_1", "name": "run", "input": {}});
    let next = |thinking: Value| {
        let body = json!({
            "model": "claude-opus-5-5", "max_tokens": 4096, "thinking": thinking,
            "tools": [{"name": "run", "input_schema": {"type": "object"}}],
            "messages": [
                {"role": "user", "content": "Run it."},
                {"role": "assistant", "content": [reply["content"][0], call]},
                {"role": "user", "content": [
                    {"type": "tool_result", "tool_use_id": "toolu_1", "content": "Done."}
                ]}
            ]
        });
        let req = decode(RequestKind::Generate, &serde_json::to_vec(&body).unwrap());
        sent_to(&req, ctx_for("anthropic", "claude-opus", StreamMode::Off))
    };
    let enabled = next(json!({"type": "enabled", "budget_tokens": 2048}));
    assert_eq!(enabled.get("thinking"), None, "{enabled}");
    let adaptive = next(json!({"type": "adaptive"}));
    assert_eq!(adaptive["thinking"]["type"], "adaptive");
    for sent in [enabled, adaptive] {
        assert_eq!(sent["messages"][1]["content"], json!([call]));
    }
}

fn without_signatures(stream: &[u8]) -> Vec<(Option<String>, Value)> {
    crate::sse::parse_all(stream)
        .unwrap()
        .into_iter()
        .filter_map(|i| match i {
            crate::sse::SseItem::Event(ev) => Some(ev),
            _ => None,
        })
        .map(|ev| (ev.event, serde_json::from_str::<Value>(&ev.data).unwrap()))
        .filter(|(_, d)| d["delta"]["type"] != "signature_delta")
        .map(|(event, mut data)| {
            if let Some(block) = data
                .get_mut("content_block")
                .and_then(Value::as_object_mut)
                .filter(|b| b.get("type") == Some(&json!("thinking")))
            {
                block.remove("signature");
            }
            (event, data)
        })
        .collect()
}

// Such streams passed through before; now they are read and written again.
#[test]
fn a_sealed_stream_differs_from_the_providers_only_in_its_signatures() {
    let on = EncodeCtx::new(RequestKind::Generate, StreamMode::on(true));
    let never = [
        "alibaba",
        "deepseek",
        "fireworks-ai",
        "hetzner",
        "huggingface",
        "minimax",
        "moonshotai",
        "ollama-cloud",
        "qianfan",
        "tencent-tokenhub",
    ];
    let (mut streams, mut signed) = (0, 0);
    for (name, bytes) in fixtures("anthropic_messages", "streams", "sse") {
        let Some(provider) = never
            .iter()
            .find(|p| name.starts_with(&format!("providers/{p}/")))
        else {
            continue;
        };
        if name.contains("/error-") {
            continue;
        }
        let ctx = unlisted(provider, StreamMode::on(true));
        assert!(crate::passthrough::for_stream(A, &ctx, &on).is_none());
        let out = encode_stream(&decode_stream_chunked(&bytes, 0, &ctx));
        assert_eq!(
            without_signatures(&out),
            without_signatures(&bytes),
            "{name}"
        );
        signed += usize::from(String::from_utf8_lossy(&out).contains(REASONING_BLOB_PREFIX));
        streams += 1;
    }
    assert!(streams >= 10 && signed >= 3, "{streams} streams, {signed}");
    let gateway = EgressCtx::for_kind(RequestKind::Generate, StreamMode::on(true))
        .with_provider("openrouter")
        .with_messages_profile(MessagesProfile::compatible("OpenRouter"));
    assert!(crate::passthrough::for_stream(A, &gateway, &on).is_some());
}

// Threads begun before models without a family were sealed, and custom providers.
#[test]
fn a_signature_that_cannot_be_claudes_is_left_out_for_claude_alone() {
    let turn = |signature: &str| {
        next_turn(&json!([
            {"type": "thinking", "thinking": "Plan.", "signature": signature},
            {"type": "text", "text": "Done."}
        ]))
    };
    let claude = || ctx_for("anthropic", "claude-opus", StreamMode::Off);
    for foreign in [
        "7f3c1a528a1b4f609d610b8f6f1e2a77",
        "2f3c1a52-8a1b-4f60-9d61-0b8f6f1e2a77",
        "69b1c2d3e4f5061728394a5b6c7d8e9f69b1c2d3e4f5061728394a5b6c7d8e9f",
    ] {
        let sent = sent_to(&turn(foreign), claude());
        assert!(thinking_blocks(&sent).is_empty(), "{sent}");
        let own = sent_to(&turn(foreign), unlisted("vllm", StreamMode::Off));
        assert_eq!(thinking_blocks(&own)[0]["signature"], foreign);
    }

    let mut kept = 0;
    for (name, bytes) in fixtures("anthropic_messages", "responses", "json") {
        let body: Value = serde_json::from_slice(&bytes).unwrap();
        let blocks = body["content"].as_array().cloned().unwrap_or_default();
        for block in blocks
            .iter()
            .filter(|b| !name.contains('/') && b["type"] == "thinking")
        {
            let Some(signature) = block["signature"].as_str().filter(|s| !s.is_empty()) else {
                continue;
            };
            let sent = sent_to(&turn(signature), claude());
            assert_eq!(thinking_blocks(&sent).len(), 1, "{name}");
            kept += 1;
        }
    }
    assert!(kept >= 3, "{kept} of Claude's own signatures");
}
