use kaeso_kpp::{GenerateRequest, KppError};
use serde_json::Value;

use super::DIALECT;
use super::overrides::{CANON, SET, UNSET};

const PROMPT: &str = "prompt";
const KEYS: &[&str] = &["id", "version", "variables"];

/// The reusable prompt a Responses request names in `prompt`
/// ([`prompt`](https://platform.openai.com/docs/api-reference/responses/create#responses_create-prompt)).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PromptReference {
    /// `prompt.id`.
    pub id: String,
    /// `prompt.version`: a string as written, or a number's digits; `None` when left out or
    /// `null`.
    pub version: Option<String>,
    /// `prompt.variables` as written; `None` when left out or `null`.
    pub variables: Option<Value>,
}

fn malformed(param: &str, what: &str) -> KppError {
    KppError::invalid_request(format!("`{param}` must be {what}.")).with_param(param)
}

/// The prompt a Responses request names; `None` for another format's request and for one
/// without `prompt` or with `prompt: null`.
pub fn prompt_reference(req: &GenerateRequest) -> Result<Option<PromptReference>, KppError> {
    if !req.extras.is_from(DIALECT) {
        return Ok(None);
    }
    let Some(raw) = req.extras.fields.get(PROMPT) else {
        return Ok(None);
    };
    let value = raw.to_value().map_err(|_| malformed(PROMPT, "an object"))?;
    let map = match value {
        Value::Null => return Ok(None),
        Value::Object(map) => map,
        _ => return Err(malformed(PROMPT, "an object")),
    };
    if let Some(key) = map.keys().find(|k| !KEYS.contains(&k.as_str())) {
        return Err(KppError::invalid_request(format!(
            "`prompt.{key}` is not a field of a prompt; send `id`, `version` and `variables`."
        ))
        .with_param(format!("prompt.{key}")));
    }
    let id = match map.get("id") {
        Some(Value::String(id)) if !id.is_empty() => id.clone(),
        _ => return Err(malformed("prompt.id", "a non-empty string")),
    };
    let version = match map.get("version") {
        None | Some(Value::Null) => None,
        Some(Value::String(v)) => Some(v.clone()),
        Some(Value::Number(n)) if n.is_u64() => Some(n.to_string()),
        Some(_) => return Err(malformed("prompt.version", "a string")),
    };
    let variables = match map.get("variables") {
        None | Some(Value::Null) => None,
        Some(v @ Value::Object(_)) => Some(v.clone()),
        Some(_) => return Err(malformed("prompt.variables", "an object")),
    };
    Ok(Some(PromptReference {
        id,
        version,
        variables,
    }))
}

/// Leaves `prompt` out of a Responses request whose prompt the caller filled in itself.
pub fn without_prompt(req: &mut GenerateRequest) {
    let ours = |path: &str| {
        path == PROMPT
            || path
                .strip_prefix(PROMPT)
                .is_some_and(|rest| rest.starts_with('.'))
    };
    req.extras.fields.retain(|path, _| !ours(path));
    for map in [SET, CANON] {
        if let Some(Value::Object(entries)) = req.extras.form.get_mut(map) {
            entries.retain(|path, _| !ours(path));
        }
    }
    if let Some(Value::Array(paths)) = req.extras.form.get_mut(UNSET) {
        paths.retain(|p| !p.as_str().is_some_and(ours));
    }
}
