use kaeso_kpp::{DialectId, KppError, Request, RequestKind};
use serde_json::{Value, json};

use crate::codec::{EgressCtx, HeaderList};
use crate::dispatch;
use crate::gemini::GeminiAction;
use crate::test_support::fixtures;

const A: DialectId = DialectId::AnthropicMessages;
const B: DialectId = DialectId::BedrockConverse;
const C: DialectId = DialectId::OpenAiChat;
const G: DialectId = DialectId::Gemini;
const R: DialectId = DialectId::OpenAiResponses;

fn decoded(body: &[u8]) -> Request {
    let mut req = dispatch::decode_request(C, RequestKind::Generate, body, &HeaderList::new())
        .unwrap_or_else(|e| panic!("{e}"));
    if let Request::Generate(r) = &mut req {
        r.sampling.max_output_tokens.get_or_insert(100);
    }
    req
}

fn fixture(name: &str) -> (Value, Request) {
    let (_, body) = fixtures("openai_chat", "requests", "json")
        .into_iter()
        .find(|(n, _)| n == name)
        .unwrap();
    (serde_json::from_slice(&body).unwrap(), decoded(&body))
}

fn sent(target: DialectId, req: &Request) -> Result<(Value, Vec<String>), KppError> {
    sent_with(target, req, EgressCtx::new(req))
}

fn sent_with(
    target: DialectId,
    req: &Request,
    mut ctx: EgressCtx,
) -> Result<(Value, Vec<String>), KppError> {
    dispatch::check(target, req, &ctx)?;
    let out = dispatch::encode_request(target, req, &mut ctx)?;
    Ok((serde_json::from_slice(&out.body).unwrap(), ctx.left_out))
}

