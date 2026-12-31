use kaeso_kpp::StreamMode;
use serde_json::json;

use super::*;
use crate::continuity::{REASONING_BLOB_PREFIX, unwrap_reasoning};

const ENCRYPTED: &str =
    "qMBBnfjN7AlLDwjCn2T2EaO/l21NxvJ6V4aqn2LpswqMBBnfjN7AlLDwjCn2T2EaO/l21NxvJ6V4aqn2Lpsw==";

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
    let claude_signature = "CAQS+AUKEAgUGAI4AUIIdGhpbmtpbmcSDFgecEAqhXJnd6ibThoM85GfgtSg\
        IjBhbHNvIGludmVudGVkIGZvciB0aGlzIHRlc3Q";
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

fn streamed(fixture: &[u8], ctx: &EgressCtx) -> Vec<u8> {
    let mut dec = crate::dispatch::stream_decoder(R, ctx).unwrap();
    let mut events = dec.feed(fixture);
    events.extend(dec.finish());
    let on = EncodeCtx::new(RequestKind::Generate, StreamMode::on(true));
    let mut enc = OpenAiResponses::stream_encoder(&on);
    let mut out = Vec::new();
    for e in &events {
        out.extend(enc.encode(e).unwrap());
    }
    out.extend(enc.finish().unwrap());
    out
}

fn data_of(stream: &[u8]) -> Vec<Value> {
    let items = crate::sse::parse_all(stream).unwrap().into_iter();
    items
        .filter_map(|i| match i {
            crate::sse::SseItem::Event(ev) => serde_json::from_str(&ev.data).ok(),
            _ => None,
        })
        .collect()
}

