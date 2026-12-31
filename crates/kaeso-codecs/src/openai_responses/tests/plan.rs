use serde_json::json;

use super::*;

fn for_plan(body: Value, from: DialectId) -> Value {
    let bytes = serde_json::to_vec(&body).unwrap();
    let mut req =
        crate::dispatch::decode_request(from, RequestKind::Generate, &bytes, &HeaderList::new())
            .unwrap();
    if let Request::Generate(g) = &mut req {
        apply_effort_changes(g);
        for_chatgpt_plan(g).unwrap();
    }
    let (encoded, _) = encode_req(&req);
    serde_json::from_slice(&encoded.body).unwrap()
}

#[test]
fn explicit_defaults_and_nulls_of_refused_fields_stay_out() {
    let sent = for_plan(
        json!({
            "model": "gpt-5",
            "input": "Hi",
            "background": false,
            "metadata": {},
            "truncation": "disabled",
            "temperature": null,
            "max_output_tokens": null,
            "top_p": null,
            "user": null,
            "safety_identifier": null,
            "previous_response_id": null,
            "max_tool_calls": null,
            "top_logprobs": 0,
            "prompt_cache_retention": null,
            "store": null,
            "stream": false,
        }),
        R,
    );
    let keys: Vec<&str> = sent
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    for refused in [
        "background",
        "metadata",
        "truncation",
        "temperature",
        "max_output_tokens",
        "top_p",
        "user",
        "safety_identifier",
        "previous_response_id",
        "max_tool_calls",
        "top_logprobs",
        "prompt_cache_retention",
    ] {
        assert!(!keys.contains(&refused), "{refused} in {sent}");
    }
    assert_eq!(sent["store"], false);
    assert_eq!(sent["stream"], true);
    assert_eq!(sent["input"], json!([{ "role": "user", "content": "Hi" }]));
}

#[test]
fn system_text_anywhere_goes_as_instructions_or_developer_messages() {
    let sent = for_plan(
        json!({
            "model": "gpt-5",
            "input": [
                { "role": "system", "content": "You are terse." },
                { "role": "user", "content": "Hi" },
                { "role": "system", "content": "be brief" },
                { "role": "user", "content": "Go" },
                { "role": "system", "content": [{ "type": "input_text", "text": "a" }, { "type": "input_image", "image_url": "https://kaeso.example.com/a.png" }] },
            ],
        }),
        R,
    );
    let roles: Vec<&str> = sent["input"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|i| i["role"].as_str())
        .collect();
    assert!(!roles.contains(&"system"), "{sent}");
    assert_eq!(roles, ["user", "developer", "user", "developer"]);
    assert_eq!(sent["instructions"], "You are terse.");
    assert_eq!(sent["input"][1]["content"], "be brief");

    let from_chat = for_plan(
        json!({
            "model": "gpt-5",
            "messages": [
                { "role": "user", "content": "Hi" },
                { "role": "system", "content": "be brief" },
                { "role": "user", "content": "Go" },
            ],
            "metadata": { "ticket": "42" },
            "store": true,
            "user": "end-user-7",
        }),
        DialectId::OpenAiChat,
    );
    assert!(!from_chat.to_string().contains("\"system\""), "{from_chat}");
    for refused in ["metadata", "user", "safety_identifier"] {
        assert!(from_chat.get(refused).is_none(), "{refused} in {from_chat}");
    }
    assert_eq!(from_chat["store"], false);
    assert_eq!(from_chat["stream"], true);
}

#[test]
fn leading_developer_items_reach_the_plan_route_as_the_app_wrote_them() {
    let input = json!([
        { "type": "message", "id": "msg_1", "role": "developer", "content": [{ "type": "input_text", "text": "You are Codex." }] },
        { "type": "message", "id": "msg_2", "role": "developer", "content": [{ "type": "input_text", "text": "<skills_instructions/>" }] },
        { "type": "message", "role": "user", "content": [{ "type": "input_text", "text": "Hi" }] },
    ]);
    let sent = for_plan(json!({ "model": "gpt-5", "input": input }), R);
    assert_eq!(sent["input"], input);
    assert!(sent.get("instructions").is_none(), "{sent}");
}

