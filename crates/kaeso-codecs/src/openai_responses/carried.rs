use std::borrow::Cow;
use std::collections::HashSet;

use kaeso_kpp::{
    Block, DialectId, GenerateRequest, KppError, Message, RawItem, RawJson, Role, ToolDef,
};
use serde::Deserialize;
use serde_json::value::RawValue;

use super::DIALECT;
use super::namespaces::{NAMESPACE, flat_name};
use super::node::Node;
use super::profile::{InputItems, ResponsesProfile};
use super::request::decode_tool;
use super::search;
use crate::adapt::Draft;
use crate::cross::HOSTED_SEARCH_TYPES;
use crate::wire::{entries_of, type_tag};

const ADDITIONAL_TOOLS: &str = "additional_tools";

/// Set on a request that sends `tools` beside `additional_tools` items, as [`sends_own_tools`] says.
pub(super) const OWN_TOOLS: &str = "own_tools";

// How Codex tells a model that another one led the conversation so far. It writes this only where
// it sends every tool in `tools`:
// https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/core/src/context/world_state/model.rs
const MODEL_SWITCH: &str = "<model_switch>";

// Codex's name for the tools outside any namespace. OpenAI returns a call to one of them without
// a namespace, and the conversation holds it so.
const NO_NAMESPACE: &str = "functions";

#[derive(Deserialize)]
struct Item {
    #[serde(default)]
    id: Option<String>,
    tools: Vec<Box<RawValue>>,
}

