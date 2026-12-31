use std::collections::HashSet;

use kaeso_kpp::{Block, DialectId, GenerateRequest, KppError, RawItem, Request, ToolDef};
use serde::Deserialize;
use serde_json::value::RawValue;

use super::DIALECT;
use super::freeform::{CUSTOM, as_function, is_custom};
use super::node::Node;
use super::parts::function_call_item;
use super::request::decode_tool;
use super::search::{self, DEFER, TOOL_SEARCH, by_app};
use crate::adapt::Draft;
use crate::cross::foreign;
use crate::wire::{entries_of, type_tag};

pub(crate) const NAMESPACE: &str = "namespace";

#[derive(Deserialize)]
struct NamespaceTool {
    name: String,
    #[serde(default)]
    description: Option<String>,
    tools: Vec<Box<RawValue>>,
}

#[derive(Deserialize)]
struct Named {
    name: String,
}

pub(crate) fn flat_name(namespace: &str, name: &str) -> String {
    format!("{namespace}__{name}")
}

fn is_namespace(item: &RawItem) -> bool {
    item.origin.is(DIALECT)
        && type_tag(item.raw.as_raw()).ok().flatten().as_deref() == Some(NAMESPACE)
}

fn namespace_tool(item: &RawItem) -> Option<NamespaceTool> {
    is_namespace(item)
        .then(|| serde_json::from_str(item.raw.get()).ok())
        .flatten()
}

const REMOVE: &str =
    "Remove it, or send the request to a model served through its original format.";

// The namespace's tools as function tools with flat names. The names of those that were freeform
// tools go to `freeform`.
fn flatten_tool(
    item: &RawItem,
    path: &str,
    target: DialectId,
    freeform: &mut Vec<String>,
) -> Result<Vec<ToolDef>, KppError> {
    let refuse = |feature: String, at: &str| foreign(feature, &item.origin, target, at, REMOVE);
    let unknown = entries_of(item.raw.as_raw())
        .unwrap_or_default()
        .into_iter()
        .find(|(k, _)| !matches!(k.as_ref(), "type" | "name" | "description" | "tools"));
    if let Some((key, _)) = unknown {
        return Err(refuse(format!("{path}.{key}"), &format!("{path}.{key}")));
    }
    let ns = namespace_tool(item).ok_or_else(|| refuse("namespace tool".to_owned(), path))?;
    // The namespace's description goes on its first tool only: repeated on every tool, it
    // multiplies the prompt by the size of MCP servers with hundreds of tools.
    let mut group = ns.description.as_deref();
    let mut out = Vec::with_capacity(ns.tools.len());
    for (j, raw) in ns.tools.iter().enumerate() {
        let at = format!("{path}.tools[{j}]");
        let mut custom = false;
        let mut f = match decode_tool(raw, &item.origin) {
            ToolDef::Function(f) => f,
            ToolDef::Unknown(tool) if is_custom(&tool) => {
                custom = true;
                as_function(&tool, &at, target)?
            }
            _ => {
                let ty = type_tag(raw).ok().flatten();
                let ty = ty.as_deref().unwrap_or("unknown");
                return Err(refuse(format!("{ty} tool in a namespace"), &at));
            }
        };
        // Without tool search, a provider gets every tool at once.
        f.extras.fields.shift_remove(DEFER);
        if let Some(key) = f.extras.fields.keys().next() {
            return Err(refuse(format!("{at}.{key}"), &format!("{at}.{key}")));
        }
        f.name = flat_name(&ns.name, &f.name);
        f.description = match (group.take(), f.description.take()) {
            (Some(group), Some(own)) => Some(format!("{group}\n\n{own}")),
            (Some(group), None) => Some(group.to_owned()),
            (None, own) => own,
        };
        if custom {
            freeform.push(f.name.clone());
        }
        out.push(ToolDef::Function(f));
    }
    Ok(out)
}

/// Where the app defined the tool sent as `sent_name`.
pub(crate) fn app_path(r: &GenerateRequest, sent_name: &str) -> Option<String> {
    own_path(r, sent_name).or_else(|| super::carried::path(r, sent_name))
}