#[test]
fn a_stream_from_a_provider_other_than_openai_seals_its_encrypted_content() {
    let name = "openai_responses/providers/xai/streams/recorded-reasoning-summary-stream.sse";
    let fixture = std::fs::read(crate::test_support::fixtures_dir().join(name)).unwrap();
    let run = |ctx: &EgressCtx| streamed(&fixture, ctx);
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
    let sealed: Vec<Value> = data_of(out.as_bytes())
        .into_iter()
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

const GPTS: &str = "gAAAAABq45wQtzUq0nW3rT8yLkE5vXo2";

fn with_profile(provider: &str, profile: ResponsesProfile) -> EgressCtx {
    ctx(provider, None, StreamMode::Off).with_responses_profile(profile)
}

fn reasoning_sent(input: &Value, mut ctx: EgressCtx) -> Vec<Value> {
    reasoning_and_left_out(input, &mut ctx)
}

fn reasoning_and_left_out(input: &Value, ctx: &mut EgressCtx) -> Vec<Value> {
    let turn = json!({
        "model": "a-model", "store": false, "include": ["reasoning.encrypted_content"],
        "input": input,
    });
    let req = decode_req(RequestKind::Generate, &serde_json::to_vec(&turn).unwrap());
    let sent = OpenAiResponses::encode_request(&req, ctx).unwrap();
    let sent: Value = serde_json::from_slice(&sent.body).unwrap();
    let items = sent["input"].as_array().unwrap().iter();
    items
        .filter(|i| i["type"] == "reasoning")
        .cloned()
        .collect()
}

fn thought(encrypted: Option<&str>) -> Value {
    let mut item = json!({
        "type": "reasoning", "id": "rs_02",
        "summary": [{"type": "summary_text", "text": "Multiply first."}],
    });
    if let Some(encrypted) = encrypted {
        item["encrypted_content"] = json!(encrypted);
    }
    item
}

// A deployment name on Azure is in no catalogue, and Azure's GPT models encrypt as OpenAI does.
#[test]
fn a_gateways_model_without_a_family_gets_its_own_reasoning_back_and_never_openais() {
    let azure = || with_profile("azure", ResponsesProfile::compatible("Azure"));
    let mut reply = grok_reply();
    reply["output"][0]["encrypted_content"] = json!(GPTS);
    let own = shown(&reply, &azure())["output"][0].clone();
    let sealed = own["encrypted_content"].as_str().unwrap();
    assert!(sealed.starts_with(REASONING_BLOB_PREFIX), "{own}");

    let user = json!({"role": "user", "content": "And times 2?"});
    let theirs = thought(Some(GPTS));
    let readable = thought(None);
    let input = json!([theirs, own, readable, user]);
    let back = reasoning_sent(&input, azure());
    assert_eq!(back.len(), 2, "{back:?}");
    assert_eq!(back[0]["id"], "rs_01");
    assert_eq!(back[0]["encrypted_content"], GPTS);
    assert_eq!(back[1], readable);

    let listed = azure().with_family("gpt-luna");
    assert_eq!(reasoning_sent(&input, listed), back, "once it has a family");
    let elsewhere = with_profile("vercel", ResponsesProfile::compatible("Vercel"));
    assert_eq!(
        reasoning_sent(&input, elsewhere),
        std::slice::from_ref(&readable)
    );
    let openai = with_profile("openai", ResponsesProfile::OPENAI);
    assert_eq!(reasoning_sent(&input, openai), [theirs, readable]);
}

// OpenAI's models name encrypted reasoning when the item starts already.
#[test]
fn a_gateways_stream_without_a_family_reaches_apps_sealed_from_the_first_event() {
    let name = "openai_responses/streams/recorded-refusal-stream.sse";
    let fixture = std::fs::read(crate::test_support::fixtures_dir().join(name)).unwrap();
    let azure = || {
        ctx("azure", None, StreamMode::on(true))
            .with_responses_profile(ResponsesProfile::compatible("Azure"))
    };
    let written = data_of(&fixture);
    let reasoning = |events: &[Value], ty: &str| -> Value {
        let mut found = events
            .iter()
            .filter(|d| d["type"] == ty && d["item"]["type"] == "reasoning");
        let item = found.next().unwrap()["item"].clone();
        assert!(found.next().is_none());
        item
    };
    let first = reasoning(&written, "response.output_item.added");
    let last = reasoning(&written, "response.output_item.done");
    assert!(first["encrypted_content"].is_string());

    // The recording ends with a refusal; most streams end with `response.completed`.
    let recorded = String::from_utf8(fixture.clone()).unwrap();
    let mut end = written.last().unwrap().clone();
    assert_eq!(end["type"], "response.failed");
    end["type"] = json!("response.completed");
    end["response"]["status"] = json!("completed");
    end["response"]["error"] = Value::Null;
    let (said, _) = recorded.split_once("event: error\n").unwrap();
    let completed = format!("{said}event: response.completed\ndata: {end}\n\n");
    for stream in [recorded, completed] {
        let out = streamed(stream.as_bytes(), &azure());
        assert!(!String::from_utf8_lossy(&out).contains("gAAAAA"));
        let out = data_of(&out);
        let mut started = first.clone();
        started.as_object_mut().unwrap().remove("encrypted_content");
        assert_eq!(reasoning(&out, "response.output_item.added"), started);
        let own = reasoning(&out, "response.output_item.done");
        let sealed = own["encrypted_content"].as_str().unwrap();
        assert!(sealed.starts_with(REASONING_BLOB_PREFIX), "{own}");
        let end = &out.last().unwrap()["response"]["output"][0];
        assert_eq!(end["encrypted_content"], sealed);

        let back = json!([own, {"role": "user", "content": "And now?"}]);
        let back = reasoning_sent(&back, azure());
        assert_eq!(back[0]["encrypted_content"], last["encrypted_content"]);
    }

    let openai = streamed(&fixture, &ctx("openai", Some("gpt"), StreamMode::on(true)));
    assert_eq!(data_of(&openai), written, "OpenAI's own stream stays");
}

// Ollama sends its thinking as plain text in `encrypted_content`, SGLang encoded.
#[test]
fn a_local_server_keeps_its_own_reasoning_and_gets_only_the_readable_part_of_openais() {
    let server = ResponsesProfile::compatible("SGLang")
        .without_openai_encrypted_reasoning()
        .with_readable_reasoning();
    let own = [
        thought(Some("Multiply first.")),
        thought(Some("sglang-reasoning-v1.eJwLzkjNyVEoS8wDABQnBGY=")),
        thought(None),
    ];
    let mut mute = thought(Some(GPTS));
    mute["summary"] = json!([]);
    let mut openais = thought(Some(GPTS));
    openais["content"] = json!([]);
    openais["status"] = json!("completed");
    let user = json!({"role": "user", "content": "And times 2?"});
    let input = json!([openais, mute, own[0], own[1], own[2], user]);
    let readable = json!({
        "type": "reasoning", "id": "rs_02", "summary": [],
        "content": [{"type": "reasoning_text", "text": "Multiply first."}],
    });
    let sent = reasoning_sent(&input, with_profile("sglang", server));
    assert_eq!(sent[0], readable);
    assert_eq!(sent[1..], own);

    let vllm = with_profile("vllm", server.without_encrypted_reasoning());
    let sent = reasoning_sent(&input, vllm);
    assert_eq!(
        sent[..3],
        [&readable, &readable, &readable].map(Value::clone)
    );
    assert_eq!(sent[3..], own[2..], "vLLM refuses any `encrypted_content`");

    // A local model the catalogue knows, such as gpt-oss, has a family, and its own is sealed.
    let known = with_profile("sglang", server).with_family("gpt-oss");
    assert_eq!(reasoning_sent(&json!([openais, user]), known), [readable]);

    let shown = shown(&grok_reply(), &with_profile("sglang", server));
    assert_eq!(shown["output"][0]["encrypted_content"], ENCRYPTED);
    let on = EncodeCtx::new(RequestKind::Generate, StreamMode::on(true));
    let stream = |profile| {
        let ctx = ctx("sglang", None, StreamMode::on(true)).with_responses_profile(profile);
        crate::passthrough::for_stream(R, &ctx, &on).is_some()
    };
    assert!(stream(server), "its streams go through as they come");
    assert!(!stream(ResponsesProfile::compatible("Azure")));
}

// llama.cpp refuses a reasoning item without text in its `content`. Ollama writes only a summary,
// beside its thinking as plain text in `encrypted_content`.
#[test]
fn a_server_that_reads_only_content_gets_a_summary_there_and_no_item_without_text() {
    let llama_cpp = || {
        let server = ResponsesProfile::compatible("llama.cpp")
            .without_openai_encrypted_reasoning()
            .with_readable_reasoning()
            .reasoning_needs_text();
        with_profile("llama.cpp", server)
    };
    let mute = |id: Option<&str>, encrypted: &str| {
        let mut item = json!({"type": "reasoning", "summary": [], "encrypted_content": encrypted});
        if let Some(id) = id {
            item["id"] = json!(id);
        }
        item
    };
    let own = json!({
        "type": "reasoning", "id": "rs_own", "summary": [], "encrypted_content": "",
        "content": [{"type": "reasoning_text", "text": "Add them."}],
    });
    let input = json!([
        thought(Some("Multiply first.")),
        thought(None),
        own,
        mute(Some("rs_03"), "Multiply first."),
        mute(None, "Multiply first."),
        mute(Some("rs_05"), GPTS),
        {"role": "user", "content": "And times 2?"},
    ]);
    let readable = json!({
        "type": "reasoning", "id": "rs_02", "summary": [],
        "content": [{"type": "reasoning_text", "text": "Multiply first."}],
    });
    let mut ctx = llama_cpp();
    let sent = reasoning_and_left_out(&input, &mut ctx);
    assert_eq!(sent, [readable.clone(), readable, own]);
    // Reasoning another provider encrypted is never named.
    assert_eq!(ctx.left_out, ["reasoning rs_03", "reasoning"]);
}

#[test]
fn a_custom_provider_that_may_be_openai_gets_reasoning_as_sent() {
    let proxy = || {
        with_profile(
            "proxy",
            ResponsesProfile::compatible("OpenAI").openai_items(),
        )
    };
    let input = json!([thought(Some(GPTS)), {"role": "user", "content": "And times 2?"}]);
    assert_eq!(reasoning_sent(&input, proxy()), [thought(Some(GPTS))]);
    let shown = shown(&grok_reply(), &proxy());
    assert_eq!(shown["output"][0]["encrypted_content"], ENCRYPTED);
}

// Such as a Grok model added by hand.
#[test]
fn grok_without_a_family_gets_its_own_reasoning_back_and_openai_none_of_it() {
    let grok = || with_profile("xai", ResponsesProfile::compatible("SpaceX"));
    let own = shown(&grok_reply(), &grok())["output"][0].clone();
    assert!(!own.to_string().contains(ENCRYPTED), "{own}");
    let input = json!([own, thought(Some(GPTS)), {"role": "user", "content": "And times 2?"}]);
    let back = reasoning_sent(&input, grok());
    assert_eq!(back.len(), 1, "{back:?}");
    assert_eq!(back[0]["encrypted_content"], ENCRYPTED);
    let openai = with_profile("openai", ResponsesProfile::OPENAI);
    assert_eq!(reasoning_sent(&input, openai), [thought(Some(GPTS))]);
}

// OpenAI answers 400 `invalid_encrypted_content` to what it can't decrypt.
#[test]
fn openai_gets_no_encrypted_content_that_cannot_be_its_own() {
    let user = json!({"role": "user", "content": "And times 2?"});
    let long = "A thought in words, long enough to be ciphertext but for the spaces in it.";
    let unknown = "qMBB".repeat(16);
    let input = json!([
        thought(Some("Multiply first.")),
        thought(Some(long)),
        thought(Some("sglang-reasoning-v1.eJwLzkjNyVEoS8wDABQnBGY=")),
        thought(Some(&unknown)),
        thought(Some(GPTS)),
        user,
    ]);
    let openai = with_profile("openai", ResponsesProfile::OPENAI);
    let kept = [thought(Some(&unknown)), thought(Some(GPTS))];
    assert_eq!(reasoning_sent(&input, openai), kept);
}

// A provider that keeps responses answers "was provided without its required 'reasoning' item" to
// an item it knows by its id.
#[test]
fn what_followed_reasoning_that_is_left_out_goes_without_its_id() {
    let call = |id: &str, call: &str| json!({"type": "function_call", "id": id, "call_id": call, "name": "run", "arguments": "{}"});
    let result =
        |call: &str| json!({"type": "function_call_output", "call_id": call, "output": "4"});
    let said = |id: &str| {
        json!({"type": "message", "id": id, "role": "assistant", "status": "completed",
            "content": [{"type": "output_text", "text": "408", "annotations": []}]})
    };
    let input = json!([
        {"role": "user", "content": "12 times 34?"},
        thought(Some(GPTS)), said("msg_1"), call("fc_1", "call_1"), result("call_1"),
        call("fc_2", "call_2"), result("call_2"),
        thought(Some(GPTS)), said("msg_3"),
        {"role": "user", "content": "And times 2?"},
        said("msg_4"),
        {"role": "user", "content": "Thanks."},
    ]);
    let ids = |mut ctx: EgressCtx| -> Vec<String> {
        let turn = json!({"model": "a-model", "input": input});
        let req = decode_req(RequestKind::Generate, &serde_json::to_vec(&turn).unwrap());
        let sent = OpenAiResponses::encode_request(&req, &mut ctx).unwrap();
        let sent: Value = serde_json::from_slice(&sent.body).unwrap();
        let items = sent["input"].as_array().unwrap().iter();
        items
            .filter_map(|i| i["id"].as_str())
            .map(str::to_owned)
            .collect()
    };
    let azure = with_profile("azure", ResponsesProfile::compatible("Azure"));
    assert_eq!(ids(azure), ["fc_2", "msg_4"]);
    let every = ["rs_02", "msg_1", "fc_1", "fc_2", "rs_02", "msg_3", "msg_4"];
    assert_eq!(ids(with_profile("openai", ResponsesProfile::OPENAI)), every);
}