#[derive(Deserialize)]
struct Named {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    tools: Option<Vec<Box<RawValue>>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Brings {
    /// `additional_tools`: tools the model has from there on.
    Tools,
    /// The output of a search the app ran: the tools it found, which the model can call next.
    Found,
}

fn brings(m: &Message) -> Option<(&RawItem, Brings)> {
    let [Block::Unknown(item)] = m.blocks.as_slice() else {
        return None;
    };
    if !item.origin.is(DIALECT) {
        return None;
    }
    match type_tag(item.raw.as_raw()).ok().flatten().as_deref() {
        Some(ADDITIONAL_TOOLS) => Some((item, Brings::Tools)),
        Some(search::OUTPUT) if search::answers_a_call(item) => Some((item, Brings::Found)),
        _ => None,
    }
}

fn carried(m: &Message) -> Option<&RawItem> {
    brings(m).and_then(|(item, what)| (what == Brings::Tools).then_some(item))
}

/// Whether the conversation has `additional_tools` items.
pub(crate) fn carries_tools(r: &GenerateRequest) -> bool {
    r.messages.iter().any(|m| carried(m).is_some())
}

/// Whether the request's `tools`, an empty list too, can be all the tools its app runs now. For its
/// built-in Bedrock and Google providers Codex keeps that list in the conversation and sends at
/// most a web search beside it. In a thread that moved to another model, Codex's instructions come
/// before the former model's list, or a note on the switch after it.
pub(super) fn sends_own_tools(r: &GenerateRequest) -> bool {
    let mut lists = r.messages.iter().enumerate();
    let Some((first, _)) = lists.find(|(_, m)| carried(m).is_some()) else {
        return false;
    };
    let last = lists
        .rfind(|(_, m)| carried(m).is_some())
        .map_or(first, |(i, _)| i);
    let by_app = |t: &ToolDef| match t {
        ToolDef::Unknown(item) => type_tag(item.raw.as_raw())
            .ok()
            .flatten()
            .is_none_or(|ty| !HOSTED_SEARCH_TYPES.contains(&ty.as_str())),
        _ => true,
    };
    let instructs = |m: &Message| m.role == Role::System;
    let switches = |m: &Message| {
        instructs(m)
            && m.blocks
                .iter()
                .any(|b| matches!(b, Block::Text(t) if t.text.starts_with(MODEL_SWITCH)))
    };
    r.tools.iter().any(by_app)
        || !r.system.is_empty()
        || r.messages.iter().take(first).any(instructs)
        || r.messages.iter().skip(last).any(switches)
}

/// Where a tool that is not in the request's own `tools` came from.
pub(super) fn path(r: &GenerateRequest, sent_name: &str) -> Option<String> {
    let from = r.messages.iter().rev().find_map(|m| {
        let (item, what) = brings(m)?;
        let named = read(item)
            .ok()?
            .tools
            .iter()
            .any(|t| tool_names(t).iter().any(|n| n == sent_name));
        named.then_some(match what {
            Brings::Tools => ADDITIONAL_TOOLS,
            Brings::Found => search::OUTPUT,
        })
    })?;
    Some(format!("input.{from}.{sent_name}"))
}

fn read(item: &RawItem) -> Result<Item, KppError> {
    item.raw.parse::<Item>().map_err(|e| {
        let ty = type_tag(item.raw.as_raw()).ok().flatten();
        KppError::invalid_request(format!(
            "This `{}` input item can't be read: {e}.",
            ty.unwrap_or_default()
        ))
        .with_param("input")
    })
}

fn named(tool: &RawValue) -> Named {
    serde_json::from_str(tool.get()).unwrap_or(Named {
        name: None,
        description: None,
        tools: None,
    })
}

fn is_namespace(tool: &RawValue) -> bool {
    type_tag(tool).ok().flatten().as_deref() == Some(NAMESPACE)
}

// What a tool is told apart by: its name, or the type of a hosted tool, which has none.
fn key(tool: &RawValue) -> String {
    named(tool)
        .name
        .or_else(|| type_tag(tool).ok().flatten())
        .unwrap_or_default()
}

/// The names a provider without namespaces gets for `tool` and the tools in it.
pub(super) fn tool_names(tool: &RawValue) -> Vec<String> {
    if !is_namespace(tool) {
        return vec![key(tool)];
    }
    let ns = named(tool);
    let group = ns.name.unwrap_or_default();
    ns.tools
        .iter()
        .flatten()
        .map(|member| member_name(&group, &key(member)))
        .collect()
}

fn member_name(group: &str, own: &str) -> String {
    if group == NO_NAMESPACE {
        own.to_owned()
    } else {
        flat_name(group, own)
    }
}

fn own_names(tools: &[ToolDef]) -> HashSet<String> {
    let mut names = HashSet::new();
    for tool in tools {
        match tool {
            ToolDef::Function(f) => {
                names.insert(f.name.clone());
            }
            ToolDef::Unknown(item) if is_namespace(item.raw.as_raw()) => {
                let ns = named(item.raw.as_raw());
                let group = ns.name.unwrap_or_default();
                for member in ns.tools.iter().flatten() {
                    let own = key(member);
                    if group == NO_NAMESPACE {
                        names.insert(own.clone());
                    }
                    names.insert(flat_name(&group, &own));
                }
            }
            ToolDef::Unknown(item) => {
                names.insert(key(item.raw.as_raw()));
            }
            _ => {}
        }
    }
    names
}

fn rebuilt(tool: &RawValue, field: &str, value: Node) -> Result<RawJson, KppError> {
    let mut node = Node::obj();
    for (k, v) in entries_of(tool).unwrap_or_default() {
        node.insert(&k, Node::raw_value(v));
    }
    node.insert(field, value);
    RawJson::from_serialize(&node).map_err(|e| {
        KppError::invalid_request(format!("An `additional_tools` tool cannot be sent: {e}."))
            .with_param("input")
    })
}

// A tool of the default namespace as the tool it is. The namespace's own description goes on its
// first tool, as for a namespace that is sent flat.
fn freed(member: &RawValue, group: Option<&str>) -> Result<RawJson, KppError> {
    let Some(group) = group.filter(|g| !g.trim().is_empty()) else {
        return Ok(RawJson::from(member));
    };
    let description = match named(member).description {
        Some(own) => format!("{group}\n\n{own}"),
        None => group.to_owned(),
    };
    rebuilt(member, "description", Node::str(description))
}

// The tools of one item that no later item and no tool of the request replaces.
fn still_offered(item: &RawItem, taken: &mut HashSet<String>) -> Result<Vec<ToolDef>, KppError> {
    let mut out = Vec::new();
    for tool in read(item)?.tools {
        if !is_namespace(&tool) {
            if taken.insert(key(&tool)) {
                out.push(decode_tool(&tool, &item.origin));
            }
            continue;
        }
        let ns = named(&tool);
        let group = ns.name.unwrap_or_default();
        let members = ns.tools.unwrap_or_default();
        let bare = group == NO_NAMESPACE;
        let kept: Vec<&RawValue> = members
            .iter()
            .map(AsRef::as_ref)
            .filter(|member| taken.insert(member_name(&group, &key(member))))
            .collect();
        if bare {
            let mut description = ns.description.as_deref();
            for member in kept {
                let raw = freed(member, description.take())?;
                out.push(decode_tool(raw.as_raw(), &item.origin));
            }
        } else if kept.len() == members.len() {
            out.push(decode_tool(&tool, &item.origin));
        } else if !kept.is_empty() {
            let members = Node::Arr(kept.into_iter().map(Node::raw_value).collect());
            let raw = rebuilt(&tool, "tools", members)?;
            out.push(decode_tool(raw.as_raw(), &item.origin));
        }
    }
    Ok(out)
}

// Codex sends its tools either in `tools` or, for some models, all of them in an item, which it
// keeps in the conversation: with both, the thread has moved to another model, `tools` is all that
// Codex runs now, and an item with its default namespace is the former model's list. Other apps
// add tools to those in `tools`. [`sends_own_tools`] has the exception.
fn replaced(r: &GenerateRequest, items: &[&RawItem]) -> Result<bool, KppError> {
    if !r.extras.form_flag(DIALECT, OWN_TOOLS) {
        return Ok(false);
    }
    for item in items {
        let from_codex = read(item)?
            .tools
            .iter()
            .any(|t| is_namespace(t) && key(t) == NO_NAMESPACE);
        if from_codex {
            return Ok(true);
        }
    }
    Ok(false)
}

// The items whose tools join the request's own, in the conversation's order, and whether its
// `additional_tools` items are the former model's list. A search's tools join only where the model
// can search: without `tool_search`, Codex lists every tool it runs in `tools`.
fn joining(r: &GenerateRequest) -> Result<(Vec<&RawItem>, bool), KppError> {
    let mut brought: Vec<(&RawItem, Brings)> = r.messages.iter().filter_map(brings).collect();
    if brought.is_empty() {
        return Ok((Vec::new(), false));
    }
    let lists: Vec<&RawItem> = brought
        .iter()
        .filter_map(|(item, what)| (*what == Brings::Tools).then_some(*item))
        .collect();
    let replaced = replaced(r, &lists)?;
    let mut searches = search::offered_among(&r.tools);
    if !searches && !replaced {
        for item in &lists {
            searches |= read(item)?.tools.iter().any(|t| search::by_app(t));
        }
    }
    brought.retain(|(_, what)| match what {
        Brings::Tools => !replaced,
        Brings::Found => searches,
    });
    let items = brought.into_iter().map(|(item, _)| item).collect();
    Ok((items, replaced))
}

/// The tools a provider that doesn't read `additional_tools` and `tool_search_output` items is
/// offered: the request's own and those of the items, each name once. The request's own
/// definition comes before an item's, and a later item's before an earlier one's.
pub(crate) fn offered(r: &GenerateRequest) -> Result<Cow<'_, [ToolDef]>, KppError> {
    let (items, _) = joining(r)?;
    if items.is_empty() {
        return Ok(Cow::Borrowed(&r.tools));
    }
    let mut taken = own_names(&r.tools);
    let mut lists = Vec::with_capacity(items.len());
    for item in items.iter().rev() {
        lists.push(still_offered(item, &mut taken)?);
    }
    let mut tools = r.tools.clone();
    tools.extend(lists.into_iter().rev().flatten());
    Ok(Cow::Owned(tools))
}

