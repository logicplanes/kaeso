//! Which provider gets which other provider's reasoning, for every pair of the providers and the
//! server software Kaeso knows. The model that wrote it has no family in the catalogue, as an Azure
//! deployment with a name of its own: only the provider's profile says whose reasoning it is. The
//! models of one gateway are told apart by their families.

#![allow(clippy::unwrap_used)]

use kaeso_codecs::anthropic_messages::MessagesProfile;
use kaeso_codecs::openai_responses::ResponsesProfile;
use kaeso_codecs::{EgressCtx, EncodeCtx, HeaderList, dispatch};
use kaeso_core::provider::PROVIDERS;
use kaeso_core::servers::SERVERS;
use kaeso_kpp::{DialectId, RequestKind, StreamMode};
use serde_json::{Value, json};

const R: DialectId = DialectId::OpenAiResponses;
const A: DialectId = DialectId::AnthropicMessages;

// They write no encrypted reasoning and refuse any.
const NONE_ENCRYPTED: [&str; 4] = ["vllm", "nim", "docker-model-runner", "hetzner"];

const SERVE_CLAUDE: [&str; 9] = [
    "anthropic",
    "openrouter",
    "vercel",
    "gemini-agent-platform",
    "cloudflare-ai-gateway",
    "deepinfra",
    "amazon-bedrock",
    "digitalocean",
    "orcarouter",
];

// They serve the models of several vendors over Responses.
const GATEWAYS: [&str; 5] = [
    "vercel",
    "cloudflare-ai-gateway",
    "azure",
    "digitalocean",
    "orcarouter",
];

// Families of the catalogue, by the vendor that can read what its models encrypted.
const VENDORS: [[&str; 2]; 4] = [
    ["gpt-sol", "o-mini"],
    ["claude-opus", "claude-haiku"],
    ["grok", "grok-code"],
    ["kimi", "gpt-oss"],
];

#[derive(Clone, Copy)]
struct Side {
    id: &'static str,
    family: Option<&'static str>,
    responses: ResponsesProfile,
    messages: MessagesProfile,
    responses_api: bool,
    messages_api: bool,
    server: bool,
}

impl Side {
    fn ctx(&self) -> EgressCtx {
        let mut ctx = EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off)
            .with_provider(self.id)
            .with_responses_profile(self.responses)
            .with_messages_profile(self.messages);
        if let Some(family) = self.family {
            ctx = ctx.with_family(family);
        }
        if self.id == "gemini-agent-platform" {
            return ctx
                .with_base_path("/v1/projects/p/locations/global/publishers/anthropic/models");
        }
        ctx
    }

    // A local server writes plain text there, as Ollama does, or encodes it. A gateway's GPT model
    // encrypts as at OpenAI, and Grok in a form of its own.
    fn encrypted(&self) -> String {
        if self.server {
            return format!("A thought in plain words at {}.", self.id);
        }
        let starts = if self.id == "xai" { "qMBB" } else { "gAAAAA" };
        let name = self.id.replace('-', "");
        format!("{starts}{}", name.repeat(64 / name.len() + 1))
    }
}

fn sides() -> Vec<Side> {
    let providers = PROVIDERS.iter().map(|p| Side {
        id: p.id,
        family: None,
        responses: p.responses,
        messages: p.messages,
        responses_api: p.dialects.contains(&R),
        messages_api: p.dialects.contains(&A),
        server: false,
    });
    let servers = SERVERS.iter().map(|s| Side {
        id: s.suggested_id,
        family: None,
        responses: s.responses,
        messages: s.messages,
        responses_api: true,
        messages_api: true,
        server: true,
    });
    providers.chain(servers).collect()
}

