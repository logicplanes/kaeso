use crate::common;

use std::sync::Arc;

use axum::http::StatusCode;
use common::v1::{Capture, Env, call, chat, messages};
use kaeso_testkit::mock_provider::MockProvider;
use serde_json::{Value, json};

const DEEPSEEK_SECRET: &str = "sk-test-deepseek-credential-0004";
const FLASH: &str = "deepseek-flash";

// Generation models are sent as Chat Completions, so an Anthropic app's request is translated;
// `native_dialects.rs` covers the Messages API it reaches as it came.
fn sent_as(_model: &str) -> Value {
    json!({ "egress_dialect": "openai_chat" })
}

async fn env_with_deepseek() -> (Env, MockProvider) {
    let deepseek = MockProvider::start().await;
    let env = common::v1::env(
        Some(Arc::new(Capture::default())),
        Some(&[(
            "KAESO_PROVIDERS_DEEPSEEK_BASE_URL",
            deepseek.base_url.as_str(),
        )]),
    )
    .await;
    let org = &env.owner.org_id;
    let r = env
        .app
        .post(
            &format!("/orgs/{org}/credentials"),
            json!({ "provider": "deepseek", "name": "DeepSeek", "secret": DEEPSEEK_SECRET }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let r = env
        .app
        .post(
            &format!("/orgs/{org}/projects/{}/models", env.project),
            json!({ "provider": "deepseek", "model_id": FLASH, "overrides": sent_as(FLASH) }),
            Some(&env.owner.cookie),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    (env, deepseek)
}

fn sse_data(text: &str) -> Vec<Value> {
    text.lines()
        .filter_map(|l| l.strip_prefix("data: "))
        .filter_map(|d| serde_json::from_str(d).ok())
        .collect()
}

#[tokio::test]
async fn an_openai_chat_app_gets_deepseeks_tool_call_and_reasoning_content() {
    let (env, deepseek) = env_with_deepseek().await;
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat(
            FLASH,
            "Weather in Paris? [mock:fixture=providers/deepseek/recorded-thinking-tools-auto]",
        )),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let message = &r.json()["choices"][0]["message"];
    assert_eq!(
        message["reasoning_content"],
        "The user wants the weather in Paris in Celsius."
    );
    assert_eq!(message["tool_calls"][0]["function"]["name"], "get_weather");
    assert_eq!(r.json()["choices"][0]["finish_reason"], "tool_calls");
    assert_eq!(r.header("kaeso-provider"), Some("deepseek"));
    let sent = deepseek.last().expect("the request reached DeepSeek");
    assert_eq!(sent.path, "/v1/chat/completions");
    assert_eq!(
        sent.header("authorization"),
        Some(format!("Bearer {DEEPSEEK_SECRET}").as_str())
    );
    assert_eq!(sent.json()["model"], FLASH);
    assert!(
        env.mock
            .received()
            .iter()
            .all(|r| r.path != "/v1/chat/completions"),
        "nothing went to the OpenAI base URL"
    );
}

#[tokio::test]
async fn a_responses_app_gets_deepseeks_tool_turn_without_an_empty_message() {
    // A Responses app with `store` on would point back to an empty message by id on its next
    // step, so it gets none, as OpenAI sends none before a call.
    let (env, _deepseek) = env_with_deepseek().await;
    let r = call(
        &env,
        "/v1/responses",
        Some(&env.key),
        false,
        Some(json!({
            "model": FLASH,
            "input": "Weather in Paris? [mock:fixture=providers/deepseek/recorded-thinking-tools-auto]",
            "tools": [{"type": "function", "name": "get_weather", "parameters": {"type": "object"}}]
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let output = r.json()["output"].as_array().unwrap().clone();
    let types: Vec<&str> = output.iter().map(|o| o["type"].as_str().unwrap()).collect();
    assert!(!types.contains(&"message"), "{types:?}");
    assert!(types.contains(&"function_call"), "{types:?}");
}

#[tokio::test]
async fn a_responses_apps_output_limit_reaches_deepseek_as_max_tokens() {
    let (env, deepseek) = env_with_deepseek().await;
    let r = call(
        &env,
        "/v1/responses",
        Some(&env.key),
        false,
        Some(json!({
            "model": FLASH,
            "max_output_tokens": 60,
            "input": "Count to forty. [mock:fixture=providers/deepseek/recorded-max-completion-tokens-limit]"
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let sent = deepseek
        .last()
        .expect("the request reached DeepSeek")
        .json();
    assert_eq!(sent["max_tokens"], 60, "{sent}");
    assert!(sent.get("max_completion_tokens").is_none(), "{sent}");
}

#[tokio::test]
async fn a_chat_apps_developer_message_reaches_deepseek_as_a_system_message() {
    let (env, deepseek) = env_with_deepseek().await;
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(json!({
            "model": FLASH,
            "messages": [
                { "role": "developer", "content": "Answer in one word." },
                { "role": "user", "content": "Hi [mock:fixture=providers/deepseek/recorded-stop-array]" }
            ]
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let sent = deepseek
        .last()
        .expect("the request reached DeepSeek")
        .json();
    assert_eq!(
        sent["messages"][0],
        json!({ "role": "system", "content": "Answer in one word." })
    );
}

#[tokio::test]
async fn an_anthropic_messages_app_pays_deepseeks_cache_hits_at_the_cache_read_price() {
    let (env, _deepseek) = env_with_deepseek().await;
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages(
            FLASH,
            "Refund? [mock:fixture=providers/deepseek/recorded-prompt-cache-hit]",
        )),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let body = r.json();
    assert_eq!(body["type"], "message");
    assert_eq!(body["stop_reason"], "end_turn");
    assert_eq!(body["usage"]["cache_read_input_tokens"], 128);
    assert_eq!(body["usage"]["input_tokens"], 154);
    assert_eq!(body["usage"]["output_tokens"], 87);
    let outcomes = env.outcomes().await;
    let o = outcomes.last().unwrap();
    assert_eq!(o.provider, Some("deepseek"));
    assert_eq!(o.usage.as_ref().unwrap().cache_read_tokens, 128);
    let prices = o.prices.as_ref().unwrap();
    assert!(prices.cache_read_price.is_some());
    assert!(prices.cache_read_price < prices.input_price);
}

#[tokio::test]
async fn an_anthropic_messages_app_streams_deepseeks_reasoning_as_a_thinking_block() {
    let (env, _deepseek) = env_with_deepseek().await;
    let mut body = messages(
        FLASH,
        "17 * 23? [mock:fixture=providers/deepseek/recorded-thinking-stream]",
    );
    body["stream"] = json!(true);
    let r = call(&env, "/v1/messages", Some(&env.key), true, Some(body)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let events = sse_data(&r.text());
    let delta = |kind: &str, field: &str| -> String {
        events
            .iter()
            .filter(|e| e["type"] == "content_block_delta" && e["delta"]["type"] == kind)
            .filter_map(|e| e["delta"][field].as_str())
            .collect()
    };
    assert_eq!(delta("text_delta", "text"), "391");
    let thinking = delta("thinking_delta", "thinking");
    assert!(thinking.starts_with("We need"), "{thinking}");
    assert!(!delta("signature_delta", "signature").is_empty());
    let starts: Vec<&Value> = events
        .iter()
        .filter(|e| e["type"] == "content_block_start")
        .map(|e| &e["content_block"]["type"])
        .collect();
    assert_eq!(starts, [&json!("thinking"), &json!("text")]);
    assert_eq!(events.last().unwrap()["type"], "message_stop");

    let reply = env.outcomes().await.pop().unwrap().reply.unwrap();
    assert_eq!(reply.blocks.len(), 2, "{:?}", reply.blocks);
    assert!(
        matches!(&reply.blocks[0], kaeso_kpp::Block::Reasoning(r) if r.text.concat() == thinking)
    );
}

#[tokio::test]
async fn an_openai_chat_app_streams_deepseeks_reasoning_content_back_as_sent() {
    let (env, _deepseek) = env_with_deepseek().await;
    let fixture = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../kaeso-codecs/fixtures/openai_chat/providers/deepseek/streams/recorded-thinking-stream.sse"
    ))
    .unwrap();
    let mut body = chat(
        FLASH,
        "17 * 23? [mock:fixture=providers/deepseek/recorded-thinking-stream]",
    );
    body["stream"] = json!(true);
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(body),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    let deltas = |chunks: &[Value]| -> Vec<Value> {
        chunks
            .iter()
            .filter_map(|c| c["choices"].get(0).map(|c| c["delta"].clone()))
            .collect()
    };
    assert_eq!(deltas(&sse_data(&r.text())), deltas(&sse_data(&fixture)));
}

#[tokio::test]
async fn deepseeks_refusal_of_a_thinking_tool_choice_reaches_both_apps_as_400() {
    let (env, _deepseek) = env_with_deepseek().await;
    let marker = "[mock:error=providers/deepseek/recorded-thinking-tool-choice-required]";
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(chat(FLASH, marker)),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert!(
        r.json()["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("Thinking mode does not support this tool_choice")
    );
    let r = call(
        &env,
        "/v1/messages",
        Some(&env.key),
        true,
        Some(messages(FLASH, marker)),
    )
    .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.text());
    assert_eq!(r.json()["type"], "error");
    assert_eq!(r.json()["error"]["type"], "invalid_request_error");
}

#[tokio::test]
async fn a_forced_tool_reaches_deepseek_with_thinking_off_from_every_format() {
    let (env, deepseek) = env_with_deepseek().await;
    let tool = json!({"type": "function", "function": {"name": "get_weather",
        "parameters": {"type": "object", "properties": {"city": {"type": "string"}}}}});
    for choice in [
        json!("required"),
        json!({"type": "function", "function": {"name": "get_weather"}}),
    ] {
        let mut body = chat(FLASH, "Weather in Paris?");
        body["tools"] = json!([tool]);
        body["tool_choice"] = choice.clone();
        let r = call(
            &env,
            "/v1/chat/completions",
            Some(&env.key),
            false,
            Some(body),
        )
        .await;
        assert_eq!(r.status, StatusCode::OK, "{choice}: {}", r.text());
        assert_eq!(r.header("kaeso-adapted"), Some("reasoning_effort"));
        let sent = deepseek.last().unwrap().json();
        assert_eq!(sent["reasoning_effort"], "none", "{sent}");
        assert_eq!(sent["tool_choice"], choice);
    }
    let mut body = messages(FLASH, "Weather in Paris?");
    body["tools"] = json!([{"name": "get_weather", "input_schema": {"type": "object"}}]);
    body["tool_choice"] = json!({"type": "any"});
    let r = call(&env, "/v1/messages", Some(&env.key), true, Some(body)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-adapted"), Some("thinking"));
    assert_eq!(deepseek.last().unwrap().json()["reasoning_effort"], "none");
}

// A tool turn another model wrote, after an alias fell back from DeepSeek in the middle of a tool
// loop or the app switched models, has no reasoning DeepSeek can take back, and DeepSeek refuses
// a thinking request without it (400 "The `reasoning_content` in the thinking mode must be
// passed back to the API").
#[tokio::test]
async fn a_tool_turn_another_model_wrote_reaches_deepseek_with_empty_reasoning() {
    let (env, deepseek) = env_with_deepseek().await;
    let chat_turn = json!({"model": FLASH, "max_tokens": 50,
        "tools": [{"type": "function", "function": {"name": "get_weather", "parameters": {"type": "object"}}}],
        "messages": [
            {"role": "user", "content": "Weather in Paris?"},
            {"role": "assistant", "content": null, "tool_calls": [{"id": "toolu_01", "type": "function",
                "function": {"name": "get_weather", "arguments": "{\"city\":\"Paris\"}"}}]},
            {"role": "tool", "tool_call_id": "toolu_01", "content": "Sunny, 21 °C"}]});
    let messages_turn = json!({"model": FLASH, "max_tokens": 50,
        "tools": [{"name": "get_weather", "input_schema": {"type": "object"}}],
        "messages": [
            {"role": "user", "content": "Weather in Paris?"},
            {"role": "assistant", "content": [{"type": "tool_use", "id": "toolu_01", "name": "get_weather",
                "input": {"city": "Paris"}}]},
            {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "toolu_01", "content": "Sunny, 21 °C"}]}]});
    for (path, body) in [
        ("/v1/chat/completions", chat_turn),
        ("/v1/messages", messages_turn),
    ] {
        let r = call(&env, path, Some(&env.key), false, Some(body)).await;
        assert_eq!(r.status, StatusCode::OK, "{path}: {}", r.text());
        let sent = deepseek.last().unwrap().json();
        assert_eq!(
            sent["messages"][1]["reasoning_content"], "",
            "{path}: {sent}"
        );
        assert_eq!(sent["messages"][1]["tool_calls"][0]["id"], "toolu_01");
    }
}

#[tokio::test]
async fn a_json_schema_reaches_deepseek_as_json_mode_with_the_schema_in_the_system_prompt() {
    let (env, deepseek) = env_with_deepseek().await;
    let schema = json!({
        "type": "object",
        "properties": {"name": {"type": "string"}, "age": {"type": "integer"}},
        "required": ["name", "age"],
        "additionalProperties": false
    });
    let instructed = format!(
        "Answer with one JSON object that matches this JSON schema, and nothing else: {schema}"
    );
    let r = call(
        &env,
        "/v1/chat/completions",
        Some(&env.key),
        false,
        Some(json!({
            "model": FLASH,
            "messages": [
                { "role": "system", "content": "You name pets." },
                { "role": "user", "content": "A cat? [mock:fixture=providers/deepseek/recorded-json-object-system]" }
            ],
            "response_format": {"type": "json_schema", "json_schema": {"name": "pet", "strict": true, "schema": schema}}
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-adapted"), Some("response_format"));
    let sent = deepseek
        .last()
        .expect("the request reached DeepSeek")
        .json();
    assert_eq!(sent["response_format"], json!({"type": "json_object"}));
    let system: Vec<String> = sent["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["role"] == "system")
        .flat_map(|m| match &m["content"] {
            Value::String(t) => vec![t.clone()],
            parts => parts
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| p["text"].as_str().map(str::to_owned))
                .collect(),
        })
        .collect();
    assert_eq!(
        system,
        ["You name pets.".to_owned(), instructed.clone()],
        "{sent}"
    );

    let r = call(
        &env,
        "/v1/responses",
        Some(&env.key),
        false,
        Some(json!({
            "model": FLASH,
            "input": "A cat? [mock:fixture=providers/deepseek/recorded-json-object-system]",
            "text": {"format": {"type": "json_schema", "name": "pet", "schema": schema}}
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(r.header("kaeso-adapted"), Some("text.format"));
    let sent = deepseek.last().unwrap().json();
    assert_eq!(sent["response_format"], json!({"type": "json_object"}));
    assert_eq!(sent["messages"][0]["content"], instructed);
}

#[tokio::test]
async fn google_genais_pydantic_response_schema_reaches_deepseek_as_json_schema_in_json_mode() {
    let (env, deepseek) = env_with_deepseek().await;
    let fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../kaeso-codecs/fixtures/gemini/requests/sdk-response-schema-pydantic.json"
    );
    let mut body: Value = serde_json::from_str(&std::fs::read_to_string(fixture).unwrap()).unwrap();
    body["contents"][0]["parts"][0]["text"] =
        json!("Facts about Tokyo. [mock:fixture=providers/deepseek/recorded-json-object-system]");
    let r = call(
        &env,
        &format!("/v1beta/models/{FLASH}:generateContent"),
        Some(&env.key),
        false,
        Some(body),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.text());
    assert_eq!(
        r.header("kaeso-adapted"),
        Some("generationConfig.responseSchema")
    );
    let sent = deepseek.last().unwrap().json();
    assert_eq!(sent["response_format"], json!({"type": "json_object"}));
    let system = sent["messages"][0]["content"].as_str().unwrap();
    let (_, schema) = system.split_once("nothing else: ").unwrap();
    let schema: Value = serde_json::from_str(schema).unwrap();
    assert_eq!(schema["type"], "object", "{schema}");
    assert_eq!(
        schema["properties"]["population"]["type"],
        json!(["integer", "null"])
    );
}