fn codex(name: &str) -> Value {
    let path = format!(
        "{}/fixtures/openai_responses/requests/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn converted(body: &Value) -> Result<(Value, Vec<String>), kaeso_kpp::KppError> {
    let bytes = serde_json::to_vec(body).unwrap();
    let mut req =
        crate::dispatch::decode_request(R, RequestKind::Generate, &bytes, &HeaderList::new())?;
    let Request::Generate(g) = &mut req else {
        panic!("a generate request");
    };
    let adapted = for_chatgpt_plan(g)?;
    let (encoded, _) = encode_req(&req);
    Ok((serde_json::from_slice(&encoded.body).unwrap(), adapted))
}

fn carried(call_id: &str, target: &str, ciphertext: &Value) -> [Value; 2] {
    [
        json!({
            "type": "function_call",
            "call_id": call_id,
            "namespace": "collaboration",
            "name": "send_message",
            "arguments": json!({ "target": target, "message": ciphertext }).to_string(),
        }),
        json!({ "type": "function_call_output", "call_id": call_id, "output": "Delivered." }),
    ]
}

#[test]
fn a_codex_subagents_encrypted_task_reaches_the_plan_as_a_call_openai_can_read() {
    let body = codex("codex-subagent-encrypted-task");
    let (sent, adapted) = converted(&body).unwrap();
    let input = sent["input"].as_array().unwrap();
    let before = body["input"].as_array().unwrap();
    let ciphertext = &before[3]["content"][1]["encrypted_content"];

    // The tools and everything else stay as Codex sent them.
    assert_eq!(input[..3], before[..3]);
    assert_eq!(
        input[3..5],
        carried(
            "call_amsg_019a0e5b-7c04-7000-8000-000000000001",
            "/root/prices",
            ciphertext
        )
    );
    assert_eq!(
        input[5],
        json!({
            "role": "user",
            "content": "Message Type: NEW_TASK\nTask name: /root/prices\nSender: /root\nPayload:\nThe `message` of the `send_message` call above, which /root wrote to /root/prices.",
        })
    );
    assert_eq!(input.len(), 6);
    assert_eq!(
        adapted,
        ["agent message amsg_019a0e5b-7c04-7000-8000-000000000001"]
    );
}

#[test]
fn a_codex_root_agent_gets_its_subagents_messages_where_they_stood() {
    let body = codex("codex-root-agent-messages");
    let (sent, adapted) = converted(&body).unwrap();
    let input = sent["input"].as_array().unwrap();
    let before = body["input"].as_array().unwrap();
    assert!(!sent.to_string().contains("agent_message\""), "{sent}");

    // The calls whose arguments hold a task's ciphertext are the root's own and stay.
    assert_eq!(input[..7], before[..7]);
    assert_eq!(
        input[7..9],
        carried(
            "call_amsg_019a0e5b-7c05-7000-8000-000000000001",
            "/root",
            &before[7]["content"][1]["encrypted_content"]
        )
    );
    assert_eq!(input[9]["role"], "user");
    assert_eq!(input[10], before[8], "the open call's output");
    assert_eq!(
        input[11],
        json!({
            "role": "user",
            "content": "Message Type: FINAL_ANSWER\nTask name: /root\nSender: /root/prices\nPayload:\nTwo of the 40 prices have no currency.",
        })
    );
    assert_eq!(adapted.len(), 2);
}

#[test]
fn a_growing_codex_conversation_keeps_its_beginning_for_the_prompt_cache() {
    let whole = codex("codex-root-agent-messages");
    let (last, _) = converted(&whole).unwrap();
    let last = last["input"].as_array().unwrap();
    for end in 4..whole["input"].as_array().unwrap().len() {
        let mut earlier = whole.clone();
        earlier["input"].as_array_mut().unwrap().truncate(end);
        let (sent, _) = converted(&earlier).unwrap();
        let sent = sent["input"].as_array().unwrap();
        assert_eq!(sent[..], last[..sent.len()], "after {end} items");
    }
}

#[test]
fn agent_messages_without_ids_or_with_several_encrypted_parts_reach_the_plan() {
    let (one, two) = ("gAAAAABa".repeat(12), "gAAAAABb".repeat(12));
    let part = |c: &str| json!({ "type": "encrypted_content", "encrypted_content": c });
    let (sent, adapted) = converted(&json!({
        "model": "gpt-5",
        "input": [
            { "role": "user", "content": "Hi" },
            { "type": "agent_message", "content": [part(&one), part(&two)] },
            { "type": "agent_message", "id": "x".repeat(80), "author": "/root", "recipient": "/root/a", "content": [part(&one)] },
        ],
    }))
    .unwrap();
    let input = sent["input"].as_array().unwrap();
    assert_eq!(
        input[1..3],
        carried("call_agent_message_1", "this agent", &json!(one))
    );
    assert_eq!(
        input[3..5],
        carried("call_agent_message_1_2", "this agent", &json!(two))
    );
    assert!(
        input[5]["content"]
            .as_str()
            .unwrap()
            .starts_with("Message from another agent to this agent:\n\n"),
        "{sent}"
    );
    assert_eq!(
        input[6..8],
        carried("call_agent_message_2", "/root/a", &json!(one))
    );
    assert_eq!(adapted[0], "agent message at 1");
}

#[test]
fn agent_messages_with_the_same_id_become_calls_with_ids_of_their_own() {
    let texts = ["gAAAAABa".repeat(12), "gAAAAABb".repeat(12)];
    let mut input = vec![json!({ "role": "user", "content": "Hi" })];
    for text in &texts {
        input.push(json!({ "type": "agent_message", "id": "amsg_1", "author": "/root", "recipient": "/root/a", "content": [{ "type": "encrypted_content", "encrypted_content": text }] }));
        input.push(json!({ "role": "assistant", "content": "Done." }));
    }
    let sent = |input: &[Value]| {
        let (sent, _) = converted(&json!({ "model": "gpt-5", "input": input })).unwrap();
        sent["input"].as_array().unwrap().clone()
    };
    let whole = sent(&input);
    assert_eq!(
        whole[1..3],
        carried("call_amsg_1", "/root/a", &json!(texts[0]))
    );
    assert_eq!(
        whole[5..7],
        carried("call_agent_message_3_1", "/root/a", &json!(texts[1]))
    );
    let earlier = sent(&input[..4]);
    assert_eq!(
        earlier[..],
        whole[..earlier.len()],
        "the same on every turn"
    );
}

#[test]
fn what_an_agent_wrote_itself_stays_its_own_on_the_plan() {
    let message = |content: Value| {
        json!({
            "model": "gpt-5",
            "input": [
                { "role": "user", "content": "Hi" },
                { "role": "assistant", "content": "I'll ask." },
                { "type": "agent_message", "id": "amsg_1", "author": "/root", "recipient": "/root/a", "content": [content] },
                { "type": "agent_message", "id": "amsg_2", "author": "/root/a", "recipient": "/root", "content": [{ "type": "input_text", "text": "Done." }] },
            ],
        })
    };
    let ciphertext = "gAAAAABc".repeat(12);
    let (sent, _) = converted(&message(
        json!({ "type": "encrypted_content", "encrypted_content": ciphertext }),
    ))
    .unwrap();
    assert_eq!(
        sent["input"].as_array().unwrap()[2..4],
        carried("call_amsg_1", "/root/a", &json!(ciphertext))
    );
    let answer = json!({ "role": "user", "content": "Message from /root/a to /root:\n\nDone." });
    assert_eq!(
        sent["input"][4], answer,
        "right after the call and its output"
    );
    // Another provider's model wrote this one, so nobody encrypted it.
    let (sent, _) = converted(&message(
        json!({ "type": "encrypted_content", "encrypted_content": "Count the files." }),
    ))
    .unwrap();
    assert_eq!(
        sent["input"][2],
        json!({ "role": "assistant", "content": "Message from /root to /root/a:\n\nCount the files." })
    );
    assert_eq!(sent["input"][3], answer);
}

#[test]
fn an_agent_message_nobody_can_read_is_refused_for_the_plan() {
    for (item, says) in [
        (
            json!({ "type": "agent_message", "author": 7, "content": [] }),
            "can't be read",
        ),
        (
            json!({ "type": "agent_message", "author": "/root", "recipient": "/root/a", "content": [{ "type": "input_audio" }] }),
            "A ChatGPT plan can't take a Codex agent message with `input_audio` content.",
        ),
    ] {
        let e = converted(&json!({ "model": "gpt-5", "input": [item] })).unwrap_err();
        assert!(e.message.contains(says), "{e}");
        assert_eq!(e.param.as_deref(), Some("input"));
    }
}

#[test]
fn an_effort_changed_in_the_conversation_becomes_the_requests() {
    let update =
        |effort: &str| json!({ "type": "configuration_update", "reasoning": { "effort": effort } });
    let user = |text: &str| json!({ "id": format!("msg_{text}"), "role": "user", "content": text });
    let sent = for_plan(
        json!({
            "model": "gpt-6.2-sol",
            "reasoning": { "effort": "low", "context": "all_turns" },
            "include": ["reasoning.encrypted_content"],
            "input": [user("Hi"), update("medium"), user("Go"), update("high")],
        }),
        R,
    );
    assert_eq!(sent["input"], json!([user("Hi"), user("Go")]));
    assert_eq!(
        sent["reasoning"],
        json!({ "effort": "high", "context": "all_turns" })
    );
    assert_eq!(sent["include"], json!(["reasoning.encrypted_content"]));

    for asked in [
        json!({}),
        json!({ "include": ["reasoning.encrypted_content"] }),
    ] {
        let mut body = json!({ "model": "gpt-6.2-sol", "input": [user("Hi"), update("high")] });
        body.as_object_mut()
            .unwrap()
            .extend(asked.as_object().unwrap().clone());
        let sent = for_plan(body, R);
        assert_eq!(sent["reasoning"]["effort"], "high", "{sent}");
    }
}
