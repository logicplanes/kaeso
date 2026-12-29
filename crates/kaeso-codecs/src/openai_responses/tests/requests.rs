use kaeso_kpp::{
    FunctionTool, OpaqueKind, OutputSpec, ReasoningEffort, ReasoningSummary, Role, Source,
    StreamMode, ToolChoice, ToolDef,
};
use serde_json::json;

use super::*;

// Requests an app sent back with item ids Kaeso invented in its replies, which no provider knows
// and Kaeso never sends; they round-trip without those ids.
const WITH_KAESO_ITEM_IDS: &[&str] = &["providers/xai/codex-freeform-after-apply-patch"];

fn without_kaeso_item_ids(name: &str, body: &[u8]) -> Vec<u8> {
    let mut v: serde_json::Value = serde_json::from_slice(body).unwrap();
    let mut removed = 0;
    for item in v["input"].as_array_mut().unwrap() {
        let item = item.as_object_mut().unwrap();
        if item
            .get("id")
            .and_then(serde_json::Value::as_str)
            .is_some_and(super::super::parts::is_kaeso_id)
        {
            item.remove("id");
            removed += 1;
        }
    }
    assert!(removed > 0, "{name} holds no Kaeso item id");
    serde_json::to_vec(&v).unwrap()
}

#[test]
fn every_request_fixture_round_trips() {
    for (folder, kind) in [
        ("requests", RequestKind::Generate),
        ("requests/input_tokens", RequestKind::CountTokens),
    ] {
        for (name, body) in fixtures(DIR, folder, "json") {
            if REFUSED_REQUESTS.iter().any(|(n, _)| *n == name) {
                continue;
            }
            let req = decode_req(kind, &body);
            assert_eq!(req.kind(), kind, "{name}");
            let (enc, _) = encode_req(&req);
            let path = if kind == RequestKind::Generate {
                RESPONSES_PATH
            } else {
                INPUT_TOKENS_PATH
            };
            assert_eq!(enc.path, path);
            let body = if WITH_KAESO_ITEM_IDS.contains(&name.as_str()) {
                without_kaeso_item_ids(&name, &body)
            } else {
                body
            };
            assert_json_eq(&name, &body, &enc.body);
        }
    }
}

#[test]
fn stateful_fixtures_are_refused_with_their_feature() {
    for (name, feature) in REFUSED_REQUESTS {
        let err = OpenAiResponses::decode_request(
            RequestKind::Generate,
            &fixture("requests", name, "json"),
            &HeaderList::new(),
        )
        .unwrap_err();
        assert_eq!(err.unsupported_feature(), Some(*feature), "{name}: {err}");
    }
}

const TYPED_KEYS: &[&str] = &[
    "model",
    "input",
    "instructions",
    "text",
    "content",
    "call_id",
    "name",
    "arguments",
    "output",
    "image_url",
    "file_id",
    "file_data",
    "file_url",
    "temperature",
    "top_p",
    "max_output_tokens",
    "parallel_tool_calls",
    "tool_choice",
    "parameters",
    "strict",
    "description",
    "schema",
    "effort",
    "summary",
    "encrypted_content",
    "delta",
    "refusal",
    "annotation",
    "annotations",
    "safety_identifier",
    "stream",
];

fn assert_no_typed_overrides(name: &str, extras: &Extras) {
    for key in extras.fields.keys() {
        let last = key.rsplit('.').next().unwrap_or(key);
        assert!(
            !TYPED_KEYS.contains(&last),
            "{name}: typed key `{key}` kept as an extras field"
        );
    }
}

fn all_extras(req: &GenerateRequest) -> Vec<&Extras> {
    let mut out = vec![&req.extras];
    out.extend(req.messages.iter().map(|m| &m.extras));
    out.extend(req.all_blocks().filter_map(Block::extras));
    for t in &req.tools {
        if let ToolDef::Function(f) = t {
            out.push(&f.extras);
        }
    }
    if let OutputSpec::JsonSchema(s) = &req.output {
        out.push(&s.extras);
    }
    if let Some(r) = &req.reasoning {
        out.push(&r.extras);
    }
    out
}

#[test]
fn typed_data_never_hides_in_extras_fields() {
    for (name, body) in fixtures(DIR, "requests", "json") {
        if REFUSED_REQUESTS.iter().any(|(n, _)| *n == name) {
            continue;
        }
        let Request::Generate(req) = decode_req(RequestKind::Generate, &body) else {
            panic!()
        };
        for e in all_extras(&req) {
            assert_no_typed_overrides(&name, e);
            assert!(
                e.is_empty() || e.is_from(R),
                "{name}: extras without origin"
            );
        }
    }
}

#[test]
fn string_input_and_instructions() {
    let r = generate("text-basic-stream");
    assert_eq!(r.model, "gpt-6-astra");
    assert_eq!(r.system, vec![Block::text("You are a helpful assistant.")]);
    assert_eq!(r.messages, vec![Message::user("Hello!")]);
    assert_eq!(r.stream, StreamMode::on(true));
    let mut plain = r.clone();
    plain.extras = Extras::default();
    let body = body_of(plain);
    assert_eq!(body["instructions"], "You are a helpful assistant.");
    assert_eq!(
        body["input"],
        json!([{"role": "user", "content": "Hello!"}])
    );
}

