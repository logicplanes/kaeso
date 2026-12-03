use kaeso_kpp::StreamMode;
use serde_json::json;

use super::*;
use crate::continuity::{REASONING_BLOB_PREFIX, unwrap_reasoning};

const ENCRYPTED: &str = "qMBBnfjN7AlLDwjCn2T2EaO/l21NxvJ6V4aqn2Lpsw==";

fn grok_reply() -> Value {
    json!({
        "id": "resp_01", "object": "response", "created_at": 1792370360, "status": "completed",
        "model": "grok-4.7",
        "output": [
            {"id": "rs_01", "type": "reasoning", "status": "completed",
             "summary": [{"type": "summary_text", "text": "Multiply first."}],
             "encrypted_content": ENCRYPTED},
            {"id": "msg_01", "type": "message", "role": "assistant", "status": "completed",
             "content": [{"type": "output_text", "text": "408", "annotations": []}]}
        ],
        "usage": {"input_tokens": 12, "output_tokens": 30, "total_tokens": 42,
            "input_tokens_details": {"cached_tokens": 0},
            "output_tokens_details": {"reasoning_tokens": 20}}
    })
}

fn ctx(provider: &str, family: Option<&str>, stream: StreamMode) -> EgressCtx {
    let ctx = EgressCtx::for_kind(RequestKind::Generate, stream).with_provider(provider);
    match family {
        Some(f) => ctx.with_family(f),
        None => ctx,
    }
}

fn shown(body: &Value, ctx: &EgressCtx) -> Value {
    let reply = crate::dispatch::decode_response(
        R,
        200,
        &HeaderList::new(),
        &serde_json::to_vec(body).unwrap(),
        ctx,
    )
    .unwrap();
    let out = OpenAiResponses::encode_response(
        &reply,
        &EncodeCtx::new(RequestKind::Generate, StreamMode::Off),
    )
    .unwrap();
    serde_json::from_slice(&out).unwrap()
}

#[test]
fn reasoning_from_a_provider_other_than_openai_keeps_its_item_and_seals_its_encrypted_content() {
    let body = grok_reply();
    let out = shown(&body, &ctx("xai", Some("grok"), StreamMode::Off));
    let item = &out["output"][0];
    assert_eq!(item["id"], "rs_01");
    assert_eq!(item["summary"], body["output"][0]["summary"]);
    let sealed = item["encrypted_content"].as_str().unwrap();
    assert!(sealed.starts_with(REASONING_BLOB_PREFIX), "{item}");
    assert!(!out.to_string().contains(ENCRYPTED), "{out}");
    let block = unwrap_reasoning(sealed).unwrap();
    assert_eq!(
        block
            .opaque_of(kaeso_kpp::OpaqueKind::OpenAiEncryptedReasoning)
            .map(|o| o.data.as_str()),
        Some(ENCRYPTED)
    );
    assert_eq!(block.origin.unwrap().provider.as_deref(), Some("xai"));

    for unsealed in [
        ctx("openai", Some("gpt"), StreamMode::Off),
        ctx("xai", None, StreamMode::Off),
    ] {
        let out = shown(&body, &unsealed);
        assert_eq!(out["output"][0]["encrypted_content"], ENCRYPTED);
    }
}

#[test]
fn sealed_reasoning_goes_back_only_to_the_provider_that_wrote_it() {
    let out = shown(&grok_reply(), &ctx("xai", Some("grok"), StreamMode::Off));
    let turn = json!({
        "model": "grok-4.7",
        "store": false,
        "include": ["reasoning.encrypted_content"],
        "input": [
            {"role": "user", "content": "17 times 24?"},
            out["output"][0].clone(),
            out["output"][1].clone(),
            {"role": "user", "content": "And times 2?"}
        ]
    });
    let req = decode_req(RequestKind::Generate, &serde_json::to_vec(&turn).unwrap());
    let send = |mut ctx: EgressCtx| -> Value {
        let enc = OpenAiResponses::encode_request(&req, &mut ctx).unwrap();
        serde_json::from_slice(&enc.body).unwrap()
    };
    let to_xai = send(ctx("xai", Some("grok"), StreamMode::Off));
    let reasoning: Vec<&Value> = to_xai["input"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["type"] == "reasoning")
        .collect();
    assert_eq!(reasoning.len(), 1, "{to_xai}");
    assert_eq!(reasoning[0]["encrypted_content"], ENCRYPTED);
    assert_eq!(reasoning[0]["id"], "rs_01");
    let to_openai = send(ctx("openai", Some("gpt"), StreamMode::Off));
    assert!(
        to_openai["input"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["type"] != "reasoning"),
        "{to_openai}"
    );
}