// The model's items or blocks, as an app that speaks `dialect` gets them.
fn shown(dialect: DialectId, reply: &Value, from: &Side) -> Value {
    let body = serde_json::to_vec(reply).unwrap();
    let reply =
        dispatch::decode_response(dialect, 200, &HeaderList::new(), &body, &from.ctx()).unwrap();
    let app = EncodeCtx::new(RequestKind::Generate, StreamMode::Off);
    let shown = dispatch::encode_response(dialect, &reply, &app).unwrap();
    let shown: Value = serde_json::from_slice(&shown).unwrap();
    let field = if dialect == R { "output" } else { "content" };
    shown.get(field).unwrap().clone()
}

fn sent(dialect: DialectId, turn: &Value, mut to: EgressCtx) -> Value {
    let body = serde_json::to_vec(turn).unwrap();
    let kind = RequestKind::Generate;
    let req = dispatch::decode_request(dialect, kind, &body, &HeaderList::new()).unwrap();
    let sent = dispatch::encode_request(dialect, &req, &mut to).unwrap();
    serde_json::from_slice(&sent.body).unwrap()
}

fn responses_items(from: &Side) -> Value {
    let mut thought = json!({
        "type": "reasoning", "id": "rs_1", "encrypted_content": from.encrypted(),
        "summary": [{"type": "summary_text", "text": "Multiply first."}],
    });
    if from.server {
        let content = json!([{"type": "reasoning_text", "text": "Multiply first."}]);
        let fields = thought.as_object_mut().unwrap();
        fields.insert("content".to_owned(), content);
    }
    let said = json!({
        "type": "message", "id": "msg_1", "role": "assistant", "status": "completed",
        "content": [{"type": "output_text", "text": "408", "annotations": []}],
    });
    let reply = json!({
        "id": "resp_1", "object": "response", "created_at": 1, "status": "completed",
        "model": "a-model", "output": [thought, said],
        "usage": {"input_tokens": 1, "output_tokens": 1, "total_tokens": 2},
    });
    shown(R, &reply, from)
}

fn next_responses_turn(items: &Value) -> Value {
    let mut input = vec![json!({"role": "user", "content": "12 times 34?"})];
    input.extend(items.as_array().unwrap().iter().cloned());
    input.push(json!({"role": "user", "content": "And times 2?"}));
    json!({
        "model": "a-model", "store": false, "include": ["reasoning.encrypted_content"],
        "input": input,
    })
}

#[test]
fn encrypted_reasoning_goes_back_only_to_the_provider_it_came_from() {
    let sides: Vec<Side> = sides().into_iter().filter(|s| s.responses_api).collect();
    let mut foreign = Vec::new();
    for from in sides.iter().filter(|s| !NONE_ENCRYPTED.contains(&s.id)) {
        let turn = next_responses_turn(&responses_items(from));
        for to in &sides {
            let sent = sent(R, &turn, to.ctx());
            let items = sent["input"].as_array().unwrap();
            let encrypted = items.iter().find_map(|i| i["encrypted_content"].as_str());
            if from.id == to.id {
                assert_eq!(encrypted, Some(from.encrypted().as_str()), "{}", to.id);
            } else if encrypted.is_some() {
                foreign.push((from.id, to.id));
            }
        }
    }
    // What a local server writes there isn't encrypted, and another one passes over it.
    let server = |id: &str| {
        let one = sides.iter().find(|s| s.id == id).unwrap();
        one.server && !NONE_ENCRYPTED.contains(&id)
    };
    foreign.retain(|(from, to)| !(server(from) && server(to)));
    assert!(foreign.is_empty(), "{foreign:?}");
}

