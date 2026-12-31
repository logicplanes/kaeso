use kaeso_kpp::{
    Block, Extras, FunctionTool, KppError, Message, RawItem, RawJson, ToolCallBlock, ToolDef,
    ToolResultBlock,
};
use serde::Deserialize;
use serde_json::value::RawValue;

use super::DIALECT;
use super::carried::tool_names;
use super::namespaces::own_path;
use super::node::Node;
use crate::adapt::Draft;
use crate::wire::{field_of, type_tag};

/// OpenAI's `tool_search` tool, which finds tools that a request leaves out. With `execution:
/// "client"`, as Codex sends it, the app searches and returns the tools it found in the
/// conversation; otherwise OpenAI does, among the request's tools with `defer_loading`.
pub(crate) const TOOL_SEARCH: &str = "tool_search";
pub(super) const CALL: &str = "tool_search_call";
pub(super) const OUTPUT: &str = "tool_search_output";
pub(super) const DEFER: &str = "defer_loading";

const CLIENT: &str = "client";

#[derive(Deserialize)]
struct SearchTool {
    #[serde(default)]
    execution: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    parameters: Option<Box<RawValue>>,
}

#[derive(Deserialize)]
struct SearchCall {
    call_id: String,
    #[serde(default)]
    arguments: Option<Box<RawValue>>,
}

#[derive(Deserialize)]
struct SearchOutput {
    call_id: String,
    #[serde(default)]
    tools: Vec<Box<RawValue>>,
}

fn is_search(tool: &RawValue) -> bool {
    type_tag(tool).ok().flatten().as_deref() == Some(TOOL_SEARCH)
}

/// Whether `tool` is a tool search that the app runs.
pub(super) fn by_app(tool: &RawValue) -> bool {
    is_search(tool)
        && serde_json::from_str::<SearchTool>(tool.get())
            .is_ok_and(|s| s.execution.as_deref() == Some(CLIENT))
}

/// Whether the app runs a tool search for the model that is offered `tools`.
pub(super) fn offered_among(tools: &[ToolDef]) -> bool {
    tools.iter().any(|t| {
        matches!(t, ToolDef::Unknown(item)
            if item.origin.is(DIALECT) && by_app(item.raw.as_raw()))
    })
}

/// Whether an item of a tool search has the id that joins a call to its output. A search OpenAI
/// ran has none.
pub(super) fn answers_a_call(item: &RawItem) -> bool {
    field_of(item.raw.as_raw(), "call_id").is_some_and(|id| id.get() != "null")
}

pub(super) fn call(item: &RawItem) -> Option<Block> {
    let c = item.raw.parse::<SearchCall>().ok()?;
    let arguments = c
        .arguments
        .map_or_else(RawJson::empty_object, |a| RawJson::from(a.as_ref()));
    Some(Block::ToolCall(ToolCallBlock::new(
        c.call_id,
        TOOL_SEARCH,
        arguments,
    )))
}

/// The search's result as a model without the tool reads it: the names the found tools have among
/// the request's tools, where [`super::carried::join`] puts them.
pub(super) fn output(item: &RawItem) -> Option<Block> {
    let o = item.raw.parse::<SearchOutput>().ok()?;
    let names: Vec<String> = o.tools.iter().flat_map(|t| tool_names(t)).collect();
    let text = if names.is_empty() {
        "The search found no tools.".to_owned()
    } else {
        format!("The search found these tools:\n- {}", names.join("\n- "))
    };
    Some(Block::ToolResult(ToolResultBlock::new(
        o.call_id,
        vec![Block::text(text)],
    )))
}

fn run_by_openai(m: &Message) -> bool {
    matches!(m.blocks.as_slice(), [Block::Unknown(item)]
        if item.origin.is(DIALECT)
            && matches!(
                type_tag(item.raw.as_raw()).ok().flatten().as_deref(),
                Some(CALL | OUTPUT)
            )
            && !answers_a_call(item))
}