/// As [`app_path`], for a tool in the request's own `tools`.
pub(super) fn own_path(r: &GenerateRequest, sent_name: &str) -> Option<String> {
    r.tools.iter().enumerate().find_map(|(i, tool)| match tool {
        ToolDef::Function(f) if f.name == sent_name => Some(format!("tools[{i}]")),
        ToolDef::Unknown(item) if is_custom(item) => serde_json::from_str::<Named>(item.raw.get())
            .is_ok_and(|own| own.name == sent_name)
            .then(|| format!("tools[{i}]")),
        ToolDef::Unknown(item) if sent_name == TOOL_SEARCH && by_app(item.raw.as_raw()) => {
            Some(format!("tools[{i}]"))
        }
        ToolDef::Unknown(item) => {
            let ns = namespace_tool(item)?;
            ns.tools.iter().enumerate().find_map(|(j, child)| {
                let own = serde_json::from_str::<Named>(child.get()).ok()?;
                (flat_name(&ns.name, &own.name) == sent_name)
                    .then(|| format!("tools[{i}].tools[{j}]"))
            })
        }
        _ => None,
    })
}

fn call_namespace(call: &kaeso_kpp::ToolCallBlock) -> Option<String> {
    if !call.extras.is_from(DIALECT) {
        return None;
    }
    call.extras.fields.get(NAMESPACE)?.parse::<String>().ok()
}

fn needs_flattening(r: &GenerateRequest) -> bool {
    let tools = r
        .tools
        .iter()
        .any(|t| matches!(t, ToolDef::Unknown(item) if is_namespace(item)));
    tools
        || r.messages.iter().any(|m| {
            m.blocks
                .iter()
                .any(|b| matches!(b, Block::ToolCall(c) if call_namespace(c).is_some()))
        })
}

pub(crate) fn flatten(d: &mut Draft<'_>, target: DialectId) -> Result<(), KppError> {
    let r = d.get();
    if !needs_flattening(r) {
        return Ok(());
    }
    let mut tools = Vec::with_capacity(r.tools.len());
    let mut flattened = HashSet::new();
    let mut freeform = Vec::new();
    for (i, tool) in r.tools.iter().enumerate() {
        match tool {
            ToolDef::Unknown(item) if is_namespace(item) => {
                for t in flatten_tool(item, &format!("tools[{i}]"), target, &mut freeform)? {
                    if let ToolDef::Function(f) = &t {
                        flattened.insert(f.name.clone());
                    }
                    tools.push((i, t));
                }
            }
            other => tools.push((i, other.clone())),
        }
    }
    let mut seen = HashSet::new();
    for (i, t) in &tools {
        if let ToolDef::Function(f) = t
            && !seen.insert(f.name.as_str())
            && flattened.contains(&f.name)
        {
            return Err(KppError::unsupported(
                "namespace tool",
                format!(
                    "`{}` names a function tool and a tool in a namespace, and {} has no namespaces. Rename one of them.",
                    f.name,
                    target.display_name()
                ),
            )
            .with_param(format!("tools[{i}]")));
        }
    }
    let out = d.edit();
    out.tools = tools.into_iter().map(|(_, t)| t).collect();
    for m in &mut out.messages {
        for b in &mut m.blocks {
            if let Block::ToolCall(c) = b
                && let Some(ns) = call_namespace(c)
            {
                c.name = flat_name(&ns, &c.name);
                c.extras.fields.shift_remove(NAMESPACE);
            }
        }
    }
    // Tools an `additional_tools` item brought along are named with their item.
    let adapted: Vec<String> = freeform
        .iter()
        .filter_map(|name| own_path(d.original(), name))
        .collect();
    for path in adapted {
        d.adapt(path);
    }
    Ok(())
}

fn generate(req: Option<&Request>) -> Option<&GenerateRequest> {
    match req {
        Some(Request::Generate(r) | Request::CountTokens(r)) => Some(r),
        _ => None,
    }
}

/// The app's names for the tool calls a reply carries: flattened namespace tools, and what a
/// target got as function tools, freeform tools ([`super::freeform`]) and the app's tool search
/// ([`super::search`]).
#[derive(Clone, Debug, Default)]
pub(crate) struct Namespaces {
    flat: Vec<(String, String, String)>,
    freeform: Vec<String>,
    searches: bool,
}

