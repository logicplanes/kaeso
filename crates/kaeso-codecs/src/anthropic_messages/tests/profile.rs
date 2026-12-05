use super::*;

const IGNORING: MessagesProfile = MessagesProfile::compatible("Example Cloud")
    .refusing(&[
        "top_k",
        "stop_sequences",
        "mcp_servers",
        "container",
        "context_management",
    ])
    .sampling_fixed_at(&[
        ("temperature", FixedValue::thousandths(1000)),
        ("top_p", FixedValue::thousandths(950)),
    ])
    .auto_tool_choice_only();

fn sent_with(
    dialect: DialectId,
    body: Value,
    profile: MessagesProfile,
) -> Result<(Value, Vec<String>), (String, String)> {
    sent_with_headers(dialect, body, profile, &HeaderList::new())
}

fn sent_with_headers(
    dialect: DialectId,
    body: Value,
    profile: MessagesProfile,
    headers: &HeaderList,
) -> Result<(Value, Vec<String>), (String, String)> {
    let req = crate::dispatch::decode_request(
        dialect,
        RequestKind::Generate,
        &serde_json::to_vec(&body).unwrap(),
        headers,
    )
    .unwrap();
    let mut ctx = EgressCtx::new(&req)
        .with_provider("example")
        .with_messages_profile(profile);
    crate::dispatch::check(A, &req, &ctx).map_err(|e| (e.param.clone().unwrap(), e.message))?;
    let out = AnthropicMessages::encode_request(&req, &mut ctx)
        .map_err(|e| (e.param.unwrap(), e.message))?;
    Ok((serde_json::from_slice(&out.body).unwrap(), ctx.left_out))
}

fn sent(body: Value) -> Result<(Value, Vec<String>), (String, String)> {
    sent_with(A, body, IGNORING)
}

fn request(extra: Value) -> Value {
    let mut body = json!({
        "model": "m",
        "max_tokens": 64,
        "tools": [{ "name": "f", "input_schema": { "type": "object" } }],
        "messages": [{ "role": "user", "content": "Hi" }]
    });
    for (k, v) in extra.as_object().unwrap() {
        body[k] = v.clone();
    }
    body
}

#[test]
fn ignored_fields_are_refused_with_the_field_the_app_wrote() {
    for (extra, param) in [
        (json!({ "stop_sequences": ["END"] }), "stop_sequences"),
        (json!({ "container": "container_011" }), "container"),
        (
            json!({ "mcp_servers": [{ "type": "url", "url": "https://mcp.example.com", "name": "x" }] }),
            "mcp_servers",
        ),
    ] {
        let (got, message) = sent(request(extra)).unwrap_err();
        assert_eq!(got, param);
        assert_eq!(
            message,
            format!("`{param}` is not supported by Example Cloud; remove it from the request.")
        );
    }
    let chat = json!({
        "model": "m",
        "max_completion_tokens": 64,
        "stop": ["END"],
        "messages": [{ "role": "user", "content": "Hi" }]
    });
    let (param, _) = sent_with(DialectId::OpenAiChat, chat, IGNORING).unwrap_err();
    assert_eq!(param, "stop");
}

#[test]
fn top_k_a_provider_ignores_is_left_out_by_the_apps_name_for_it() {
    let (body, left_out) = sent(request(json!({ "top_k": 5 }))).unwrap();
    assert!(body.get("top_k").is_none(), "{body}");
    assert_eq!(left_out, ["top_k"]);
    let gemini_cli = json!({
        "contents": [{ "role": "user", "parts": [{ "text": "Hi" }] }],
        "generationConfig": { "temperature": 1, "topP": 0.95, "topK": 64, "maxOutputTokens": 64 }
    });
    let (body, left_out) = sent_with(DialectId::Gemini, gemini_cli, IGNORING).unwrap();
    assert!(body.get("top_k").is_none(), "{body}");
    assert_eq!(
        (body["temperature"].clone(), body["top_p"].clone()),
        (json!(1.0), json!(0.95))
    );
    assert_eq!(left_out, ["generationConfig.topK"]);
}