/// Whether the model is offered tools that the conversation brings along in `additional_tools`
/// items.
pub fn offers_carried_tools(r: &GenerateRequest) -> bool {
    carries_tools(r) && offered(r).is_ok_and(|tools| tools.len() > r.tools.len())
}

/// Whether a provider in this format reads `additional_tools` items itself.
pub(crate) fn reads_items(target: DialectId, profile: &ResponsesProfile) -> bool {
    target == DIALECT && profile.input_items == InputItems::AsSent
}

/// The tools a provider in the format `target` finds in the request's `tools`, with those Kaeso
/// moves there from `additional_tools` items.
pub fn sent_tools<'a>(
    r: &'a GenerateRequest,
    target: DialectId,
    profile: &ResponsesProfile,
) -> Cow<'a, [ToolDef]> {
    if reads_items(target, profile) {
        return Cow::Borrowed(&r.tools);
    }
    // An item that can't be read is refused before the request goes out.
    offered(r).unwrap_or(Cow::Borrowed(&r.tools))
}

/// Takes `additional_tools` items out of the conversation for a provider that doesn't read them,
/// and moves the tools it is still to be offered into the request's `tools`, with those the app's
/// searches found.
pub(crate) fn join(d: &mut Draft<'_>) -> Result<(), KppError> {
    let r = d.get();
    let (items, replaced) = joining(r)?;
    let mut names = Vec::new();
    for (i, m) in r.messages.iter().enumerate() {
        if let Some(item) = carried(m) {
            let id = read(item)?.id.unwrap_or_else(|| format!("at {i}"));
            names.push(format!("additional tools {id}"));
        }
    }
    if items.is_empty() && names.is_empty() {
        return Ok(());
    }
    let tools = offered(r)?.into_owned();
    let carries = !names.is_empty();
    let r = d.edit();
    r.tools = tools;
    if carries {
        r.messages =
            super::history::without(std::mem::take(&mut r.messages), |m| carried(m).is_some());
    }
    if replaced {
        d.leave_out(ADDITIONAL_TOOLS.to_owned());
        return Ok(());
    }
    for name in names {
        d.adapt(name);
    }
    Ok(())
}
