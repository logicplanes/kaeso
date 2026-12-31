use kaeso_kpp::{
    DialectId, Extras, FunctionTool, GenerateRequest, KppError, RawItem, RawJson, ToolChoice,
    ToolDef,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::DIALECT;
use super::namespaces::own_path;
use crate::adapt::Draft;
use crate::cross::foreign;
use crate::wire::{entries_of, type_tag};

pub(crate) const CUSTOM: &str = "custom";
pub(crate) const INPUT: &str = "input";

#[derive(Deserialize)]
struct CustomTool {
    name: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    format: Option<Format>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Format {
    Text,
    Grammar { syntax: Syntax, definition: String },
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Syntax {
    Lark,
    Regex,
}

#[derive(Deserialize)]
struct CustomChoice {
    name: String,
}

pub(super) fn is_custom(item: &RawItem) -> bool {
    item.origin.is(DIALECT) && type_tag(item.raw.as_raw()).ok().flatten().as_deref() == Some(CUSTOM)
}

/// The names of the freeform tools among an OpenAI Responses request's `tools`, such as Codex's
/// `apply_patch`.
pub(crate) fn names(tools: &[ToolDef]) -> Vec<String> {
    tools
        .iter()
        .filter_map(|t| match t {
            ToolDef::Unknown(item) if is_custom(item) => {
                serde_json::from_str::<CustomTool>(item.raw.get())
                    .ok()
                    .map(|c| c.name)
            }
            _ => None,
        })
        .collect()
}

fn needs_functions(r: &GenerateRequest) -> bool {
    r.tools
        .iter()
        .any(|t| matches!(t, ToolDef::Unknown(item) if is_custom(item)))
        || matches!(&r.tool_choice, Some(ToolChoice::Unknown(item)) if is_custom(item))
}

const REMOVE: &str =
    "Remove it, or send the request to a model served through its original format.";

fn description(tool: &CustomTool) -> String {
    let take = match &tool.format {
        None | Some(Format::Text) => {
            "This tool takes free text: put the whole text in `input`, as the tool reads it."
                .to_owned()
        }
        Some(Format::Grammar {
            syntax: Syntax::Lark,
            definition,
        }) => format!(
            "This tool takes free text: put the whole text in `input`, as the tool reads it. The text follows this Lark grammar:\n\n{definition}"
        ),
        Some(Format::Grammar {
            syntax: Syntax::Regex,
            definition,
        }) => format!(
            "This tool takes free text: put the whole text in `input`, as the tool reads it. The text matches this regular expression:\n\n{definition}"
        ),
    };
    match tool.description.as_deref().map(str::trim) {
        Some(own) if !own.is_empty() => format!("{own}\n\n{take}"),
        _ => take,
    }
}

fn parameters() -> Result<RawJson, KppError> {
    RawJson::from_serialize(&json!({
        "type": "object",
        "properties": {
            INPUT: {"type": "string", "description": "The tool's whole input text."}
        },
        "required": [INPUT],
        "additionalProperties": false
    }))
    .map_err(|e| KppError::invalid_request(format!("A custom tool cannot be sent: {e}.")))
}

pub(super) fn as_function(
    item: &RawItem,
    path: &str,
    target: DialectId,
) -> Result<FunctionTool, KppError> {
    let refuse = |feature: String, at: &str| foreign(feature, &item.origin, target, at, REMOVE);
    let unknown = entries_of(item.raw.as_raw())
        .unwrap_or_default()
        .into_iter()
        .find(|(k, _)| {
            !matches!(
                k.as_ref(),
                "type" | "name" | "description" | "format" | super::search::DEFER
            )
        });
    if let Some((key, _)) = unknown {
        return Err(refuse(format!("{path}.{key}"), &format!("{path}.{key}")));
    }
    let tool = serde_json::from_str::<CustomTool>(item.raw.get())
        .map_err(|_| refuse("custom tool".to_owned(), path))?;
    let mut f = FunctionTool::new(tool.name.clone(), Some(parameters()?));
    f.description = Some(description(&tool));
    f.extras = Extras::new(item.origin.clone());
    Ok(f)
}

/// Sends the request's freeform tools as function tools with one string argument, `input`,
/// for a target without freeform tools; the reply turns their calls back into
/// `custom_tool_call` items ([`input_of`]). Each tool is named in `kaeso-adapted`.
pub(crate) fn as_functions(d: &mut Draft<'_>, target: DialectId) -> Result<(), KppError> {
    let r = d.get();
    if !needs_functions(r) {
        return Ok(());
    }
    let mut tools = Vec::with_capacity(r.tools.len());
    let mut adapted = Vec::new();
    for (i, tool) in r.tools.iter().enumerate() {
        match tool {
            ToolDef::Unknown(item) if is_custom(item) => {
                let f = as_function(item, &format!("tools[{i}]"), target)?;
                // Tools an `additional_tools` item brought along are named with their item.
                adapted.extend(own_path(d.original(), &f.name));
                tools.push(ToolDef::Function(f));
            }
            other => tools.push(other.clone()),
        }
    }
    let choice = match &r.tool_choice {
        Some(ToolChoice::Unknown(item)) if is_custom(item) => {
            let only_type_and_name = entries_of(item.raw.as_raw())
                .is_some_and(|e| e.iter().all(|(k, _)| k == "type" || k == "name"));
            let named = serde_json::from_str::<CustomChoice>(item.raw.get())
                .ok()
                .filter(|_| only_type_and_name);
            match named {
                Some(c) => Some(Some(ToolChoice::Tool(c.name))),
                None => {
                    return Err(foreign(
                        "tool_choice `custom`".to_owned(),
                        &item.origin,
                        target,
                        "tool_choice",
                        "Use `auto`, `none`, `required` or a single named tool instead.",
                    ));
                }
            }
        }
        _ => None,
    };
    let out = d.edit();
    out.tools = tools;
    if let Some(choice) = choice {
        out.tool_choice = choice;
    }
    for path in adapted {
        d.adapt(path);
    }
    Ok(())
}

/// The input of a freeform tool's call, from the arguments of the function call a model made
/// in its place: the `input` string, or the arguments as written when they hold no such string.
pub(crate) fn input_of(arguments: &str) -> String {
    match serde_json::from_str::<Value>(arguments) {
        Ok(Value::Object(map)) => match map.get(INPUT) {
            Some(Value::String(s)) if map.len() == 1 => s.clone(),
            _ => arguments.to_owned(),
        },
        Ok(Value::String(s)) => s,
        _ => arguments.to_owned(),
    }
}
