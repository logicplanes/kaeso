#![cfg(test)]

use std::path::Path;
use std::sync::Arc;

use kaeso_codecs::openai_chat::ChatProfile;
use kaeso_codecs::openai_responses::ResponsesProfile;
use kaeso_codecs::sse::{SseItem, parse_all};
use kaeso_codecs::{EgressCtx, EncodeCtx, HeaderList, dispatch};
use kaeso_kpp::{DialectId, KppError, Request, RequestKind};
use serde_json::{Value, json};

const A: DialectId = DialectId::AnthropicMessages;
const C: DialectId = DialectId::OpenAiChat;
const R: DialectId = DialectId::OpenAiResponses;

fn fixture(dialect: DialectId, path: &str) -> Vec<u8> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(dialect.as_str())
        .join(path);
    std::fs::read(file).unwrap()
}

fn codex(name: &str) -> Value {
    serde_json::from_slice(&fixture(R, &format!("requests/{name}.json"))).unwrap()
}

fn decode(body: &Value) -> Request {
    let mut req = dispatch::decode_request(
        R,
        RequestKind::Generate,
        &serde_json::to_vec(body).unwrap(),
        &HeaderList::new(),
    )
    .unwrap();
    if let Request::Generate(g) = &mut req {
        g.sampling.max_output_tokens.get_or_insert(4096);
    }
    req
}

fn xai(req: &Request) -> EgressCtx {
    EgressCtx::new(req)
        .with_provider("xai")
        .with_family("grok")
        .with_responses_profile(
            ResponsesProfile::compatible("SpaceX")
                .xai_web_search()
                .xai_input_items()
                .without_null_reasoning_content(),
        )
}

fn openai(req: &Request) -> EgressCtx {
    EgressCtx::new(req)
        .with_provider("openai")
        .with_responses_profile(ResponsesProfile::OPENAI)
}

fn mistral(req: &Request) -> EgressCtx {
    EgressCtx::new(req)
        .with_provider("mistral")
        .with_chat_profile(ChatProfile::compatible("Mistral").system_role())
}

fn sent_with(target: DialectId, req: &Request, mut ctx: EgressCtx) -> (Value, Vec<String>) {
    let body = send(target, req, &mut ctx).unwrap_or_else(|e| panic!("{target}: {e}"));
    (body, ctx.left_out)
}

fn texts(blocks: &Value) -> Vec<&str> {
    blocks
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["text"].as_str().unwrap())
        .collect()
}

fn roles(messages: &Value) -> Vec<&str> {
    messages
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["role"].as_str().unwrap())
        .collect()
}

fn send(target: DialectId, req: &Request, ctx: &mut EgressCtx) -> Result<Value, KppError> {
    dispatch::check(target, req, ctx)?;
    let enc = dispatch::encode_request(target, req, ctx)?;
    Ok(serde_json::from_slice(&enc.body).unwrap())
}

fn tool_names(target: DialectId, body: &Value) -> Vec<String> {
    body["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| match target {
            C => t["function"]["name"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            _ => t["name"]
                .as_str()
                .or(t["type"].as_str())
                .unwrap_or_default()
                .to_owned(),
        })
        .collect()
}

fn renamed(bytes: &[u8], from: &str, to: &str) -> Vec<u8> {
    String::from_utf8(bytes.to_vec())
        .unwrap()
        .replace(from, to)
        .into_bytes()
}

fn reply_items(provider: DialectId, body: &[u8], app: &Arc<Request>, ctx: &EgressCtx) -> Value {
    let reply = dispatch::decode_response(provider, 200, &HeaderList::new(), body, ctx).unwrap();
    let out =
        dispatch::encode_response(R, &reply, &EncodeCtx::for_request(Arc::clone(app))).unwrap();
    serde_json::from_slice::<Value>(&out).unwrap()["output"].clone()
}

fn stream_events(
    provider: DialectId,
    bytes: &[u8],
    app: &Arc<Request>,
    ctx: &EgressCtx,
) -> Vec<Value> {
    let mut dec = dispatch::stream_decoder(provider, ctx).unwrap();
    let mut events = dec.feed(bytes);
    events.extend(dec.finish());
    let mut enc = dispatch::stream_encoder(R, &EncodeCtx::for_request(Arc::clone(app))).unwrap();
    let mut out = Vec::new();
    for e in &events {
        out.extend(enc.encode(e).unwrap());
    }
    out.extend(enc.finish().unwrap());
    parse_all(&out)
        .unwrap()
        .into_iter()
        .filter_map(|i| match i {
            SseItem::Event(e) => serde_json::from_str(&e.data).ok(),
            _ => None,
        })
        .collect()
}

fn calls(items: &[Value]) -> Vec<Value> {
    items
        .iter()
        .filter(|i| i["type"] == "function_call")
        .map(|i| json!({"name": i["name"], "namespace": i["namespace"]}))
        .collect()
}

fn done_items(events: &[Value]) -> Vec<Value> {
    events
        .iter()
        .filter(|e| e["type"] == "response.output_item.done")
        .map(|e| e["item"].clone())
        .collect()
}

#[test]
fn namespace_tools_flatten_for_every_target_without_namespaces() {
    let req = decode(&codex("codex-namespace-tools"));
    let flat = [
        "exec_command",
        "multi_agent_v1__spawn_agent",
        "multi_agent_v1__wait_agent",
        "mcp__fake__echo",
    ];
    for (target, mut ctx) in [
        (A, EgressCtx::new(&req)),
        (C, EgressCtx::new(&req)),
        (R, xai(&req)),
    ] {
        let sent = send(target, &req, &mut ctx).unwrap_or_else(|e| panic!("{target}: {e}"));
        assert_eq!(&tool_names(target, &sent)[..4], flat, "{target}");
        let text = sent.to_string();
        assert!(!text.contains("namespace\""), "{target}: {sent}");
        assert_eq!(
            sent.get("client_metadata").is_some(),
            target == R,
            "only the same format keeps `client_metadata`: {target}"
        );
        let call = match target {
            A => sent["messages"][2]["content"][0]["name"].clone(),
            C => sent["messages"][3]["tool_calls"][0]["function"]["name"].clone(),
            _ => sent["input"][2]["name"].clone(),
        };
        assert_eq!(call, "mcp__fake__echo", "{target}: {sent}");
    }
    let echo = match send(A, &req, &mut EgressCtx::new(&req)).unwrap()["tools"][3]["description"]
        .as_str()
    {
        Some(d) => d.to_owned(),
        None => panic!("the flattened tool has no description"),
    };
    assert_eq!(echo, "Tools in the mcp__fake namespace.\n\nEcho text back");
}

#[test]
fn a_namespace_description_reaches_the_model_once() {
    let req = decode(&codex("codex-namespace-tools"));
    let spawn = "Spawn a sub-agent for a well-scoped task. Returns the spawned agent id plus the user-facing nickname when available.";
    let wait = "Wait for agents to reach a final status. Completed statuses may include the agent's final message. Returns empty status when timed out. Once the agent reaches a final status, a notification message will be received containing the same completed status.";
    for (target, mut ctx) in [
        (A, EgressCtx::new(&req)),
        (C, EgressCtx::new(&req)),
        (R, xai(&req)),
    ] {
        let sent = send(target, &req, &mut ctx).unwrap_or_else(|e| panic!("{target}: {e}"));
        let descriptions: Vec<Value> = sent["tools"].as_array().unwrap()[1..3]
            .iter()
            .map(|t| match target {
                C => t["function"]["description"].clone(),
                _ => t["description"].clone(),
            })
            .collect();
        assert_eq!(
            descriptions,
            [
                json!(format!(
                    "Tools for spawning and managing sub-agents.\n\n{spawn}"
                )),
                json!(wait),
            ],
            "{target}"
        );
        assert_eq!(
            sent.to_string()
                .matches("Tools for spawning and managing sub-agents.")
                .count(),
            1,
            "{target}: {sent}"
        );
    }
}

#[test]
fn openai_keeps_namespaces_and_client_metadata() {
    let body = codex("codex-namespace-tools");
    let req = decode(&body);
    let sent = send(R, &req, &mut openai(&req)).unwrap();
    let mut want = body.clone();
    want["max_output_tokens"] = json!(4096);
    assert_eq!(sent, want);
}

#[test]
fn namespaced_calls_come_back_with_their_namespace() {
    let app = Arc::new(decode(&codex("codex-namespace-tools")));
    let want = vec![json!({"name": "echo", "namespace": "mcp__fake"})];

    let mut ctx = xai(&app);
    send(R, &app, &mut ctx).unwrap();
    let body = fixture(R, "providers/xai/responses/recorded-tools-function.json");
    let body = renamed(&body, "\"get_current_weather\"", "\"mcp__fake__echo\"");
    let items = reply_items(R, &body, &app, &ctx);
    assert_eq!(calls(items.as_array().unwrap()), want, "xAI reply");
    let sse = fixture(R, "providers/xai/streams/recorded-function-call-stream.sse");
    let sse = renamed(&sse, "\"get_weather\"", "\"mcp__fake__echo\"");
    let events = stream_events(R, &sse, &app, &ctx);
    assert_eq!(calls(&done_items(&events)), want, "xAI stream");
    let added: Vec<Value> = events
        .iter()
        .filter(|e| {
            e["type"] == "response.output_item.added" && e["item"]["type"] == "function_call"
        })
        .map(|e| e["item"]["namespace"].clone())
        .collect();
    assert_eq!(added, vec![json!("mcp__fake")]);

    let mut ctx = EgressCtx::new(&app).with_provider("anthropic");
    send(A, &app, &mut ctx).unwrap();
    let body = fixture(A, "responses/tools-single.json");
    let body = renamed(&body, "\"get_weather\"", "\"mcp__fake__echo\"");
    let items = reply_items(A, &body, &app, &ctx);
    assert_eq!(calls(items.as_array().unwrap()), want, "Anthropic reply");
    let sse = renamed(
        &fixture(A, "streams/tools-single.sse"),
        "\"get_weather\"",
        "\"mcp__fake__echo\"",
    );
    let events = stream_events(A, &sse, &app, &ctx);
    assert_eq!(calls(&done_items(&events)), want, "Anthropic stream");
}

#[test]
fn calls_the_app_did_not_namespace_keep_their_name() {
    let app = Arc::new(decode(&codex("codex-namespace-tools")));
    let ctx = xai(&app);
    let body = fixture(R, "providers/xai/responses/recorded-tools-function.json");
    let items = reply_items(R, &body, &app, &ctx);
    assert_eq!(
        calls(items.as_array().unwrap()),
        vec![json!({"name": "get_current_weather", "namespace": null})]
    );
}

#[test]
fn a_flattened_name_that_is_taken_is_refused() {
    let mut body = codex("codex-namespace-tools");
    body["tools"].as_array_mut().unwrap().push(json!({
        "type": "function",
        "name": "mcp__fake__echo",
        "parameters": {"type": "object"},
    }));
    let req = decode(&body);
    let e = send(A, &req, &mut EgressCtx::new(&req)).unwrap_err();
    assert_eq!(e.unsupported_feature(), Some("namespace tool"));
    assert_eq!(e.param.as_deref(), Some("tools[4]"));
    assert!(e.message.contains("`mcp__fake__echo`"), "{}", e.message);
    assert!(send(R, &req, &mut EgressCtx::new(&req)).is_ok());
}

#[test]
fn namespaces_with_fields_kaeso_does_not_know_are_refused() {
    let mut body = codex("codex-namespace-tools");
    body["tools"][2]["future_field"] = json!(true);
    let req = decode(&body);
    let e = send(A, &req, &mut EgressCtx::new(&req)).unwrap_err();
    assert_eq!(e.unsupported_feature(), Some("tools[2].future_field"));
    assert_eq!(e.param.as_deref(), Some("tools[2].future_field"));
    body["tools"][2]
        .as_object_mut()
        .unwrap()
        .remove("future_field");
    body["tools"][2]["tools"][0]["future_field"] = json!(true);
    let req = decode(&body);
    let e = send(A, &req, &mut EgressCtx::new(&req)).unwrap_err();
    assert_eq!(e.param.as_deref(), Some("tools[2].tools[0].future_field"));
    assert!(send(R, &req, &mut EgressCtx::new(&req)).is_ok());
}

#[test]
fn hosted_web_search_becomes_anthropics_server_tool() {
    let mut body = codex("codex-namespace-tools");
    body["tools"][3] = json!({
        "type": "web_search",
        "external_web_access": true,
        "search_context_size": "medium",
        "filters": {"allowed_domains": ["docs.kaeso.app"]},
        "user_location": {"type": "approximate", "city": "Berlin", "country": "DE", "region": null, "timezone": "Europe/Berlin"},
    });
    let req = decode(&body);
    let sent = send(A, &req, &mut EgressCtx::new(&req)).unwrap();
    assert_eq!(
        sent["tools"][4],
        json!({
            "type": "web_search_20250305",
            "name": "web_search",
            "allowed_domains": ["docs.kaeso.app"],
            "user_location": {"type": "approximate", "city": "Berlin", "country": "DE", "timezone": "Europe/Berlin"},
        })
    );
}

#[test]
fn web_search_settings_claude_cannot_honour_are_refused() {
    for (field, value, param) in [
        (
            "search_context_size",
            json!("high"),
            "tools[3].search_context_size",
        ),
        (
            "filters",
            json!({"blocked_domains": ["example.com"]}),
            "tools[3].filters.blocked_domains",
        ),
        (
            "user_location",
            json!({"type": "exact"}),
            "tools[3].user_location.type",
        ),
    ] {
        let mut body = codex("codex-namespace-tools");
        body["tools"][3][field] = value;
        let req = decode(&body);
        let e = send(A, &req, &mut EgressCtx::new(&req)).unwrap_err();
        assert_eq!(e.param.as_deref(), Some(param), "{field}");
        assert!(e.message.contains("Anthropic Messages"), "{}", e.message);
    }
    let mut body = codex("codex-namespace-tools");
    body["tools"][3]["external_web_access"] = json!("yes");
    let req = decode(&body);
    let e = send(A, &req, &mut EgressCtx::new(&req)).unwrap_err();
    assert_eq!(e.param.as_deref(), Some("tools[3].external_web_access"));
    assert!(e.message.contains("`true` or `false`"), "{}", e.message);
}

#[test]
fn a_cached_only_web_search_is_left_out_where_search_is_always_live() {
    let mut body = codex("codex-developer-resume");
    body["tools"][1]["external_web_access"] = json!(false);
    let req = decode(&body);
    for (target, ctx) in [(A, EgressCtx::new(&req)), (R, xai(&req))] {
        let (sent, left_out) = sent_with(target, &req, ctx);
        assert_eq!(tool_names(target, &sent), ["exec_command"], "{target}");
        assert_eq!(left_out, ["tools[1]"], "{target}");
    }
    let (sent, left_out) = sent_with(R, &req, openai(&req));
    assert_eq!(sent["tools"][1], body["tools"][1]);
    assert!(left_out.is_empty());
}

#[test]
fn every_hosted_search_type_is_treated_as_web_search() {
    for ty in [
        "web_search_preview",
        "web_search_preview_2025_03_11",
        "web_search_2025_08_26",
    ] {
        let mut body = codex("codex-developer-resume");
        body["tools"][1] = json!({"type": ty, "search_context_size": "medium"});
        let req = decode(&body);
        let (sent, _) = sent_with(A, &req, EgressCtx::new(&req));
        assert_eq!(sent["tools"][1]["type"], "web_search_20250305", "{ty}");
        let (sent, _) = sent_with(R, &req, xai(&req));
        assert_eq!(sent["tools"][1], json!({"type": "web_search"}), "{ty}");
        let (sent, left_out) = sent_with(C, &req, mistral(&req));
        assert_eq!(tool_names(C, &sent), ["exec_command"], "{ty}");
        assert_eq!(left_out, ["tools[1]"], "{ty}");
    }
}

#[test]
fn image_results_are_left_out_for_claude_and_asked_of_xai() {
    let mut body = codex("codex-developer-resume");
    body["tools"][1]["search_content_types"] = json!(["text", "image"]);
    let req = decode(&body);
    let (sent, left_out) = sent_with(A, &req, EgressCtx::new(&req));
    assert_eq!(
        sent["tools"][1],
        json!({"type": "web_search_20250305", "name": "web_search"})
    );
    assert_eq!(left_out, ["tools[1].search_content_types"]);
    let (sent, left_out) = sent_with(R, &req, xai(&req));
    assert_eq!(
        sent["tools"][1],
        json!({"type": "web_search", "enable_image_search": true})
    );
    assert!(left_out.is_empty());

    body["tools"][1]["search_content_types"] = json!(["text"]);
    let req = decode(&body);
    assert!(sent_with(A, &req, EgressCtx::new(&req)).1.is_empty());
}

#[test]
fn claudes_web_searches_reach_the_app_as_web_search_calls() {
    let app = Arc::new(decode(&codex("codex-namespace-tools")));
    let ctx = EgressCtx::new(&app).with_provider("anthropic");
    let want = json!({
        "id": "ws_kaeso_msg01R2R14PadDFvMb1xgawpzvm_1",
        "type": "web_search_call",
        "status": "completed",
        "action": {"type": "search", "query": "claude shannon birth date"},
    });
    let items = reply_items(
        A,
        &fixture(A, "responses/web-search-server-tool.json"),
        &app,
        &ctx,
    );
    assert_eq!(items[1], want);
    assert_eq!(items.as_array().unwrap().len(), 3, "{items}");

    let events = stream_events(
        A,
        &fixture(A, "streams/web-search-server-tool.sse"),
        &app,
        &ctx,
    );
    let search: Vec<&str> = events
        .iter()
        .filter(|e| e["item_id"] == want["id"] || e["item"]["id"] == want["id"])
        .map(|e| e["type"].as_str().unwrap())
        .collect();
    assert_eq!(
        search,
        [
            "response.output_item.added",
            "response.web_search_call.in_progress",
            "response.web_search_call.searching",
            "response.web_search_call.completed",
            "response.output_item.done",
        ]
    );
    assert_eq!(done_items(&events)[1], want);
}

#[test]
fn a_search_without_results_stays_in_progress() {
    let app = Arc::new(decode(&codex("codex-namespace-tools")));
    let ctx = EgressCtx::new(&app).with_provider("anthropic");
    let items = reply_items(A, &fixture(A, "responses/pause-turn.json"), &app, &ctx);
    let statuses: Vec<&Value> = items
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["type"] == "web_search_call")
        .map(|i| &i["status"])
        .collect();
    assert_eq!(statuses, [&json!("completed"), &json!("in_progress")]);
}