#[test]
fn roles_system_items_and_non_leading_developer_messages() {
    let r = generate("multi-turn-roles");
    assert_eq!(
        r.system,
        vec![
            Block::text("You are a concise travel assistant."),
            Block::text("Answer in at most two sentences.")
        ]
    );
    let roles: Vec<Role> = r.messages.iter().map(|m| m.role).collect();
    assert_eq!(
        roles,
        [
            Role::User,
            Role::Assistant,
            Role::User,
            Role::Assistant,
            Role::System,
            Role::User
        ]
    );
    assert_eq!(
        r.extras.fields.get("text.verbosity").unwrap().get(),
        "\"low\""
    );
    let Block::Text(t) = &r.messages[3].blocks[0] else {
        panic!()
    };
    assert!(t.text.starts_with("Bring comfortable"));
    assert!(r.messages[3].extras.fields.is_empty());
}

#[test]
fn tool_calls_results_and_reasoning_group_into_turns() {
    let r = generate("reasoning-encrypted");
    assert_eq!(r.messages.len(), 3);
    assert_eq!(r.messages[1].role, Role::Assistant);
    let [Block::Reasoning(rs), Block::ToolCall(call)] = r.messages[1].blocks.as_slice() else {
        panic!("{:?}", r.messages[1].blocks)
    };
    assert_eq!(rs.summary.len(), 1);
    assert!(rs.replayable_to(R));
    assert!(
        rs.opaque_of(OpaqueKind::OpenAiReasoningItemId)
            .unwrap()
            .data
            .starts_with("rs_")
    );
    assert!(
        rs.opaque_of(OpaqueKind::OpenAiEncryptedReasoning)
            .unwrap()
            .data
            .starts_with("gAAAA")
    );
    assert_eq!(call.id, "call_5GXBuXmucGIkbFfAryp6wDbC");
    assert_eq!(call.name, "get_weather");
    assert_eq!(call.arguments.get(), r#"{"city":"Paris","unit":"celsius"}"#);
    let [Block::ToolResult(res)] = r.messages[2].blocks.as_slice() else {
        panic!()
    };
    assert_eq!(res.call_id, call.id);
    assert_eq!(r.messages[2].role, Role::User);
    let cfg = r.reasoning.as_ref().unwrap();
    assert_eq!(cfg.effort, Some(ReasoningEffort::High));
    assert_eq!(cfg.summary, Some(ReasoningSummary::Auto));
    assert!(cfg.include_encrypted);
    assert_eq!(r.tools.len(), 1);
    r.validate().unwrap();
}

#[test]
fn tool_outputs_with_parts_images_and_files() {
    let r = generate("function-call-output-array");
    let [Block::ToolResult(res)] = r.messages[2].blocks.as_slice() else {
        panic!()
    };
    assert!(matches!(&res.content[0], Block::Text(t) if t.text == "Chart rendered (1 image)."));
    assert!(
        matches!(&res.content[1], Block::Image(i) if matches!(&i.source, Source::Base64(b) if b.media_type == "image/png"))
    );
    assert!(
        matches!(&res.content[2], Block::Document(d) if matches!(&d.source, Source::Base64(b) if b.media_type == "application/pdf"))
    );
    let ToolDef::Function(f) = &r.tools[0] else {
        panic!()
    };
    assert_eq!(f.strict, Some(true));
    assert!(f.parameters.as_ref().unwrap().get().contains("Weekly") || f.parameters.is_some());
}

#[test]
fn image_and_file_sources() {
    let r = generate("image-base64-file-id");
    let b = &r.messages[0].blocks;
    assert!(matches!(&b[1], Block::Image(i) if matches!(&i.source, Source::Base64(_))));
    assert!(
        matches!(&b[2], Block::Image(i) if matches!(&i.source, Source::FileId(f) if f.id == "file-6F2ksmvXxt4VdoqmHRw6kL" && f.origin.is(R)))
    );
    assert!(
        matches!(&b[3], Block::Image(i) if matches!(&i.source, Source::Url(u) if u.starts_with("https://")))
    );
    let r = generate("file-input-url");
    assert!(
        matches!(&r.messages[0].blocks[1], Block::Document(d) if matches!(&d.source, Source::Url(_)))
    );
    let r = generate("file-input-base64-file-id");
    assert!(
        matches!(&r.messages[0].blocks[2], Block::Document(d) if matches!(&d.source, Source::FileId(_)))
    );
}

#[test]
fn output_formats_tools_and_choices() {
    let r = generate("structured-output-json-schema");
    let OutputSpec::JsonSchema(s) = &r.output else {
        panic!()
    };
    assert_eq!(s.name.as_deref(), Some("calendar_event"));
    assert_eq!(s.strict, Some(true));
    assert!(s.description.is_some());
    assert_eq!(
        r.system,
        vec![Block::text("Extract the event information.")]
    );
    assert_eq!(generate("json-object-mode").output, OutputSpec::JsonObject);
    assert_eq!(generate("json-object-mode").sampling.temperature, Some(0.0));
    assert_eq!(
        generate("tool-choice-none").tool_choice,
        Some(ToolChoice::None)
    );
    assert_eq!(
        generate("tools-parallel").tool_choice,
        Some(ToolChoice::Required)
    );
    assert_eq!(generate("tools-parallel").parallel_tool_calls, Some(true));
    assert_eq!(
        generate("function-call-stream").tool_choice,
        Some(ToolChoice::Tool("get_weather".into()))
    );
    let r = generate("tool-choice-allowed-tools");
    assert!(matches!(&r.tool_choice, Some(ToolChoice::Unknown(i)) if i.origin.is(R)));
    assert!(matches!(&r.tools[2], ToolDef::Unknown(_)));
    assert_eq!(r.parallel_tool_calls, Some(false));
    let r = generate("tools-function");
    let ToolDef::Function(f) = &r.tools[0] else {
        panic!()
    };
    assert_eq!(f.strict, None);
}

#[test]
fn sampling_user_and_extras() {
    let r = generate("sampling-and-ids");
    assert_eq!(r.sampling.temperature, Some(0.2));
    assert_eq!(r.sampling.top_p, Some(0.9));
    assert_eq!(r.sampling.max_output_tokens, Some(64));
    assert_eq!(r.user.as_deref(), Some("5f2b8c1e9a7d4b3c8e6f1a2d3c4b5a69"));
    for key in [
        "user",
        "metadata",
        "service_tier",
        "truncation",
        "prompt_cache_key",
        "top_logprobs",
        "include",
    ] {
        assert!(r.extras.fields.contains_key(key), "{key}");
    }
    let r = generate("unknown-top-level-field");
    assert!(r.extras.fields.contains_key("x_future_field"));
    let r = generate("explicit-nulls");
    assert!(
        r.extras.fields.is_empty(),
        "nulls and defaults are presentation"
    );
    assert_eq!(r.tool_choice, Some(ToolChoice::Auto));
}

#[test]
fn unknown_items_references_breakpoints_and_phase() {
    let r = generate("unknown-item-type");
    assert_eq!(r.messages.len(), 2);
    assert!(matches!(&r.messages[1].blocks[..], [Block::Unknown(i)] if i.origin.is(R)));
    let r = generate("item-reference-breakpoint");
    assert!(
        matches!(&r.messages[0].blocks[..], [Block::Text(t)] if crate::openai_responses::message_reference(t).is_some()),
        "a reference to a message stands for it in an assistant turn"
    );
    assert_eq!(r.messages[0].role, Role::Assistant);
    let Block::Text(t) = &r.messages[1].blocks[0] else {
        panic!()
    };
    assert!(t.cache.is_some(), "explicit breakpoint is a cache hint");
    assert!(r.messages[2].extras.fields.contains_key("phase"));
    assert!(r.extras.fields.contains_key("prompt_cache_options"));
}

#[test]
fn input_tokens_requests_decode_as_count_tokens() {
    let body = fixture("requests/input_tokens", "tools-and-instructions", "json");
    let Request::CountTokens(r) = decode_req(RequestKind::CountTokens, &body) else {
        panic!()
    };
    assert_eq!(r.system.len(), 1);
    assert_eq!(r.reasoning.unwrap().effort, Some(ReasoningEffort::Low));
    assert!(r.extras.fields.contains_key("text.verbosity"));
    assert!(!r.extras.fields.contains_key("truncation"));
    assert_eq!(r.extras.form["set"]["truncation"], "disabled");
}

#[test]
fn allowlisted_headers_are_kept_and_forwarded() {
    let headers = HeaderList::new()
        .with("OpenAI-Beta", "responses=v1")
        .with("Authorization", "Bearer sk-secret");
    let req = OpenAiResponses::decode_request(
        RequestKind::Generate,
        br#"{"model":"m","input":"hi"}"#,
        &headers,
    )
    .unwrap();
    let (enc, _) = encode_req(&req);
    assert_eq!(enc.headers.get("openai-beta"), Some("responses=v1"));
    assert_eq!(enc.headers.get("authorization"), None);
    assert_eq!(enc.headers.get("content-type"), Some("application/json"));
}

#[test]
fn body_keys_shaped_like_headers_or_scopes_stay_in_the_body() {
    let body = br#"{"model":"m","input":"hi","header:authorization":"Bearer x","header:openai-beta":"v","@x":1,"~event":2}"#;
    let req = decode_req(RequestKind::Generate, body);
    let (enc, _) = encode_req(&req);
    assert_eq!(enc.headers.get("authorization"), None);
    assert_eq!(enc.headers.get("openai-beta"), None);
    assert_json_eq("header-shaped keys", body, &enc.body);
}

#[test]
fn invalid_bodies_are_invalid_requests() {
    for body in [
        &b"[1]"[..],
        b"{",
        br#"{"input":"x"}"#,
        br#"{"model":"m","max_output_tokens":"many"}"#,
    ] {
        let err = OpenAiResponses::decode_request(RequestKind::Generate, body, &HeaderList::new())
            .unwrap_err();
        assert_eq!(err.kind, kaeso_kpp::ErrorKind::InvalidRequest, "{err}");
    }
    let err =
        OpenAiResponses::decode_request(RequestKind::Embed, b"{}", &HeaderList::new()).unwrap_err();
    assert_eq!(err.unsupported_feature(), Some("embeddings"));
    let ok = br#"{"model":"m","input":"x","store":false,"background":false,"previous_response_id":null}"#;
    OpenAiResponses::decode_request(RequestKind::Generate, ok, &HeaderList::new()).unwrap();
    let stored = generate_from_body(
        br#"{"model":"m","input":"x","store":true,"previous_response_id":"resp_1"}"#,
    );
    assert_eq!(
        crate::openai_responses::stored_state(&stored),
        crate::openai_responses::StoredState {
            store: Some(true),
            previous: Some("resp_1".to_owned()),
        }
    );
    let sent = body_of(stored.clone());
    assert_eq!(
        (&sent["store"], &sent["previous_response_id"]),
        (&Value::Bool(true), &Value::from("resp_1"))
    );
    let plain = generate_from_body(br#"{"model":"m","input":"x","store":false}"#);
    assert_eq!(
        crate::openai_responses::stored_state(&plain).store,
        Some(false)
    );
    assert_eq!(
        crate::openai_responses::stored_state(&generate_from_body(br#"{"model":"m","input":"x"}"#)),
        Default::default()
    );
    let mut to_messages = crate::EgressCtx::new(&Request::Generate(stored.clone()));
    let err = crate::anthropic_messages::AnthropicMessages::encode_request(
        &Request::Generate(stored),
        &mut to_messages,
    )
    .unwrap_err();
    assert!(
        err.message.contains("previous_response_id") || err.message.contains("store"),
        "{err}"
    );
}

#[test]
fn typed_fields_changed_after_decoding_win_over_recorded_spellings() {
    let mut r = generate("explicit-nulls");
    r.system = vec![Block::text("Be nice.")];
    r.messages.push(Message::assistant("Hi."));
    r.sampling.max_output_tokens = Some(100);
    r.sampling.temperature = Some(0.5);
    r.sampling.top_p = Some(0.8);
    r.parallel_tool_calls = Some(false);
    r.tools
        .push(ToolDef::Function(FunctionTool::new("f", None)));
    r.tool_choice = Some(ToolChoice::Required);
    r.output = OutputSpec::JsonObject;
    let mut cfg = kaeso_kpp::ReasoningConfig::default();
    cfg.effort = Some(ReasoningEffort::Low);
    cfg.include_encrypted = true;
    r.reasoning = Some(cfg);
    r.user = Some("u".into());
    r.stream = StreamMode::on(true);
    let body = body_of(r);
    assert_eq!(body["instructions"], "Be nice.");
    assert_eq!(
        body["input"][1],
        json!({"role": "assistant", "content": "Hi."})
    );
    assert_eq!(body["max_output_tokens"], 100);
    assert_eq!(body["temperature"], 0.5);
    assert_eq!(body["top_p"], 0.8);
    assert_eq!(body["parallel_tool_calls"], false);
    assert_eq!(body["tools"], json!([{"type": "function", "name": "f"}]));
    assert_eq!(body["tool_choice"], "required");
    assert_eq!(body["text"]["format"], json!({"type": "json_object"}));
    assert_eq!(body["reasoning"], json!({"effort": "low"}));
    assert_eq!(body["include"], json!(["reasoning.encrypted_content"]));
    assert_eq!(body["safety_identifier"], "u");
    assert_eq!(body["stream"], true);
    assert_eq!(body["store"], Value::Null);
    assert_eq!(body["conversation"], Value::Null);

    let mut r = match decode_req(
        RequestKind::Generate,
        br#"{"model":"m","prompt":{"id":"p"}}"#,
    ) {
        Request::Generate(r) => r,
        _ => panic!(),
    };
    r.messages.push(Message::user("hi"));
    assert_eq!(
        body_of(r)["input"],
        json!([{"role": "user", "content": "hi"}])
    );

    for spelling in [r#"{"effort":null}"#, "null"] {
        let body = format!(r#"{{"model":"m","input":"x","reasoning":{spelling}}}"#);
        let mut r = match decode_req(RequestKind::Generate, body.as_bytes()) {
            Request::Generate(r) => r,
            _ => panic!(),
        };
        let mut cfg = r.reasoning.clone().unwrap_or_default();
        cfg.effort = Some(ReasoningEffort::High);
        r.reasoning = Some(cfg);
        assert_eq!(body_of(r)["reasoning"]["effort"], "high", "{spelling}");
    }
}

#[test]
fn count_tokens_requests_omit_create_only_fields() {
    let body = br#"{"input":"x","temperature":0.5,"stream":true}"#;
    let req = decode_req(RequestKind::CountTokens, body);
    let Request::CountTokens(r) = &req else {
        panic!()
    };
    assert_eq!(r.model, "");
    assert!(
        r.sampling.temperature.is_none(),
        "create-only fields stay extras"
    );
    let (enc, _) = encode_req(&req);
    assert_json_eq("count", body, &enc.body);
    let mut g = GenerateRequest::new("gpt-5.5").with_message(Message::user("hi"));
    g.sampling.max_output_tokens = Some(10);
    g.sampling.temperature = Some(1.0);
    g.user = Some("u".into());
    g.stream = StreamMode::on(true);
    let (enc, _) = encode_req(&Request::CountTokens(g));
    let v: Value = serde_json::from_slice(&enc.body).unwrap();
    assert_eq!(
        v,
        json!({"model": "gpt-5.5", "input": [{"role": "user", "content": "hi"}]})
    );
    assert_eq!(enc.path, INPUT_TOKENS_PATH);
    let err = OpenAiResponses::decode_request(
        RequestKind::Generate,
        br#"{"input":"x"}"#,
        &HeaderList::new(),
    )
    .unwrap_err();
    assert_eq!(err.param.as_deref(), Some("model"));
}

#[test]
fn request_errors_name_the_field_without_parser_positions() {
    let err = OpenAiResponses::decode_request(
        RequestKind::Generate,
        br#"{"model":"m","input":"x","max_output_tokens":"many"}"#,
        &HeaderList::new(),
    )
    .unwrap_err();
    assert_eq!(err.param.as_deref(), Some("max_output_tokens"));
    assert!(
        err.message
            .contains("`max_output_tokens` must be a non-negative integer"),
        "{}",
        err.message
    );
    assert!(!err.message.contains("line"), "{}", err.message);
    let err = OpenAiResponses::decode_request(
        RequestKind::Generate,
        br#"{"model":"m","input":"x","model":"n"}"#,
        &HeaderList::new(),
    )
    .unwrap_err();
    assert!(err.message.contains("duplicate"), "{}", err.message);
}

#[test]
fn a_request_repeating_an_unknown_key_is_refused_however_the_repeat_is_written() {
    let many: String = (0..20).map(|i| format!(r#","x{i}":{i}"#)).collect();
    for repeat in [r#","foo":1,"foo":2"#, r#","foo":1,"\u0066oo":2"#] {
        for extra in ["", many.as_str()] {
            let body = format!(r#"{{"model":"m","input":"x"{extra}{repeat}}}"#);
            let err = OpenAiResponses::decode_request(
                RequestKind::Generate,
                body.as_bytes(),
                &HeaderList::new(),
            )
            .unwrap_err();
            assert_eq!(
                err.message,
                "The request body is not a valid OpenAI Responses request: the body must be a JSON object without duplicate keys.",
                "{body}"
            );
        }
    }
}

#[test]
fn max_output_tokens_below_the_documented_minimum_is_refused() {
    for low in [0, 15] {
        let body = format!(r#"{{"model":"m","input":"x","max_output_tokens":{low}}}"#);
        let err = OpenAiResponses::decode_request(
            RequestKind::Generate,
            body.as_bytes(),
            &HeaderList::new(),
        )
        .unwrap_err();
        assert_eq!(err.kind, kaeso_kpp::ErrorKind::InvalidRequest);
        assert_eq!(err.param.as_deref(), Some("max_output_tokens"));
        assert_eq!(
            err.message,
            "The request body is not a valid OpenAI Responses request: `max_output_tokens` must be at least 16."
        );
    }
    let req = decode_req(
        RequestKind::Generate,
        br#"{"model":"m","input":"x","max_output_tokens":16}"#,
    );
    let Request::Generate(r) = &req else { panic!() };
    assert_eq!(r.sampling.max_output_tokens, Some(16));
    let count = decode_req(
        RequestKind::CountTokens,
        br#"{"model":"m","input":"x","max_output_tokens":0}"#,
    );
    let (enc, _) = encode_req(&count);
    assert_json_eq(
        "count",
        br#"{"model":"m","input":"x","max_output_tokens":0}"#,
        &enc.body,
    );
}

fn generate_from_body(body: &[u8]) -> GenerateRequest {
    match decode_req(RequestKind::Generate, body) {
        Request::Generate(r) => r,
        other => panic!("{other:?}"),
    }
}

#[test]
fn openrouter_reasoning_fields_work_on_responses_requests_and_exclude_hides_reasoning() {
    let budget = decode_req(
        RequestKind::Generate,
        br#"{"model":"claude-sonnet-5-5","input":"hi","reasoning":{"max_tokens":4096}}"#,
    );
    let Request::Generate(g) = &budget else {
        panic!()
    };
    let r = g.reasoning.as_ref().unwrap();
    assert_eq!(r.mode, Some(kaeso_kpp::ReasoningMode::Enabled));
    assert_eq!(r.budget_tokens, Some(4096));
    assert!(r.extras.fields.is_empty(), "{:?}", r.extras);
    let (same, _) = encode_req(&budget);
    let same_v: Value = serde_json::from_slice(&same.body).unwrap();
    assert_eq!(same_v["reasoning"], json!({"effort": "medium"}));
    let mut anth_req = budget.clone();
    if let Request::Generate(g) = &mut anth_req {
        g.sampling.max_output_tokens = Some(16_384);
    }
    let anth = crate::dispatch::encode_request(
        DialectId::AnthropicMessages,
        &anth_req,
        &mut EgressCtx::new(&anth_req),
    )
    .unwrap();
    let anth_v: Value = serde_json::from_slice(&anth.body).unwrap();
    assert_eq!(
        anth_v["thinking"],
        json!({"type": "enabled", "budget_tokens": 4096})
    );

    let on = decode_req(
        RequestKind::Generate,
        br#"{"model":"claude-sonnet-5-5","input":"hi","reasoning":{"enabled":true}}"#,
    );
    let mut on_anth = on.clone();
    if let Request::Generate(g) = &mut on_anth {
        g.sampling.max_output_tokens = Some(4096);
    }
    let anth = crate::dispatch::encode_request(
        DialectId::AnthropicMessages,
        &on_anth,
        &mut EgressCtx::new(&on_anth),
    )
    .unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&anth.body).unwrap()["thinking"],
        json!({"type": "adaptive"})
    );
    let (on_same, _) = encode_req(&on);
    assert!(
        serde_json::from_slice::<Value>(&on_same.body)
            .unwrap()
            .get("reasoning")
            .is_none()
    );

    let off = decode_req(
        RequestKind::Generate,
        br#"{"model":"gpt-5.5","input":"hi","reasoning":{"enabled":false}}"#,
    );
    let (off_same, _) = encode_req(&off);
    assert_eq!(
        serde_json::from_slice::<Value>(&off_same.body).unwrap()["reasoning"],
        json!({"effort": "none"})
    );

    let unknown = decode_req(
        RequestKind::Generate,
        br#"{"model":"claude-sonnet-5-5","input":"hi","reasoning":{"enabled":true,"custom_flag":1}}"#,
    );
    let mut unknown_anth = unknown.clone();
    if let Request::Generate(g) = &mut unknown_anth {
        g.sampling.max_output_tokens = Some(4096);
    }
    let err = crate::dispatch::check(
        DialectId::AnthropicMessages,
        &unknown_anth,
        &EgressCtx::new(&unknown_anth),
    )
    .unwrap_err();
    assert_eq!(err.unsupported_feature(), Some("reasoning.custom_flag"));

    for (body, param) in [
        (
            r#"{"model":"m","input":"x","reasoning":{"effort":"high","max_tokens":2048}}"#,
            "reasoning",
        ),
        (
            r#"{"model":"m","input":"x","reasoning":{"enabled":false,"effort":"low"}}"#,
            "reasoning.enabled",
        ),
        (
            r#"{"model":"m","input":"x","reasoning":{"max_tokens":"big"}}"#,
            "reasoning.max_tokens",
        ),
    ] {
        let err = OpenAiResponses::decode_request(
            RequestKind::Generate,
            body.as_bytes(),
            &HeaderList::new(),
        )
        .unwrap_err();
        assert_eq!(err.kind, kaeso_kpp::ErrorKind::InvalidRequest);
        assert_eq!(err.param.as_deref(), Some(param), "{body}: {err:?}");
    }

    let excl = decode_req(
        RequestKind::Generate,
        br#"{"model":"claude-sonnet-5-5","input":"hi","reasoning":{"effort":"high","exclude":true}}"#,
    );
    let mut thought = kaeso_kpp::ReasoningBlock::new(Origin::new(DialectId::AnthropicMessages));
    thought.text.push("Hidden thinking.".into());
    let mut resp = kaeso_kpp::Response::new(
        "msg_1",
        "claude-sonnet-5-5",
        vec![Block::Reasoning(thought), Block::text("Visible.")],
    );
    resp.stop = kaeso_kpp::StopReason::EndTurn;
    let out = OpenAiResponses::encode_response(
        &kaeso_kpp::Reply::Generate(resp),
        &crate::codec::EncodeCtx::for_request(excl.clone()).with_created_at(1_700_000_000),
    )
    .unwrap();
    let out_v: Value = serde_json::from_slice(&out).unwrap();
    assert!(
        out_v["output"]
            .as_array()
            .unwrap()
            .iter()
            .all(|item| item["type"] != "reasoning"),
        "{out_v}"
    );

    let mut enc = OpenAiResponses::stream_encoder(
        &crate::codec::EncodeCtx::for_request(excl).with_created_at(1_700_000_000),
    );
    let stream_events = vec![
        kaeso_kpp::StreamEvent::ResponseStart(kaeso_kpp::ResponseStart::new(
            "msg_1",
            "claude-sonnet-5-5",
        )),
        kaeso_kpp::StreamEvent::BlockStart(kaeso_kpp::BlockStart::new(
            0,
            kaeso_kpp::BlockHeader::Reasoning(kaeso_kpp::ReasoningHeader::new(Origin::new(
                DialectId::AnthropicMessages,
            ))),
        )),
        kaeso_kpp::StreamEvent::BlockDelta(kaeso_kpp::BlockDelta::new(
            0,
            kaeso_kpp::Delta::ReasoningText("Secret.".into()),
        )),
        kaeso_kpp::StreamEvent::BlockStop(kaeso_kpp::BlockStop::new(0)),
        kaeso_kpp::StreamEvent::BlockStart(kaeso_kpp::BlockStart::new(
            1,
            kaeso_kpp::BlockHeader::Text,
        )),
        kaeso_kpp::StreamEvent::BlockDelta(kaeso_kpp::BlockDelta::new(
            1,
            kaeso_kpp::Delta::Text("Hello.".into()),
        )),
        kaeso_kpp::StreamEvent::BlockStop(kaeso_kpp::BlockStop::new(1)),
        kaeso_kpp::StreamEvent::ResponseDelta(kaeso_kpp::ResponseDelta::new(
            Some(kaeso_kpp::StopReason::EndTurn),
            None,
        )),
        kaeso_kpp::StreamEvent::ResponseStop(kaeso_kpp::ResponseStop::default()),
    ];
    let mut bytes = Vec::new();
    for ev in &stream_events {
        bytes.extend(enc.encode(ev).unwrap());
    }
    bytes.extend(enc.finish().unwrap());
    let text = String::from_utf8(bytes).unwrap();
    assert!(!text.contains("Secret."), "{text}");
    assert!(text.contains("Hello."), "{text}");

    // Review fix #1: same-dialect Responses reply with `exclude: true` keeps message `@out{i}` overrides.
    let native_reply_body = serde_json::to_vec(&json!({
        "id": "resp_native_1",
        "object": "response",
        "created_at": 1_700_000_000,
        "status": "completed",
        "model": "gpt-5.5",
        "output": [
            {
                "id": "rs_real_0",
                "type": "reasoning",
                "summary": [{ "type": "summary_text", "text": "Hidden thought." }]
            },
            {
                "id": "msg_real_1",
                "type": "message",
                "status": "completed",
                "role": "assistant",
                "phase": "final_answer",
                "content": [{ "type": "output_text", "text": "Visible answer.", "annotations": [] }]
            }
        ],
        "usage": {
            "input_tokens": 10,
            "input_tokens_details": { "cached_tokens": 0 },
            "output_tokens": 20,
            "output_tokens_details": { "reasoning_tokens": 12 },
            "total_tokens": 30
        }
    }))
    .unwrap();
    let native_reply = OpenAiResponses::decode_response(
        200,
        &HeaderList::new(),
        &native_reply_body,
        &EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off),
    )
    .unwrap();
    let decode_v = |v: Value| {
        let bytes = serde_json::to_vec(&v).unwrap();
        decode_req(RequestKind::Generate, &bytes)
    };
    let excl_req = decode_v(json!({
        "model": "gpt-5.5",
        "input": "Hi",
        "reasoning": { "effort": "high", "exclude": true }
    }));
    let native_out: Value = serde_json::from_slice(
        &OpenAiResponses::encode_response(
            &native_reply,
            &crate::codec::EncodeCtx::for_request(excl_req.clone()),
        )
        .unwrap(),
    )
    .unwrap();
    let output = native_out["output"].as_array().unwrap();
    assert_eq!(output.len(), 1, "{native_out}");
    assert_eq!(output[0]["type"], "message");
    assert_eq!(output[0]["id"], "msg_real_1", "{native_out}");
    assert_eq!(output[0]["phase"], "final_answer", "{native_out}");
    assert_eq!(
        native_out["usage"]["output_tokens_details"]["reasoning_tokens"],
        12
    );

    // Review fix #4: same-dialect Responses stream with `exclude: true` strips reasoning from `response.completed`.
    let native_sse = concat!(
        "event: response.created\n",
        "data: {\"type\":\"response.created\",\"sequence_number\":0,\"response\":{\"id\":\"resp_s1\",\"object\":\"response\",\"created_at\":1700000000,\"status\":\"in_progress\",\"model\":\"gpt-5.5\",\"output\":[]}}\n\n",
        "event: response.output_item.added\n",
        "data: {\"type\":\"response.output_item.added\",\"sequence_number\":1,\"output_index\":0,\"item\":{\"id\":\"rs_s0\",\"type\":\"reasoning\",\"summary\":[]}}\n\n",
        "event: response.reasoning_summary_part.added\n",
        "data: {\"type\":\"response.reasoning_summary_part.added\",\"sequence_number\":2,\"item_id\":\"rs_s0\",\"output_index\":0,\"summary_index\":0,\"part\":{\"type\":\"summary_text\",\"text\":\"\"}}\n\n",
        "event: response.reasoning_summary_text.delta\n",
        "data: {\"type\":\"response.reasoning_summary_text.delta\",\"sequence_number\":3,\"item_id\":\"rs_s0\",\"output_index\":0,\"summary_index\":0,\"delta\":\"Secret stream thought.\"}\n\n",
        "event: response.output_item.done\n",
        "data: {\"type\":\"response.output_item.done\",\"sequence_number\":4,\"output_index\":0,\"item\":{\"id\":\"rs_s0\",\"type\":\"reasoning\",\"summary\":[{\"type\":\"summary_text\",\"text\":\"Secret stream thought.\"}]}}\n\n",
        "event: response.output_item.added\n",
        "data: {\"type\":\"response.output_item.added\",\"sequence_number\":5,\"output_index\":1,\"item\":{\"id\":\"msg_s1\",\"type\":\"message\",\"status\":\"in_progress\",\"role\":\"assistant\",\"content\":[]}}\n\n",
        "event: response.content_part.added\n",
        "data: {\"type\":\"response.content_part.added\",\"sequence_number\":6,\"item_id\":\"msg_s1\",\"output_index\":1,\"content_index\":0,\"part\":{\"type\":\"output_text\",\"text\":\"\",\"annotations\":[]}}\n\n",
        "event: response.output_text.delta\n",
        "data: {\"type\":\"response.output_text.delta\",\"sequence_number\":7,\"item_id\":\"msg_s1\",\"output_index\":1,\"content_index\":0,\"delta\":\"Visible stream.\"}\n\n",
        "event: response.content_part.done\n",
        "data: {\"type\":\"response.content_part.done\",\"sequence_number\":8,\"item_id\":\"msg_s1\",\"output_index\":1,\"content_index\":0,\"part\":{\"type\":\"output_text\",\"text\":\"Visible stream.\",\"annotations\":[]}}\n\n",
        "event: response.output_item.done\n",
        "data: {\"type\":\"response.output_item.done\",\"sequence_number\":9,\"output_index\":1,\"item\":{\"id\":\"msg_s1\",\"type\":\"message\",\"status\":\"completed\",\"role\":\"assistant\",\"content\":[{\"type\":\"output_text\",\"text\":\"Visible stream.\",\"annotations\":[]}]}}\n\n",
        "event: response.completed\n",
        "data: {\"type\":\"response.completed\",\"sequence_number\":10,\"response\":{\"id\":\"resp_s1\",\"object\":\"response\",\"created_at\":1700000000,\"status\":\"completed\",\"model\":\"gpt-5.5\",\"extra_tag\":true,\"output\":[{\"id\":\"rs_s0\",\"type\":\"reasoning\",\"summary\":[{\"type\":\"summary_text\",\"text\":\"Secret stream thought.\"}]},{\"id\":\"msg_s1\",\"type\":\"message\",\"status\":\"completed\",\"role\":\"assistant\",\"content\":[{\"type\":\"output_text\",\"text\":\"Visible stream.\",\"annotations\":[]}]}]}}\n\n"
    );
    let mut dec = OpenAiResponses::stream_decoder(&EgressCtx::for_kind(
        RequestKind::Generate,
        StreamMode::on(true),
    ));
    let mut native_evs = dec.feed(native_sse.as_bytes());
    native_evs.extend(dec.finish());
    let mut native_enc =
        OpenAiResponses::stream_encoder(&crate::codec::EncodeCtx::for_request(excl_req));
    let mut native_bytes = Vec::new();
    for ev in &native_evs {
        native_bytes.extend(native_enc.encode(ev).unwrap());
    }
    native_bytes.extend(native_enc.finish().unwrap());
    let native_text = String::from_utf8(native_bytes).unwrap();
    assert!(
        !native_text.contains("Secret stream thought"),
        "{native_text}"
    );
    assert!(
        !native_text.contains(r#""type":"reasoning""#),
        "{native_text}"
    );
    assert!(native_text.contains("Visible stream."), "{native_text}");

    // Review fix #5: `effort: null` + `max_tokens` keeps mapped effort, and `exclude: false` omits empty `reasoning: {}`.
    let null_effort_budget = decode_v(json!({
        "model": "gpt-5.5",
        "input": "Hi",
        "reasoning": { "effort": null, "max_tokens": 4096 }
    }));
    let encoded_budget: Value = serde_json::from_slice(
        &OpenAiResponses::encode_request(
            &null_effort_budget,
            &mut EgressCtx::new(&null_effort_budget),
        )
        .unwrap()
        .body,
    )
    .unwrap();
    assert_eq!(encoded_budget["reasoning"], json!({ "effort": "medium" }));

    let excl_false = decode_v(json!({
        "model": "gpt-5.5",
        "input": "Hi",
        "reasoning": { "exclude": false }
    }));
    let encoded_excl_false: Value = serde_json::from_slice(
        &OpenAiResponses::encode_request(&excl_false, &mut EgressCtx::new(&excl_false))
            .unwrap()
            .body,
    )
    .unwrap();
    assert!(
        encoded_excl_false.get("reasoning").is_none(),
        "{encoded_excl_false}"
    );
}

// Each refused body with its message and `param`.
const REFUSED_BODIES: [(&[u8], &str, Option<&str>); 12] = [
    (b"{\"model\": \"m\", ", "the body is not valid JSON", None),
    (
        b"{\"model\": \"m\", \"input\": \"\xff\"}",
        "the body is not valid JSON",
        None,
    ),
    (
        b"[\"m\", \"x\"]",
        "the body must be a JSON object without duplicate keys",
        None,
    ),
    (
        b"\"m\"",
        "the body must be a JSON object without duplicate keys",
        None,
    ),
    (
        b"{\"model\": \"m\", \"model\": \"n\", \"input\": \"x\"}",
        "the body must be a JSON object without duplicate keys",
        None,
    ),
    (
        b"{\"model\": \"m\", \"input\": \"x\", \"foo\": 1, \"foo\": 2}",
        "the body must be a JSON object without duplicate keys",
        None,
    ),
    (
        b"\n  {\"model\": 5, \"input\": \"x\"}",
        "`model` must be a string",
        Some("model"),
    ),
    (
        b"{\"model\": \"m\", \"input\": 5}",
        "`input` must be a string or an array of items",
        Some("input"),
    ),
    (
        b"{\"model\": \"m\", \"input\": \"x\", \"reasoning\": {\"effort\": 3}}",
        "`reasoning.effort` must be a string",
        Some("reasoning.effort"),
    ),
    (
        b"{\"model\": \"m\", \"input\": \"x\"} trailing",
        "the body is not valid JSON",
        None,
    ),
    (
        b"\xef\xbb\xbf{\"model\": \"m\", \"input\": \"x\"}",
        "the body is not valid JSON",
        None,
    ),
    (b"", "the body is not valid JSON", None),
];

#[test]
fn a_body_read_in_one_pass_is_refused_as_a_whole_read_refuses_it() {
    for (body, message, param) in REFUSED_BODIES {
        let err = OpenAiResponses::decode_request(RequestKind::Generate, body, &HeaderList::new())
            .unwrap_err();
        assert_eq!(
            err.message,
            format!("The request body is not a valid OpenAI Responses request: {message}."),
            "{}",
            String::from_utf8_lossy(body)
        );
        assert_eq!(err.param.as_deref(), param);
    }
    let body = fixture("requests", "codex-model-switch", "json");
    let spaced = [b" \r\n\t".as_slice(), &body, b"\n "].concat();
    assert_eq!(
        serde_json::to_value(decode_req(RequestKind::Generate, &spaced)).unwrap(),
        serde_json::to_value(decode_req(RequestKind::Generate, &body)).unwrap()
    );
}

#[test]
fn a_body_read_once_reads_as_a_whole_read_does() {
    let mut bodies: Vec<Vec<u8>> = fixtures(DIR, "requests", "json")
        .into_iter()
        .map(|(_, body)| body)
        .collect();
    let base = String::from_utf8(fixture("requests", "codex-model-switch", "json")).unwrap();
    let inner = base.trim().strip_prefix('{').unwrap();
    for extra in [
        r#""\u006dodel":"x","#,
        r#""foo":1,"f\u006fo":2,"#,
        r#""\ud800":1,"#,
        r#""temperature":1e400,"#,
        r#""metadata":null,"#,
        r#""user":"\ud83d","#,
        r#""safety_identifier":null,"user":"u","#,
    ] {
        bodies.push(format!("{{{extra}{inner}").into_bytes());
    }
    bodies.extend([b"null".to_vec(), b"5".to_vec(), b"[]".to_vec(), Vec::new()]);
    bodies.push(
        format!(
            r#"{{"model":"m","input":"{}"}}"#,
            "x\\n\\\"".repeat(200_000)
        )
        .into_bytes(),
    );
    let mut accepted = 0;
    for body in &bodies {
        let whole = super::request::read_whole(body);
        let read = crate::read::Body::new(body, false);
        match (super::request::read_once(read), &whole) {
            (Some((text, read)), Ok((whole_text, whole_read))) => {
                accepted += 1;
                assert_eq!(text, *whole_text);
                assert_eq!(format!("{read:?}"), format!("{whole_read:?}"));
            }
            (Some((text, _)), Err(_)) => assert!(
                crate::scan::members(text).is_none(),
                "read once took a body a whole read refuses for more than its keys"
            ),
            (None, _) => {}
        }
        let decoded =
            OpenAiResponses::decode_request(RequestKind::Generate, body, &HeaderList::new());
        if let Err(e) = &whole {
            assert_eq!(decoded.unwrap_err().message, e.message);
        }
    }
    assert!(accepted > 50, "{accepted}");
}
