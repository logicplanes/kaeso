use axum::http::StatusCode;
use axum::response::Response;
use kaeso_core::prompts::{BadValues, Template, TurnRole, Unfilled, Values};
use kaeso_mcp::{Message, RpcError, Version, code};
use serde_json::{Value, json};

use super::auth::Caller;
use super::snapshot::PortalSnapshot;
use super::{json_bytes, result_bytes, rpc_error, upstream};
use crate::services::prompts;
use crate::state::AppState;

// A default longer than this is shortened in the argument's description; the prompt keeps it.
const DEFAULT_SHOWN: usize = 200;

fn unavailable() -> RpcError {
    RpcError::new(
        code::INTERNAL_ERROR,
        "Kaeso can't read this project's prompts right now; try again shortly.",
    )
}

fn shown(default: &str) -> String {
    if default.chars().count() <= DEFAULT_SHOWN {
        return default.to_owned();
    }
    let mut short: String = default.chars().take(DEFAULT_SHOWN).collect();
    short.push('…');
    short
}

fn listed(name: &str, description: &str, t: &Template) -> Value {
    let arguments: Vec<Value> = t
        .variables
        .iter()
        .map(|v| match &v.default {
            Some(d) => json!({
                "name": v.name,
                "description": format!("Default: {}", shown(d)),
                "required": false,
            }),
            None => json!({ "name": v.name, "required": true }),
        })
        .collect();
    if description.is_empty() {
        json!({ "name": name, "arguments": arguments })
    } else {
        json!({ "name": name, "description": description, "arguments": arguments })
    }
}

// The project's prompts go to a caller who may read them (`prompts.view`); for anyone else they
// are left out and their names unknown, so the portal shows nothing of them. The servers' own
// prompts follow, for a caller who may call one of the server's tools.
pub(super) async fn list(
    state: &AppState,
    caller: &Caller,
    snapshot: &PortalSnapshot,
    version: Version,
    message: &Message<'_>,
) -> Response {
    let id = message.id();
    let found = if caller.prompts {
        match prompts::in_production(state, caller.project).await {
            Ok(found) => found,
            Err(e) => {
                tracing::error!(error = %e, "a portal's prompts couldn't be read");
                return rpc_error(StatusCode::OK, id, &unavailable());
            }
        }
    } else {
        Vec::new()
    };
    let mut listed: Vec<Value> = found
        .iter()
        .map(|(p, t)| listed(&p.name, &p.description, t))
        .collect();
    listed.extend(upstream::prompts(state, caller, snapshot).await);
    let out = if version.is_stateless() {
        json!({
            "prompts": listed,
            "resultType": "complete",
            "ttlMs": super::LIST_TTL_MS,
            "cacheScope": "private",
        })
    } else {
        json!({ "prompts": listed })
    };
    json_bytes(StatusCode::OK, result_bytes(id, &out.to_string()))
}

fn invalid(message: String) -> RpcError {
    RpcError::new(code::INVALID_PARAMS, message)
}

// MCP prompts carry only user and assistant messages, so a version's system text comes as the
// user's, in its place before the first turn.
fn role(r: TurnRole) -> &'static str {
    match r {
        TurnRole::System | TurnRole::User => "user",
        TurnRole::Assistant => "assistant",
    }
}

pub(super) async fn get(
    state: &AppState,
    caller: &Caller,
    snapshot: &PortalSnapshot,
    version: Version,
    message: &Message<'_>,
) -> Response {
    let id = message.id();
    let error = |e: RpcError| rpc_error(StatusCode::OK, id, &e);
    let params: Value = message
        .params()
        .and_then(|p| serde_json::from_slice(&p.to_vec()).ok())
        .unwrap_or(Value::Null);
    let Some(name) = params.get("name").and_then(Value::as_str) else {
        return error(invalid("`name` is required.".to_owned()));
    };
    let unknown = || {
        invalid(format!(
            "No prompt of this project's portal is named `{name}`; list the prompts again."
        ))
    };
    let own = if caller.prompts {
        match prompts::production(state, caller.project, name).await {
            Ok(found) => found,
            Err(e) => {
                tracing::error!(error = %e, "a portal's prompt couldn't be read");
                return error(unavailable());
            }
        }
    } else {
        None
    };
    let Some(template) = own else {
        return match upstream::prompt(state, caller, snapshot, name, params.get("arguments")).await
        {
            Some(Ok(mut got)) => {
                if version.is_stateless()
                    && let Some(o) = got.as_object_mut()
                {
                    o.entry("resultType").or_insert_with(|| json!("complete"));
                }
                json_bytes(StatusCode::OK, result_bytes(id, &got.to_string()))
            }
            Some(Err(e)) => error(e),
            None => error(unknown()),
        };
    };
    let values = match params.get("arguments") {
        None | Some(Value::Null) => Ok(Values::default()),
        Some(v) => Values::of(v),
    };
    let values = match values {
        Ok(v) => v,
        Err(BadValues::NotAnObject) => {
            return error(invalid("`arguments` is an object of strings.".to_owned()));
        }
        Err(BadValues::NotAString(arg)) => {
            return error(invalid(format!(
                "The argument `{arg}` needs a string value."
            )));
        }
        Err(BadValues::TooLong(arg)) => {
            return error(invalid(format!(
                "The value of `{arg}` is longer than 64 KiB."
            )));
        }
    };
    let turns = match template.turns(&values) {
        Ok(t) => t,
        Err(Unfilled::Missing(arg)) => {
            return error(invalid(format!(
                "The prompt `{name}` needs the argument `{arg}`."
            )));
        }
        Err(Unfilled::Unknown(arg)) => {
            return error(invalid(format!(
                "The prompt `{name}` has no argument `{arg}`; list the prompts to see its arguments."
            )));
        }
    };
    let messages: Vec<Value> = turns
        .into_iter()
        .map(|t| json!({ "role": role(t.role), "content": { "type": "text", "text": t.content } }))
        .collect();
    let out = if version.is_stateless() {
        json!({ "messages": messages, "resultType": "complete" })
    } else {
        json!({ "messages": messages })
    };
    json_bytes(StatusCode::OK, result_bytes(id, &out.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaeso_core::prompts::{Settings, Turn, Variable};

    #[test]
    fn a_listed_prompt_names_its_arguments_and_their_defaults() {
        let t = Template {
            messages: vec![Turn {
                role: TurnRole::System,
                content: "For {{company}} in a {{tone}} tone.".into(),
            }],
            variables: vec![
                Variable {
                    name: "company".into(),
                    default: None,
                },
                Variable {
                    name: "tone".into(),
                    default: Some("x".repeat(300)),
                },
            ],
            settings: Settings::default(),
        };
        let shown = format!("Default: {}…", "x".repeat(200));
        assert_eq!(
            listed("support-reply", "Answers a customer", &t),
            json!({
                "name": "support-reply",
                "description": "Answers a customer",
                "arguments": [
                    { "name": "company", "required": true },
                    { "name": "tone", "description": shown, "required": false },
                ],
            })
        );
        assert_eq!(
            listed("plain", "", &Template::default()),
            json!({ "name": "plain", "arguments": [] })
        );
    }

    #[test]
    fn system_text_comes_as_the_users() {
        assert_eq!(role(TurnRole::System), "user");
        assert_eq!(role(TurnRole::User), "user");
        assert_eq!(role(TurnRole::Assistant), "assistant");
    }
}