#[test]
fn sampling_goes_only_at_the_values_the_provider_always_uses() {
    let (body, _) = sent(request(json!({ "temperature": 1, "top_p": 0.95 }))).unwrap();
    assert_eq!(
        (body["temperature"].clone(), body["top_p"].clone()),
        (json!(1), json!(0.95))
    );
    let (param, message) = sent(request(json!({ "temperature": 0.2 }))).unwrap_err();
    assert_eq!(param, "temperature");
    assert_eq!(
        message,
        "Example Cloud always samples at `temperature` 1; remove `temperature` or set it to 1."
    );
    let (param, message) = sent(request(json!({ "top_p": 0.9 }))).unwrap_err();
    assert_eq!(param, "top_p");
    assert!(message.ends_with("set it to 0.95."), "{message}");
}

#[test]
fn only_auto_tool_choice_reaches_a_provider_that_chooses_tools_itself() {
    let (body, _) = sent(request(json!({ "tool_choice": { "type": "auto" } }))).unwrap();
    assert_eq!(body["tool_choice"], json!({ "type": "auto" }));
    for choice in [
        json!({ "type": "any" }),
        json!({ "type": "tool", "name": "f" }),
        json!({ "type": "none" }),
    ] {
        let (param, message) = sent(request(json!({ "tool_choice": choice }))).unwrap_err();
        assert_eq!(param, "tool_choice");
        assert_eq!(
            message,
            "Example Cloud chooses tools itself; remove `tool_choice` or set it to `auto`."
        );
    }
}

#[test]
fn context_management_that_only_clears_thinking_is_left_out_and_named() {
    let clears = json!({ "edits": [{ "type": "clear_thinking_20251015", "keep": "all" }] });
    let (body, left_out) = sent(request(json!({ "context_management": clears }))).unwrap();
    assert!(body.get("context_management").is_none(), "{body}");
    assert_eq!(left_out, ["context_management"]);
    let tool_uses = json!({ "edits": [{ "type": "clear_tool_uses_20250919" }] });
    let (param, message) = sent(request(json!({ "context_management": tool_uses }))).unwrap_err();
    assert_eq!(param, "context_management");
    assert!(
        message.contains("CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS=1"),
        "{message}"
    );
    assert!(!message.contains("capability_rejected"), "{message}");
}

#[test]
fn a_refused_beta_field_names_the_beta_value_claude_code_sent() {
    let tool_uses = json!({ "edits": [{ "type": "clear_tool_uses_20250919" }] });
    let headers = HeaderList::new().with(
        "anthropic-beta",
        "claude-code-20250219, context-management-2025-06-27,effort-2025-11-24",
    );
    let (param, message) = sent_with_headers(
        A,
        request(json!({ "context_management": tool_uses })),
        IGNORING,
        &headers,
    )
    .unwrap_err();
    assert_eq!(param, "context_management");
    assert!(
        message.ends_with(" capability_rejected: beta_header:context-management-2025-06-27"),
        "{message}"
    );
}

#[test]
fn anthropics_own_profile_sends_every_field_as_written() {
    let body = request(json!({
        "top_k": 5,
        "temperature": 0.2,
        "stop_sequences": ["END"],
        "tool_choice": { "type": "any" },
        "container": "container_011"
    }));
    let (sent, left_out) = sent_with(A, body.clone(), MessagesProfile::ANTHROPIC).unwrap();
    for field in [
        "top_k",
        "temperature",
        "stop_sequences",
        "tool_choice",
        "container",
    ] {
        assert_eq!(sent[field], body[field], "{field}");
    }
    assert!(left_out.is_empty());
    assert_eq!(MessagesProfile::default(), MessagesProfile::ANTHROPIC);
    assert_eq!(
        MessagesProfile::compatible("Example Cloud").provider,
        "Example Cloud"
    );
}

#[test]
fn a_provider_without_the_custom_tool_type_gets_an_apps_tools_without_it() {
    let tools = json!({ "tools": [
        { "type": "custom", "name": "get_weather", "input_schema": { "type": "object" } },
        { "name": "plain", "input_schema": { "type": "object" } },
        { "type": null, "name": "typed_null", "input_schema": { "type": "object" } },
        { "type": "web_search_20250305", "name": "web_search", "max_uses": 1 }
    ]});
    let untyped = MessagesProfile::compatible("Example Cloud").without_custom_tool_type();
    let (body, left_out) = sent_with(A, request(tools.clone()), untyped).unwrap();
    assert_eq!(
        body["tools"],
        json!([
            { "name": "get_weather", "input_schema": { "type": "object" } },
            { "name": "plain", "input_schema": { "type": "object" } },
            { "type": null, "name": "typed_null", "input_schema": { "type": "object" } },
            { "type": "web_search_20250305", "name": "web_search", "max_uses": 1 }
        ]),
        "only `custom` goes; a server tool and a `null` keep their type"
    );
    assert!(left_out.is_empty(), "the type is form: {left_out:?}");
    let (body, _) = sent_with(A, request(tools), MessagesProfile::ANTHROPIC).unwrap();
    assert_eq!(
        body["tools"][0]["type"], "custom",
        "Anthropic gets it as sent"
    );
}