impl Namespaces {
    /// Whether a reply's calls may need the app's names back: always for namespace tools, and
    /// for freeform tools and a tool search when the target got them as function tools.
    pub(crate) fn renames_calls(&self, target_takes_custom_tools: bool) -> bool {
        !self.flat.is_empty()
            || ((self.searches || !self.freeform.is_empty()) && !target_takes_custom_tools)
    }

    pub(crate) fn of(req: Option<&Request>) -> Namespaces {
        // An item that can't be read was refused before the request went out.
        generate(req).map_or_else(Namespaces::default, |r| match super::carried::offered(r) {
            Ok(tools) => Namespaces::among(&tools),
            Err(_) => Namespaces::among(&r.tools),
        })
    }

    /// The names in a request to a provider that reads `additional_tools` items itself and calls
    /// their tools by the app's names.
    pub(crate) fn without_carried(req: Option<&Request>) -> Namespaces {
        generate(req).map_or_else(Namespaces::default, |r| Namespaces::among(&r.tools))
    }

    fn among(tools: &[ToolDef]) -> Namespaces {
        let mut flat = Vec::new();
        let mut freeform = super::freeform::names(tools);
        for t in tools {
            let ToolDef::Unknown(item) = t else { continue };
            let Some(ns) = namespace_tool(item) else {
                continue;
            };
            for child in &ns.tools {
                if let Ok(c) = serde_json::from_str::<Named>(child.get()) {
                    let sent = flat_name(&ns.name, &c.name);
                    if type_tag(child).ok().flatten().as_deref() == Some(CUSTOM) {
                        freeform.push(sent.clone());
                    }
                    flat.push((sent, ns.name.clone(), c.name));
                }
            }
        }
        Namespaces {
            flat,
            freeform,
            searches: search::offered_among(tools),
        }
    }

    pub(crate) fn split(&self, name: &str) -> Option<(&str, &str)> {
        self.flat
            .iter()
            .find(|(flat, _, _)| flat == name)
            .map(|(_, ns, own)| (ns.as_str(), own.as_str()))
    }

    /// Whether a call with this name answers one of the app's freeform tools.
    pub(crate) fn is_freeform(&self, name: &str) -> bool {
        self.freeform.iter().any(|n| n == name)
    }

    /// Whether a call with this name runs the app's tool search.
    pub(crate) fn is_search(&self, name: &str) -> bool {
        self.searches && name == TOOL_SEARCH
    }

    /// Whether the app gets a call with this name whole, and no function call's argument deltas.
    pub(super) fn sent_whole(&self, name: &str) -> bool {
        self.is_freeform(name) || self.is_search(name)
    }

    /// The prefix of the item id for a call with this name.
    pub(super) fn id_prefix(&self, name: &str) -> &'static str {
        if self.is_freeform(name) {
            "ctc"
        } else if self.is_search(name) {
            "tsc"
        } else {
            "fc"
        }
    }

    pub(super) fn call_item(
        &self,
        call_id: &str,
        name: &str,
        arguments: &str,
        id_status: Option<(&str, &str)>,
    ) -> Node {
        if self.is_search(name) {
            return search::call_item(call_id, arguments, id_status);
        }
        let (namespace, own) = match self.split(name) {
            Some((ns, own)) => (Some(ns), own),
            None => (None, name),
        };
        let item = if self.is_freeform(name) {
            let input = super::freeform::input_of(arguments);
            custom_call_item(call_id, own, &input, id_status.map(|(id, _)| id))
        } else {
            function_call_item(call_id, own, arguments, id_status)
        };
        match namespace {
            Some(ns) => item.with(NAMESPACE, Node::str(ns)),
            None => item,
        }
    }
}

/// A `custom_tool_call` output item (`ResponseCustomToolCall` in the OpenAI SDKs), which has
/// no `status`.
pub(super) fn custom_call_item(call_id: &str, name: &str, input: &str, id: Option<&str>) -> Node {
    let mut node = Node::obj();
    if let Some(id) = id {
        node.insert("id", Node::str(id));
    }
    node.with("type", Node::str("custom_tool_call"))
        .with("call_id", Node::str(call_id))
        .with("name", Node::str(name))
        .with("input", Node::str(input))
}
