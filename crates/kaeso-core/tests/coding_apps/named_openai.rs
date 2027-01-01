// Codex writes more into a request when it knows its provider by the name OpenAI, as with only
// `openai_base_url` set, whatever model answers: `build_responses_request_base` in
// https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/core/src/client.rs. Every model has to
// get the conversation as it gets it from a Codex that knows Kaeso by another name.

use kaeso_kpp::Request;
use serde_json::{Value, json};

use crate::check::RESPONSES;
use crate::switches::{
    Found, Turn, body_of, decoded, pairs, problems, report, takers_of_tools, turn,
};

// Invented, and not the ciphertext of the reasoning, so that a test can tell them apart.
const TOKENS: &str =
    "gAAAAABrNZ22aW52ZW50ZWQtdG9rZW5zLWJlc2lkZS1hLW1lc3NhZ2Utb3ItYS1jYWxsLWZvci1vcGVuYWk=";
const TASK: &str =
    "gAAAAABrNZ23aW52ZW50ZWQtdGFzay1mb3ItYS1zdWJhZ2VudC10aGF0LW9ubHktb3BlbmFpLXJlYWRz";
const NOTE: &str = "[This text is encrypted, and only OpenAI's models can read it.]";

fn as_for_openai(items: &mut [Value]) {
    for item in items {
        item["internal_chat_message_metadata_passthrough"] =
            json!({"turn_id": "turn-1", "create_time": 1_798_703_000.5});
        if ["message", "function_call"].contains(&item["type"].as_str().unwrap()) {
            item["encrypted_content"] = json!(TOKENS);
        }
    }
}

fn subagent(message: &str) -> [Value; 2] {
    let arguments = json!({"task_name": "a", "message": message}).to_string();
    [
        json!({"type": "function_call", "call_id": "call_agent", "name": "spawn_agent", "arguments": arguments}),
        json!({"type": "function_call_output", "call_id": "call_agent", "output": "agent-result"}),
    ]
}

fn body(history: Vec<Value>, effort: &str) -> Value {
    let spawn = json!({"type": "function", "name": "spawn_agent", "parameters": {"type": "object",
        "properties": {"task_name": {"type": "string"}, "message": {"type": "string"}}}});
    let mut body = body_of(RESPONSES, history, Some("third-question"), vec![spawn]);
    body["reasoning"] = json!({"effort": effort, "summary": "auto", "context": "all_turns"});
    body
}

/// The same conversation from a Codex that knows its provider by the name OpenAI, and by another.
fn conversation(turns: &[Turn; 2]) -> (Request, Request) {
    let mut plain = turns[0].items.clone();
    plain.extend(subagent(NOTE));
    plain.extend(turns[1].items.clone());

    let mut own = turns[0].items.clone();
    own.extend(subagent(TASK));
    let call = own.len() - 2;
    own[call]["encrypted_function_args"] = json!(["message"]);
    let mut later = turns[1].items.clone();
    as_for_openai(&mut own);
    as_for_openai(&mut later);
    own.push(json!({"type": "configuration_update", "reasoning": {"effort": "high"}}));
    own.extend(later);
    let mut own = body(own, "low");
    own["include"] = json!(["reasoning.encrypted_content", "output.encrypted_content"]);
    own["stream_options"] = json!({"reasoning_summary_delivery": "sequential_cutoff"});

    let plain = body(plain, "high");
    (decoded(RESPONSES, &own), decoded(RESPONSES, &plain))
}

#[test]
fn a_codex_that_calls_its_provider_openai_goes_on_with_every_model() {
    let mut words = vec!["the-system".to_owned(), "agent-result".to_owned()];
    for tag in ["first", "second"] {
        words.extend(["question", "result", "answer"].map(|w| format!("{tag}-{w}")));
    }
    words.push("third-question".to_owned());
    let targets = takers_of_tools();
    let mut found = Found::new();
    for [first, second] in pairs() {
        let turns = [
            turn(RESPONSES, first, "first", true),
            turn(RESPONSES, second, "second", true),
        ];
        let (own, plain) = conversation(&turns);
        for target in &targets {
            let way = format!("{} > {} > {}", first.name, second.name, target.name());
            let mut add = |what: String| {
                found.entry(what).or_default().insert(way.clone());
            };
            let sent = match target.send(&own) {
                Ok(sent) => sent.body,
                Err(e) => {
                    add(format!("refused: {e}"));
                    continue;
                }
            };
            problems(target, &sent, &words, &turns)
                .into_iter()
                .for_each(&mut add);
            if target.may_be_openai() {
                // What Codex adds for OpenAI goes along.
                let text = sent.to_string();
                for own in ["turn-1", TOKENS, TASK, "sequential_cutoff"] {
                    if !text.contains(own) {
                        add(format!("OpenAI loses {own}"));
                    }
                }
            } else if sent != target.send(&plain).unwrap().body {
                add("gets another request than under another name".to_owned());
            }
        }
    }
    report(&found);
}