#[test]
fn a_null_thread_reaches_no_provider() {
    let req = crate::dispatch::decode_request(
        A,
        RequestKind::Generate,
        &std::fs::read(
            crate::test_support::fixtures_dir()
                .join("anthropic_messages/requests/thread-null.json"),
        )
        .unwrap(),
        &HeaderList::new(),
    )
    .unwrap();
    for (provider, profile) in [
        ("anthropic", MessagesProfile::ANTHROPIC),
        ("my-proxy", MessagesProfile::ANTHROPIC),
        ("deepseek", MessagesProfile::compatible("DeepSeek")),
    ] {
        let mut ctx = EgressCtx::new(&req)
            .with_provider(provider)
            .with_messages_profile(profile);
        let out = AnthropicMessages::encode_request(&req, &mut ctx).unwrap();
        let body: Value = serde_json::from_slice(&out.body).unwrap();
        assert!(body.get("thread").is_none(), "{provider}: {body}");
        assert_eq!(ctx.left_out, ["thread"], "{provider}");
    }
}

fn eager_flags(body: &Value) -> Vec<Value> {
    body["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            t.get("eager_input_streaming")
                .cloned()
                .unwrap_or(Value::Null)
        })
        .collect()
}

fn chat_with_tools(stream: bool) -> Value {
    json!({
        "model": "m",
        "max_completion_tokens": 64,
        "stream": stream,
        "messages": [{ "role": "user", "content": "Write notes.md" }],
        "tools": [
            { "type": "function", "function": { "name": "Write", "parameters": { "type": "object" } } },
            { "type": "function", "function": { "name": "Read", "parameters": { "type": "object" } } }
        ]
    })
}

#[test]
fn a_streamed_request_from_another_format_gets_tool_input_as_claude_writes_it() {
    let responses = json!({
        "model": "m",
        "max_output_tokens": 64,
        "stream": true,
        "input": "Write notes.md",
        "tools": [{ "type": "function", "name": "Write", "parameters": { "type": "object" } }]
    });
    let streaming = MessagesProfile::compatible("Example Cloud").with_eager_input_streaming();
    for (dialect, body, profile) in [
        (CHAT, chat_with_tools(true), MessagesProfile::ANTHROPIC),
        (CHAT, chat_with_tools(true), streaming),
        (
            DialectId::OpenAiResponses,
            responses,
            MessagesProfile::ANTHROPIC,
        ),
    ] {
        let (sent, _) = sent_with(dialect, body, profile).unwrap();
        assert_eq!(sent["stream"], true, "{sent}");
        let flags = eager_flags(&sent);
        assert!(flags.iter().all(|f| *f == true), "{dialect}: {sent}");
    }
}

#[test]
fn tool_input_streams_as_written_only_where_it_streams_and_the_provider_takes_it() {
    let (whole, _) = sent_with(CHAT, chat_with_tools(false), MessagesProfile::ANTHROPIC).unwrap();
    assert_eq!(eager_flags(&whole), [Value::Null, Value::Null], "{whole}");
    let (elsewhere, _) = sent_with(
        CHAT,
        chat_with_tools(true),
        MessagesProfile::compatible("DeepSeek"),
    )
    .unwrap();
    assert_eq!(
        eager_flags(&elsewhere),
        [Value::Null, Value::Null],
        "{elsewhere}"
    );
}

#[test]
fn an_anthropic_app_keeps_its_own_tool_definitions() {
    let tools = json!({
        "stream": true,
        "tools": [
            { "name": "a", "input_schema": { "type": "object" } },
            { "name": "b", "input_schema": { "type": "object" }, "eager_input_streaming": false },
            { "name": "c", "input_schema": { "type": "object" }, "eager_input_streaming": true }
        ]
    });
    let (body, _) = sent_with(A, request(tools), MessagesProfile::ANTHROPIC).unwrap();
    assert_eq!(
        eager_flags(&body),
        [Value::Null, json!(false), json!(true)],
        "{body}"
    );
}
