use kaeso_kpp::{Extras, GenerateRequest, KppError, Role, StreamMode};
use serde_json::Value;

use super::DIALECT;
use super::history::agent_messages_for_plan;
use super::input::{INSTRUCTIONS, SYSTEM_ITEMS};
use super::overrides::{CANON, SET, UNSET, form_set_insert};
use super::request::INPUT;

// SIWC "Preview limitations": the plan route refuses these fields, `previous_response_id`
// over HTTP included, and wants `stream: true` and `store: false` on every request.
const REFUSED: &[&str] = &[
    "background",
    "conversation",
    "max_output_tokens",
    "max_tool_calls",
    "metadata",
    "moderation",
    "multi_agent",
    "prompt",
    "prompt_cache_retention",
    "safety_identifier",
    "temperature",
    "top_logprobs",
    "top_p",
    "truncation",
    "user",
    "previous_response_id",
    "store",
    "stream",
];

const ROLE: &str = "role";

fn refused(path: &str) -> bool {
    REFUSED.contains(&path.split('.').next().unwrap_or(path))
}

pub(super) fn forget(extras: &mut Extras, drop: impl Fn(&str) -> bool) {
    extras.fields.retain(|path, _| !drop(path));
    for map in [SET, CANON] {
        if let Some(Value::Object(entries)) = extras.form.get_mut(map) {
            entries.retain(|path, _| !drop(path));
        }
    }
    if let Some(Value::Array(paths)) = extras.form.get_mut(UNSET) {
        paths.retain(|p| !p.as_str().is_some_and(&drop));
    }
}

/// Rewrites a request for the Responses route that serves a ChatGPT plan through Sign in
/// with ChatGPT ([preview limitations](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations)).
///
/// It leaves out every field that route refuses, wherever the request keeps it (typed
/// fields, extras, and a Responses app's explicit defaults and nulls), asks for a stream
/// that OpenAI doesn't store, sends `input` as an array, and sends every system text as
/// `instructions` or a `developer` message, since the route refuses `system` items. Leading
/// `developer` items that need no change keep their own shape and ids. Codex's `agent_message`
/// items, which the route refuses, become items it takes; the names of what was converted come
/// back, for `kaeso-adapted`. The route refuses `configuration_update` items too, so
/// [`super::apply_effort_changes`] comes first.
///
/// # Errors
///
/// When an `agent_message` can't be read, or has content of an unknown type.
pub fn for_chatgpt_plan(req: &mut GenerateRequest) -> Result<Vec<String>, KppError> {
    let adapted = agent_messages_for_plan(&mut req.messages)?;
    req.sampling.max_output_tokens = None;
    req.sampling.temperature = None;
    req.sampling.top_p = None;
    req.user = None;
    crate::web_search::without_search_limit(&mut req.tools);
    req.stream = StreamMode::on(true);
    forget(&mut req.extras, refused);
    if req.extras.is_from(DIALECT) {
        let system_items = match req.extras.form.get(SYSTEM_ITEMS) {
            Some(Value::Array(items)) => items.iter().any(|i| i["role"] == "system"),
            _ => false,
        };
        req.extras.form.retain(|name, _| {
            name != INPUT
                && !(system_items && [SYSTEM_ITEMS, INSTRUCTIONS].contains(&name.as_str()))
        });
        form_set_insert(&mut req.extras, "store".to_owned(), Value::Bool(false));
    }
    for message in req.messages.iter_mut().filter(|m| m.role == Role::System) {
        forget(&mut message.extras, |path| path == ROLE);
    }
    Ok(adapted)
}

/// Sets `store: false` on a Responses-format request unless it already sets `store: false`, so
/// a provider that keeps responses by default does not keep this one.
pub fn without_store(req: &mut GenerateRequest) {
    if req.extras.is_from(DIALECT) && super::stored::stored_state(req).store != Some(false) {
        forget(&mut req.extras, |path| path == "store");
        form_set_insert(&mut req.extras, "store".to_owned(), Value::Bool(false));
    }
}