fn is_deferred(tool: &ToolDef) -> bool {
    matches!(tool, ToolDef::Function(f)
        if f.extras.is_from(DIALECT) && f.extras.fields.contains_key(DEFER))
}

/// Sends the app's tool search as a function tool of that name for a provider without tool
/// search; replies turn its calls back into `tool_search_call` items. Such a provider can't load
/// tools later, so it gets those with `defer_loading` at once, and no search of OpenAI's.
pub(crate) fn as_function(d: &mut Draft<'_>) -> Result<(), KppError> {
    let r = d.get();
    let search = |t: &ToolDef| {
        matches!(t, ToolDef::Unknown(item)
            if item.origin.is(DIALECT) && is_search(item.raw.as_raw()))
    };
    let done = r.messages.iter().any(run_by_openai);
    if !done && !r.tools.iter().any(|t| search(t) || is_deferred(t)) {
        return Ok(());
    }
    let own = d.original().tools.len();
    let mut tools = Vec::with_capacity(r.tools.len());
    let (mut adapted, mut left_out) = (Vec::new(), Vec::new());
    for (i, tool) in r.tools.iter().enumerate() {
        match tool {
            ToolDef::Function(f) if is_deferred(tool) => {
                let mut f = f.clone();
                f.extras.fields.shift_remove(DEFER);
                if i < own {
                    left_out.push(format!("tools[{i}].{DEFER}"));
                }
                tools.push(ToolDef::Function(f));
            }
            ToolDef::Unknown(item) if search(tool) => {
                if !by_app(item.raw.as_raw()) {
                    left_out.push(TOOL_SEARCH.to_owned());
                    continue;
                }
                let taken = r
                    .tools
                    .iter()
                    .any(|t| matches!(t, ToolDef::Function(f) if f.name == TOOL_SEARCH));
                if taken {
                    return Err(KppError::unsupported(
                        "tool_search tool",
                        "`tool_search` names a function tool and OpenAI's tool search, and only OpenAI can tell them apart. Rename the function.",
                    )
                    .with_param("tools"));
                }
                tools.push(ToolDef::Function(function(item)?));
                adapted.extend(own_path(d.original(), TOOL_SEARCH));
            }
            other => tools.push(other.clone()),
        }
    }
    if done {
        left_out.push(CALL.to_owned());
    }
    let out = d.edit();
    out.tools = tools;
    if done {
        out.messages = super::history::without(std::mem::take(&mut out.messages), run_by_openai);
    }
    for path in adapted {
        d.adapt(path);
    }
    for path in left_out {
        d.leave_out(path);
    }
    Ok(())
}

fn function(item: &RawItem) -> Result<FunctionTool, KppError> {
    let tool = item.raw.parse::<SearchTool>().map_err(|e| {
        KppError::invalid_request(format!("The `tool_search` tool can't be read: {e}."))
            .with_param("tools")
    })?;
    let parameters = tool.parameters.map(|p| RawJson::from(p.as_ref()));
    let mut f = FunctionTool::new(TOOL_SEARCH, parameters);
    f.description = tool.description;
    f.extras = Extras::new(item.origin.clone());
    Ok(f)
}

/// A `tool_search_call` output item, whose arguments are an object.
pub(super) fn call_item(call_id: &str, arguments: &str, id_status: Option<(&str, &str)>) -> Node {
    let arguments = match serde_json::from_str::<&RawValue>(arguments) {
        Ok(raw) => Node::raw_value(raw),
        Err(_) if arguments.trim().is_empty() => Node::obj(),
        Err(_) => Node::str(arguments),
    };
    let mut node = Node::obj();
    if let Some((id, _)) = id_status {
        node.insert("id", Node::str(id));
    }
    let mut node = node
        .with("type", Node::str(CALL))
        .with("call_id", Node::str(call_id));
    if let Some((_, status)) = id_status {
        node.insert("status", Node::str(status));
    }
    node.with("execution", Node::str(CLIENT))
        .with("arguments", arguments)
}