#[test]
fn local_servers_and_hetzner_read_the_summary_of_what_another_provider_encrypted() {
    let sides: Vec<Side> = sides().into_iter().filter(|s| s.responses_api).collect();
    let summary = json!([{"type": "reasoning_text", "text": "Multiply first."}]);
    for from in sides.iter().filter(|s| !NONE_ENCRYPTED.contains(&s.id)) {
        let turn = next_responses_turn(&responses_items(from));
        for to in &sides {
            let sent = sent(R, &turn, to.ctx());
            let items = sent["input"].as_array().unwrap();
            let read = items.iter().find(|i| i["type"] == "reasoning");
            let pair = format!("{} to {}", from.id, to.id);
            if to.server || to.id == "hetzner" {
                let read = read.unwrap_or_else(|| panic!("{pair}"));
                assert_eq!(read["content"], summary, "{pair}");
                assert_eq!(read["id"], "rs_1", "{pair}");
            } else {
                assert_eq!(read.is_some(), to.id == from.id, "{pair}");
            }
        }
    }
}

// A model without a family may be any vendor's, so nothing is kept from it.
#[test]
fn a_gateways_model_gets_no_reasoning_another_vendors_model_encrypted_there() {
    let models = || {
        let known = VENDORS.iter().flat_map(|v| v.map(|f| (Some(v), Some(f))));
        known.chain([(None, None)])
    };
    let sides = sides();
    let gateways: Vec<&Side> = sides.iter().filter(|s| GATEWAYS.contains(&s.id)).collect();
    assert_eq!(gateways.len(), GATEWAYS.len());
    for gateway in gateways {
        for (wrote, family) in models() {
            let from = Side { family, ..*gateway };
            let turn = next_responses_turn(&responses_items(&from));
            for (reads, family) in models() {
                let to = Side { family, ..*gateway };
                let sent = sent(R, &turn, to.ctx());
                let items = sent["input"].as_array().unwrap();
                let encrypted = items.iter().find_map(|i| i["encrypted_content"].as_str());
                let one_vendor = wrote.is_none() || reads.is_none() || wrote == reads;
                let kept = one_vendor.then(|| from.encrypted());
                let pair = format!("{}: {:?} to {family:?}", gateway.id, from.family);
                assert_eq!(encrypted, kept.as_deref(), "{pair}");
                // One that keeps responses may refuse the message without its reasoning.
                let said = items.iter().find(|i| i["role"] == "assistant").unwrap();
                assert_eq!(said["id"].is_string(), one_vendor, "{pair}");
            }
        }
    }
}

#[test]
fn claude_gets_no_thinking_of_a_provider_that_never_serves_it() {
    let sides: Vec<Side> = sides().into_iter().filter(|s| s.messages_api).collect();
    let (claudes, others): (Vec<Side>, Vec<Side>) =
        sides.iter().partition(|s| SERVE_CLAUDE.contains(&s.id));
    assert_eq!(claudes.len(), SERVE_CLAUDE.len());
    let mut foreign = Vec::new();
    for from in &others {
        // In base64 as Claude's, so that only its origin tells it apart.
        let signature = format!("EqQB{}", from.id.replace('-', "").repeat(30));
        let reply = json!({
            "id": "msg_1", "type": "message", "role": "assistant", "model": "a-model",
            "content": [
                {"type": "thinking", "thinking": "Multiply first.", "signature": signature},
                {"type": "text", "text": "408"},
            ],
            "stop_reason": "end_turn", "stop_sequence": null,
            "usage": {"input_tokens": 1, "output_tokens": 1},
        });
        let turn = json!({
            "model": "a-model", "max_tokens": 4096,
            "messages": [
                {"role": "user", "content": "12 times 34?"},
                {"role": "assistant", "content": shown(A, &reply, from)},
                {"role": "user", "content": "And times 2?"},
            ],
        });
        let own = sent(A, &turn, from.ctx());
        assert_eq!(
            own["messages"][1]["content"][0]["signature"], signature,
            "{}",
            from.id
        );
        for to in &claudes {
            let sent = sent(A, &turn, to.ctx().with_family("claude-opus"));
            let blocks = sent["messages"][1]["content"].as_array();
            if blocks.is_some_and(|b| b.iter().any(|b| b["type"] == "thinking")) {
                foreign.push((from.id, to.id));
            }
        }
    }
    assert!(foreign.is_empty(), "{foreign:?}");
}