// The Grok Build TUI keeps a Claude turn's thinking signature and sends it back as a reasoning
// item's `encrypted_content` once the session is on a Grok model again.
#[test]
fn an_unsealed_encrypted_content_never_reaches_a_provider_whose_reasoning_is_sealed() {
    let claude_signature = "CAQS+AUKEAgUGAI4AUIIdGhpbmtpbmcSDFgecEAqhXJnd6ibThoM85GfgtSg";
    let turn = json!({
        "model": "grok-4.7",
        "store": false,
        "include": ["reasoning.encrypted_content"],
        "input": [
            {"role": "user", "content": "17 times 24?"},
            {"type": "reasoning", "id": "", "encrypted_content": claude_signature,
             "summary": [{"type": "summary_text", "text": "Multiply first."}]},
            {"role": "assistant", "content": "408"},
            {"role": "user", "content": "And times 2?"}
        ]
    });
    let req = decode_req(RequestKind::Generate, &serde_json::to_vec(&turn).unwrap());
    let send = |mut ctx: EgressCtx| -> Value {
        let enc = OpenAiResponses::encode_request(&req, &mut ctx).unwrap();
        serde_json::from_slice(&enc.body).unwrap()
    };
    let reasoning = |body: &Value| -> usize {
        body["input"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["type"] == "reasoning")
            .count()
    };
    let to_grok = send(ctx("xai", Some("grok"), StreamMode::Off));
    assert_eq!(reasoning(&to_grok), 0, "{to_grok}");
    assert!(!to_grok.to_string().contains(claude_signature));
    for kept in [
        ctx("openai", Some("gpt"), StreamMode::Off),
        ctx("xai", None, StreamMode::Off),
    ] {
        let out = send(kept);
        assert_eq!(
            reasoning(&out),
            1,
            "a provider whose reasoning reaches apps as written: {out}"
        );
    }
}

#[test]
fn a_stream_from_a_provider_other_than_openai_seals_its_encrypted_content() {
    let name = "openai_responses/providers/xai/streams/recorded-reasoning-summary-stream.sse";
    let fixture = std::fs::read(crate::test_support::fixtures_dir().join(name)).unwrap();
    let run = |ctx: &EgressCtx| -> Vec<u8> {
        let mut dec = crate::dispatch::stream_decoder(R, ctx).unwrap();
        let mut events = dec.feed(&fixture);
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
        out
    };
    let raw = String::from_utf8(fixture.clone()).unwrap();
    let encrypted = raw
        .split("\"encrypted_content\":\"")
        .nth(1)
        .and_then(|s| s.split('"').next())
        .unwrap()
        .to_owned();

    let out = String::from_utf8(run(&ctx("xai", Some("grok"), StreamMode::on(true)))).unwrap();
    assert!(
        !out.contains(&encrypted),
        "the raw encrypted content leaked"
    );
    let sealed: Vec<Value> = crate::sse::parse_all(out.as_bytes())
        .unwrap()
        .into_iter()
        .filter_map(|i| match i {
            crate::sse::SseItem::Event(ev) => serde_json::from_str::<Value>(&ev.data).ok(),
            _ => None,
        })
        .filter_map(|d| match d["type"].as_str() {
            Some("response.output_item.done") => Some(d["item"].clone()),
            Some("response.completed") => Some(d["response"]["output"][0].clone()),
            _ => None,
        })
        .filter(|item| item["type"] == "reasoning")
        .collect();
    assert_eq!(sealed.len(), 2, "{out}");
    for item in &sealed {
        assert_eq!(item["id"], "rs_6c91b3a6-9dfe-9e25-a4ba-62d07d1a2208");
        let block = unwrap_reasoning(item["encrypted_content"].as_str().unwrap()).unwrap();
        assert_eq!(
            block.summary,
            vec![item["summary"][0]["text"].as_str().unwrap()]
        );
        assert!(block.opaque.iter().any(|o| o.data == encrypted));
    }

    let openai = run(&ctx("openai", Some("gpt"), StreamMode::on(true)));
    assert_sse_eq(name, &fixture, &openai);
}