fn items(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn empty_text(v: &Value) -> bool {
    v.get("text").and_then(Value::as_str) == Some("")
}

fn refused_empties(target: DialectId, body: &Value) -> Vec<String> {
    let mut found = Vec::new();
    match target {
        A => {
            fn walk(v: &Value, path: &str, found: &mut Vec<String>) {
                match v {
                    Value::Object(m) => {
                        if m.get("type").and_then(Value::as_str) == Some("text") && empty_text(v) {
                            found.push(path.to_owned());
                        }
                        for (k, x) in m {
                            walk(x, &format!("{path}.{k}"), found);
                        }
                    }
                    Value::Array(a) => {
                        for (i, x) in a.iter().enumerate() {
                            walk(x, &format!("{path}[{i}]"), found);
                        }
                    }
                    _ => {}
                }
            }
            walk(body, "", &mut found);
            for (i, m) in items(&body["messages"]).iter().enumerate() {
                if m["content"] == json!("") || m["content"] == json!([]) {
                    found.push(format!("messages[{i}]"));
                }
            }
            if body.get("system") == Some(&json!("")) {
                found.push("system".to_owned());
            }
        }
        B => {
            for (i, m) in items(&body["messages"]).iter().enumerate() {
                for (j, c) in items(&m["content"]).iter().enumerate() {
                    if empty_text(c) {
                        found.push(format!("messages[{i}].content[{j}]"));
                    }
                }
            }
            for (j, c) in items(&body["system"]).iter().enumerate() {
                if empty_text(c) {
                    found.push(format!("system[{j}]"));
                }
            }
        }
        G => {
            let mut contents: Vec<(String, &Value)> = items(&body["contents"])
                .iter()
                .enumerate()
                .map(|(i, c)| (format!("contents[{i}]"), c))
                .collect();
            if let Some(system) = body.get("systemInstruction") {
                contents.push(("systemInstruction".to_owned(), system));
            }
            for (path, c) in contents {
                if items(&c["parts"]).is_empty() {
                    found.push(path.clone());
                }
                for (j, p) in items(&c["parts"]).iter().enumerate() {
                    if empty_text(p) && p.get("thoughtSignature").is_none() {
                        found.push(format!("{path}.parts[{j}]"));
                    }
                }
            }
        }
        _ => {}
    }
    found
}

#[test]
fn cursors_call_only_turn_reaches_every_format() {
    let (_, req) = fixture("cursor-empty-content-replay");
    for target in [A, B, G, R] {
        let (body, left_out) = sent(target, &req).unwrap_or_else(|e| panic!("{target}: {e}"));
        assert_eq!(
            refused_empties(target, &body),
            Vec::<String>::new(),
            "{target}: {body}"
        );
        assert_eq!(left_out, ["messages[4].name"], "{target}");
        let text = body.to_string();
        assert_eq!(
            text.matches("toolu_01QrStUvWxYzAbCdEfGhIjKl").count(),
            2,
            "{target}: the call and its result: {body}"
        );
        assert!(text.contains("Add one for the farewell too."), "{target}");
    }
    let (body, _) = sent(A, &req).unwrap();
    assert_eq!(
        body["messages"][2]["content"],
        json!([{"type": "tool_use", "id": "toolu_01QrStUvWxYzAbCdEfGhIjKl", "name": "shell",
            "input": {"command": "cargo test -- --list", "description": "List the tests"}}]),
        "the call-only turn is the call alone"
    );
    let (body, _) = sent(R, &req).unwrap();
    assert!(
        !items(&body["input"])
            .iter()
            .any(|i| i["role"] == json!("assistant")),
        "Responses gets the call as its item, without an assistant message: {body}"
    );
}

#[test]
fn every_empty_spelling_reaches_every_format_without_what_it_refuses() {
    let (_, req) = fixture("empty-content-arrays");
    for target in [A, B, G, R] {
        let (body, left_out) = sent(target, &req).unwrap_or_else(|e| panic!("{target}: {e}"));
        assert_eq!(
            refused_empties(target, &body),
            Vec::<String>::new(),
            "{target}: {body}"
        );
        assert!(left_out.is_empty(), "{target}: {left_out:?}");
        let text = body.to_string();
        for id in [
            "call_8Hx2Lq4Zt1Vb6Nm3Pk9Wd5Rs",
            "call_3Fj7Kc1Yp8Gm2Ts6Qa4Ve9Lz",
            "call_6Wn1Dr5Hb9Xk3Ju7Ec2Sf8Ty",
        ] {
            assert_eq!(text.matches(id).count(), 2, "{target}: {id} and its result");
        }
        assert!(
            text.contains("List the files, then read the notes."),
            "{target}"
        );
        assert!(text.contains("All three came back empty."), "{target}");
    }
    let (body, _) = sent(A, &req).unwrap();
    assert!(
        body.get("system").is_none(),
        "empty instructions are no system prompt: {body}"
    );
    let (body, _) = sent(B, &req).unwrap();
    assert!(body.get("system").is_none(), "{body}");
    let (body, _) = sent(G, &req).unwrap();
    assert!(body.get("systemInstruction").is_none(), "{body}");
    assert_eq!(
        body["contents"][0]["parts"],
        json!([{"text": "List the files, then read the notes."}]),
        "the empty part before the text is left out"
    );
}

#[test]
fn a_chat_provider_gets_the_empty_content_openai_documents() {
    for name in ["cursor-empty-content-replay", "empty-content-arrays"] {
        let (original, req) = fixture(name);
        let (body, left_out) = sent(C, &req).unwrap();
        assert!(left_out.is_empty(), "{name}: {left_out:?}");
        let mut expected = original["messages"].clone();
        for m in expected.as_array_mut().unwrap() {
            if m["content"] == json!([]) {
                m["content"] = if m["role"] == "assistant" {
                    json!(null)
                } else {
                    json!("")
                };
            }
        }
        assert_eq!(body["messages"], expected, "{name}");
    }
}

#[test]
fn a_chat_provider_that_takes_empty_arrays_gets_them_as_sent() {
    let profile = super::ChatProfile::OPENAI.with_empty_content_arrays();
    for name in ["cursor-empty-content-replay", "empty-content-arrays"] {
        let (original, req) = fixture(name);
        let ctx = EgressCtx::new(&req).with_chat_profile(profile);
        let (body, left_out) = sent_with(C, &req, ctx).unwrap();
        assert!(left_out.is_empty(), "{name}: {left_out:?}");
        assert_eq!(body["messages"], original["messages"], "{name}");
    }
}

#[test]
fn an_assistant_without_content_or_calls_is_refused_alike_for_null_and_an_empty_array() {
    for content in [json!(null), json!([])] {
        let body = json!({"model": "m", "messages": [
            {"role": "user", "content": "Say hi."},
            {"role": "assistant", "content": content},
            {"role": "user", "content": "Again."},
        ]});
        let req = decoded(body.to_string().as_bytes());
        let err = req.validate().unwrap_err();
        assert_eq!(err.message, "Message 1 has no content.", "{content}");
        assert_eq!(err.param.as_deref(), Some("messages[1]"), "{content}");
    }
}

#[test]
fn gemini_gets_no_turn_left_without_parts() {
    // DeepSeek's history replay: reasoning Gemini can't take, beside content that is empty.
    for content in [json!(null), json!([])] {
        let body = json!({"model": "m", "messages": [
            {"role": "user", "content": "Say hi."},
            {"role": "assistant", "content": content, "reasoning_content": "The user wants a greeting."},
            {"role": "user", "content": "Again."},
        ]});
        let req = decoded(body.to_string().as_bytes());
        for target in [A, B, G] {
            let (body, _) = sent(target, &req).unwrap_or_else(|e| panic!("{target}: {e}"));
            assert_eq!(
                refused_empties(target, &body),
                Vec::<String>::new(),
                "{target}: {body}"
            );
        }
        let (body, _) = sent(G, &req).unwrap();
        assert_eq!(
            body["contents"],
            json!([{"parts": [{"text": "Say hi."}], "role": "user"},
                   {"parts": [{"text": "Again."}], "role": "user"}]),
            "{content}"
        );
    }
}

#[test]
fn gemini_keeps_the_empty_text_of_its_own_requests() {
    let body = json!({"contents": [
        {"role": "user", "parts": [{"text": "Read a.txt."}]},
        {"role": "model", "parts": [{"text": ""}, {"functionCall": {"name": "read", "args": {}}}]},
        {"role": "user", "parts": [{"functionResponse": {"name": "read", "response": {"output": "hi"}}}]},
    ]});
    let bytes = serde_json::to_vec(&body).unwrap();
    let req = dispatch::decode_gemini_request(
        "gemini-x",
        GeminiAction::GenerateContent,
        &bytes,
        &HeaderList::new(),
    )
    .unwrap();
    let (out, _) = sent(G, &req).unwrap();
    assert_eq!(out["contents"], body["contents"], "same format, as sent");
}

#[test]
fn gemini_signs_a_call_whose_turn_no_empty_message_ends() {
    let call = json!([{"id": "call_1", "type": "function",
        "function": {"name": "read", "arguments": "{}"}}]);
    let history = |after: Value| {
        let mut messages = vec![
            json!({"role": "user", "content": "Read the notes."}),
            json!({"role": "assistant", "content": null, "tool_calls": call}),
            json!({"role": "tool", "tool_call_id": "call_1", "content": "hi"}),
        ];
        messages.push(after);
        json!({"model": "m", "messages": messages,
            "tools": [{"type": "function", "function": {"name": "read", "parameters": {"type": "object"}}}]})
    };
    for after in [
        json!({"role": "user", "content": []}),
        json!({"role": "user", "content": ""}),
        json!({"role": "developer", "content": []}),
    ] {
        let req = decoded(history(after.clone()).to_string().as_bytes());
        let (body, _) = sent(G, &req).unwrap();
        assert_eq!(
            body["contents"][1]["parts"][0]["thoughtSignature"],
            json!("skip_thought_signature_validator"),
            "{after}: the call is still in the turn Gemini answers: {body}"
        );
        assert_eq!(refused_empties(G, &body), Vec::<String>::new(), "{body}");
    }
}

#[test]
fn an_empty_texts_cache_breakpoint_ends_the_prefix_for_bedrock_and_claude() {
    let (original, req) = fixture("prompt-cache-breakpoint-empty-text");
    let policy = original["messages"][0]["content"][0]["text"].clone();
    let (body, _) = sent(B, &req).unwrap();
    assert_eq!(
        body["system"],
        json!([{"text": policy}, {"cachePoint": {"type": "default"}}])
    );
    let (body, _) = sent(A, &req).unwrap();
    assert_eq!(
        body["system"],
        json!([{"type": "text", "text": policy, "cache_control": {"type": "ephemeral"}}])
    );
    assert!(
        body["messages"][0]["content"][0]
            .get("cache_control")
            .is_none(),
        "the app's breakpoint is kept, so Kaeso places none of its own: {body}"
    );
}