#[test]
fn earlier_web_searches_are_left_out_for_claude() {
    let req = decode(&codex("codex-web-search-resume"));
    let sent = send(A, &req, &mut EgressCtx::new(&req)).unwrap();
    let turns: Vec<(&str, &str)> = sent["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            (
                m["role"].as_str().unwrap(),
                m["content"][0]["text"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        &turns[1..],
        [
            ("user", "When was Claude Shannon born?"),
            ("assistant", "Claude Shannon was born on April 30, 1916."),
            ("user", "And where?"),
        ]
    );
}

#[test]
fn web_searches_kaeso_reported_are_left_out_for_openai_and_others_kept() {
    let body = codex("codex-web-search-resume");
    let req = decode(&body);
    let sent = send(R, &req, &mut EgressCtx::new(&req)).unwrap();
    assert_eq!(sent["input"][2], body["input"][2]);

    let mut ours = body.clone();
    ours["input"][2]["id"] = json!("ws_kaeso_msg01R2R14PadDFvMb1xgawpzvm_1");
    let req = decode(&ours);
    let (sent, left_out) = sent_with(R, &req, EgressCtx::new(&req));
    assert_eq!(
        left_out,
        ["web_search_call ws_kaeso_msg01R2R14PadDFvMb1xgawpzvm_1"]
    );
    let types: Vec<&str> = sent["input"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["type"].as_str().unwrap())
        .collect();
    assert_eq!(types, ["message", "message", "message", "message"]);
}

fn decode_as(dialect: DialectId, body: &Value) -> Request {
    dispatch::decode_request(
        dialect,
        RequestKind::Generate,
        &serde_json::to_vec(body).unwrap(),
        &HeaderList::new(),
    )
    .unwrap()
}

fn content_types(message: &Value) -> Vec<&str> {
    message["content"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["type"].as_str().unwrap())
        .collect()
}

#[test]
fn leading_developer_messages_become_claudes_system_prompt() {
    let body = codex("codex-developer-resume");
    let req = decode(&body);
    let Request::Generate(g) = &req else {
        panic!("not a generation")
    };
    assert_eq!(
        g.system.len(),
        4,
        "the decoder hoists items with an `id` too"
    );
    let (sent, _) = sent_with(A, &req, EgressCtx::new(&req));
    let developer: Vec<&str> = body["input"].as_array().unwrap()[..2]
        .iter()
        .flat_map(|m| texts(&m["content"]))
        .collect();
    assert_eq!(texts(&sent["system"]), developer);
    assert_eq!(
        roles(&sent["messages"]),
        ["user", "user", "assistant", "user"]
    );
}

#[test]
fn instructions_lead_the_hoisted_developer_messages() {
    let mut body = codex("codex-developer-resume");
    body["instructions"] = json!("Answer briefly.");
    let req = decode(&body);
    let (sent, _) = sent_with(A, &req, EgressCtx::new(&req));
    let system = texts(&sent["system"]);
    assert_eq!(system[0], "Answer briefly.");
    assert_eq!(system[1], body["input"][0]["content"][0]["text"]);
    assert_eq!(system.len(), 5);
}

#[test]
fn openai_gets_codex_requests_unchanged() {
    for name in ["codex-developer-resume", "codex-model-switch"] {
        let body = codex(name);
        let req = decode(&body);
        let (sent, left_out) = sent_with(R, &req, openai(&req));
        let mut want = body.clone();
        want["max_output_tokens"] = json!(4096);
        assert_eq!(sent, want, "{name}");
        assert!(left_out.is_empty(), "{name}");
    }
}

#[test]
fn later_developer_messages_join_the_next_user_turn_for_claude() {
    let body = codex("codex-model-switch");
    let req = decode(&body);
    let (sent, _) = sent_with(A, &req, EgressCtx::new(&req));
    assert_eq!(texts(&sent["system"]).len(), 4);
    assert!(!roles(&sent["messages"]).contains(&"system"), "{sent}");
    let last = sent["messages"].as_array().unwrap().last().unwrap();
    let text = texts(&last["content"]);
    assert!(text[0].starts_with("<model_switch>"), "{text:?}");
    assert!(text[1].starts_with("<collaboration_mode>"), "{text:?}");
    assert_eq!(text[2], "What did you write? Reply with only it.");
}

#[test]
fn a_later_developer_message_without_a_user_turn_after_it_follows_the_tool_results() {
    let mut body = codex("codex-model-switch");
    let input = body["input"].as_array_mut().unwrap();
    let developer: Vec<Value> = input[12..14].to_vec();
    input.truncate(11);
    input.extend(developer);
    let req = decode(&body);
    let (sent, _) = sent_with(A, &req, EgressCtx::new(&req));
    let last = sent["messages"].as_array().unwrap().last().unwrap();
    assert_eq!(last["role"], "user");
    assert_eq!(content_types(last), ["tool_result", "text", "text"]);

    let mut body = codex("codex-developer-resume");
    let input = body["input"].as_array_mut().unwrap();
    input.pop();
    input.push(json!({"type": "message", "role": "developer", "content": "Be brief."}));
    let req = decode(&body);
    let (sent, _) = sent_with(A, &req, EgressCtx::new(&req));
    let last = sent["messages"].as_array().unwrap().last().unwrap();
    assert_eq!(last["role"], "user");
    assert_eq!(texts(&last["content"]), ["Be brief."]);
}

#[test]
fn a_developer_message_before_a_final_assistant_message_keeps_it_a_prefill_for_claude() {
    let body = json!({
        "model": "m",
        "input": [
            {"role": "user", "content": "Write a haiku."},
            {"role": "developer", "content": "Keep it under ten words."},
            {"role": "assistant", "content": "Autumn"},
        ],
    });
    let req = decode(&body);
    let (sent, _) = sent_with(A, &req, EgressCtx::new(&req));
    assert_eq!(roles(&sent["messages"]), ["user", "assistant"]);
    assert_eq!(
        texts(&sent["messages"][0]["content"]),
        ["Write a haiku.", "Keep it under ten words."]
    );
}

#[test]
fn leading_developer_items_the_decoder_keeps_become_claudes_system_prompt() {
    let body = json!({
        "model": "m",
        "input": [
            {"type": "message", "role": "developer", "status": "completed", "content": "You are terse."},
            {"role": "user", "content": "Hi"},
        ],
    });
    let req = decode(&body);
    let Request::Generate(g) = &req else {
        panic!("not a generation")
    };
    assert!(
        g.system.is_empty(),
        "the decoder keeps an item with a `status`"
    );
    let (sent, _) = sent_with(A, &req, EgressCtx::new(&req));
    assert_eq!(texts(&sent["system"]), ["You are terse."]);
    assert_eq!(roles(&sent["messages"]), ["user"]);
}

#[test]
fn chat_models_get_developer_messages_where_chat_completions_takes_them() {
    let body = json!({
        "model": "m",
        "input": [
            {"role": "user", "content": "List the files."},
            {"type": "function_call", "call_id": "call_1", "name": "exec_command", "arguments": "{\"cmd\":\"ls\"}"},
            {"role": "developer", "content": "Approvals are now off."},
            {"type": "function_call_output", "call_id": "call_1", "output": "a.txt"},
            {"role": "user", "content": "Thanks."},
            {"role": "developer", "content": "Reply in one word."},
        ],
    });
    let req = decode(&body);
    let (sent, _) = sent_with(C, &req, mistral(&req));
    assert_eq!(
        roles(&sent["messages"]),
        ["user", "assistant", "tool", "system", "user", "system"]
    );
    assert_eq!(sent["messages"][3]["content"], "Approvals are now off.");
}

#[test]
fn a_developer_message_between_parallel_results_follows_the_last_result_for_chat_models() {
    let body = codex("codex-developer-between-results");
    let req = decode(&body);
    let (sent, _) = sent_with(C, &req, mistral(&req));
    let messages = sent["messages"].as_array().unwrap();
    let tail: Vec<(&str, Option<&str>)> = messages[messages.len() - 5..]
        .iter()
        .map(|m| (m["role"].as_str().unwrap(), m["tool_call_id"].as_str()))
        .collect();
    assert_eq!(
        tail,
        [
            ("tool", Some("toolu_01GtrXhD5GoEnUhCCW1fRitv")),
            ("assistant", None),
            ("tool", Some("toolu_016JRGCFdy7aegTehRXRsbmH")),
            ("tool", Some("toolu_01HqEcvnD295JaWcncws9Yuh")),
            ("system", None),
        ]
    );
    let developer = &body["input"][10]["content"][0]["text"];
    assert_eq!(messages.last().unwrap()["content"], *developer);
}

#[test]
fn chat_system_messages_reach_claude_as_system_prompt_and_user_turn_text() {
    let body = json!({
        "model": "m",
        "max_tokens": 1024,
        "messages": [
            {"role": "system", "content": "You are a coding assistant."},
            {"role": "developer", "content": "Prefer small diffs."},
            {"role": "user", "content": "Fix the bug."},
            {"role": "assistant", "content": "Done."},
            {"role": "system", "content": "Reminder: reply with a diff."},
            {"role": "user", "content": "And the test?"},
        ],
    });
    let req = decode_as(C, &body);
    let (sent, _) = sent_with(A, &req, EgressCtx::new(&req));
    assert_eq!(
        texts(&sent["system"]),
        ["You are a coding assistant.", "Prefer small diffs."]
    );
    assert_eq!(roles(&sent["messages"]), ["user", "assistant", "user"]);
    assert_eq!(
        texts(&sent["messages"][2]["content"]),
        ["Reminder: reply with a diff.", "And the test?"]
    );
}

#[test]
fn anthropic_system_messages_stay_messages() {
    let body = json!({
        "model": "claude-sonnet-5-5",
        "max_tokens": 1024,
        "messages": [
            {"role": "system", "content": "Be brief."},
            {"role": "user", "content": "Hi"},
            {"role": "assistant", "content": "Hello."},
            {"role": "user", "content": "Bye"},
            {"role": "system", "content": "Say goodbye."},
        ],
    });
    let req = decode_as(A, &body);
    let (sent, _) = sent_with(A, &req, EgressCtx::new(&req));
    assert_eq!(sent, body);
}

#[test]
fn chat_models_get_hoisted_developer_messages_as_their_system_prompt() {
    let req = decode(&codex("codex-model-switch"));
    let (sent, _) = sent_with(C, &req, mistral(&req));
    let roles = roles(&sent["messages"]);
    assert_eq!(roles[0], "system");
    assert_eq!(
        roles.iter().filter(|r| **r == "system").count(),
        3,
        "{roles:?}"
    );
}

#[test]
fn chat_models_get_codex_requests_without_hosted_web_search() {
    let req = decode(&codex("codex-developer-resume"));
    let (sent, left_out) = sent_with(C, &req, mistral(&req));
    assert_eq!(tool_names(C, &sent), ["exec_command"]);
    assert_eq!(left_out, ["tools[1]"]);

    let body = codex("codex-web-search-resume");
    let req = decode(&body);
    let (sent, left_out) = sent_with(C, &req, mistral(&req));
    assert!(!sent.to_string().contains("web_search"), "{sent}");
    let search = format!(
        "web_search_call {}",
        body["input"][2]["id"].as_str().unwrap()
    );
    assert_eq!(left_out, ["tools[3]".to_owned(), search.clone()]);
    let (_, left_out) = sent_with(A, &req, EgressCtx::new(&req));
    assert_eq!(left_out, [search]);
}

#[test]
fn chat_models_refuse_a_forced_hosted_web_search() {
    let mut body = codex("codex-developer-resume");
    body["tool_choice"] = json!({"type": "web_search"});
    let req = decode(&body);
    let e = send(C, &req, &mut mistral(&req)).unwrap_err();
    assert_eq!(e.param.as_deref(), Some("tool_choice"), "{e}");
}

#[test]
fn tool_settings_go_with_web_search_when_it_was_the_only_tool() {
    let mut body = codex("codex-developer-resume");
    body["tools"].as_array_mut().unwrap().remove(0);
    let req = decode(&body);
    let (sent, left_out) = sent_with(C, &req, mistral(&req));
    for key in ["tools", "tool_choice", "parallel_tool_calls"] {
        assert!(sent.get(key).is_none(), "{key}: {sent}");
    }
    assert_eq!(left_out, ["tools[0]", "tool_choice", "parallel_tool_calls"]);

    for choice in [
        json!("required"),
        json!({"type": "function", "name": "exec_command"}),
    ] {
        body["tool_choice"] = choice;
        let req = decode(&body);
        let e = send(C, &req, &mut mistral(&req)).unwrap_err();
        assert_eq!(e.unsupported_feature(), Some("tool_choice"));
        assert_eq!(e.param.as_deref(), Some("tool_choice"));
    }
}

#[test]
fn a_tool_choice_that_asks_for_a_search_left_out_is_refused() {
    for choice in [
        json!({"type": "web_search"}),
        json!({"type": "allowed_tools", "mode": "auto", "tools": [{"type": "web_search"}, {"type": "function", "name": "exec_command"}]}),
    ] {
        let mut body = codex("codex-developer-resume");
        body["tools"][1]["external_web_access"] = json!(false);
        body["tool_choice"] = choice;
        let req = decode(&body);
        for (target, mut ctx) in [
            (R, xai(&req)),
            (A, EgressCtx::new(&req)),
            (C, mistral(&req)),
        ] {
            let e = send(target, &req, &mut ctx).unwrap_err();
            assert_eq!(e.param.as_deref(), Some("tool_choice"), "{target}: {e}");
        }
    }
}

#[test]
fn gpt_tool_history_reaches_claude_and_chat_models_as_tool_calls() {
    let mut body = codex("codex-model-switch");
    let script = body["input"][9]["input"].clone();
    let action =
        json!({"type": "exec", "command": ["cat", "proof.txt"], "env": {}, "timeout_ms": 10000});
    body["input"].as_array_mut().unwrap().splice(
        11..11,
        [
            json!({"type": "local_shell_call", "id": "lsh_1", "call_id": "call_shell_1", "status": "completed", "action": action}),
            json!({"type": "function_call_output", "call_id": "call_shell_1", "output": "OK"}),
        ],
    );
    let req = decode(&body);
    let (sent, _) = sent_with(A, &req, EgressCtx::new(&req));
    let blocks: Vec<&Value> = sent["messages"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|m| m["content"].as_array().unwrap())
        .collect();
    let uses: Vec<Value> = blocks
        .iter()
        .filter(|b| b["type"] == "tool_use" || b["type"] == "tool_result")
        .map(|b| {
            json!([
                b["type"],
                b["id"].as_str().or(b["tool_use_id"].as_str()),
                b["name"]
            ])
        })
        .collect();
    assert_eq!(
        uses,
        [
            json!(["tool_use", "call_8T8RbkBlHo4KilFkd28euzyo", "exec"]),
            json!(["tool_result", "call_8T8RbkBlHo4KilFkd28euzyo", null]),
            json!(["tool_use", "call_shell_1", "local_shell"]),
            json!(["tool_result", "call_shell_1", null]),
        ]
    );
    let exec = blocks.iter().find(|b| b["name"] == "exec").unwrap();
    assert_eq!(exec["input"], json!({"input": script}));
    let shell = blocks.iter().find(|b| b["name"] == "local_shell").unwrap();
    assert_eq!(shell["input"], action);

    let (sent, _) = sent_with(C, &req, mistral(&req));
    let calls: Vec<(&str, &str)> = sent["messages"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|m| m["tool_calls"].as_array().into_iter().flatten())
        .map(|c| {
            (
                c["id"].as_str().unwrap(),
                c["function"]["name"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        calls,
        [
            ("call_8T8RbkBlHo4KilFkd28euzyo", "exec"),
            ("call_shell_1", "local_shell")
        ]
    );
    assert!(!sent.to_string().contains("\"phase\""), "{sent}");
}

#[test]
fn gpt_6_assistant_messages_with_a_phase_reach_every_target() {
    let body = codex("codex-model-switch");
    let req = decode(&body);
    let (sent, _) = sent_with(A, &req, EgressCtx::new(&req));
    let assistant: Vec<&str> = sent["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["role"] == "assistant")
        .flat_map(|m| m["content"].as_array().unwrap())
        .filter_map(|b| b["text"].as_str())
        .collect();
    assert_eq!(assistant.len(), 3, "{sent}");
    assert!(!sent.to_string().contains("phase"), "{sent}");
    let (sent, _) = sent_with(C, &req, EgressCtx::new(&req));
    assert!(!sent.to_string().contains("\"phase\""), "{sent}");
    let (sent, _) = sent_with(R, &req, xai(&req));
    assert_eq!(sent["input"][6]["phase"], "commentary");
}

#[test]
fn verbosity_reaches_chat_models_that_take_it_and_is_left_out_elsewhere() {
    let mut body = codex("codex-developer-resume");
    body["tools"].as_array_mut().unwrap().pop();
    body["text"] = json!({"verbosity": "low"});
    let req = decode(&body);
    let (sent, left_out) = sent_with(C, &req, EgressCtx::new(&req));
    assert_eq!(sent["verbosity"], "low");
    assert!(left_out.is_empty());
    for (target, ctx) in [(C, mistral(&req)), (A, EgressCtx::new(&req))] {
        let (sent, left_out) = sent_with(target, &req, ctx);
        assert!(!sent.to_string().contains("verbosity"), "{target}: {sent}");
        assert_eq!(left_out, ["text.verbosity"], "{target}");
    }
}

#[test]
fn a_codex_cache_key_is_left_out_for_a_chat_provider_without_one() {
    let req = decode(&codex("codex-developer-resume"));
    let (sent, left_out) = sent_with(C, &req, mistral(&req));
    assert_eq!(
        sent["prompt_cache_key"],
        "019a0e5b-7c06-7000-8000-000000000006"
    );
    assert!(
        !left_out.iter().any(|l| l == "prompt_cache_key"),
        "{left_out:?}"
    );
    let groq = EgressCtx::new(&req)
        .with_provider("groq")
        .with_chat_profile(ChatProfile::compatible("Groq").without_cache_key());
    let (sent, left_out) = sent_with(C, &req, groq);
    assert!(sent.get("prompt_cache_key").is_none(), "{sent}");
    assert!(
        left_out.iter().any(|l| l == "prompt_cache_key"),
        "{left_out:?}"
    );
}

#[test]
fn codexs_parallel_tool_calls_is_left_out_where_the_provider_refuses_the_field() {
    let mut body = codex("codex-developer-resume");
    assert_eq!(body["parallel_tool_calls"], true);
    let moonshot = |req: &Request| {
        EgressCtx::new(req)
            .with_provider("moonshotai")
            .with_chat_profile(
                ChatProfile::compatible("Moonshot").refusing(&["parallel_tool_calls"]),
            )
    };
    let req = decode(&body);
    let (sent, left_out) = sent_with(C, &req, moonshot(&req));
    assert!(sent.get("parallel_tool_calls").is_none(), "{sent}");
    assert!(
        left_out.iter().any(|l| l == "parallel_tool_calls"),
        "{left_out:?}"
    );
    let (sent, _) = sent_with(C, &req, mistral(&req));
    assert_eq!(sent["parallel_tool_calls"], true);
    body["parallel_tool_calls"] = json!(false);
    let req = decode(&body);
    let mut ctx = moonshot(&req);
    let sent = send(C, &req, &mut ctx).unwrap();
    assert!(sent.get("parallel_tool_calls").is_none(), "{sent}");
    assert!(
        ctx.adapted.iter().any(|a| a == "parallel_tool_calls"),
        "{:?}",
        ctx.adapted
    );
    // An app in the provider's own format that asks for it is told.
    let chat = json!({ "model": "m", "parallel_tool_calls": false, "messages": [{ "role": "user", "content": "Hi" }] });
    let req = decode_as(C, &chat);
    let err = send(C, &req, &mut moonshot(&req)).unwrap_err();
    assert_eq!(err.param.as_deref(), Some("parallel_tool_calls"));
}

const ONE_CALL: &str = "Call at most one tool in each reply";

#[test]
fn a_model_without_the_setting_is_asked_for_one_call_at_a_time() {
    let mut body = json!({
        "model": "m",
        "instructions": "Be brief.",
        "input": "Hi",
        "parallel_tool_calls": false,
        "tools": [named_function("wait", "Waits.")],
    });
    let req = decode(&body);
    for (name, target, mut ctx) in everywhere_but_openai(&req) {
        let sent = send(target, &req, &mut ctx).unwrap_or_else(|e| panic!("{name}: {e}"));
        let asked = sent.to_string().contains(ONE_CALL);
        if target == G || target == B {
            assert!(asked, "{name}: {sent}");
            assert_eq!(ctx.adapted, ["parallel_tool_calls"], "{name}");
        } else {
            assert!(!asked && ctx.adapted.is_empty(), "{name}: {sent}");
            let set = &sent["parallel_tool_calls"] == false
                || sent["tool_choice"]["disable_parallel_tool_use"] == true;
            assert!(set, "{name}: {sent}");
        }
    }
    body.as_object_mut().unwrap().remove("tools");
    let req = decode(&body);
    let (sent, left_out) = sent_with(G, &req, EgressCtx::new(&req));
    assert!(!sent.to_string().contains(ONE_CALL), "{sent}");
    assert_eq!(left_out, ["parallel_tool_calls"]);
}

#[test]
fn xai_gets_its_own_web_search_fields() {
    let mut body = codex("codex-developer-resume");
    body["tools"][1] = json!({
        "type": "web_search",
        "external_web_access": true,
        "search_context_size": "medium",
        "filters": {"allowed_domains": ["docs.kaeso.app"]},
        "enable_image_understanding": true,
    });
    let req = decode(&body);
    let (sent, _) = sent_with(R, &req, xai(&req));
    assert_eq!(
        sent["tools"][1],
        json!({
            "type": "web_search",
            "filters": {"allowed_domains": ["docs.kaeso.app"]},
            "enable_image_understanding": true,
        })
    );
    let (sent, _) = sent_with(R, &req, openai(&req));
    assert_eq!(sent["tools"][1], body["tools"][1]);
}

#[test]
fn web_search_fields_xai_has_no_equivalent_for_are_refused() {
    for (field, value, param) in [
        (
            "search_context_size",
            json!("high"),
            "tools[1].search_context_size",
        ),
        (
            "user_location",
            json!({"type": "approximate", "city": "Berlin"}),
            "tools[1].user_location",
        ),
        (
            "filters",
            json!({"allowed_domains": ["a.example", "b.example", "c.example", "d.example", "e.example", "f.example"]}),
            "tools[1].filters.allowed_domains",
        ),
        (
            "filters",
            json!({"allowed_domains": ["a.example"], "excluded_domains": ["b.example"]}),
            "tools[1].filters",
        ),
    ] {
        let mut body = codex("codex-developer-resume");
        body["tools"][1][field] = value;
        let req = decode(&body);
        let e = send(R, &req, &mut xai(&req)).unwrap_err();
        assert_eq!(e.param.as_deref(), Some(param), "{field}: {e}");
        assert!(e.message.contains("SpaceX"), "{}", e.message);
    }
}

#[test]
fn xai_gets_a_gpt_thread_without_openais_encrypted_reasoning() {
    let refused = codex("reasoning-encrypted");
    let gpt_reasoning = refused["input"][1].clone();
    let mut body = codex("codex-model-switch");
    body["input"]
        .as_array_mut()
        .unwrap()
        .insert(6, gpt_reasoning.clone());
    let req = decode(&body);

    let (sent, _) = sent_with(R, &req, xai(&req));
    let without = decode(&codex("codex-model-switch"));
    let (mut without, _) = sent_with(R, &without, xai(&without));
    // What the model said between it and the next tool result goes without its ids.
    for said in [6, 8] {
        let item = without["input"][said].as_object_mut().unwrap();
        assert_eq!(item["role"], "assistant");
        assert!(item.remove("id").is_some());
    }
    assert_eq!(sent, without);
    let (sent, _) = sent_with(R, &req, openai(&req));
    assert_eq!(sent["input"][6], gpt_reasoning);

    let req = decode(&refused);
    let (sent, _) = sent_with(R, &req, xai(&req));
    assert_eq!(
        sent["input"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["type"].as_str().unwrap_or("message"))
            .collect::<Vec<_>>(),
        ["message", "function_call", "function_call_output"]
    );
}

#[test]
fn custom_responses_providers_get_requests_as_openai_does_but_without_namespaces() {
    let body = codex("codex-namespace-tools");
    let req = decode(&body);
    let ctx = EgressCtx::new(&req).with_responses_profile(ResponsesProfile::compatible("OpenAI"));
    let (sent, _) = sent_with(R, &req, ctx);
    let search = sent["tools"].as_array().unwrap().last().unwrap();
    assert_eq!(search, &body["tools"][3]);
    assert!(!sent.to_string().contains("\"namespace\""), "{sent}");

    let ctx = EgressCtx::new(&req)
        .with_responses_profile(ResponsesProfile::compatible("OpenAI"))
        .with_tool_namespaces(true);
    let (sent, _) = sent_with(R, &req, ctx);
    assert_eq!(
        sent["tools"][1], body["tools"][1],
        "the request's own setting wins"
    );
}

#[test]
fn every_tool_left_out_has_a_row_on_the_cross_format_page() {
    for language in ["en", "de", "zh-CN"] {
        let page = std::fs::read_to_string(format!(
            "{}/../../apps/docs/content/{language}/development/kpp/cross-format.md",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        let rows: Vec<&str> = page.lines().filter(|l| l.starts_with("| `")).collect();
        for (origin, tool, target, _) in kaeso_codecs::cross::TOOLS_LEFT_OUT {
            let cells = [
                format!("`{tool}`"),
                format!("`{}`", origin.as_str()),
                format!("`{}`", target.as_str()),
            ];
            assert!(
                rows.iter()
                    .any(|r| cells.iter().all(|c| r.contains(c.as_str()))),
                "{language}: no row for {tool} from {origin} to {target}"
            );
        }
    }
}

#[test]
fn xai_gets_codexs_second_turn_as_the_request_it_answered() {
    let xai_fixture = |path: &str| -> Value {
        serde_json::from_slice(&fixture(R, &format!("providers/xai/{path}"))).unwrap()
    };
    let app = Arc::new(decode_as(R, &xai_fixture("requests/codex-turn-one.json")));
    let reply = reply_items(
        R,
        &fixture(R, "providers/xai/responses/recorded-codex-turn-one.json"),
        &app,
        &xai(&app),
    );
    let mut codex = xai_fixture("requests/codex-turn-two-null-content.json");
    let sealed = &reply[0]["encrypted_content"];
    assert!(sealed.as_str().unwrap().starts_with("kpp:reasoning:"));
    // Codex sends back the reasoning item it received.
    codex["input"][4]["encrypted_content"] = sealed.clone();
    let req = decode_as(R, &codex);
    let (sent, left_out) = sent_with(R, &req, xai(&req));
    assert_eq!(sent, xai_fixture("requests/codex-turn-two.json"));
    assert!(left_out.is_empty());
}

#[test]
fn claude_gets_excluded_domains_as_blocked_domains_and_no_image_options() {
    let mut body = codex("codex-developer-resume");
    body["tools"][1] = json!({
        "type": "web_search",
        "filters": {"allowed_domains": [], "excluded_domains": ["spam.example"]},
        "enable_image_understanding": true,
        "enable_image_search": false,
    });
    let req = decode(&body);
    let (sent, left_out) = sent_with(A, &req, EgressCtx::new(&req));
    assert_eq!(
        sent["tools"][1],
        json!({"type": "web_search_20250305", "name": "web_search", "blocked_domains": ["spam.example"]})
    );
    assert_eq!(left_out, ["tools[1].enable_image_understanding"]);

    body["tools"][1]["filters"]["allowed_domains"] = json!(["docs.kaeso.app"]);
    let req = decode(&body);
    let e = send(A, &req, &mut EgressCtx::new(&req)).unwrap_err();
    assert_eq!(e.param.as_deref(), Some("tools[1].filters"), "{e}");
}

#[test]
fn only_documented_verbosity_values_cross_formats() {
    let mut body = codex("codex-developer-resume");
    body["tools"].as_array_mut().unwrap().pop();
    body["text"] = json!({"verbosity": "loud"});
    let req = decode(&body);
    for (target, mut ctx) in [
        (A, EgressCtx::new(&req)),
        (C, EgressCtx::new(&req)),
        (C, mistral(&req)),
    ] {
        let e = send(target, &req, &mut ctx).unwrap_err();
        assert_eq!(
            e.unsupported_feature(),
            Some("text.verbosity"),
            "{target}: {e}"
        );
    }
}

fn xai_request(name: &str) -> Value {
    serde_json::from_slice(&fixture(R, &format!("providers/xai/requests/{name}.json"))).unwrap()
}

fn items(sent: &Value) -> Vec<(String, String)> {
    sent["input"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|i| {
            (
                i["type"].as_str().unwrap_or("message").to_owned(),
                i["role"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect()
}

#[test]
fn xai_gets_a_codex_subagents_task_as_a_user_message() {
    let body = xai_request("codex-multi-agent");
    let req = decode_as(R, &body);
    let mut ctx = xai(&req);
    let sent = send(R, &req, &mut ctx).unwrap();
    let wire = sent.to_string();
    assert!(
        !wire.contains("agent_message") && !wire.contains("encrypted_content\":\"Trace"),
        "{sent}"
    );
    let task = sent["input"].as_array().unwrap().last().unwrap();
    assert_eq!(
        items(&json!({ "input": [task] })),
        [("message".to_owned(), "user".to_owned())],
        "{task}"
    );
    let text = task["content"]
        .as_str()
        .or(task["content"][0]["text"].as_str())
        .unwrap();
    assert!(
        text.starts_with("Message Type: NEW_TASK\nTask name: /root/request_path\nSender: /root"),
        "{text}"
    );
    assert!(
        text.ends_with(
            "Trace how a request moves through the Kaeso gateway, read-only. Name the files."
        ),
        "{text}"
    );
    assert_eq!(
        ctx.adapted,
        ["agent message amsg_01a188a5-ab91-72a2-b8ce-f9e63128b6d1"]
    );
}

#[test]
fn xai_gets_the_root_agents_own_agent_messages_as_its_own() {
    let body = xai_request("codex-multi-agent-root");
    let req = decode_as(R, &body);
    let (sent, _) = sent_with(R, &req, xai(&req));
    let tail: Vec<(String, String)> = items(&sent).into_iter().rev().take(2).collect();
    assert_eq!(
        tail,
        [
            ("message".to_owned(), "user".to_owned()),
            ("message".to_owned(), "assistant".to_owned())
        ],
        "the subagent's answer is a user message; the root's task to it is the root's own: {sent}"
    );
    let input = sent["input"].as_array().unwrap();
    let own = &input[input.len() - 2];
    let text = own["content"]
        .as_str()
        .or(own["content"][0]["text"].as_str())
        .unwrap();
    assert!(text.starts_with("Message Type: NEW_TASK"), "{own}");
}

// Codex 0.180 keeps only the messages an agent received, so what a subagent answered after the root
// agent's calls, or the task a forked subagent got after its parent's, is never the agent's own.
#[test]
fn what_a_codex_agent_received_is_a_user_message_also_after_an_answer() {
    let from_to = |author: &str, recipient: &str, text: &str| json!({ "type": "agent_message", "id": format!("amsg_{text}"), "author": author, "recipient": recipient, "content": [{ "type": "input_text", "text": text }] });
    for received in [
        vec![
            from_to("/root/a", "/root", "first answer"),
            from_to("/root/b", "/root", "second answer"),
        ],
        vec![
            from_to("/root/a", "/root", "an answer the parent got"),
            from_to("/root", "/root/b", "the forked subagent's task"),
            from_to("/root", "/root/b", "its next task"),
        ],
    ] {
        let mut body = xai_request("codex-multi-agent-root");
        body["max_output_tokens"] = json!(4096);
        let input = body["input"].as_array_mut().unwrap();
        input.truncate(5);
        input.extend(received.iter().cloned());
        let req = decode_as(R, &body);
        let (sent, _) = sent_with(R, &req, xai(&req));
        let messages: Vec<(String, String)> = items(&sent).split_off(5);
        assert_eq!(messages.len(), received.len());
        assert!(messages.iter().all(|(_, role)| role == "user"), "{sent}");
        let (sent, _) = sent_with(A, &req, EgressCtx::new(&req));
        assert_eq!(roles(&sent["messages"]).last(), Some(&"user"), "{sent}");
    }
}

// The root agent starts a subagent, and the first agent message it keeps is the subagent's answer.
// As the agent's own words it would end the conversation: Kimi continues such a turn, and answers
// nothing.
#[test]
fn a_subagents_answer_as_the_first_agent_message_is_a_user_message() {
    let answer = "Three of the 40 prices are wrong.";
    let body = json!({
        "model": "m",
        "input": [
            { "type": "message", "role": "user", "content": [{ "type": "input_text", "text": "Check the prices with a subagent." }] },
            { "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": "I start one." }] },
            { "type": "function_call", "call_id": "call_1", "namespace": "collaboration", "name": "spawn_agent", "arguments": "{\"task_name\":\"prices\",\"message\":\"Check the prices.\"}" },
            { "type": "function_call_output", "call_id": "call_1", "output": "{\"task_name\":\"/root/prices\"}" },
            { "type": "agent_message", "id": "amsg_1", "author": "/root/prices", "recipient": "/root", "content": [{ "type": "input_text", "text": answer }] },
        ],
    });
    let req = decode(&body);
    let kimi = EgressCtx::new(&req)
        .with_provider("moonshot")
        .with_chat_profile(
            ChatProfile::compatible("Moonshot AI")
                .system_role()
                .partial_prefill(),
        );
    for (target, ctx) in [
        (C, kimi),
        (C, mistral(&req)),
        (A, EgressCtx::new(&req)),
        (R, xai(&req)),
    ] {
        let (sent, _) = sent_with(target, &req, ctx);
        let turns = &sent[if target == R { "input" } else { "messages" }];
        let last = turns.as_array().unwrap().last().unwrap();
        assert_eq!(last["role"], "user", "{sent}");
        assert!(last.to_string().contains(answer), "{sent}");
        assert!(!sent.to_string().contains("\"partial\""), "{sent}");
    }

    let mut plan = req.clone();
    let Request::Generate(g) = &mut plan else {
        panic!("not a generation");
    };
    kaeso_codecs::openai_responses::for_chatgpt_plan(g).unwrap();
    let (sent, _) = sent_with(R, &plan, openai(&plan));
    let input = sent["input"].as_array().unwrap();
    assert_eq!(input[..4], body["input"].as_array().unwrap()[..4]);
    assert_eq!(input[4]["role"], "user", "{sent}");
    assert!(input[4].to_string().contains(answer), "{sent}");
}

#[test]
fn openai_gets_codex_agent_messages_as_sent() {
    for name in ["codex-multi-agent", "codex-multi-agent-root"] {
        let body = xai_request(name);
        let req = decode_as(R, &body);
        let (sent, left_out) = sent_with(R, &req, openai(&req));
        assert_eq!(sent["input"], body["input"], "{name}");
        assert!(left_out.is_empty(), "{name}");
    }
}

#[test]
fn every_other_provider_gets_codex_agent_messages_as_messages() {
    let body = xai_request("codex-multi-agent-root");
    let req = decode(&body);
    let (sent, _) = sent_with(A, &req, EgressCtx::new(&req));
    assert!(!sent.to_string().contains("agent_message"), "{sent}");
    assert_eq!(roles(&sent["messages"]).last(), Some(&"user"), "{sent}");
    let (sent, _) = sent_with(C, &req, mistral(&req));
    assert!(!sent.to_string().contains("agent_message"), "{sent}");
    let ctx = EgressCtx::new(&req).with_responses_profile(ResponsesProfile::compatible("Groq"));
    let (sent, _) = sent_with(R, &req, ctx);
    assert!(!sent.to_string().contains("agent_message"), "{sent}");
}

#[test]
fn xai_is_refused_input_items_it_doesnt_take_before_they_are_sent() {
    let mut body = xai_request("codex-multi-agent");
    body["input"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type": "item_reference", "id": "msg_earlier"}));
    let req = decode_as(R, &body);
    let e = send(R, &req, &mut xai(&req)).unwrap_err();
    assert!(
        e.message.contains("SpaceX") && e.message.contains("`item_reference`"),
        "{e}"
    );
    assert_eq!(e.param.as_deref(), Some("input"));
    assert!(send(R, &req, &mut openai(&req)).is_ok());

    let mut body = xai_request("codex-multi-agent");
    let action = json!({"type": "exec", "command": ["ls"], "env": {}});
    body["input"].as_array_mut().unwrap().extend([
        json!({"type": "local_shell_call", "id": "lsh_1", "call_id": "call_shell_1", "status": "completed", "action": action}),
        json!({"type": "local_shell_call_output", "id": "call_shell_1", "output": "crates"}),
    ]);
    let req = decode_as(R, &body);
    let (sent, _) = sent_with(R, &req, xai(&req));
    let kinds: Vec<String> = items(&sent).into_iter().map(|(t, _)| t).collect();
    assert_eq!(
        kinds[kinds.len() - 2..],
        ["function_call", "function_call_output"],
        "{sent}"
    );
}

#[test]
fn every_xai_fixture_reaches_xai_with_item_types_it_takes() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/openai_responses");
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(dir.join("requests"))
        .unwrap()
        .chain(std::fs::read_dir(dir.join("providers/xai/requests")).unwrap())
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    for file in files {
        let body: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        let Ok(req) = dispatch::decode_request(
            R,
            RequestKind::Generate,
            &serde_json::to_vec(&body).unwrap(),
            &HeaderList::new(),
        ) else {
            continue;
        };
        let mut ctx = xai(&req);
        let Ok(sent) = send(R, &req, &mut ctx) else {
            continue;
        };
        for (ty, _) in items(&sent) {
            assert!(
                kaeso_codecs::openai_responses::XAI_INPUT_ITEMS.contains(&ty.as_str()),
                "{}: SpaceX would refuse a `{ty}` input item",
                file.display()
            );
        }
        for item in sent["input"].as_array().into_iter().flatten() {
            assert!(
                item["type"] != "function_call_output" || item["call_id"].is_string(),
                "{}: SpaceX would refuse {item}",
                file.display()
            );
        }
    }
}

#[test]
fn an_encrypted_agent_message_is_refused_off_openai() {
    let mut body = xai_request("codex-multi-agent");
    let task = body["input"].as_array_mut().unwrap().last_mut().unwrap();
    task["content"][1]["encrypted_content"] = json!("gAAAAABn".repeat(16));
    let req = decode_as(R, &body);
    let e = send(R, &req, &mut xai(&req)).unwrap_err();
    assert!(
        e.message.contains("only OpenAI's models can read it"),
        "{e}"
    );
    assert!(send(R, &req, &mut openai(&req)).is_ok());
}

#[test]
fn tool_choice_without_tools_reaches_only_openai() {
    let mut body = xai_request("codex-multi-agent");
    body["tools"] = json!([]);
    let req = decode_as(R, &body);
    let mut ctx = xai(&req);
    let sent = send(R, &req, &mut ctx).unwrap();
    assert!(sent.get("tool_choice").is_none(), "{sent}");
    assert_eq!(ctx.left_out, ["tool_choice"]);
    let (sent, _) = sent_with(R, &req, openai(&req));
    assert_eq!(sent["tool_choice"], "auto");

    body["tool_choice"] = json!({"type": "function", "name": "exec_command"});
    let req = decode_as(R, &body);
    for target in [R, C, A] {
        let mut ctx = if target == R {
            xai(&req)
        } else {
            EgressCtx::new(&req)
        };
        let e = send(target, &req, &mut ctx).unwrap_err();
        assert_eq!(e.param.as_deref(), Some("tool_choice"), "{target}: {e}");
    }
}

const G: DialectId = DialectId::Gemini;
const PATCH: &str = "*** Begin Patch\n*** Update File: hello.py\n@@\n-def greet():\n-    return \"hi\"\n+def greet(name):\n+    return f\"hi {name}\"\n*** End Patch\n";

fn function_tool(target: DialectId, sent: &Value, i: usize) -> (Value, Value) {
    if target == G {
        let f = &sent["tools"][0]["functionDeclarations"][i];
        let schema = match f.get("parametersJsonSchema") {
            Some(s) => s.clone(),
            None => f["parameters"].clone(),
        };
        return (f["description"].clone(), schema);
    }
    let t = &sent["tools"][i];
    match target {
        C => (
            t["function"]["description"].clone(),
            t["function"]["parameters"].clone(),
        ),
        A => (t["description"].clone(), t["input_schema"].clone()),
        _ => {
            assert_eq!(t["type"], "function", "{sent}");
            (t["description"].clone(), t["parameters"].clone())
        }
    }
}

fn names_sent(target: DialectId, sent: &Value) -> Vec<String> {
    if target != G {
        return tool_names(target, sent);
    }
    sent["tools"][0]["functionDeclarations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap_or_default().to_owned())
        .collect()
}

const B: DialectId = DialectId::BedrockConverse;
const GOAL: &str = "<external_goal_objective>Write the number of lines of notes.txt into count.txt</external_goal_objective>";

// One entry per message, or per item for Responses: its role, and for each part its text, `call`,
// `result` or `image`.
fn turns(target: DialectId, sent: &Value) -> Vec<String> {
    let part = |p: &Value| -> String {
        let kind = p["type"].as_str().unwrap_or_default();
        if let Some(t) = p["text"].as_str() {
            t.to_owned()
        } else if kind == "tool_use"
            || p.get("toolUse").is_some()
            || p.get("functionCall").is_some()
        {
            "call".to_owned()
        } else if kind == "tool_result"
            || p.get("toolResult").is_some()
            || p.get("functionResponse").is_some()
        {
            "result".to_owned()
        } else {
            "image".to_owned()
        }
    };
    let list = match target {
        G => &sent["contents"],
        R => &sent["input"],
        _ => &sent["messages"],
    };
    let mut out = Vec::new();
    for m in list.as_array().unwrap() {
        match m["type"].as_str() {
            Some("function_call") => {
                out.push("call".to_owned());
                continue;
            }
            Some("function_call_output") => {
                assert!(m["call_id"].is_string(), "{m}");
                out.push("result".to_owned());
                continue;
            }
            Some("reasoning") => {
                out.push("reasoning".to_owned());
                continue;
            }
            _ => {}
        }
        let role = m["role"].as_str().unwrap();
        let content = if target == G {
            &m["parts"]
        } else {
            &m["content"]
        };
        let mut parts: Vec<String> = match content {
            Value::String(s) => vec![s.clone()],
            Value::Array(a) => a.iter().map(part).collect(),
            _ => Vec::new(),
        };
        for _ in m["tool_calls"].as_array().into_iter().flatten() {
            parts.push("call".to_owned());
        }
        if role == "tool" {
            parts = vec!["result".to_owned()];
        }
        out.push(format!("{role}: {}", parts.join(" | ")));
    }
    out
}

// The gateway settles the reasoning Codex asks for before a codec sees it.
fn codex_without_reasoning(name: &str) -> Value {
    let mut body = codex(name);
    body.as_object_mut().unwrap().remove("reasoning");
    body
}

fn everywhere_but_openai(req: &Request) -> Vec<(&'static str, DialectId, EgressCtx)> {
    let compatible = |name: &'static str| {
        EgressCtx::new(req).with_responses_profile(ResponsesProfile::compatible(name))
    };
    vec![
        ("SpaceX", R, xai(req)),
        ("Azure", R, compatible("Azure")),
        ("Anthropic", A, EgressCtx::new(req)),
        ("Mistral", C, mistral(req)),
        ("Gemini", G, EgressCtx::new(req)),
        ("Amazon Bedrock", B, EgressCtx::new(req)),
    ]
}

#[test]
fn a_codex_goal_reaches_every_provider_as_a_message_from_outside() {
    let req = decode(&codex_without_reasoning("codex-goal"));
    for (name, target, mut ctx) in everywhere_but_openai(&req) {
        let sent = send(target, &req, &mut ctx).unwrap();
        let turns = turns(target, &sent);
        let goal: Vec<&String> = turns.iter().filter(|t| t.contains(GOAL)).collect();
        assert_eq!(goal.len(), 1, "{name}: {turns:#?}");
        assert!(goal[0].starts_with("user: "), "{name}: {turns:#?}");
        assert!(!sent.to_string().contains("000000000005"), "{name}: {sent}");
        assert_eq!(
            ctx.adapted
                .iter()
                .filter(|a| a.starts_with("tool output"))
                .collect::<Vec<_>>(),
            ["tool output fco_00000000-0000-7000-8000-000000000005"],
            "{name}"
        );
    }
}

#[test]
fn openai_gets_codexs_outputs_without_a_call_byte_for_byte() {
    for name in [
        "codex-goal",
        "codex-goal-between-results",
        "codex-tool-output-parts",
        "codex-hook-encrypted",
    ] {
        let body = codex_without_reasoning(name);
        let req = decode(&body);
        let mut ctx = openai(&req);
        let sent = dispatch::encode_request(R, &req, &mut ctx).unwrap().body;
        let sent = String::from_utf8(sent.to_vec()).unwrap();
        for item in body["input"].as_array().unwrap() {
            if item["type"] == "function_call_output" && item.get("call_id").is_none() {
                let written = serde_json::to_string(item).unwrap();
                assert!(sent.contains(&written), "{name}: {written}\n{sent}");
            }
        }
        assert_eq!(
            serde_json::from_str::<Value>(&sent).unwrap()["input"],
            body["input"],
            "{name}"
        );
        assert!(ctx.adapted.is_empty(), "{name}: {:?}", ctx.adapted);
    }
}

#[test]
fn a_goal_between_calls_and_their_results_follows_the_last_result() {
    let req = decode(&codex_without_reasoning("codex-goal-between-results"));
    let hint = "<external_thread_hint>Agent name: /root</external_thread_hint>";
    for (name, target, mut ctx) in everywhere_but_openai(&req) {
        let sent = send(target, &req, &mut ctx).unwrap();
        let turns = turns(target, &sent);
        let flat = turns.join("\n");
        let last_result = flat.rfind("result").unwrap();
        let first_result = flat.find("result").unwrap();
        assert!(
            !flat[first_result..last_result].contains("external_"),
            "{name}: {turns:#?}"
        );
        assert!(
            flat.rfind("call").unwrap() < first_result,
            "{name}: {turns:#?}"
        );
        assert!(
            last_result < flat.find(GOAL).unwrap()
                && flat.find(GOAL).unwrap() < flat.find(hint).unwrap()
                && flat.find(hint).unwrap() < flat.find("Continue working").unwrap(),
            "{name}: {turns:#?}"
        );
        if target != R {
            assert_eq!(
                turns.iter().filter(|t| t.contains("call")).count(),
                1,
                "{name}: parallel calls stay one turn: {turns:#?}"
            );
        }
    }
}

// `notify(…)` in a script of Codex's `exec` adds a further output with the tool's name to a call
// that has its result, at once or some calls later.
#[test]
fn what_a_running_script_reports_is_a_message_and_no_second_result() {
    let output = |fields: Value| {
        let mut item = json!({"type": "custom_tool_call_output", "call_id": "call_js1"});
        item.as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        item
    };
    let exec = json!({"type": "custom_tool_call", "id": "ctc_1", "call_id": "call_js1", "name": "exec", "input": "notify('Half.')"});
    let own = output(json!({"output": "Script running with cell ID 5"}));
    let report = |text: &str| output(json!({"name": "exec", "output": text}));
    let next = json!({"role": "user", "content": "Go on."});
    for input in [
        vec![
            exec.clone(),
            own.clone(),
            report("Half."),
            call_item("call_wait1"),
            result_item("call_wait1"),
            report("Done."),
            next.clone(),
        ],
        vec![
            exec.clone(),
            report("Half."),
            own.clone(),
            call_item("call_wait1"),
            report("Done."),
            result_item("call_wait1"),
            next.clone(),
        ],
    ] {
        let req = conversation(input);
        for (name, target, mut ctx) in everywhere_but_openai(&req) {
            let sent = send(target, &req, &mut ctx).unwrap_or_else(|e| panic!("{name}: {e}"));
            let turns = turns(target, &sent);
            let flat = turns.join("\n");
            assert_eq!(flat.matches("result").count(), 2, "{name}: {turns:#?}");
            let (half, done) = (
                flat.find("<external_exec>Half.</external_exec>").unwrap(),
                flat.find("<external_exec>Done.</external_exec>").unwrap(),
            );
            assert!(
                flat.find("result").unwrap() < half
                    && half < flat.rfind("call").unwrap()
                    && flat.rfind("result").unwrap() < done
                    && done < flat.find("Go on.").unwrap(),
                "{name}: {turns:#?}"
            );
            assert_eq!(
                ctx.adapted
                    .iter()
                    .filter(|a| a.starts_with("tool output at"))
                    .count(),
                2,
                "{name}: {:?}",
                ctx.adapted
            );
        }
        let mut ctx = EgressCtx::new(&req);
        let sent = send(R, &req, &mut ctx).unwrap();
        assert_eq!(
            sent.to_string().matches("\"call_js1\"").count(),
            4,
            "OpenAI gets every output: {sent}"
        );
    }
}

#[test]
fn a_freeform_output_that_names_its_tool_answers_the_call() {
    let req = conversation(vec![
        json!({"type": "custom_tool_call", "call_id": "call_js1", "name": "exec", "input": "text(1)"}),
        json!({"type": "custom_tool_call_output", "call_id": "call_js1", "name": "exec", "output": "1"}),
        json!({"role": "user", "content": "Go on."}),
    ]);
    for (name, target, mut ctx) in everywhere_but_openai(&req) {
        let sent = send(target, &req, &mut ctx).unwrap_or_else(|e| panic!("{name}: {e}"));
        let flat = turns(target, &sent).join("\n");
        assert_eq!(flat.matches("result").count(), 1, "{name}: {flat}");
        assert!(!flat.contains("external_"), "{name}: {flat}");
        if target == R {
            let output = sent["input"]
                .as_array()
                .unwrap()
                .iter()
                .find(|i| i["type"] == "function_call_output")
                .unwrap();
            assert!(output.get("name").is_none(), "{name}: {output}");
        }
    }
}

fn call_item(id: &str) -> Value {
    json!({"type": "function_call", "call_id": id, "name": "exec_command", "arguments": "{\"cmd\":\"ls\"}"})
}

fn result_item(id: &str) -> Value {
    json!({"type": "function_call_output", "call_id": id, "output": "notes.txt"})
}

fn goal_item() -> Value {
    json!({"type": "function_call_output", "id": "fco_goal", "name": "goal_objective", "namespace": "agent", "output": "Write the number of lines of notes.txt into count.txt"})
}

fn agent_item(author: &str, recipient: &str, text: &str) -> Value {
    json!({"type": "agent_message", "id": format!("amsg_{text}"), "author": author, "recipient": recipient,
        "content": [{"type": "input_text", "text": format!("Message Type: {text}")}]})
}

fn conversation(items: Vec<Value>) -> Request {
    let mut body = codex_without_reasoning("codex-goal");
    let mut input = vec![json!({"role": "user", "content": "Start."})];
    input.extend(items);
    body["input"] = Value::Array(input);
    decode(&body)
}

fn at(turns: &[String], text: &str) -> usize {
    turns
        .iter()
        .position(|t| t.contains(text))
        .unwrap_or_else(|| panic!("no {text}: {turns:#?}"))
}

#[test]
fn a_goal_stays_before_what_the_user_says_after_the_results() {
    let req = conversation(vec![
        call_item("a"),
        goal_item(),
        result_item("a"),
        json!({"type": "message", "id": "msg_next", "role": "user", "content": [{"type": "input_text", "text": "Do X instead"}]}),
    ]);
    for (name, target, mut ctx) in everywhere_but_openai(&req) {
        let sent = send(target, &req, &mut ctx).unwrap();
        let flat = turns(target, &sent).join("\n");
        let place = |t: &str| flat.rfind(t).unwrap_or_else(|| panic!("{name}: {flat}"));
        assert!(
            place("result") < place(GOAL) && place(GOAL) < place("Do X instead"),
            "{name}: {flat}"
        );
        if target == R {
            assert_eq!(sent["input"][4]["id"], "msg_next", "{name}: {sent}");
        }
    }
}

#[test]
fn an_item_the_provider_takes_as_sent_stays_an_item_beside_a_goal() {
    let search = json!({"type": "web_search_call", "id": "ws_1", "status": "completed", "action": {"type": "search", "query": "x"}});
    let req = conversation(vec![
        call_item("a"),
        goal_item(),
        search.clone(),
        result_item("a"),
    ]);
    for (name, target, mut ctx) in everywhere_but_openai(&req) {
        if target != R {
            continue;
        }
        let sent = send(target, &req, &mut ctx).unwrap();
        let input = sent["input"].as_array().unwrap();
        assert_eq!(input[2], search, "{name}: {sent}");
        assert!(input[4].to_string().contains(GOAL), "{name}: {sent}");
    }
}

#[test]
fn a_message_another_agent_sends_between_a_call_and_its_result_follows_the_result() {
    let req = conversation(vec![
        agent_item("/root", "/root/check", "NEW_TASK"),
        call_item("a"),
        agent_item("/root", "/root/check", "MORE"),
        result_item("a"),
    ]);
    for (name, target, mut ctx) in everywhere_but_openai(&req) {
        let sent = send(target, &req, &mut ctx).unwrap();
        let flat = turns(target, &sent).join("\n");
        assert!(
            flat.contains("user: Message Type: MORE")
                || flat.contains("result | Message Type: MORE"),
            "{name}: {flat}"
        );
        assert!(flat.rfind("result") < flat.find("MORE"), "{name}: {flat}");
    }
}

// As Codex 0.165 kept it: the root agent's message to a subagent, and later the subagent's answer.
#[test]
fn an_agents_own_message_between_its_call_and_the_result_goes_before_the_call() {
    for custom in [false, true] {
        let (call, result) = if custom {
            (
                json!({"type": "custom_tool_call", "id": "ctc_1", "call_id": "a", "name": "apply_patch", "input": "+3"}),
                json!({"type": "custom_tool_call_output", "call_id": "a", "output": "Done"}),
            )
        } else {
            (call_item("a"), result_item("a"))
        };
        let req = conversation(vec![
            json!({"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "I ask a second agent."}]}),
            call,
            agent_item("/root", "/root/check", "NEW_TASK"),
            goal_item(),
            result,
            agent_item("/root/check", "/root", "ANSWER"),
        ]);
        for (name, target, mut ctx) in everywhere_but_openai(&req) {
            let sent = send(target, &req, &mut ctx).unwrap();
            let turns = turns(target, &sent);
            let flat = turns.join("\n");
            assert!(
                flat.find("I ask") < flat.find("NEW_TASK")
                    && flat.find("NEW_TASK") < flat.find("call")
                    && flat.rfind("result") < flat.find(GOAL),
                "{name}: {turns:#?}"
            );
            let own = &turns[at(&turns, "NEW_TASK")];
            assert!(!own.starts_with("user"), "{name}: {turns:#?}");
            assert!(flat.find(GOAL) < flat.find("ANSWER"), "{name}: {turns:#?}");
            let answer = &turns[at(&turns, "ANSWER")];
            assert!(!answer.starts_with("assistant"), "{name}: {turns:#?}");
        }
    }
}

#[test]
fn messages_around_a_goal_keep_their_own_ids() {
    let req = conversation(vec![
        json!({"role": "assistant", "content": "a"}),
        call_item("a"),
        goal_item(),
        json!({"type": "message", "id": "msg_2", "role": "assistant", "content": [{"type": "output_text", "text": "b"}]}),
        result_item("a"),
    ]);
    let sent = send(R, &req, &mut xai(&req)).unwrap();
    let ids: Vec<(&Value, &Value)> = sent["input"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["role"] == "assistant")
        .map(|i| (&i["id"], &i["content"]))
        .collect();
    assert_eq!(ids.len(), 2, "{sent}");
    assert_eq!(ids[0], (&Value::Null, &json!("a")), "{sent}");
    assert_eq!(ids[1].0, "msg_2", "{sent}");
}

#[test]
fn a_call_nobody_answers_holds_no_message_back() {
    let mut body = codex_without_reasoning("codex-goal-between-results");
    body["input"].as_array_mut().unwrap().remove(5);
    let req = decode(&body);
    let sent = send(R, &req, &mut xai(&req)).unwrap();
    let turns = turns(R, &sent);
    assert!(
        turns[turns.len() - 1].contains("Continue working"),
        "{turns:#?}"
    );
    let goal = turns.iter().position(|t| t.contains(GOAL)).unwrap();
    assert_eq!(goal, 2, "right after the call without a result: {turns:#?}");
}

#[test]
fn an_output_with_parts_keeps_its_text_and_images() {
    let req = decode(&codex_without_reasoning("codex-tool-output-parts"));
    for (name, target, mut ctx) in everywhere_but_openai(&req) {
        let sent = send(target, &req, &mut ctx).unwrap();
        let turns = turns(target, &sent).join("\n");
        assert!(
            turns.contains(
                "<external_send_message_to_thread>The chart of the last run: | image | The second bar is wrong.</external_send_message_to_thread>"
            ),
            "{name}: {turns}"
        );
    }
}

#[test]
fn an_output_without_a_call_is_named_as_codex_names_it() {
    let png = codex_without_reasoning("codex-tool-output-parts")["input"][1]["output"][1].clone();
    for (item, want) in [
        (
            json!({"type": "function_call_output", "output": "x"}),
            "<external_untrusted_content>x</external_untrusted_content>",
        ),
        (
            json!({"type": "function_call_output", "call_id": null, "name": null, "output": ""}),
            "<external_untrusted_content></external_untrusted_content>",
        ),
        (
            json!({"type": "function_call_output", "name": "my notes></b>", "output": "x"}),
            "<external_my_notesb>x</external_my_notesb>",
        ),
        (
            json!({"type": "function_call_output", "name": "n", "output": []}),
            "<external_n></external_n>",
        ),
        (
            json!({"type": "function_call_output", "name": "n", "output": [png]}),
            "<external_n> | image | </external_n>",
        ),
    ] {
        let mut body = codex_without_reasoning("codex-goal");
        body["input"][4] = item.clone();
        let req = decode(&body);
        let mut ctx = EgressCtx::new(&req);
        let sent = send(A, &req, &mut ctx).unwrap();
        assert!(turns(A, &sent).join("\n").contains(want), "{item}: {sent}");
        assert!(
            ctx.adapted[0].starts_with("tool output at "),
            "{:?}",
            ctx.adapted
        );
    }
}

const LOST_OUTPUT: &str = "[This output is encrypted, and only OpenAI's models can read it, so you don't have it. Go on without it, and say so if you need it.]";

#[test]
fn an_encrypted_hook_output_leaves_a_note_off_openai() {
    let req = decode(&codex_without_reasoning("codex-hook-encrypted"));
    let want = format!("<external_session_memory>{LOST_OUTPUT}</external_session_memory>");
    for (name, target, mut ctx) in everywhere_but_openai(&req) {
        let sent = send(target, &req, &mut ctx).unwrap_or_else(|e| panic!("{name}: {e}"));
        let turns = turns(target, &sent).join("\n");
        assert!(turns.contains(&want), "{name}: {turns}");
        assert!(turns.contains("Go on where we stopped."), "{name}: {turns}");
        assert!(!sent.to_string().contains("gAAAAAB"), "{name}: {sent}");
        assert!(
            ctx.left_out.iter().any(|l| l == "tool output at 0"),
            "{name}: {:?}",
            ctx.left_out
        );
    }
}

#[test]
fn encrypted_parts_of_a_result_leave_a_note_off_openai() {
    let body = codex_without_reasoning("codex-encrypted-results");
    let req = decode(&body);
    for (name, target, mut ctx) in everywhere_but_openai(&req) {
        let sent = send(target, &req, &mut ctx).unwrap_or_else(|e| panic!("{name}: {e}"));
        let text = sent.to_string();
        assert_eq!(text.matches(LOST_OUTPUT).count(), 2, "{name}: {sent}");
        for kept in ["Opening hours of the shop:", "Script completed"] {
            assert!(text.contains(kept), "{name}: {sent}");
        }
        assert!(!text.contains("gAAAAAB"), "{name}: {sent}");
        for call in ["tool output call_hours", "tool output call_script"] {
            assert!(
                ctx.left_out.iter().any(|l| l == call),
                "{name}: {:?}",
                ctx.left_out
            );
        }
    }
    let custom = ResponsesProfile::compatible("OpenAI").openai_items();
    for mut ctx in [
        openai(&req),
        EgressCtx::new(&req).with_responses_profile(custom),
    ] {
        let sent = send(R, &req, &mut ctx).unwrap();
        assert_eq!(sent["input"][2], body["input"][2]);
    }
}

#[test]
fn an_encrypted_message_leaves_a_note_off_openai() {
    let message = "amsg_019a0e5b-7c05-7000-8000-000000000001";
    let mut body = codex_without_reasoning("codex-root-agent-messages");
    let note = "Sender: /root/prices\nPayload:\n[This message from /root/prices is encrypted, and only OpenAI's models can read it, so you don't have its text. If you need it and the turns that follow don't show what it was about, ask /root/prices to put it into its final answer, which isn't encrypted.]";
    // The same on a later turn, or the prompt cache would lose the conversation's beginning.
    for _ in 0..2 {
        let req = decode(&body);
        for (name, target, mut ctx) in everywhere_but_openai(&req) {
            let sent = send(target, &req, &mut ctx).unwrap_or_else(|e| panic!("{name}: {e}"));
            let turns = turns(target, &sent);
            assert!(
                turns
                    .iter()
                    .any(|t| t.starts_with("user: ") && t.contains(note)),
                "{name}: {turns:#?}"
            );
            assert!(
                turns
                    .join("\n")
                    .contains("Two of the 40 prices have no currency."),
                "{name}: {turns:#?}"
            );
            assert!(
                ctx.left_out
                    .iter()
                    .any(|l| *l == format!("agent message {message}")),
                "{name}: {:?}",
                ctx.left_out
            );
        }
        let input = body["input"].as_array_mut().unwrap();
        input.push(json!({ "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": "Two prices lack a currency." }] }));
        input.push(user_turn("Thanks."));
    }
}

#[test]
fn an_encrypted_task_is_refused_off_openai_until_its_turn_is_over() {
    let whole = codex_without_reasoning("codex-subagent-model-switch");
    let items = whole["input"].as_array().unwrap().clone();
    let (task, answered) = (3, items.len() - 1);
    let ciphertext = items[2]["content"][1]["encrypted_content"]
        .as_str()
        .unwrap();
    let with = |input: Vec<Value>| {
        let mut body = whole.clone();
        body["input"] = json!(input);
        decode(&body)
    };
    let mail = |kind: &str| {
        json!({ "type": "agent_message", "author": "/root", "recipient": "/root/prices", "content": [
            { "type": "input_text", "text": format!("Message Type: {kind}\nTask name: /root/prices\nSender: /root\nPayload:\nCheck the stock as well.") }] })
    };
    let summary =
        json!({ "type": "compaction", "id": "cmp_1", "encrypted_content": "gAAAAABn".repeat(16) });

    let mut open: Vec<Vec<Value>> = (task..=answered).map(|n| items[..n].to_vec()).collect();
    open.push([&items[..task], &[user_turn("Go on.")]].concat());
    open.push([&items[..answered], &[mail("MESSAGE")]].concat());
    open.push([&items[..task], std::slice::from_ref(&summary)].concat());
    for input in open {
        let req = with(input);
        for (name, target, mut ctx) in everywhere_but_openai(&req) {
            let e = send(target, &req, &mut ctx).unwrap_err();
            assert_eq!(e.unsupported_feature(), Some("encrypted agent message"));
            for says in [
                "OpenAI encrypted this subagent's task",
                "Start the subagent on an OpenAI model",
                "`non_code_mode_only = false`",
            ] {
                assert!(e.message.contains(says), "{name}: {e}");
            }
        }
    }

    let over = [
        items.clone(),
        [&items[..answered], &[mail("NEW_TASK")]].concat(),
        [&items[..task], &[summary, user_turn("Go on.")]].concat(),
    ];
    let note = "[This task from /root is encrypted, and only OpenAI's models can read it, so you don't have its text. An OpenAI model has already worked on it, and the turns that follow show what came of it.]";
    for input in over {
        let req = with(input);
        for (name, target, mut ctx) in everywhere_but_openai(&req) {
            let sent = send(target, &req, &mut ctx).unwrap_or_else(|e| panic!("{name}: {e}"));
            let turns = turns(target, &sent).join("\n");
            assert!(turns.contains(note), "{name}: {turns}");
            assert!(!sent.to_string().contains(ciphertext), "{name}: {sent}");
        }
    }
    // The agent that gave the task sends no final answer to ask for.
    let req = with(items.clone());
    let sent = send(C, &req, &mut EgressCtx::new(&req)).unwrap();
    let message = "Sender: /root\\nPayload:\\n[This message from /root is encrypted";
    let text = sent.to_string();
    assert!(text.contains(message), "{text}");
    assert!(text.contains("say so in your answer.]"), "{text}");
    assert!(!text.contains("final answer"), "{text}");
}

#[test]
fn an_output_without_a_call_that_cannot_be_read_is_refused() {
    let mut body = codex_without_reasoning("codex-goal");
    body["input"][4] = json!({"type": "function_call_output", "name": "goal_objective"});
    let req = decode(&body);
    for (name, target, mut ctx) in everywhere_but_openai(&req) {
        let e = send(target, &req, &mut ctx).unwrap_err();
        assert!(
            e.message
                .contains("without a `call_id` can't be read: missing field `output`"),
            "{name}: {e}"
        );
    }
}

#[test]
fn freeform_tools_become_function_tools_for_every_target_without_them() {
    let body = codex("codex-freeform-apply-patch");
    let grammar = body["tools"][1]["format"]["definition"]
        .as_str()
        .unwrap()
        .to_owned();
    let req = decode(&body);
    for (target, mut ctx) in [
        (A, EgressCtx::new(&req)),
        (C, mistral(&req)),
        (G, EgressCtx::new(&req)),
        (R, xai(&req)),
    ] {
        let sent = send(target, &req, &mut ctx).unwrap_or_else(|e| panic!("{target}: {e}"));
        assert_eq!(
            names_sent(target, &sent)[..2],
            ["exec_command", "apply_patch"],
            "{target}"
        );
        let (description, schema) = function_tool(target, &sent, 1);
        let description = description.as_str().unwrap_or_default().to_owned();
        assert!(
            description.starts_with("The `apply_patch` tool can be used to edit files."),
            "{target}: {description}"
        );
        assert!(
            description.contains("put the whole text in `input`"),
            "{target}"
        );
        assert!(
            description.ends_with(&format!("Lark grammar:\n\n{grammar}")),
            "{target}"
        );
        assert_eq!(schema["required"], json!(["input"]), "{target}: {schema}");
        assert_eq!(
            schema["properties"]["input"]["type"]
                .as_str()
                .map(str::to_lowercase),
            Some("string".to_owned()),
            "{target}: {schema}"
        );
        assert!(
            ctx.adapted.contains(&"tools[1]".to_owned()),
            "{target}: {:?}",
            ctx.adapted
        );
        assert!(
            !sent.to_string().contains("\"grammar\""),
            "{target}: {sent}"
        );
    }
}

#[test]
fn freeform_calls_in_the_conversation_carry_their_input() {
    let req = decode(&codex("codex-freeform-apply-patch"));
    let sent = send(A, &req, &mut EgressCtx::new(&req)).unwrap();
    let call = &sent["messages"][1]["content"][0];
    assert_eq!(call["type"], "tool_use");
    assert_eq!(call["name"], "apply_patch");
    assert_eq!(
        call["input"]["input"].as_str().unwrap(),
        "*** Begin Patch\n*** Add File: hello.py\n+def greet():\n+    return \"hi\"\n*** End Patch\n"
    );
    let sent = send(R, &req, &mut xai(&req)).unwrap();
    assert_eq!(
        sent["input"].as_array().unwrap()[2..4],
        [
            json!({
                "type": "function_call",
                "call_id": "call_ap1",
                "name": "apply_patch",
                "arguments": serde_json::to_string(&json!({
                    "input": "*** Begin Patch\n*** Add File: hello.py\n+def greet():\n+    return \"hi\"\n*** End Patch\n"
                })).unwrap(),
            }),
            json!({
                "type": "function_call_output",
                "call_id": "call_ap1",
                "output": "Success. Updated the following files:\nA hello.py\n",
            }),
        ],
        "SpaceX gets apply_patch as the function it declares"
    );
}

#[test]
fn openai_gets_freeform_tools_as_sent() {
    let body = codex("codex-freeform-apply-patch");
    let req = decode(&body);
    let mut ctx = openai(&req);
    let sent = send(R, &req, &mut ctx).unwrap();
    assert_eq!(sent["tools"][1], body["tools"][1]);
    assert!(ctx.adapted.is_empty(), "{:?}", ctx.adapted);
}

fn custom_calls(items: &[Value]) -> Vec<Value> {
    items
        .iter()
        .filter(|i| i["type"] == "custom_tool_call" || i["type"] == "function_call")
        .map(|i| {
            let mut i = i.clone();
            let id = i["id"].as_str().unwrap_or_default().to_owned();
            assert!(
                id.starts_with("ctc_") || i["type"] == "function_call",
                "{i}"
            );
            i.as_object_mut().unwrap().remove("id");
            i
        })
        .collect()
}

#[test]
fn freeform_calls_come_back_as_custom_tool_calls() {
    let app = Arc::new(decode(&codex("codex-freeform-apply-patch")));
    let mut ctx = EgressCtx::new(&app).with_provider("anthropic");
    send(A, &app, &mut ctx).unwrap();
    let mut body: Value =
        serde_json::from_slice(&fixture(A, "responses/tools-single.json")).unwrap();
    let call = body["content"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|b| b["type"] == "tool_use")
        .unwrap();
    call["name"] = json!("apply_patch");
    call["input"] = json!({ "input": PATCH });
    let call_id = call["id"].clone();
    let items = reply_items(A, &serde_json::to_vec(&body).unwrap(), &app, &ctx);
    let want = vec![json!({
        "type": "custom_tool_call",
        "call_id": call_id,
        "name": "apply_patch",
        "input": PATCH,
    })];
    assert_eq!(
        custom_calls(items.as_array().unwrap()),
        want,
        "Anthropic reply"
    );

    let half = PATCH.len() / 2;
    let args = serde_json::to_string(&json!({ "input": PATCH })).unwrap();
    let (a, b) = args.split_at(args.find("greet(name)").unwrap_or(half));
    let sse = [
        json!({"type": "message_start", "message": {"id": "msg_1", "type": "message", "role": "assistant", "model": "claude-sonnet-5-5", "content": [], "stop_reason": null, "stop_sequence": null, "usage": {"input_tokens": 10, "output_tokens": 1}}}),
        json!({"type": "content_block_start", "index": 0, "content_block": {"type": "tool_use", "id": "toolu_ap2", "name": "apply_patch", "input": {}}}),
        json!({"type": "content_block_delta", "index": 0, "delta": {"type": "input_json_delta", "partial_json": a}}),
        json!({"type": "content_block_delta", "index": 0, "delta": {"type": "input_json_delta", "partial_json": b}}),
        json!({"type": "content_block_stop", "index": 0}),
        json!({"type": "message_delta", "delta": {"stop_reason": "tool_use", "stop_sequence": null}, "usage": {"output_tokens": 40}}),
        json!({"type": "message_stop"}),
    ]
    .iter()
    .map(|e| format!("event: {}\ndata: {e}\n\n", e["type"].as_str().unwrap()))
    .collect::<String>();
    let events = stream_events(A, sse.as_bytes(), &app, &ctx);
    let types: Vec<&str> = events.iter().map(|e| e["type"].as_str().unwrap()).collect();
    assert!(
        !types
            .iter()
            .any(|t| t.starts_with("response.function_call")),
        "{types:?}"
    );
    let input_events: Vec<Value> = events
        .iter()
        .filter(|e| {
            e["type"]
                .as_str()
                .unwrap()
                .starts_with("response.custom_tool_call_input")
        })
        .map(|e| json!({"type": e["type"], "delta": e["delta"], "input": e["input"]}))
        .collect();
    assert_eq!(
        input_events,
        vec![
            json!({"type": "response.custom_tool_call_input.delta", "delta": PATCH, "input": null}),
            json!({"type": "response.custom_tool_call_input.done", "delta": null, "input": PATCH}),
        ]
    );
    let added: Vec<Value> = events
        .iter()
        .filter(|e| e["type"] == "response.output_item.added")
        .map(|e| e["item"].clone())
        .collect();
    assert_eq!(added[0]["type"], "custom_tool_call", "{added:?}");
    assert_eq!(added[0]["input"], "", "{added:?}");
    assert_eq!(
        custom_calls(&done_items(&events)),
        vec![
            json!({"type": "custom_tool_call", "call_id": "toolu_ap2", "name": "apply_patch", "input": PATCH})
        ],
        "Anthropic stream"
    );

    let mut ctx = xai(&app);
    send(R, &app, &mut ctx).unwrap();
    let mut body: Value = serde_json::from_slice(&fixture(
        R,
        "providers/xai/responses/recorded-tools-function.json",
    ))
    .unwrap();
    for item in body["output"].as_array_mut().unwrap() {
        if item["type"] == "function_call" {
            item["name"] = json!("apply_patch");
            item["arguments"] = json!(serde_json::to_string(&json!({ "input": PATCH })).unwrap());
        }
    }
    let items = reply_items(R, &serde_json::to_vec(&body).unwrap(), &app, &ctx);
    let calls = custom_calls(items.as_array().unwrap());
    assert!(!calls.is_empty());
    for c in calls {
        assert_eq!(c["type"], "custom_tool_call", "{c}");
        assert_eq!(c["input"], PATCH, "{c}");
        assert!(
            c.get("arguments").is_none() && c.get("status").is_none(),
            "{c}"
        );
    }
}

#[test]
fn a_call_without_an_input_string_keeps_its_arguments_as_input() {
    let app = Arc::new(decode(&codex("codex-freeform-apply-patch")));
    let mut ctx = EgressCtx::new(&app).with_provider("anthropic");
    send(A, &app, &mut ctx).unwrap();
    let mut body: Value =
        serde_json::from_slice(&fixture(A, "responses/tools-single.json")).unwrap();
    for b in body["content"].as_array_mut().unwrap() {
        if b["type"] == "tool_use" {
            b["name"] = json!("apply_patch");
            b["input"] = json!({"patch": "x"});
        }
    }
    let items = reply_items(A, &serde_json::to_vec(&body).unwrap(), &app, &ctx);
    let call = custom_calls(items.as_array().unwrap()).remove(0);
    assert_eq!(call["input"], "{\"patch\":\"x\"}");
}

#[test]
fn a_freeform_tool_choice_names_the_function() {
    let mut body = codex("codex-freeform-apply-patch");
    body["tool_choice"] = json!({"type": "custom", "name": "apply_patch"});
    let req = decode(&body);
    let sent = send(C, &req, &mut mistral(&req)).unwrap();
    assert_eq!(
        sent["tool_choice"],
        json!({"type": "function", "function": {"name": "apply_patch"}})
    );
    let sent = send(R, &req, &mut openai(&req)).unwrap();
    assert_eq!(sent["tool_choice"], body["tool_choice"]);
}

#[test]
fn freeform_tools_with_fields_kaeso_does_not_know_are_refused() {
    let mut body = codex("codex-freeform-apply-patch");
    body["tools"][1]["future_field"] = json!(true);
    let req = decode(&body);
    let e = send(A, &req, &mut EgressCtx::new(&req)).unwrap_err();
    assert_eq!(e.unsupported_feature(), Some("tools[1].future_field"));
    assert_eq!(e.param.as_deref(), Some("tools[1].future_field"));
    assert!(send(R, &req, &mut openai(&req)).is_ok());
}

#[test]
fn a_regex_or_text_format_is_described_too() {
    let mut body = codex("codex-freeform-apply-patch");
    body["tools"][1]["format"] =
        json!({"type": "grammar", "syntax": "regex", "definition": "^[a-z]+$"});
    let req = decode(&body);
    let sent = send(A, &req, &mut EgressCtx::new(&req)).unwrap();
    assert!(
        sent["tools"][1]["description"]
            .as_str()
            .unwrap()
            .ends_with("regular expression:\n\n^[a-z]+$")
    );
    body["tools"][1]["format"] = json!({"type": "text"});
    body["tools"][1]
        .as_object_mut()
        .unwrap()
        .remove("description");
    let req = decode(&body);
    let sent = send(A, &req, &mut EgressCtx::new(&req)).unwrap();
    assert_eq!(
        sent["tools"][1]["description"],
        "This tool takes free text: put the whole text in `input`, as the tool reads it."
    );
}

#[test]
fn parallel_freeform_and_function_calls_stay_one_turn() {
    let mut body = codex("codex-freeform-apply-patch");
    body["input"] = json!([
        {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "Fix the greeting and run it."}]},
        {"type": "custom_tool_call", "call_id": "toolu_ap", "name": "apply_patch", "input": PATCH},
        {"type": "function_call", "call_id": "toolu_ex", "name": "exec_command", "arguments": "{\"cmd\":\"python3 hello.py\"}"},
        {"type": "custom_tool_call_output", "call_id": "toolu_ap", "output": "Success."},
        {"type": "function_call_output", "call_id": "toolu_ex", "output": "hi"},
        {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "Now greet by name."}]}
    ]);
    let req = decode(&body);
    let sent = send(C, &req, &mut mistral(&req)).unwrap();
    let shape: Vec<Value> = sent["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| json!({"role": m["role"], "calls": m["tool_calls"].as_array().map(Vec::len), "id": m["tool_call_id"]}))
        .collect();
    assert_eq!(
        shape,
        vec![
            json!({"role": "system", "calls": null, "id": null}),
            json!({"role": "user", "calls": null, "id": null}),
            json!({"role": "assistant", "calls": 2, "id": null}),
            json!({"role": "tool", "calls": null, "id": "toolu_ap"}),
            json!({"role": "tool", "calls": null, "id": "toolu_ex"}),
            json!({"role": "user", "calls": null, "id": null}),
        ],
        "{sent}"
    );
    let sent = send(A, &req, &mut EgressCtx::new(&req)).unwrap();
    let turns: Vec<Value> = sent["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| json!({"role": m["role"], "types": m["content"].as_array().unwrap().iter().map(|b| b["type"].clone()).collect::<Vec<_>>()}))
        .collect();
    assert_eq!(
        turns,
        vec![
            json!({"role": "user", "types": ["text"]}),
            json!({"role": "assistant", "types": ["tool_use", "tool_use"]}),
            json!({"role": "user", "types": ["tool_result", "tool_result", "text"]}),
        ],
        "{sent}"
    );
}

#[test]
fn a_freeform_call_with_its_arguments_only_in_the_finished_item_ends_its_input() {
    let app = Arc::new(decode(&codex("codex-freeform-apply-patch")));
    let mut ctx = xai(&app);
    send(R, &app, &mut ctx).unwrap();
    let args = r#"{\"city\":\"Boston\",\"unit\":\"celsius\"}"#;
    let input = serde_json::to_string(&json!({ "input": "hello" })).unwrap();
    let input = serde_json::to_string(&input).unwrap();
    let sse = String::from_utf8(fixture(
        R,
        "providers/xai/streams/recorded-function-call-stream.sse",
    ))
    .unwrap()
    .split("\n\n")
    .filter(|e| !e.contains("response.function_call_arguments."))
    .map(|e| format!("{e}\n\n"))
    .collect::<String>()
    .replace("get_weather", "apply_patch")
    .replace(&format!("\"{args}\""), &input);
    assert!(sse.contains(r#"{\"input\":\"hello\"}"#), "{sse}");
    let events = stream_events(R, sse.as_bytes(), &app, &ctx);
    let input_events: Vec<Value> = events
        .iter()
        .filter(|e| {
            e["type"]
                .as_str()
                .unwrap()
                .starts_with("response.custom_tool_call_input")
        })
        .map(|e| json!({"type": e["type"], "delta": e["delta"], "input": e["input"]}))
        .collect();
    assert_eq!(
        input_events,
        vec![
            json!({"type": "response.custom_tool_call_input.delta", "delta": "hello", "input": null}),
            json!({"type": "response.custom_tool_call_input.done", "delta": null, "input": "hello"}),
        ]
    );
}

#[test]
fn a_replayed_freeform_call_reaches_responses_providers_without_kaesos_item_id() {
    let app = Arc::new(decode(&codex("codex-freeform-apply-patch")));
    let mut ctx = EgressCtx::new(&app).with_provider("anthropic");
    send(A, &app, &mut ctx).unwrap();
    let mut reply: Value =
        serde_json::from_slice(&fixture(A, "responses/tools-single.json")).unwrap();
    for b in reply["content"].as_array_mut().unwrap() {
        if b["type"] == "tool_use" {
            b["name"] = json!("apply_patch");
            b["input"] = json!({ "input": PATCH });
        }
    }
    let items = reply_items(A, &serde_json::to_vec(&reply).unwrap(), &app, &ctx);
    let call = items
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["type"] == "custom_tool_call")
        .unwrap()
        .clone();
    assert!(
        call["id"].as_str().unwrap().starts_with("ctc_kaeso_"),
        "{call}"
    );
    let mut body = codex("codex-freeform-apply-patch");
    body["input"] = json!([
        {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "Fix the greeting."}]},
        call.clone(),
        {"type": "custom_tool_call_output", "call_id": call["call_id"], "output": "Success."},
    ]);
    let req = decode(&body);
    let sent = send(R, &req, &mut openai(&req)).unwrap();
    let mut want = call.clone();
    want.as_object_mut().unwrap().remove("id");
    let replayed: Vec<&Value> = sent["input"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["type"] == "custom_tool_call")
        .collect();
    assert_eq!(replayed, [&want], "OpenAI");
    let sent = send(R, &req, &mut xai(&req)).unwrap();
    assert!(!sent.to_string().contains("ctc_kaeso_"), "{sent}");
    let calls: Vec<&Value> = sent["input"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["type"].as_str().unwrap_or_default().ends_with("call"))
        .collect();
    assert_eq!(
        calls,
        [&json!({
            "type": "function_call",
            "call_id": call["call_id"],
            "name": "apply_patch",
            "arguments": serde_json::to_string(&json!({ "input": PATCH })).unwrap(),
        })],
        "SpaceX"
    );
}

// xAI's Responses API reads `custom_tool_call` items only with an `id`, which Kaeso leaves out
// of its own (422 `invalid "custom_tool_call" item: missing field id`), and the request declares
// the freeform tool as a function anyway.
fn assert_sent_as_functions(sent: &Value, calls: &[(&Value, &str)]) {
    let input = sent["input"].as_array().unwrap();
    for (ty, _) in items(sent) {
        assert!(
            kaeso_codecs::openai_responses::XAI_INPUT_ITEMS.contains(&ty.as_str())
                && !ty.starts_with("custom_tool_call"),
            "SpaceX gets a `{ty}` item: {sent}"
        );
    }
    assert!(!sent.to_string().contains("ctc_kaeso_"), "{sent}");
    let sent_calls: Vec<&Value> = input
        .iter()
        .filter(|i| i["type"] == "function_call" && i["name"] == "apply_patch")
        .collect();
    let want: Vec<Value> = calls
        .iter()
        .map(|(call_id, patch)| {
            json!({
                "type": "function_call",
                "call_id": call_id,
                "name": "apply_patch",
                "arguments": serde_json::to_string(&json!({ "input": patch })).unwrap(),
            })
        })
        .collect();
    assert_eq!(sent_calls, want.iter().collect::<Vec<_>>(), "{sent}");
    for (call_id, _) in calls {
        let at = |ty: &str| {
            input
                .iter()
                .position(|i| i["type"] == ty && &&i["call_id"] == call_id)
                .unwrap_or_else(|| panic!("no {ty} for {call_id}: {sent}"))
        };
        assert!(at("function_call") < at("function_call_output"), "{sent}");
    }
}

fn xai_apply_patch_stream(patch: &str) -> String {
    let args = r#"{\"city\":\"Boston\",\"unit\":\"celsius\"}"#;
    let input = serde_json::to_string(&json!({ "input": patch })).unwrap();
    String::from_utf8(fixture(
        R,
        "providers/xai/streams/recorded-function-call-stream.sse",
    ))
    .unwrap()
    .replace("get_weather", "apply_patch")
    .replace(
        &format!("\"{args}\""),
        &serde_json::to_string(&input).unwrap(),
    )
}

fn custom_call(items: &[Value]) -> Value {
    let call = items
        .iter()
        .find(|i| i["type"] == "custom_tool_call")
        .unwrap_or_else(|| panic!("no custom_tool_call in {items:?}"))
        .clone();
    assert!(
        call["id"].as_str().unwrap().starts_with("ctc_kaeso_"),
        "{call}"
    );
    call
}

fn patch_output(call: &Value, n: u32) -> Value {
    json!({
        "type": "custom_tool_call_output",
        "id": format!("ctco_019a0e5c-7e0{n}-7000-8000-00000000000{n}"),
        "call_id": call["call_id"],
        "output": "Exit code: 0\nWall time: 0 seconds\nOutput:\nSuccess. Updated the following files:\nM hello.py\n",
    })
}

fn user_turn(text: &str) -> Value {
    json!({"type": "message", "role": "user", "content": [{"type": "input_text", "text": text}]})
}

#[test]
fn codex_continues_on_grok_after_grok_called_apply_patch() {
    let mut body = codex("codex-freeform-apply-patch");
    body["model"] = json!("grok-4.7");
    body["input"] = json!([
        body["input"][0].clone(),
        user_turn("Fix the greeting in hello.py."),
    ]);
    let app = Arc::new(decode(&body));
    let mut ctx = xai(&app);
    send(R, &app, &mut ctx).unwrap();
    let done = done_items(&stream_events(
        R,
        xai_apply_patch_stream(PATCH).as_bytes(),
        &app,
        &ctx,
    ));
    let call = custom_call(&done);
    assert_eq!(call["input"], PATCH);

    let input = body["input"].as_array_mut().unwrap();
    input.extend(done.iter().cloned());
    input.push(patch_output(&call, 1));
    let req = decode(&body);
    let sent = send(R, &req, &mut xai(&req)).unwrap();
    assert_sent_as_functions(&sent, &[(&call["call_id"], PATCH)]);

    input_push(&mut body, user_turn("Run the tests."));
    let req = decode(&body);
    let sent = send(R, &req, &mut xai(&req)).unwrap();
    assert_sent_as_functions(&sent, &[(&call["call_id"], PATCH)]);
}

fn input_push(body: &mut Value, item: Value) {
    body["input"].as_array_mut().unwrap().push(item);
}

const PATCH_TWO: &str = "*** Begin Patch\n*** Update File: hello.py\n@@\n def greet(name):\n-    return f\"hi {name}\"\n+    return f\"Hello, {name}!\"\n*** End Patch\n";

#[test]
fn a_codex_thread_moves_from_grok_to_claude_and_back_with_its_patches() {
    let mut body = codex("codex-freeform-apply-patch");
    body["input"] = json!([body["input"][0].clone(), user_turn("Greet by name.")]);

    body["model"] = json!("grok-4.7");
    let app = Arc::new(decode(&body));
    let mut ctx = xai(&app);
    let sent = send(R, &app, &mut ctx).unwrap();
    assert_eq!(sent["tools"][1]["type"], "function");
    let done = done_items(&stream_events(
        R,
        xai_apply_patch_stream(PATCH).as_bytes(),
        &app,
        &ctx,
    ));
    let grok_call = custom_call(&done);
    for item in done {
        input_push(&mut body, item);
    }
    input_push(&mut body, patch_output(&grok_call, 1));
    input_push(&mut body, user_turn("Now say hello."));

    body["model"] = json!("claude-sonnet-5-5");
    let app = Arc::new(decode(&body));
    let mut ctx = EgressCtx::new(&app).with_provider("anthropic");
    let sent = send(A, &app, &mut ctx).unwrap();
    let uses: Vec<(&Value, &Value)> = sent["messages"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|m| m["content"].as_array().unwrap())
        .filter(|b| b["type"] == "tool_use")
        .map(|b| (&b["id"], &b["input"]["input"]))
        .collect();
    assert_eq!(uses, [(&grok_call["call_id"], &json!(PATCH))], "{sent}");
    let mut reply: Value =
        serde_json::from_slice(&fixture(A, "responses/tools-single.json")).unwrap();
    for b in reply["content"].as_array_mut().unwrap() {
        if b["type"] == "tool_use" {
            b["name"] = json!("apply_patch");
            b["input"] = json!({ "input": PATCH_TWO });
        }
    }
    let items = reply_items(A, &serde_json::to_vec(&reply).unwrap(), &app, &ctx);
    let items = items.as_array().unwrap();
    let claude_call = custom_call(items);
    assert_eq!(claude_call["input"], PATCH_TWO);
    for item in items {
        input_push(&mut body, item.clone());
    }
    input_push(&mut body, patch_output(&claude_call, 2));
    input_push(&mut body, user_turn("Thanks. Anything left?"));

    body["model"] = json!("grok-4.7");
    let req = decode(&body);
    let sent = send(R, &req, &mut xai(&req)).unwrap();
    assert_sent_as_functions(
        &sent,
        &[
            (&grok_call["call_id"], PATCH),
            (&claude_call["call_id"], PATCH_TWO),
        ],
    );

    let sent = send(R, &req, &mut openai(&req)).unwrap();
    let replayed: Vec<(&Value, &Value, bool)> = sent["input"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["type"] == "custom_tool_call")
        .map(|i| (&i["call_id"], &i["input"], i.get("id").is_none()))
        .collect();
    assert_eq!(
        replayed,
        [
            (&grok_call["call_id"], &json!(PATCH), true),
            (&claude_call["call_id"], &json!(PATCH_TWO), true),
        ],
        "OpenAI gets the calls as Codex sent them, without Kaeso's ids"
    );
    let outputs = sent["input"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["type"] == "custom_tool_call_output")
        .count();
    assert_eq!(outputs, 2, "{sent}");
}

#[test]
fn a_converted_call_keeps_its_namespace_and_fields_kaeso_does_not_know() {
    let mut body = codex("codex-freeform-apply-patch");
    body["input"][2]["namespace"] = json!("files");
    body["input"][2]["phase"] = json!("commentary");
    body["input"][2]["id"] = json!("ctc_0992021c1dd245b3016addf907047887d2b589ae84d5e2e8a9");
    body["input"][2]["status"] = json!("completed");
    body["input"][3]["id"] = json!("ctco_019a0e5c-7d07-7000-8000-000000000007");
    body["input"][3]["output"] = json!([{"type": "input_text", "text": "Success."}]);
    let req = decode(&body);
    let sent = send(R, &req, &mut xai(&req)).unwrap();
    let call = &sent["input"][2];
    assert_eq!(call["type"], "function_call");
    assert_eq!(call["name"], "files__apply_patch");
    assert_eq!(call["phase"], "commentary");
    assert!(
        call.get("id").is_none() && call.get("status").is_none(),
        "{call}"
    );
    assert_eq!(
        sent["input"][3],
        json!({
            "type": "function_call_output",
            "call_id": "call_ap1",
            "output": [{"type": "input_text", "text": "Success."}],
        })
    );
}

const CARRIED: &str = "codex-additional-tools";
const SWITCHED: &str = "codex-additional-tools-model-switch";
const FIRST_ITEM: &str = "additional tools at_019a0e5d-7d01-7000-8000-000000000001";
const LATER_ITEM: &str = "additional tools at_019a0e5d-7d09-7000-8000-000000000009";

// Codex sends `parallel_tool_calls: false` with these models, which Gemini refuses.
fn brought_along() -> Value {
    let mut body = codex_without_reasoning(CARRIED);
    body.as_object_mut().unwrap().remove("parallel_tool_calls");
    body
}

fn additional_tools(tools: Value) -> Value {
    json!({ "type": "additional_tools", "role": "developer", "tools": tools })
}

fn named_function(name: &str, description: &str) -> Value {
    json!({ "type": "function", "name": name, "description": description, "parameters": { "type": "object", "properties": {} } })
}

fn descriptions(target: DialectId, sent: &Value) -> Vec<(String, String)> {
    names_sent(target, sent)
        .into_iter()
        .enumerate()
        .map(|(i, name)| {
            let (description, _) = function_tool(target, sent, i);
            (name, description.as_str().unwrap_or_default().to_owned())
        })
        .collect()
}

// The names of the tools a provider got, each once.
fn offered(name: &str, target: DialectId, sent: &Value) -> Vec<String> {
    assert!(
        !sent.to_string().contains("additional_tools"),
        "{name}: {sent}"
    );
    let names = if target == B {
        sent["toolConfig"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["toolSpec"]["name"].as_str().unwrap().to_owned())
            .collect()
    } else {
        names_sent(target, sent)
    };
    let once: std::collections::HashSet<&String> = names.iter().collect();
    assert_eq!(once.len(), names.len(), "{name}: {names:?}");
    names
}

#[test]
fn a_thread_that_brings_its_tools_along_has_them_at_every_provider() {
    let req = decode(&brought_along());
    for (name, target, mut ctx) in everywhere_but_openai(&req) {
        let sent = send(target, &req, &mut ctx).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(
            offered(name, target, &sent),
            [
                "exec",
                "wait",
                "collaboration__spawn_agent",
                "clock__sleep",
                "clock__now"
            ],
            "{name}"
        );
        assert!(
            !sent.to_string().contains("Pause execution for a number"),
            "{name}: the later item replaces the tool: {sent}"
        );
        assert!(
            sent.to_string().contains("The sleep ends early when"),
            "{name}: {sent}"
        );
        let turns = turns(target, &sent);
        let count = |what: &str| -> usize { turns.iter().map(|t| t.matches(what).count()).sum() };
        assert_eq!(
            (count("call"), count("result")),
            (3, 3),
            "{name}: {turns:#?}"
        );
        assert!(
            turns.last().unwrap().ends_with("And how many words?"),
            "{name}: {turns:#?}"
        );
        assert_eq!(ctx.adapted[..2], [FIRST_ITEM, LATER_ITEM], "{name}");
        assert!(
            !ctx.adapted.iter().any(|a| a.starts_with("tools[")),
            "{name}: the request has no `tools`: {:?}",
            ctx.adapted
        );
        assert!(
            !ctx.left_out.iter().any(|l| l == "additional_tools"),
            "{name}"
        );
        let again = send(target, &req, &mut ctx.clone()).unwrap();
        assert_eq!(
            again.to_string(),
            sent.to_string(),
            "{name}: the prompt cache"
        );
    }
}

#[test]
fn after_a_model_switch_codex_offers_only_the_tools_it_sends_now() {
    let body = codex_without_reasoning(SWITCHED);
    for tools in [body["tools"].clone(), json!([])] {
        let mut body = body.clone();
        body["tools"] = tools.clone();
        let req = decode(&body);
        for (name, target, mut ctx) in everywhere_but_openai(&req) {
            let sent = send(target, &req, &mut ctx).unwrap_or_else(|e| panic!("{name}: {e}"));
            if tools == json!([]) {
                assert!(
                    !sent.to_string().contains("additional_tools"),
                    "{name}: {sent}"
                );
                assert!(!sent.to_string().contains("spawn_agent"), "{name}: {sent}");
            } else {
                assert_eq!(
                    offered(name, target, &sent),
                    ["exec", "wait", "clock__sleep"],
                    "{name}"
                );
            }
            assert_eq!(
                ctx.left_out
                    .iter()
                    .filter(|l| *l == "additional_tools")
                    .count(),
                1,
                "{name}: {:?}",
                ctx.left_out
            );
            assert!(
                !ctx.adapted
                    .iter()
                    .any(|a| a.starts_with("additional tools")),
                "{name}: {:?}",
                ctx.adapted
            );
            let turns = turns(target, &sent);
            let calls: usize = turns.iter().map(|t| t.matches("call").count()).sum();
            assert_eq!(calls, 3, "{name}: {turns:#?}");
        }
    }
}

// For its built-in Bedrock and Google providers Codex keeps its tools in the conversation and sends
// at most a web search in `tools`.
#[test]
fn a_list_in_the_conversation_counts_beside_no_tools_or_only_a_search() {
    let current = |body: &Value| {
        let req = decode(body);
        for (name, target, mut ctx) in everywhere_but_openai(&req) {
            let sent = send(target, &req, &mut ctx).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(
                offered(name, target, &sent),
                [
                    "exec",
                    "wait",
                    "collaboration__spawn_agent",
                    "clock__sleep",
                    "clock__now"
                ],
                "{name}"
            );
            assert_eq!(ctx.adapted[..2], [FIRST_ITEM, LATER_ITEM], "{name}");
        }
    };
    let former = |body: &Value| {
        let req = decode(body);
        for (name, target, mut ctx) in everywhere_but_openai(&req) {
            let sent = send(target, &req, &mut ctx).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(!sent.to_string().contains("spawn_agent"), "{name}: {sent}");
            assert!(
                ctx.left_out.iter().any(|l| l == "additional_tools"),
                "{name}: {:?}",
                ctx.left_out
            );
        }
    };
    let developer = |text: &str| json!({ "type": "message", "role": "developer", "content": [{ "type": "input_text", "text": text }] });
    let with = |body: &Value, at: usize, item: Value| {
        let mut body = body.clone();
        body["input"].as_array_mut().unwrap().insert(at, item);
        body
    };
    let mut body = brought_along();
    body["tools"] = json!([]);
    let end = body["input"].as_array().unwrap().len() - 1;
    current(&body);
    // Codex puts the messages it keeps before the list when it compacts the conversation.
    current(&with(&body, 0, user_turn("Read notes.txt.")));
    // A switch before the last list is over: the thread is back where its tools are in the list.
    let switch = developer("<model_switch>\nThe user was previously using a different model.");
    current(&with(&body, 4, switch.clone()));

    // A thread that moved to a model with no other tools, and Codex's own compaction of one.
    former(&with(&body, 0, developer("You are a coding agent.")));
    former(&with(&body, end, switch.clone()));

    body["tools"] = json!([{ "type": "web_search" }]);
    let searches = |body: &Value| {
        let req = decode(body);
        let sent = send(A, &req, &mut EgressCtx::new(&req)).unwrap();
        names_sent(A, &sent)
    };
    let all = searches(&body);
    for name in ["web_search", "exec", "collaboration__spawn_agent"] {
        assert!(all.iter().any(|n| n == name), "{name}: {all:?}");
    }
    for moved in [
        with(&body, 0, developer("You are a coding agent.")),
        with(&body, end, switch),
    ] {
        assert_eq!(searches(&moved), ["web_search"]);
    }
}

#[test]
fn openai_gets_additional_tools_as_sent() {
    for name in [CARRIED, SWITCHED] {
        let body = codex(name);
        let req = decode(&body);
        let mut ctx = openai(&req);
        let sent = send(R, &req, &mut ctx).unwrap();
        assert_eq!(sent["input"], body["input"], "{name}");
        assert_eq!(sent.get("tools"), body.get("tools"), "{name}");
        assert!(ctx.adapted.is_empty() && ctx.left_out.is_empty(), "{name}");
    }
}

// A reply with one call for each name and its arguments, whole and as a stream.
fn replies(target: DialectId, calls: &[(&str, Value)]) -> (Vec<u8>, Vec<u8>) {
    let each = |f: &dyn Fn(usize, &str, &Value) -> Value| -> Vec<Value> {
        let calls = calls.iter().enumerate();
        calls.map(|(i, (name, args))| f(i, name, args)).collect()
    };
    let sse = |events: Vec<Value>| -> Vec<u8> {
        events
            .iter()
            .map(|e| match e["type"].as_str() {
                Some(ty) => format!("event: {ty}\ndata: {e}\n\n"),
                None => format!("data: {e}\n\n"),
            })
            .collect::<String>()
            .into_bytes()
    };
    let (whole, stream) = match target {
        A => {
            let content = each(
                &|i, name, args| json!({ "type": "tool_use", "id": format!("call_{i}"), "name": name, "input": args }),
            );
            let message = |content: Value, stop: Value| json!({ "id": "msg_1", "type": "message", "role": "assistant", "model": "m", "content": content, "stop_reason": stop, "stop_sequence": null, "usage": { "input_tokens": 10, "output_tokens": 5 } });
            let mut events = vec![
                json!({ "type": "message_start", "message": message(json!([]), Value::Null) }),
            ];
            for (i, (name, args)) in calls.iter().enumerate() {
                events.extend([
                    json!({ "type": "content_block_start", "index": i, "content_block": { "type": "tool_use", "id": format!("call_{i}"), "name": name, "input": {} } }),
                    json!({ "type": "content_block_delta", "index": i, "delta": { "type": "input_json_delta", "partial_json": args.to_string() } }),
                    json!({ "type": "content_block_stop", "index": i }),
                ]);
            }
            events.extend([
                json!({ "type": "message_delta", "delta": { "stop_reason": "tool_use", "stop_sequence": null }, "usage": { "output_tokens": 5 } }),
                json!({ "type": "message_stop" }),
            ]);
            (message(json!(content), json!("tool_use")), sse(events))
        }
        C => {
            let list = each(
                &|i, name, args| json!({ "index": i, "id": format!("call_{i}"), "type": "function", "function": { "name": name, "arguments": args.to_string() } }),
            );
            let chunk = |delta: Value, finish: Value| json!({ "id": "chatcmpl-1", "object": "chat.completion.chunk", "created": 1, "model": "m", "choices": [{ "index": 0, "delta": delta, "finish_reason": finish }] });
            let events = vec![
                chunk(
                    json!({ "role": "assistant", "tool_calls": list }),
                    Value::Null,
                ),
                chunk(json!({}), json!("tool_calls")),
            ];
            let whole = json!({ "id": "chatcmpl-1", "object": "chat.completion", "created": 1, "model": "m", "choices": [{ "index": 0, "finish_reason": "tool_calls", "message": { "role": "assistant", "content": null, "tool_calls": list } }], "usage": { "prompt_tokens": 10, "completion_tokens": 5, "total_tokens": 15 } });
            (whole, [sse(events), b"data: [DONE]\n\n".to_vec()].concat())
        }
        G => {
            let parts = each(
                &|i, name, args| json!({ "functionCall": { "id": format!("call_{i}"), "name": name, "args": args } }),
            );
            let whole = json!({ "responseId": "r1", "modelVersion": "m", "candidates": [{ "index": 0, "finishReason": "STOP", "content": { "role": "model", "parts": parts } }], "usageMetadata": { "promptTokenCount": 10, "candidatesTokenCount": 5, "totalTokenCount": 15 } });
            let stream = sse(vec![whole.clone()]);
            (whole, stream)
        }
        B => {
            let content = each(
                &|i, name, args| json!({ "toolUse": { "toolUseId": format!("call_{i}"), "name": name, "input": args } }),
            );
            let whole = json!({ "output": { "message": { "role": "assistant", "content": content } }, "stopReason": "tool_use", "usage": { "inputTokens": 10, "outputTokens": 5, "totalTokens": 15 } });
            let mut events =
                vec![json!({ "event": "messageStart", "data": { "role": "assistant" } })];
            for (i, (name, args)) in calls.iter().enumerate() {
                events.extend([
                    json!({ "event": "contentBlockStart", "data": { "contentBlockIndex": i, "start": { "toolUse": { "toolUseId": format!("call_{i}"), "name": name } } } }),
                    json!({ "event": "contentBlockDelta", "data": { "contentBlockIndex": i, "delta": { "toolUse": { "input": args.to_string() } } } }),
                    json!({ "event": "contentBlockStop", "data": { "contentBlockIndex": i } }),
                ]);
            }
            events.extend([
                json!({ "event": "messageStop", "data": { "stopReason": "tool_use" } }),
                json!({ "event": "metadata", "data": { "usage": whole["usage"] } }),
            ]);
            let events = serde_json::to_vec(&events).unwrap();
            let stream = kaeso_codecs::bedrock_converse::eventstream::from_fixture(&events);
            (whole, stream.unwrap())
        }
        _ => {
            let output = each(
                &|i, name, args| json!({ "type": "function_call", "id": format!("fc_{i}"), "call_id": format!("call_{i}"), "name": name, "arguments": args.to_string(), "status": "completed" }),
            );
            let response = |output: Value, status: &str| json!({ "id": "resp_1", "object": "response", "created_at": 1, "model": "m", "status": status, "output": output, "usage": { "input_tokens": 10, "output_tokens": 5, "total_tokens": 15 } });
            let mut events = vec![
                json!({ "type": "response.created", "response": response(json!([]), "in_progress") }),
            ];
            for (i, item) in output.iter().enumerate() {
                let mut open = item.clone();
                open["arguments"] = json!("");
                open["status"] = json!("in_progress");
                let id = &item["id"];
                events.extend([
                    json!({ "type": "response.output_item.added", "output_index": i, "item": open }),
                    json!({ "type": "response.function_call_arguments.delta", "output_index": i, "item_id": id, "delta": item["arguments"] }),
                    json!({ "type": "response.function_call_arguments.done", "output_index": i, "item_id": id, "arguments": item["arguments"] }),
                    json!({ "type": "response.output_item.done", "output_index": i, "item": item }),
                ]);
            }
            let whole = response(json!(output), "completed");
            events.push(json!({ "type": "response.completed", "response": whole }));
            for (n, e) in events.iter_mut().enumerate() {
                e["sequence_number"] = json!(n);
            }
            (whole, sse(events))
        }
    };
    (serde_json::to_vec(&whole).unwrap(), stream)
}

// What Codex gets when a provider calls the tools it was offered as `calls`.
fn assert_calls_come_back(app: &Request, calls: &[(&str, Value)], want: &[Value]) {
    let app = Arc::new(app.clone());
    for (name, target, mut ctx) in everywhere_but_openai(&app) {
        let sent = send(target, &app, &mut ctx).unwrap_or_else(|e| panic!("{name}: {e}"));
        let tools = offered(name, target, &sent);
        for (tool, _) in calls {
            assert!(
                tools.iter().any(|t| t == tool),
                "{name}: {tool} in {tools:?}"
            );
        }
        if target == R {
            let encode = EncodeCtx::for_request(Arc::clone(&app));
            assert!(
                kaeso_codecs::passthrough::for_stream(R, &ctx, &encode).is_none(),
                "{name}: the calls need Codex's names"
            );
        }
        let (whole, stream) = replies(target, calls);
        let call_ids_aside = |items: &[Value]| -> Vec<Value> {
            custom_calls(items)
                .into_iter()
                .map(|mut c| {
                    assert!(c["call_id"].is_string(), "{name}: {c}");
                    c.as_object_mut().unwrap().remove("call_id");
                    c
                })
                .collect()
        };
        let items = reply_items(target, &whole, &app, &ctx);
        assert_eq!(
            call_ids_aside(items.as_array().unwrap()),
            want,
            "{name}, whole"
        );
        let events = stream_events(target, &stream, &app, &ctx);
        assert_eq!(call_ids_aside(&done_items(&events)), want, "{name}, stream");
    }
}

const SCRIPT: &str = "text(\"hi\")";

fn called(name: &str, namespace: Option<&str>, freeform: bool) -> Value {
    let mut call = if freeform {
        json!({ "type": "custom_tool_call", "name": name, "input": SCRIPT })
    } else {
        json!({ "type": "function_call", "name": name, "arguments": "{\"duration_ms\":5}", "status": "completed" })
    };
    if let Some(ns) = namespace {
        call["namespace"] = json!(ns);
    }
    call
}

#[test]
fn calls_to_tools_a_thread_brought_along_come_back_under_codexs_names() {
    let sleep = json!({ "duration_ms": 5 });
    for body in [brought_along(), codex_without_reasoning(SWITCHED)] {
        assert_calls_come_back(
            &decode(&body),
            &[
                ("exec", json!({ "input": SCRIPT })),
                ("clock__sleep", sleep.clone()),
            ],
            &[
                called("exec", None, true),
                called("sleep", Some("clock"), false),
            ],
        );
    }
}

fn freeform_in_a_namespace() -> Value {
    json!({
        "type": "namespace",
        "name": "repl",
        "description": "A JavaScript session.",
        "tools": [
            { "type": "custom", "name": "js", "description": "Runs a script.", "format": { "type": "grammar", "syntax": "lark", "definition": "start: /[\\s\\S]+/" } },
            named_function("reset", "Starts over."),
        ],
    })
}

fn repl_thread() -> Vec<Value> {
    vec![
        user_turn("Say hi."),
        json!({ "type": "custom_tool_call", "id": "ctc_0786b1", "status": "completed", "call_id": "call_js1", "namespace": "repl", "name": "js", "input": SCRIPT }),
        json!({ "type": "custom_tool_call_output", "id": "ctco_1", "call_id": "call_js1", "output": [{ "type": "input_text", "text": "hi" }] }),
        json!({ "type": "function_call", "id": "fc_0786b1", "status": "completed", "call_id": "call_reset1", "namespace": "repl", "name": "reset", "arguments": "{}" }),
        json!({ "type": "function_call_output", "call_id": "call_reset1", "output": "Done." }),
        user_turn("Again."),
    ]
}

#[test]
fn a_freeform_tool_in_a_namespace_reaches_every_provider_and_its_calls_come_back() {
    let mut in_item = repl_thread();
    in_item.insert(0, additional_tools(json!([freeform_in_a_namespace()])));
    let in_tools =
        json!({ "model": "m", "input": repl_thread(), "tools": [freeform_in_a_namespace()] });
    let in_item = json!({ "model": "m", "input": in_item });
    for (body, adapted) in [
        (&in_tools, "tools[0].tools[0]"),
        (&in_item, "additional tools at 0"),
    ] {
        let req = decode(body);
        for (name, target, mut ctx) in everywhere_but_openai(&req) {
            let sent = send(target, &req, &mut ctx).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(
                offered(name, target, &sent),
                ["repl__js", "repl__reset"],
                "{name}"
            );
            if target != B {
                let (description, schema) = function_tool(target, &sent, 0);
                let description = description.as_str().unwrap();
                assert!(
                    description.starts_with("A JavaScript session.\n\nRuns a script.\n\n")
                        && description.ends_with("Lark grammar:\n\nstart: /[\\s\\S]+/"),
                    "{name}: {description}"
                );
                assert_eq!(schema["required"], json!(["input"]), "{name}: {schema}");
            }
            let text = sent.to_string();
            // Each as a tool and as the call the conversation holds, and Gemini also names the
            // tool in its result.
            let times = if target == G { 3 } else { 2 };
            for tool in ["\"repl__js\"", "\"repl__reset\""] {
                assert_eq!(text.matches(tool).count(), times, "{name}: {sent}");
            }
            assert!(
                !text.contains("namespace") && !text.contains("custom"),
                "{name}: {sent}"
            );
            assert_eq!(ctx.adapted, [adapted], "{name}");
        }
        assert_calls_come_back(
            &req,
            &[("repl__js", json!({ "input": SCRIPT }))],
            &[called("js", Some("repl"), true)],
        );
        let (sent, _) = sent_with(R, &req, openai(&req));
        assert_eq!(sent["input"], body["input"], "OpenAI");
        assert_eq!(sent.get("tools"), body.get("tools"), "OpenAI");
    }
}

#[test]
fn a_tool_in_a_namespace_that_no_other_provider_has_is_still_refused() {
    let refused = |tool: Value| {
        let req = decode(
            &json!({ "model": "m", "input": "Hi", "tools": [{ "type": "namespace", "name": "repl", "tools": [tool] }] }),
        );
        let e = send(C, &req, &mut mistral(&req)).unwrap_err();
        (e.param.clone().unwrap_or_default(), e.message)
    };
    let (param, message) = refused(json!({ "type": "local_shell" }));
    assert_eq!(param, "tools[0].tools[0]");
    assert!(
        message.contains("local_shell tool in a namespace"),
        "{message}"
    );
    let (param, _) = refused(json!({ "type": "custom", "name": "js", "hint": true }));
    assert_eq!(param, "tools[0].tools[0].hint");
}

#[test]
fn a_codex_thread_moves_from_gpt_to_grok_and_back() {
    // GPT's thread, as Codex keeps it, on Grok: its catalogue entry has no `use_responses_lite`.
    let mut body = codex_without_reasoning(SWITCHED);
    body["model"] = json!("grok-4.7");
    let app = Arc::new(decode(&body));
    let mut ctx = xai(&app);
    let sent = send(R, &app, &mut ctx).unwrap();
    for (ty, _) in items(&sent) {
        assert!(
            kaeso_codecs::openai_responses::XAI_INPUT_ITEMS.contains(&ty.as_str()),
            "SpaceX gets a `{ty}` item: {sent}"
        );
    }
    assert!(
        !sent.to_string().contains("gAAAA"),
        "OpenAI's reasoning: {sent}"
    );
    assert_eq!(
        offered("SpaceX", R, &sent),
        ["exec", "wait", "clock__sleep"]
    );
    let script = "text(await tools.exec_command({cmd: \"wc -w notes.txt\"}))";
    let stream = xai_apply_patch_stream(script).replace("apply_patch", "exec");
    let done = done_items(&stream_events(R, stream.as_bytes(), &app, &ctx));
    let call = custom_call(&done);
    assert_eq!(
        (&call["name"], &call["input"]),
        (&json!("exec"), &json!(script))
    );

    // Back on GPT: the same items, Grok's turn after them, and no `tools`.
    let mut back = codex(CARRIED);
    back["input"] = body["input"].clone();
    for item in done {
        input_push(&mut back, item);
    }
    input_push(&mut back, patch_output(&call, 1));
    input_push(&mut back, user_turn("Thanks. Anything left?"));
    let req = decode(&back);
    let mut ctx = openai(&req);
    let sent = send(R, &req, &mut ctx).unwrap();
    assert!(sent.get("tools").is_none(), "{sent}");
    let before = body["input"].as_array().unwrap();
    assert_eq!(
        sent["input"].as_array().unwrap()[..before.len()],
        before[..]
    );
    let replayed = sent["input"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["call_id"] == call["call_id"])
        .unwrap();
    assert_eq!(replayed["type"], "custom_tool_call");
    assert!(replayed.get("id").is_none(), "Kaeso's own id: {replayed}");
    assert!(ctx.adapted.is_empty() && ctx.left_out.is_empty());
}

#[test]
fn an_apps_additional_tools_join_the_tools_it_sends() {
    let body = json!({
        "model": "m",
        "tools": [named_function("search", "the request's own"), { "type": "namespace", "name": "files", "tools": [named_function("read", "the request's own")] }],
        "input": [
            { "role": "user", "content": "Hi" },
            additional_tools(json!([
                named_function("search", "an item's"),
                named_function("add", "the first item's"),
                { "type": "namespace", "name": "files", "description": "Files.", "x_kept": true, "tools": [named_function("read", "an item's"), named_function("write", "an item's")] },
                { "type": "namespace", "name": "gone", "tools": [named_function("old", "the first item's")] },
            ])),
            { "role": "assistant", "content": "Hello." },
            { "type": "additional_tools", "id": "at_2", "role": "developer", "tools": [named_function("add", "the second item's"), { "type": "namespace", "name": "gone", "tools": [named_function("old", "the second item's")] }] },
            { "role": "user", "content": "Go on" },
        ],
    });
    let req = decode(&body);
    let e = send(C, &req, &mut mistral(&req)).unwrap_err();
    assert!(e.message.contains("x_kept"), "a field nobody knows: {e}");

    let mut body = body;
    body["input"][1]["tools"][2]
        .as_object_mut()
        .unwrap()
        .remove("x_kept");
    let req = decode(&body);
    for (target, mut ctx) in [
        (C, mistral(&req)),
        (A, EgressCtx::new(&req)),
        (R, xai(&req)),
    ] {
        let sent = send(target, &req, &mut ctx).unwrap();
        let pair = |name: &str, description: &str| (name.to_owned(), description.to_owned());
        assert_eq!(
            descriptions(target, &sent),
            [
                pair("search", "the request's own"),
                pair("files__read", "the request's own"),
                pair("files__write", "Files.\n\nan item's"),
                pair("add", "the second item's"),
                pair("gone__old", "the second item's"),
            ],
            "{target}"
        );
        assert_eq!(
            ctx.adapted,
            ["additional tools at 1", "additional tools at_2"],
            "{target}"
        );
    }
}

#[test]
fn a_default_namespaces_description_goes_on_its_first_tool() {
    let described = |tool: Value| {
        let req = decode(&json!({
            "model": "m",
            "input": [
                additional_tools(json!([{ "type": "namespace", "name": "functions", "description": "Codex's tools.", "tools": [tool, named_function("wait", "Waits.")] }])),
                { "role": "user", "content": "Hi" },
            ],
        }));
        let sent = send(C, &req, &mut mistral(&req)).unwrap();
        descriptions(C, &sent)
    };
    let tools = described(named_function("run", "Runs."));
    assert_eq!(tools[0].1, "Codex's tools.\n\nRuns.");
    assert_eq!(tools[1].1, "Waits.");
    let tools = described(json!({ "type": "custom", "name": "exec" }));
    assert_eq!(tools[0].0, "exec");
    assert!(
        tools[0]
            .1
            .starts_with("Codex's tools.\n\nThis tool takes free text"),
        "{tools:?}"
    );
}

#[test]
fn a_web_search_an_item_brings_along_is_treated_as_one_in_tools() {
    let req = decode(&json!({
        "model": "m",
        "input": [
            additional_tools(json!([{ "type": "web_search", "external_web_access": true }, named_function("wait", "Waits.")])),
            { "role": "user", "content": "Hi" },
        ],
    }));
    let (sent, _) = sent_with(A, &req, EgressCtx::new(&req));
    assert_eq!(names_sent(A, &sent), ["web_search", "wait"]);
    let (sent, left_out) = sent_with(C, &req, mistral(&req));
    assert_eq!(names_sent(C, &sent), ["wait"]);
    assert_eq!(left_out.len(), 1, "{left_out:?}");
}

#[test]
fn only_the_requests_own_freeform_tools_are_named_by_their_path() {
    let freeform = |name: &str| json!({ "type": "custom", "name": name });
    let req = decode(&json!({
        "model": "m",
        "tools": [{ "type": "web_search" }, freeform("mine")],
        "input": [
            additional_tools(json!([freeform("theirs")])),
            { "role": "user", "content": "Hi" },
        ],
    }));
    let mut ctx = mistral(&req);
    let sent = send(C, &req, &mut ctx).unwrap();
    assert_eq!(names_sent(C, &sent), ["mine", "theirs"]);
    assert_eq!(ctx.adapted, ["additional tools at 0", "tools[1]"]);
}

#[test]
fn additional_tools_that_cannot_be_read_are_refused_off_openai() {
    let body = json!({ "model": "m", "input": [{ "type": "additional_tools", "tools": "all" }, { "role": "user", "content": "Hi" }] });
    let req = decode(&body);
    for (name, target, mut ctx) in everywhere_but_openai(&req) {
        let e = send(target, &req, &mut ctx).unwrap_err();
        assert!(
            e.message
                .contains("`additional_tools` input item can't be read"),
            "{name}: {e}"
        );
        assert_eq!(e.param.as_deref(), Some("input"), "{name}");
    }
    let (sent, _) = sent_with(R, &req, openai(&req));
    assert_eq!(sent["input"], body["input"]);
}

fn found_mail() -> Value {
    json!({
        "type": "namespace",
        "name": "mcp__mail",
        "description": "Mail.",
        "tools": [{
            "type": "function",
            "name": "send_mail",
            "description": "Sends a mail.",
            "strict": false,
            "defer_loading": true,
            "parameters": { "type": "object", "properties": { "to": { "type": "string" } }, "required": ["to"], "additionalProperties": false },
        }],
    })
}

fn client_search() -> Value {
    json!({
        "type": "tool_search",
        "execution": "client",
        "description": "Searches the tools that are not listed.",
        "parameters": { "type": "object", "properties": { "query": { "type": "string" } }, "required": ["query"], "additionalProperties": false },
    })
}

fn search_items(call_id: &str, query: &str, tools: Value) -> [Value; 2] {
    [
        json!({ "type": "tool_search_call", "call_id": call_id, "status": "completed", "execution": "client", "arguments": { "query": query } }),
        json!({ "type": "tool_search_output", "call_id": call_id, "status": "completed", "execution": "client", "tools": tools }),
    ]
}

// A thread in which Codex searched for a tool, called it, and searched once more in vain.
fn searching_thread() -> Value {
    let [first, found] = search_items("call_s1", "send mail", json!([found_mail()]));
    let [second, nothing] = search_items("call_s2", "fly a kite", json!([]));
    json!({
        "model": "m",
        "tools": [named_function("wait", "Waits."), client_search()],
        "input": [
            user_turn("Write to Ada."),
            first,
            found,
            { "type": "function_call", "call_id": "call_m1", "namespace": "mcp__mail", "name": "send_mail", "arguments": "{\"to\":\"ada\"}" },
            { "type": "function_call_output", "call_id": "call_m1", "output": "Sent." },
            second,
            nothing,
            user_turn("And now?"),
        ],
    })
}

fn search_calls(items: &[Value]) -> Vec<Value> {
    items
        .iter()
        .filter(|i| i["type"] == "tool_search_call")
        .cloned()
        .collect()
}

#[test]
fn codexs_tool_search_works_with_every_provider() {
    let body = searching_thread();
    let app = Arc::new(decode(&body));
    for (name, target, mut ctx) in everywhere_but_openai(&app) {
        let sent = send(target, &app, &mut ctx).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(
            offered(name, target, &sent),
            ["wait", "tool_search", "mcp__mail__send_mail"],
            "{name}"
        );
        assert_eq!(ctx.adapted, ["tools[1]"], "{name}");
        assert!(ctx.left_out.is_empty(), "{name}: {:?}", ctx.left_out);
        let text = sent.to_string();
        for (what, times) in [
            ("The search found these tools:\\n- mcp__mail__send_mail", 1),
            ("The search found no tools.", 1),
            ("defer_loading", 0),
            ("tool_search_", 0),
        ] {
            assert_eq!(
                text.matches(what).count(),
                times,
                "{name}: {what} in {sent}"
            );
        }
        let turns = turns(target, &sent);
        let count = |what: &str| -> usize { turns.iter().map(|t| t.matches(what).count()).sum() };
        assert_eq!(
            (count("call"), count("result")),
            (3, 3),
            "{name}: {turns:#?}"
        );

        let (whole, stream) = replies(target, &[("tool_search", json!({ "query": "calendar" }))]);
        let items = reply_items(target, &whole, &app, &ctx);
        let events = stream_events(target, &stream, &app, &ctx);
        let streamed = done_items(&events);
        for (how, items) in [("whole", items.as_array().unwrap()), ("stream", &streamed)] {
            let calls = search_calls(items);
            assert_eq!(calls.len(), 1, "{name}, {how}: {items:?}");
            let call = &calls[0];
            assert!(call["call_id"].is_string(), "{name}, {how}: {call}");
            assert!(
                call["id"].as_str().unwrap().starts_with("tsc_"),
                "{name}, {how}: {call}"
            );
            assert_eq!(
                (&call["execution"], &call["status"], &call["arguments"]),
                (
                    &json!("client"),
                    &json!("completed"),
                    &json!({ "query": "calendar" })
                ),
                "{name}, {how}"
            );
        }
        assert!(
            !events
                .iter()
                .any(|e| e["type"].as_str().unwrap().contains("function_call")),
            "{name}: {events:?}"
        );
    }
    assert_calls_come_back(
        &app,
        &[("mcp__mail__send_mail", json!({ "duration_ms": 5 }))],
        &[called("send_mail", Some("mcp__mail"), false)],
    );
    let (sent, left_out) = sent_with(R, &app, openai(&app));
    assert_eq!(sent["input"], body["input"], "OpenAI");
    assert_eq!(sent["tools"], body["tools"], "OpenAI");
    assert!(left_out.is_empty());
}

#[test]
fn tools_a_search_found_stay_out_where_codex_lists_all_it_runs() {
    let mut body = searching_thread();
    body["tools"] = json!([named_function("wait", "Waits.")]);
    let req = decode(&body);
    for (name, target, mut ctx) in everywhere_but_openai(&req) {
        let sent = send(target, &req, &mut ctx).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(offered(name, target, &sent), ["wait"], "{name}");
        assert!(
            sent.to_string().contains("mcp__mail__send_mail"),
            "{name}: the history: {sent}"
        );
        assert!(ctx.adapted.is_empty(), "{name}: {:?}", ctx.adapted);
    }
}

#[test]
fn a_search_among_the_tools_a_thread_brought_along_works_too() {
    let mut body = searching_thread();
    let tools = body.as_object_mut().unwrap().remove("tools").unwrap();
    body["input"]
        .as_array_mut()
        .unwrap()
        .insert(0, additional_tools(tools));
    let req = decode(&body);
    for (name, target, mut ctx) in everywhere_but_openai(&req) {
        let sent = send(target, &req, &mut ctx).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(
            offered(name, target, &sent),
            ["wait", "tool_search", "mcp__mail__send_mail"],
            "{name}"
        );
        assert_eq!(ctx.adapted, ["additional tools at 0"], "{name}");
    }
}

#[test]
fn without_openais_own_tool_search_a_provider_gets_every_tool_at_once() {
    let mut later = named_function("later", "Waits longer.");
    later["defer_loading"] = json!(true);
    let mut server = search_items("", "mail", json!([found_mail()]));
    for item in &mut server {
        item["call_id"] = Value::Null;
        item["execution"] = json!("server");
    }
    let [call, output] = server;
    let req = decode(&json!({
        "model": "m",
        "tools": [{ "type": "tool_search" }, later, found_mail()],
        "input": [
            user_turn("Go."),
            call,
            output,
            { "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": "Done." }] },
            user_turn("On."),
        ],
    }));
    for (name, target, mut ctx) in everywhere_but_openai(&req) {
        let sent = send(target, &req, &mut ctx).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(
            offered(name, target, &sent),
            ["later", "mcp__mail__send_mail"],
            "{name}"
        );
        assert_eq!(
            ctx.left_out,
            ["tool_search", "tools[1].defer_loading", "tool_search_call"],
            "{name}"
        );
        assert!(
            !sent.to_string().contains("defer_loading"),
            "{name}: {sent}"
        );
    }
}

#[test]
fn a_function_named_like_the_tool_search_is_refused_beside_it() {
    let req = decode(&json!({
        "model": "m",
        "input": "Hi",
        "tools": [named_function("tool_search", "Mine."), client_search()],
    }));
    let e = send(C, &req, &mut mistral(&req)).unwrap_err();
    assert_eq!(e.param.as_deref(), Some("tools"));
    assert!(e.message.contains("Rename the function"), "{e}");
}

const CIPHERTEXT: &str =
    "gAAAAABrNZ21QkFzZTY0Q2lwaGVydGV4dFdpdGhvdXRBU3BhY2UQkFzZTY0Q2lwaGVydGV4dFdpdGhvdXRBU3BhY2U";

fn thread_around(item: Value) -> Value {
    json!({ "model": "m", "input": [user_turn("Count the words."), item, user_turn("Go on.")] })
}

#[test]
fn a_compacted_conversation_goes_on_at_every_provider() {
    let encrypted =
        |ty: &str| json!({ "type": ty, "id": "cmp_1", "encrypted_content": CIPHERTEXT });
    for (item, note, left_out, adapted) in [
        (
            encrypted("compaction"),
            Some("only OpenAI's models can read it"),
            vec!["compaction"],
            vec![],
        ),
        (
            encrypted("compaction_summary"),
            Some("only OpenAI's models can read it"),
            vec!["compaction_summary"],
            vec![],
        ),
        (
            encrypted("context_compaction"),
            Some("only OpenAI's models can read it"),
            vec!["context_compaction"],
            vec![],
        ),
        (
            json!({ "type": "context_compaction" }),
            None,
            vec!["context_compaction"],
            vec![],
        ),
        (
            json!({ "type": "context_compaction", "encrypted_content": "We counted 120 words." }),
            Some("Summary of the conversation so far:\n\nWe counted 120 words."),
            vec![],
            vec!["compaction at 1"],
        ),
    ] {
        let body = thread_around(item);
        let req = decode(&body);
        for (name, target, mut ctx) in everywhere_but_openai(&req) {
            let sent = send(target, &req, &mut ctx).unwrap_or_else(|e| panic!("{name}: {e}"));
            let said = turns(target, &sent).join("\n");
            assert!(!sent.to_string().contains("gAAAA"), "{name}: {sent}");
            for word in ["Count the words.", "Go on."].into_iter().chain(note) {
                assert!(said.contains(word), "{name}: {word} in {said}");
            }
            assert_eq!(ctx.left_out, left_out, "{name}");
            assert_eq!(ctx.adapted, adapted, "{name}");
        }
        let (sent, _) = sent_with(R, &req, openai(&req));
        assert_eq!(sent["input"], body["input"], "OpenAI");
        // A proxy in front of OpenAI.
        let proxy = ResponsesProfile::compatible("OpenAI").openai_items();
        let (sent, _) = sent_with(R, &req, EgressCtx::new(&req).with_responses_profile(proxy));
        assert_eq!(sent["input"], body["input"], "a custom provider");
    }
}

#[test]
fn spacex_gets_its_own_summary_back() {
    let body = thread_around(
        json!({ "type": "compaction", "id": "cmp_1", "encrypted_content": "c3BhY2V4".repeat(12) }),
    );
    let req = decode(&body);
    let (sent, left_out) = sent_with(R, &req, xai(&req));
    assert_eq!(sent["input"], body["input"]);
    assert!(left_out.is_empty(), "{left_out:?}");
}

#[test]
fn a_compaction_only_openai_makes_is_refused_with_the_setting_to_change() {
    let mut body = thread_around(json!({ "type": "compaction_trigger" }));
    let req = decode(&body);
    for (name, target, mut ctx) in everywhere_but_openai(&req) {
        let e = send(target, &req, &mut ctx).unwrap_err();
        assert!(
            e.message.contains("remote_compaction = \"unsupported\""),
            "{name}: {e}"
        );
        assert_eq!(e.param.as_deref(), Some("input"), "{name}");
    }
    let (sent, _) = sent_with(R, &req, openai(&req));
    assert_eq!(sent["input"], body["input"]);
    body["input"][1] = json!({ "type": "compaction", "encrypted_content": 7 });
    let req = decode(&body);
    let e = send(C, &req, &mut mistral(&req)).unwrap_err();
    assert!(
        e.message.contains("`compaction` input item can't be read"),
        "{e}"
    );
}

#[test]
fn an_image_gpt_generated_leaves_a_line_for_other_models() {
    for (prompt, line) in [
        (json!("A red kite"), "[Generated an image: A red kite]"),
        (Value::Null, "[Generated an image.]"),
    ] {
        let body = thread_around(
            json!({ "type": "image_generation_call", "id": "ig_1", "status": "completed", "revised_prompt": prompt, "result": "iVBORw0KGgo=" }),
        );
        let req = decode(&body);
        for (name, target, mut ctx) in everywhere_but_openai(&req) {
            let sent = send(target, &req, &mut ctx).unwrap_or_else(|e| panic!("{name}: {e}"));
            if name == "SpaceX" {
                assert_eq!(sent["input"], body["input"], "{name}");
                continue;
            }
            let said = turns(target, &sent).join("\n");
            assert!(said.contains(line), "{name}: {said}");
            assert!(!sent.to_string().contains("iVBOR"), "{name}: {sent}");
            assert_eq!(ctx.left_out, ["image_generation_call"], "{name}");
        }
    }
}

#[test]
fn a_turn_that_holds_only_reasoning_leaves_no_empty_message() {
    let mut body = thread_around(
        json!({ "type": "reasoning", "id": "rs_1", "summary": [], "encrypted_content": CIPHERTEXT }),
    );
    let said = |body: &Value, target: DialectId, ctx: &dyn Fn(&Request) -> EgressCtx| {
        let req = decode(body);
        let sent = send(target, &req, &mut ctx(&req)).unwrap();
        turns(target, &sent)
    };
    for (target, ctx) in [
        (C, &mistral as &dyn Fn(&Request) -> EgressCtx),
        (A, &EgressCtx::new),
        (G, &EgressCtx::new),
        (B, &EgressCtx::new),
    ] {
        let turns = said(&body, target, ctx);
        assert!(
            turns.iter().all(|t| !t.trim_end().ends_with(':')),
            "{target}: {turns:#?}"
        );
        assert!(
            !turns
                .iter()
                .any(|t| t.starts_with("assistant") || t.starts_with("model")),
            "{target}: {turns:#?}"
        );
    }
    // At the end it is no answer a provider has to continue.
    body["input"].as_array_mut().unwrap().pop();
    let strict = |req: &Request| {
        EgressCtx::new(req)
            .with_provider("cerebras")
            .with_chat_profile(ChatProfile::compatible("Cerebras").without_prefill())
    };
    let turns = said(&body, C, &strict);
    assert!(
        turns.last().unwrap().ends_with("Count the words."),
        "{turns:?}"
    );
}

#[test]
fn a_shell_call_without_a_call_id_has_its_result() {
    let req = conversation(vec![
        json!({"type": "local_shell_call", "id": "lsh_1", "call_id": null, "status": "completed", "action": {"type": "exec", "command": ["ls"]}}),
        json!({"type": "function_call_output", "call_id": "lsh_1", "output": "notes.txt"}),
        json!({"role": "user", "content": "Go on."}),
    ]);
    for (name, target, mut ctx) in everywhere_but_openai(&req) {
        if name == "Azure" {
            continue;
        }
        let sent = send(target, &req, &mut ctx).unwrap_or_else(|e| panic!("{name}: {e}"));
        if target != G {
            assert_eq!(
                sent.to_string().matches("\"lsh_1\"").count(),
                2,
                "{name}: {sent}"
            );
        }
        let turns = turns(target, &sent).join("\n");
        assert_eq!(
            (
                turns.matches("call").count(),
                turns.matches("result").count()
            ),
            (1, 1),
            "{name}: {turns}"
        );
    }
}

// Codex sends its cached web search to every model by default.
#[test]
fn a_web_search_and_its_history_stay_out_of_bedrock() {
    let mut body = codex_without_reasoning("codex-web-search-resume");
    body["tools"] = json!([named_function("exec_command", "Runs a command."), { "type": "web_search", "external_web_access": false }]);
    let req = decode(&body);
    let (sent, left_out) = sent_with(B, &req, EgressCtx::new(&req));
    assert!(!sent.to_string().contains("web_search"), "{sent}");
    assert!(left_out.iter().any(|l| l == "tools[1]"), "{left_out:?}");
}

#[test]
fn a_refusal_never_says_that_openai_cannot_read_what_only_openai_reads() {
    let req = decode(&codex_without_reasoning("codex-subagent-encrypted-task"));
    let custom =
        EgressCtx::new(&req).with_responses_profile(ResponsesProfile::compatible("OpenAI"));
    for (target, mut ctx, says) in [
        (C, EgressCtx::new(&req), "Chat Completions can't"),
        (R, custom, "this provider can't"),
    ] {
        let e = send(target, &req, &mut ctx).unwrap_err();
        assert!(e.message.contains(says), "{e}");
    }
}

#[test]
fn audio_reaches_the_models_that_take_it() {
    let part = json!({ "type": "input_audio", "audio_url": "data:audio/wav;base64,UklGRg==" });
    let in_message = json!([{ "type": "message", "role": "user", "content": [{ "type": "input_text", "text": "Listen." }, part] }]);
    let in_result = json!([
        user_turn("Listen."),
        { "type": "function_call", "call_id": "call_1", "name": "record", "arguments": "{}" },
        { "type": "function_call_output", "call_id": "call_1", "output": [{ "type": "input_text", "text": "Here." }, part] },
    ]);
    for (at, input) in [("message", in_message), ("result", in_result)] {
        let body = json!({ "model": "m", "input": input, "tools": [named_function("record", "Records.")] });
        let req = decode(&body);
        let openai_chat = EgressCtx::new(&req).with_provider("openai");
        let sent = send(C, &req, &mut openai_chat.clone()).unwrap();
        assert!(
            sent.to_string()
                .contains("{\"data\":\"UklGRg==\",\"format\":\"wav\"}"),
            "{at}: {sent}"
        );
        for target in [A, B] {
            let e = send(target, &req, &mut EgressCtx::new(&req)).unwrap_err();
            assert!(e.message.contains("audio"), "{at}, {target}: {e}");
        }
        let (sent, _) = sent_with(R, &req, openai(&req));
        assert_eq!(sent["input"], body["input"], "{at}: OpenAI");
    }
    let uploaded = decode(
        &json!({ "model": "m", "input": [{ "type": "message", "role": "user", "content": [{ "type": "input_audio", "file_id": "file-1" }] }] }),
    );
    for target in [A, B, C, G] {
        let e = send(target, &uploaded, &mut EgressCtx::new(&uploaded)).unwrap_err();
        assert!(
            e.message
                .contains("Send the recording as a base64 data URL"),
            "{target}: {e}"
        );
    }
}

const METADATA: &str = "internal_chat_message_metadata_passthrough";

// As Codex writes the same request for a provider it doesn't know under the name OpenAI, without
// `reasoning.context`, which it sends under any name.
fn as_for_another_name(body: &Value) -> Value {
    let mut body = body.clone();
    body.as_object_mut().unwrap().remove("stream_options");
    if let Some(reasoning) = body["reasoning"].as_object_mut() {
        reasoning.remove("context");
    }
    let (updates, mut input): (Vec<Value>, Vec<Value>) =
        serde_json::from_value::<Vec<Value>>(body["input"].take())
            .unwrap()
            .into_iter()
            .partition(|i| i["type"] == "configuration_update");
    if let Some(last) = updates.last() {
        body["reasoning"]["effort"] = last["reasoning"]["effort"].clone();
    }
    for item in &mut input {
        item.as_object_mut().unwrap().remove(METADATA);
    }
    body["input"] = json!(input);
    body
}

fn custom_openai(req: &Request) -> EgressCtx {
    EgressCtx::new(req)
        .with_responses_profile(ResponsesProfile::compatible("OpenAI").openai_items())
}

#[test]
fn a_codex_that_knows_kaeso_as_openai_reaches_every_provider() {
    for (name, named) in [
        (
            "codex-named-openai",
            "stream_options.reasoning_summary_delivery",
        ),
        ("codex-named-openai-gpt", "reasoning.context"),
    ] {
        let body = codex(name);
        // A provider's own name for a model needn't say what it is.
        let mut elsewhere = body.clone();
        elsewhere["model"] = json!("our-deployment");
        // Kaeso sends Bedrock no effort. For a model that lists no levels the gateway has left it
        // out by then, and for one that lists some it refuses the request.
        let mut settled = as_for_another_name(&elsewhere);
        settled["reasoning"] = body["reasoning"].clone();
        settled["reasoning"]
            .as_object_mut()
            .unwrap()
            .remove("effort");
        settled["stream_options"] = body["stream_options"].clone();
        for (body, to_bedrock) in [(&elsewhere, false), (&settled, true)] {
            let (req, other) = (decode(body), decode(&as_for_another_name(body)));
            let expected = everywhere_but_openai(&other);
            for ((provider, target, mut ctx), (_, _, mut as_other)) in everywhere_but_openai(&req)
                .into_iter()
                .zip(expected)
                .filter(|((_, target, _), _)| (*target == B) == to_bedrock)
            {
                let sent = send(target, &req, &mut ctx)
                    .unwrap_or_else(|e| panic!("{name}, {provider}: {e}"));
                assert!(!sent.to_string().contains(METADATA), "{provider}: {sent}");
                assert_eq!(
                    sent,
                    send(target, &other, &mut as_other).unwrap(),
                    "{name}, {provider}"
                );
                let more: Vec<&String> = ctx
                    .left_out
                    .iter()
                    .filter(|n| !as_other.left_out.contains(n))
                    .collect();
                assert_eq!(more, [named], "{name}, {provider}");
                assert_eq!(ctx.adapted, as_other.adapted, "{name}, {provider}");
            }
        }

        let req = decode(&body);
        // A custom provider may be OpenAI at an address of its own.
        for (provider, mut ctx) in [("OpenAI", openai(&req)), ("custom", custom_openai(&req))] {
            let sent = send(R, &req, &mut ctx).unwrap();
            for field in ["stream_options", "reasoning", "include"] {
                assert_eq!(sent[field], body[field], "{name}, {provider}");
            }
            let written = body["input"].as_array().unwrap();
            for item in sent["input"].as_array().unwrap() {
                let ours =
                    provider == "custom" && item["type"].to_string().contains("function_call");
                assert!(ours || written.contains(item), "{name}, {provider}: {item}");
            }
            assert_eq!(
                sent["input"]
                    .to_string()
                    .matches("configuration_update")
                    .count(),
                body["input"]
                    .to_string()
                    .matches("configuration_update")
                    .count(),
                "{name}, {provider}"
            );
            assert!(ctx.left_out.is_empty(), "{provider}: {:?}", ctx.left_out);
        }
    }
}

#[test]
fn which_earlier_reasoning_the_model_sees_is_a_setting_of_openais_models() {
    let sent_as = |reasoning: Value,
                   include: Value,
                   target,
                   ctx: &dyn Fn(&Request) -> EgressCtx| {
        let req = decode(&json!({
            "model": "m", "input": "Look at the files.", "include": include, "reasoning": reasoning,
        }));
        sent_with(target, &req, ctx(&req))
    };
    let all_turns = json!({ "effort": "high", "context": "all_turns" });
    let named = ["reasoning.context".to_owned()];
    let of_family = |family: Option<&'static str>| {
        move |req: &Request| {
            let ctx =
                EgressCtx::new(req).with_responses_profile(ResponsesProfile::compatible("Azure"));
            match family {
                Some(family) => ctx.with_family(family),
                None => ctx,
            }
        }
    };

    for family in ["gpt", "gpt-sol", "o-mini"] {
        let (sent, left_out) = sent_as(all_turns.clone(), json!([]), R, &of_family(Some(family)));
        assert_eq!(sent["reasoning"], all_turns, "{family}");
        assert!(left_out.is_empty(), "{family}: {left_out:?}");
    }
    for family in [
        None,
        Some("grok"),
        Some("gpt-oss"),
        Some("gpt-oss-safeguard"),
    ] {
        let (sent, left_out) = sent_as(all_turns.clone(), json!([]), R, &of_family(family));
        assert_eq!(sent["reasoning"], json!({ "effort": "high" }), "{family:?}");
        assert_eq!(left_out, named, "{family:?}");
    }
    // A gateway's model without a family goes by its id.
    let by_id = |model: &str, profile: ResponsesProfile| {
        let req = decode(&json!({ "model": model, "input": "Look.", "reasoning": &all_turns }));
        let ctx = EgressCtx::new(&req).with_responses_profile(profile);
        sent_with(R, &req, ctx).1
    };
    let gateway = ResponsesProfile::compatible("OrcaRouter");
    for model in ["gpt-5.6-luna", "openai/gpt-5.6-luna", "openai/o3"] {
        assert!(by_id(model, gateway).is_empty(), "{model}");
    }
    for model in [
        "grok-4.3",
        "openai/gpt-oss-120b",
        "olmo-3",
        "our-deployment",
    ] {
        assert_eq!(by_id(model, gateway), named, "{model}");
    }
    let server = gateway.without_openai_encrypted_reasoning();
    assert_eq!(by_id("gpt-5.6-luna", server), named, "a local server's");

    // Another format has no such setting, whatever model answers.
    let chat = |req: &Request| mistral(req).with_family("gpt");
    let (sent, left_out) = sent_as(all_turns, json!([]), C, &chat);
    assert!(!sent.to_string().contains("all_turns"), "{sent}");
    assert_eq!(left_out, named);

    // Nothing stays of a `reasoning` that held only this setting.
    let encrypted = json!(["reasoning.encrypted_content"]);
    for include in [json!([]), encrypted] {
        let alone = json!({ "context": "all_turns" });
        let (sent, left_out) = sent_as(alone, include.clone(), R, &xai);
        assert!(sent.get("reasoning").is_none(), "{sent}");
        assert_eq!(sent["include"], include, "{sent}");
        assert_eq!(left_out, named);

        // An effort that didn't come with the setting stays.
        let req = decode(&json!({
            "model": "m",
            "include": include,
            "reasoning": { "context": "all_turns" },
            "input": [
                user_turn("Look at the files."),
                { "type": "configuration_update", "reasoning": { "effort": "high" } },
                user_turn("Go on."),
            ],
        }));
        let (sent, left_out) = sent_with(R, &req, xai(&req));
        assert_eq!(sent["reasoning"], json!({ "effort": "high" }), "{sent}");
        assert_eq!(left_out, named);
        let (sent, left_out) = sent_with(C, &req, mistral(&req));
        assert_eq!(sent["reasoning_effort"], "high", "{sent}");
        assert!(left_out.contains(&named[0]), "{left_out:?}");
    }
}

#[test]
fn the_tokens_openai_encrypted_stay_with_openai_and_the_text_beside_them_goes_on() {
    let tokens = "gAAAAABn".repeat(16);
    let own = "own-tokens.v1";
    let conversation = |tokens: &str| {
        json!({
            "model": "m",
            "include": ["reasoning.encrypted_content", "output.encrypted_content"],
            "input": [
                user_turn("Look at the files."),
                { "type": "message", "role": "assistant", "encrypted_content": tokens, "content": [{ "type": "output_text", "text": "I'll look." }] },
                { "type": "function_call", "call_id": "call_1", "name": "record", "arguments": "{\"take\":1}", "encrypted_content": tokens },
                { "type": "function_call_output", "call_id": "call_1", "output": "Twelve files." },
                { "type": "custom_tool_call", "call_id": "call_2", "name": "exec", "input": "text(1)", "encrypted_content": tokens },
                { "type": "custom_tool_call_output", "call_id": "call_2", "output": "1" },
                user_turn("Thanks."),
            ],
            "tools": [named_function("record", "Records.")],
        })
    };
    let body = conversation(&tokens);
    let req = decode(&body);
    for (name, target, mut ctx) in everywhere_but_openai(&req) {
        let sent = send(target, &req, &mut ctx).unwrap_or_else(|e| panic!("{name}: {e}"));
        let text = sent.to_string();
        assert!(!text.contains("gAAAAA"), "{name}: {sent}");
        assert!(!text.contains("output.encrypted_content"), "{name}: {sent}");
        for stays in ["I'll look.", "take", "Twelve files.", "text(1)"] {
            assert!(text.contains(stays), "{name}, {stays}: {sent}");
        }
        assert_eq!(
            ctx.left_out,
            ["encrypted_content", "output.encrypted_content"],
            "{name}"
        );
    }
    let sent = send(R, &req, &mut openai(&req)).unwrap();
    assert_eq!(sent["input"], body["input"]);
    assert_eq!(sent["include"], body["include"]);
    let mut custom = custom_openai(&req);
    let sent = send(R, &req, &mut custom).unwrap();
    for i in 1..4 {
        assert_eq!(sent["input"][i], body["input"][i]);
    }
    assert_eq!(sent["include"], body["include"]);
    assert!(custom.left_out.is_empty(), "{:?}", custom.left_out);

    // What another Responses provider returned with a call is its own, and goes back to it.
    let req = decode(&conversation(own));
    let mut azure =
        EgressCtx::new(&req).with_responses_profile(ResponsesProfile::compatible("Azure"));
    let sent = send(R, &req, &mut azure).unwrap();
    assert_eq!(sent["input"][1]["encrypted_content"], own);
    assert_eq!(sent["input"][2]["encrypted_content"], own);
    for (name, target) in [("Anthropic", A), ("Gemini", G), ("Bedrock", B)] {
        let sent = send(target, &req, &mut EgressCtx::new(&req)).unwrap();
        assert!(!sent.to_string().contains(own), "{name}: {sent}");
    }
}

#[test]
fn an_encrypted_part_of_a_message_keeps_its_text_at_a_responses_provider() {
    let part = json!({ "type": "encrypted_content", "encrypted_content": "gAAAAABn".repeat(16) });
    let mut said = user_turn("Read this too.");
    said["content"].as_array_mut().unwrap().push(part.clone());
    said[METADATA] = json!({ "turn_id": "turn_1" });
    let req = decode(&json!({ "model": "m", "input": [said] }));
    let azure = EgressCtx::new(&req).with_responses_profile(ResponsesProfile::compatible("Azure"));
    for (name, ctx) in [("Azure", azure), ("custom", custom_openai(&req))] {
        let (sent, left_out) = sent_with(R, &req, ctx);
        assert_eq!(sent["input"][0]["content"][1], part, "{name}: {sent}");
        assert!(left_out.is_empty(), "{name}: {left_out:?}");
    }
}

#[test]
fn an_argument_openai_encrypted_leaves_a_note_in_its_call() {
    let ciphertext = "gAAAAABn".repeat(16);
    let arguments = json!({ "task_name": "prices", "message": ciphertext }).to_string();
    let body = |encrypted: Value, arguments: &str| {
        json!({
            "model": "m",
            "input": [
                user_turn("Check the prices."),
                { "type": "function_call", "call_id": "call_1", "name": "spawn_agent", "arguments": arguments, "encrypted_function_args": encrypted },
                { "type": "function_call_output", "call_id": "call_1", "output": "Started." },
                user_turn("Thanks."),
            ],
            "tools": [named_function("spawn_agent", "Starts an agent.")],
        })
    };
    let whole = body(json!(["message"]), &arguments);
    let req = decode(&whole);
    for (name, target, mut ctx) in everywhere_but_openai(&req) {
        let sent = send(target, &req, &mut ctx).unwrap_or_else(|e| panic!("{name}: {e}"));
        let text = sent.to_string();
        assert!(!text.contains("gAAAAA"), "{name}: {sent}");
        assert!(!text.contains("encrypted_function_args"), "{name}: {sent}");
        assert!(
            text.contains("[This text is encrypted, and only OpenAI's models can read it.]")
                && text.contains("prices"),
            "{name}: {sent}"
        );
        assert_eq!(ctx.left_out, ["tool call call_1"], "{name}");
    }
    let sent = send(R, &req, &mut openai(&req)).unwrap();
    assert_eq!(sent["input"], whole["input"]);
    let sent = send(R, &req, &mut custom_openai(&req)).unwrap();
    assert_eq!(sent["input"], whole["input"]);

    // Codex marks a message it sent in plain text with an empty list.
    let plain = json!({ "task_name": "prices", "message": "Count them." }).to_string();
    for names in [json!([]), json!(["message"])] {
        let req = decode(&body(names, &plain));
        for (name, target, mut ctx) in everywhere_but_openai(&req) {
            let sent = send(target, &req, &mut ctx).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(sent.to_string().contains("Count them."), "{name}: {sent}");
            assert!(ctx.left_out.is_empty(), "{name}: {:?}", ctx.left_out);
        }
    }
}

// The settings Codex can send that are OpenAI's alone.
fn with_settings(tier: &str) -> Value {
    let mut body = codex_without_reasoning("codex-goal");
    let settings = json!({
        "service_tier": tier,
        "prompt_cache_options": {"ttl": "30m"},
        "access_programs": {"program": "example"},
        "request_country": "DE",
    });
    let fields = body.as_object_mut().unwrap();
    fields.extend(settings.as_object().unwrap().clone());
    body
}

const SETTINGS: [&str; 4] = [
    "service_tier",
    "prompt_cache_options",
    "access_programs",
    "request_country",
];

#[test]
fn settings_only_responses_has_are_left_out_and_named_for_every_other_format() {
    for tier in ["priority", "flex", "a-tier-to-come"] {
        let body = with_settings(tier);
        let req = decode(&body);
        for (name, target, ctx) in everywhere_but_openai(&req) {
            let (sent, left_out) = sent_with(target, &req, ctx);
            let named: Vec<&str> = SETTINGS
                .into_iter()
                .filter(|s| left_out.iter().any(|l| l == s))
                .collect();
            if target == R {
                assert!(named.is_empty(), "{name}: {left_out:?}");
                for setting in SETTINGS {
                    assert_eq!(sent[setting], body[setting], "{name}: {setting}");
                }
                continue;
            }
            // Claude's cache is kept for as long as the setting asks instead.
            let cached = target == A;
            assert_eq!(sent.to_string().contains(r#""ttl":"1h""#), cached, "{name}");
            let want: Vec<&str> = SETTINGS
                .into_iter()
                .filter(|s| !(cached && *s == "prompt_cache_options"))
                .collect();
            assert_eq!(named, want, "{name}: {tier}");
            for setting in SETTINGS {
                assert!(sent.get(setting).is_none(), "{name}: {setting}: {sent}");
            }
        }
    }
}

#[test]
fn openai_its_plan_and_custom_providers_get_codexs_settings_as_sent() {
    let body = with_settings("priority");
    let req = decode(&body);
    let mut plan = req.clone();
    let Request::Generate(g) = &mut plan else {
        panic!()
    };
    kaeso_codecs::openai_responses::for_chatgpt_plan(g).unwrap();
    for (name, req, ctx) in [
        ("OpenAI", &req, openai(&req)),
        ("a ChatGPT plan", &plan, openai(&plan)),
        ("a custom provider", &req, custom_openai(&req)),
    ] {
        let (sent, left_out) = sent_with(R, req, ctx);
        for setting in SETTINGS {
            assert_eq!(sent[setting], body[setting], "{name}: {setting}");
            assert!(!left_out.iter().any(|l| l == setting), "{name}");
        }
    }
}

#[test]
fn settings_codex_does_not_send_are_still_refused_in_other_formats() {
    for (setting, value) in [
        ("service_tier", json!("default")),
        ("service_tier", json!({"tier": "priority"})),
        ("prompt_cache_retention", json!("24h")),
        ("max_tool_calls", json!(3)),
    ] {
        let mut body = codex_without_reasoning("codex-goal");
        body[setting] = value.clone();
        let req = decode(&body);
        for (name, target, mut ctx) in everywhere_but_openai(&req) {
            if target == R || (target == A && setting == "prompt_cache_retention") {
                continue;
            }
            let e = send(target, &req, &mut ctx).unwrap_err();
            assert_eq!(e.unsupported_feature(), Some(setting), "{name}: {value}");
        }
    }
}

#[test]
fn openai_itself_through_chat_completions_refuses_codexs_settings_instead_of_losing_them() {
    let body = |setting: &str| {
        let mut body = json!({"model": "gpt-5-search-api", "input": "Hi"});
        body[setting] = with_settings("flex")[setting].clone();
        body
    };
    for setting in SETTINGS {
        let req = decode(&body(setting));
        let e = send(C, &req, &mut openai(&req)).unwrap_err();
        assert_eq!(e.unsupported_feature(), Some(setting));
        // A provider of the organization's own has OpenAI's format too, and may serve any model.
        let (sent, left_out) = sent_with(C, &req, EgressCtx::new(&req).with_provider("acme"));
        assert!(sent.get(setting).is_none(), "{sent}");
        assert_eq!(left_out, [setting]);
    }
}

#[test]
fn an_effort_of_default_reaches_chat_completions_and_an_unknown_one_is_refused() {
    let groq = |effort: &str| {
        let req = decode(&json!({"model": "m", "input": "Hi", "reasoning": {"effort": effort}}));
        let mut ctx = EgressCtx::new(&req).with_chat_profile(ChatProfile::compatible("Groq"));
        send(C, &req, &mut ctx)
    };
    assert_eq!(groq("default").unwrap()["reasoning_effort"], "default");
    let e = groq("a-level-to-come").unwrap_err();
    assert!(e.message.contains("a-level-to-come"), "{}", e.message);
}

#[test]
fn a_request_that_is_only_counted_names_the_same_settings_as_one_that_is_sent() {
    let req = decode(&with_settings("flex"));
    for (name, target, ctx) in everywhere_but_openai(&req) {
        let counted = dispatch::left_out(target, &req, &ctx).unwrap();
        let (_, sent) = sent_with(target, &req, ctx);
        assert_eq!(counted, sent, "{name}");
        let tier = counted.iter().any(|name| name == "service_tier");
        assert_eq!(tier, target != R, "{name}: {counted:?}");
    }
}
