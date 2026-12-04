use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use kaeso_crypto::MacKey;
use kaeso_store::pg::agents::Agent;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::tools::{AGENT_MODEL, Tool};
use crate::state::AppState;

const PURPOSE: &str = "mcp-confirm";
const REQUEST: &str = "confirm";
// How long the user has to answer before the client's retry asks again.
const ANSWER_WITHIN_SECONDS: i64 = 600;

#[derive(Debug, PartialEq, Eq)]
pub enum Answer {
    Allowed,
    Ask,
    Declined,
}

// `agent_model` may differ between a call and its retry; everything else must be the same call.
fn digest(args: &Map<String, Value>) -> [u8; 32] {
    let mut kept = args.clone();
    kept.remove(AGENT_MODEL);
    Sha256::digest(kaeso_mcp::canonical::to_vec(&Value::Object(kept))).into()
}

fn tag(
    state: &AppState,
    agent: Uuid,
    tool: &Tool,
    args: &Map<String, Value>,
    expires: i64,
) -> Vec<u8> {
    let digest = digest(args);
    let expires = expires.to_string();
    MacKey::derive(&state.keyring, PURPOSE)
        .tag(&[
            agent.as_bytes(),
            tool.name.as_bytes(),
            &digest,
            expires.as_bytes(),
        ])
        .to_vec()
}

// The multi round-trip pattern (2026-07-28) keeps no state on the server: the client echoes
// `requestState`, which the spec says to treat as attacker-controlled, so it is a MAC over the
// agent, the tool, the arguments and an expiry, and a retry with anything else is asked again.
fn request_state(state: &AppState, agent: Uuid, tool: &Tool, args: &Map<String, Value>) -> String {
    let expires = state.clock.now().unix_timestamp() + ANSWER_WITHIN_SECONDS;
    let tag = tag(state, agent, tool, args, expires);
    format!("{expires}.{}", URL_SAFE_NO_PAD.encode(tag))
}

fn valid(
    state: &AppState,
    agent: Uuid,
    tool: &Tool,
    args: &Map<String, Value>,
    presented: &str,
) -> bool {
    let Some((expires, tag)) = presented.split_once('.') else {
        return false;
    };
    let (Ok(expires), Ok(tag)) = (expires.parse::<i64>(), URL_SAFE_NO_PAD.decode(tag)) else {
        return false;
    };
    if state.clock.now().unix_timestamp() >= expires {
        return false;
    }
    let digest = digest(args);
    let expires = expires.to_string();
    MacKey::verify_any(
        &state.keyring,
        PURPOSE,
        &[
            agent.as_bytes(),
            tool.name.as_bytes(),
            &digest,
            expires.as_bytes(),
        ],
        &tag,
    )
}

pub fn answer(
    state: &AppState,
    agent: Uuid,
    tool: &Tool,
    args: &Map<String, Value>,
    params: &Map<String, Value>,
) -> Answer {
    let response = params.get("inputResponses").and_then(|r| r.get(REQUEST));
    let presented = params.get("requestState").and_then(Value::as_str);
    match (response, presented) {
        (Some(response), Some(presented)) if valid(state, agent, tool, args, presented) => {
            match response.get("action").and_then(Value::as_str) {
                Some("accept") => Answer::Allowed,
                Some("decline" | "cancel") => Answer::Declined,
                _ => Answer::Ask,
            }
        }
        _ => Answer::Ask,
    }
}

fn message(agent: &Agent, tool: &Tool, args: &Map<String, Value>) -> String {
    let on: Vec<String> = tool
        .path_params
        .iter()
        .filter_map(|p| args.get(p))
        .filter_map(|v| match v {
            Value::String(s) => Some(s.chars().take(80).collect()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        })
        .collect();
    let on = if on.is_empty() {
        String::new()
    } else {
        format!(" on {}", on.join(" › "))
    };
    format!(
        "{} asks to call {}{on}: {}. Allow it?",
        agent.name, tool.name, tool.title
    )
}

pub fn ask(state: &AppState, agent: &Agent, tool: &Tool, args: &Map<String, Value>) -> Value {
    json!({
        "resultType": "input_required",
        "inputRequests": {
            REQUEST: {
                "method": "elicitation/create",
                "params": {
                    "mode": "form",
                    "message": message(agent, tool, args),
                    "requestedSchema": { "type": "object", "properties": {} },
                },
            },
        },
        "requestState": request_state(state, agent.id, tool, args),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arguments_digest_leaves_out_only_the_model() {
        let a = json!({ "org": "org_1", "key": "key_1", "agent_model": "claude" });
        let b = json!({ "key": "key_1", "agent_model": "gpt", "org": "org_1" });
        let c = json!({ "org": "org_1", "key": "key_2" });
        assert_eq!(
            digest(a.as_object().unwrap()),
            digest(b.as_object().unwrap())
        );
        assert_ne!(
            digest(a.as_object().unwrap()),
            digest(c.as_object().unwrap())
        );
    }
}
