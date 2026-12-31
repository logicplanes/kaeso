use std::collections::{HashMap, HashSet};

use kaeso_kpp::{
    Block, Extras, KppError, Message, Origin, RawItem, RawJson, Role, ToolCallBlock,
    ToolResultBlock,
};
use serde::Deserialize;
use serde_json::value::RawValue;
use serde_json::{Value, json};

use super::DIALECT;
use super::input::{EMPTY_AT, RAW_ITEM};
use super::namespaces::flat_name;
use super::overrides::{CANON, SET};
use super::parts::{TextKind, decode_function_call_output, decode_parts, is_content};
use super::search;
use super::server_items::{self, Reads};
use crate::adapt::Draft;
use crate::cross::reasoning_replayable;
use crate::wire::{StringOr, entries_of, field_of, type_tag};

pub(crate) const LOCAL_SHELL: &str = "local_shell";

#[derive(Deserialize)]
struct CustomCall {
    call_id: String,
    name: String,
    input: String,
    #[serde(default)]
    namespace: Option<String>,
}

#[derive(Deserialize)]
struct ShellCall {
    #[serde(default)]
    call_id: Option<String>,
    #[serde(default)]
    id: Option<String>,
    action: Box<RawValue>,
}

#[derive(Deserialize)]
struct ShellOutput {
    id: String,
    output: String,
}

fn is_convertible(item: &RawItem) -> bool {
    item.origin.is(DIALECT)
        && type_tag(item.raw.as_raw()).ok().flatten().is_some_and(|t| {
            matches!(
                t.as_str(),
                "custom_tool_call"
                    | "custom_tool_call_output"
                    | "local_shell_call"
                    | "local_shell_call_output"
                    | search::CALL
                    | search::OUTPUT
            )
        })
}

fn converted(item: &RawItem) -> Result<Option<Block>, KppError> {
    let raw = item.raw.as_raw();
    let ty = type_tag(raw).ok().flatten();
    Ok(match ty.as_deref() {
        Some("custom_tool_call") => match item.raw.parse::<CustomCall>() {
            Ok(c) => {
                let name = match &c.namespace {
                    Some(ns) => flat_name(ns, &c.name),
                    None => c.name,
                };
                let args = RawJson::from_serialize(&json!({ "input": c.input })).map_err(|e| {
                    KppError::invalid_request(format!("`custom_tool_call` cannot be sent: {e}."))
                })?;
                Some(Block::ToolCall(ToolCallBlock::new(c.call_id, name, args)))
            }
            Err(_) => None,
        },
        Some("custom_tool_call_output") => {
            decode_function_call_output(raw, &item.origin).map(|mut result| {
                result.extras.fields.shift_remove(TOOL_NAME);
                Block::ToolResult(result)
            })
        }
        // Codex answers a call without a `call_id` under the item's `id`.
        Some("local_shell_call") => item.raw.parse::<ShellCall>().ok().and_then(|c| {
            Some(Block::ToolCall(ToolCallBlock::new(
                c.call_id.or(c.id)?,
                LOCAL_SHELL,
                RawJson::from(c.action.as_ref()),
            )))
        }),
        Some("local_shell_call_output") => item
            .raw
            .parse::<ShellOutput>()
            .ok()
            .map(|o| Block::ToolResult(ToolResultBlock::new(o.id, vec![Block::text(o.output)]))),
        Some(search::CALL) => search::call(item),
        Some(search::OUTPUT) => search::output(item),
        _ => None,
    })
}

pub(crate) fn as_function_calls(d: &mut Draft<'_>) -> Result<(), KppError> {
    let any = d.get().messages.iter().any(|m| {
        m.blocks
            .iter()
            .any(|b| matches!(b, Block::Unknown(item) if is_convertible(item)))
    });
    if !any {
        return Ok(());
    }
    let out = d.edit();
    let mut joins = vec![false; out.messages.len()];
    for (m, join) in out.messages.iter_mut().zip(joins.iter_mut()) {
        for block in &mut m.blocks {
            if let Block::Unknown(item) = block
                && is_convertible(item)
                && let Some(b) = converted(item)?
            {
                *block = b;
                *join = true;
            }
        }
        if *join {
            m.extras.form.shift_remove(RAW_ITEM);
        }
    }
    // The decoder gave each unknown item a message of its own; Chat Completions refuses tool
    // messages that don't follow their calls directly, and Anthropic wants one user turn of results.
    let messages = std::mem::take(&mut out.messages);
    let mut last_joins = false;
    for (m, join) in messages.into_iter().zip(joins) {
        match out.messages.last_mut() {
            Some(prev) if prev.role == m.role && (join || last_joins) => {
                prev.blocks.extend(m.blocks);
                last_joins = join;
            }
            _ => {
                out.messages.push(m);
                last_joins = join;
            }
        }
    }
    Ok(())
}

fn is_custom_item(item: &RawItem) -> bool {
    matches!(
        item_type(item).as_deref(),
        Some("custom_tool_call" | "custom_tool_call_output" | search::CALL | search::OUTPUT)
    )
}

// What a `custom_tool_call` carries that its function call holds elsewhere or doesn't take: the
// arguments hold `input`, and `id` and `status` describe the custom item.
const CUSTOM_CALL_KEYS: &[&str] = &["type", "id", "status", "call_id", "name", "input"];

fn as_function_call(item: &RawItem) -> Result<Option<Block>, KppError> {
    let Ok(c) = item.raw.parse::<CustomCall>() else {
        return Ok(None);
    };
    let args = RawJson::from_serialize(&json!({ "input": c.input })).map_err(|e| {
        KppError::invalid_request(format!("`custom_tool_call` cannot be sent: {e}."))
    })?;
    let mut call = ToolCallBlock::new(c.call_id, c.name, args);
    call.extras = Extras::new(item.origin.clone());
    for (key, value) in entries_of(item.raw.as_raw()).unwrap_or_default() {
        if !CUSTOM_CALL_KEYS.contains(&key.as_ref()) {
            call.extras
                .fields
                .insert(key.into_owned(), RawJson::from(value));
        }
    }
    Ok(Some(Block::ToolCall(call)))
}

// Codex names the tool on some outputs of a freeform call; the call names it as well.
const TOOL_NAME: &str = "name";

// A converted output is a `function_call_output`; the type and id it was read with name the
// custom item.
fn as_function_call_output(item: &RawItem) -> Option<Block> {
    let mut result = decode_function_call_output(item.raw.as_raw(), &item.origin)?;
    result.extras.fields.shift_remove(TOOL_NAME);
    for map in [SET, CANON] {
        if let Some(Value::Object(m)) = result.extras.form.get_mut(map) {
            m.remove("type");
            m.remove("id");
            if m.is_empty() {
                result.extras.form.shift_remove(map);
            }
        }
    }
    Some(Block::ToolResult(result))
}

/// For a Responses provider without freeform tools, which gets them as function tools: Codex's
/// `custom_tool_call` and `custom_tool_call_output` items become `function_call` and
/// `function_call_output` items, so the conversation calls the function the request declares.
/// Each item stays where it was, and replies turn the calls back into `custom_tool_call` items.
/// The items of an app's tool search go the same way ([`super::search`]).
pub(crate) fn custom_calls_as_function_calls(d: &mut Draft<'_>) -> Result<(), KppError> {
    let any = d.get().messages.iter().any(|m| {
        m.blocks
            .iter()
            .any(|b| matches!(b, Block::Unknown(item) if is_custom_item(item)))
    });
    if !any {
        return Ok(());
    }
    for m in &mut d.edit().messages {
        let mut changed = false;
        for block in &mut m.blocks {
            let Block::Unknown(item) = block else {
                continue;
            };
            let converted = match item_type(item).as_deref() {
                Some("custom_tool_call") => as_function_call(item)?,
                Some("custom_tool_call_output") => as_function_call_output(item),
                Some(search::CALL) => search::call(item),
                Some(search::OUTPUT) => search::output(item),
                _ => None,
            };
            if let Some(b) = converted {
                *block = b;
                changed = true;
            }
        }
        if changed {
            m.extras.form.shift_remove(RAW_ITEM);
        }
    }
    Ok(())
}

const AGENT_MESSAGE: &str = "agent_message";

// Codex's subagents talk through `agent_message` input items: a task from the root agent to a
// subagent, and each agent's messages to the others. Only OpenAI reads them.
#[derive(Deserialize)]
struct AgentMessage {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    author: Option<String>,
    #[serde(default)]
    recipient: Option<String>,
    #[serde(default)]
    content: Vec<AgentPart>,
}

#[derive(Deserialize)]
struct AgentPart {
    #[serde(rename = "type")]
    ty: String,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    encrypted_content: Option<String>,
}

// Codex's own first lines of an agent message.
const HEADER: &str = "Message Type:";
const NEW_TASK: &str = "Message Type: NEW_TASK";

impl AgentMessage {
    fn read(item: &RawItem) -> Result<Self, KppError> {
        item.raw.parse::<AgentMessage>().map_err(|e| {
            KppError::invalid_request(format!(
                "A Codex `agent_message` input item can't be read: {e}."
            ))
            .with_param("input")
        })
    }

    fn between(&self) -> (&str, &str) {
        (
            self.author.as_deref().unwrap_or("another agent"),
            self.recipient.as_deref().unwrap_or("this agent"),
        )
    }

    // An agent starts work on a `NEW_TASK`; a `MESSAGE` only reaches it on the way.
    fn is_task(&self) -> bool {
        let text = self.content.iter().find_map(|p| p.text.as_deref());
        let header = text.unwrap_or_default().trim_start();
        !header.starts_with(HEADER) || header.starts_with(NEW_TASK)
    }

    // What stands for a text that OpenAI encrypted.
    fn unreadable(&self) -> String {
        let (author, recipient) = self.between();
        if self.is_task() {
            format!(
                "[This task from {author} is encrypted, and only OpenAI's models can read it, so you don't have its text. An OpenAI model has already worked on it, and the turns that follow show what came of it.]"
            )
        } else {
            // A subagent's final answer to the agent that started it is never encrypted.
            let subagent = author
                .strip_prefix(recipient)
                .is_some_and(|path| path.starts_with('/'));
            let ask = if subagent {
                format!("ask {author} to put it into its final answer, which isn't encrypted")
            } else {
                "say so in your answer".to_owned()
            };
            format!(
                "[This message from {author} is encrypted, and only OpenAI's models can read it, so you don't have its text. If you need it and the turns that follow don't show what it was about, {ask}.]"
            )
        }
    }

    fn name(&self, at: usize) -> String {
        match &self.id {
            Some(id) => format!("agent message {id}"),
            None => format!("agent message at {at}"),
        }
    }
}

pub(super) fn item_type(item: &RawItem) -> Option<String> {
    if !item.origin.is(DIALECT) {
        return None;
    }
    type_tag(item.raw.as_raw()).ok().flatten()
}

fn agent_message(m: &Message) -> Option<&RawItem> {
    match m.blocks.as_slice() {
        [Block::Unknown(item)] if item_type(item).as_deref() == Some(AGENT_MESSAGE) => Some(item),
        _ => None,
    }
}

// Codex writes the task's own text into `encrypted_content`. Real ciphertext is one unbroken
// run of base64, which no model could read anywhere but at OpenAI.
pub(super) fn looks_encrypted(s: &str) -> bool {
    s.len() >= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=' | b'-' | b'_'))
}

fn encrypted_task(provider: &str) -> KppError {
    KppError::unsupported(
        "encrypted agent message",
        format!(
            "OpenAI encrypted this subagent's task, and only OpenAI's models can read it; {provider} can't. Start the subagent on an OpenAI model. Or set `non_code_mode_only = false` under `[features.multi_agent_v2]` in Codex's `config.toml` and start a new thread, so that GPT models write tasks in plain text."
        ),
    )
    .with_param("input")
}

// Whether the model still has to work on the task at `at`, or is in the middle of it: nothing
// asks for anything new after what a model made of it.
fn is_open(messages: &[Message], at: usize) -> bool {
    let mut worked = false;
    for m in messages.iter().skip(at + 1) {
        if m.role == Role::Assistant || is_summary(m) {
            worked = true;
        } else if worked && asks(m) {
            return false;
        }
    }
    true
}

// OpenAI's summary stands for the turns it replaced.
fn is_summary(m: &Message) -> bool {
    matches!(m.blocks.as_slice(), [Block::Unknown(item)]
        if item_type(item).is_some_and(|ty| server_items::SUMMARIES.contains(&ty.as_str())))
}

fn asks(m: &Message) -> bool {
    if let Some(item) = agent_message(m) {
        return AgentMessage::read(item).is_ok_and(|a| a.is_task());
    }
    m.role == Role::User
        && !m.extras.form_flag(DIALECT, RAW_ITEM)
        && m.blocks.iter().any(|b| !matches!(b, Block::ToolResult(_)))
}

// The message's text, with what `encrypted` makes of a part that is ciphertext.
fn agent_text(
    m: &AgentMessage,
    provider: &str,
    mut encrypted: impl FnMut(&str) -> Result<String, KppError>,
) -> Result<String, KppError> {
    let mut text = String::new();
    for part in &m.content {
        match part.ty.as_str() {
            "input_text" | "output_text" | "text" => {
                text.push_str(part.text.as_deref().unwrap_or_default());
            }
            "encrypted_content" => {
                let s = part.encrypted_content.as_deref().unwrap_or_default();
                if looks_encrypted(s) {
                    text.push_str(&encrypted(s)?);
                } else {
                    text.push_str(s);
                }
            }
            other => {
                return Err(KppError::unsupported(
                    format!("agent message {other} content"),
                    format!("{provider} can't take a Codex agent message with `{other}` content."),
                )
                .with_param("input"));
            }
        }
    }
    // Codex's own header names the sender and the task; without one, say who wrote to whom.
    if !text.trim_start().starts_with(HEADER) {
        let (author, recipient) = m.between();
        text = format!("Message from {author} to {recipient}:\n\n{text}");
    }
    Ok(text)
}

/// What an item only OpenAI reads becomes for another provider.
pub(super) struct Converted {
    /// Where its message stands in the conversation.
    pub(super) at: usize,
    /// `None` where nothing takes its place.
    pub(super) message: Option<Message>,
    pub(super) note: Note,
}

/// The header that tells the app about it.
pub(super) enum Note {
    Adapted(String),
    LeftOut(String),
}

impl Note {
    fn of(name: String, lost: bool) -> Note {
        if lost {
            Note::LeftOut(name)
        } else {
            Note::Adapted(name)
        }
    }
}

// The conversation's agent messages with the role each one gets. Codex keeps the messages an agent
// received, and a forked subagent also those its parent received before the fork, so they are user
// messages. Older versions, such as 0.165, also kept what the root agent wrote to a subagent: a
// message whose author a later one is addressed to is the requesting agent's own.
fn read_agent_messages(messages: &[Message]) -> Result<Vec<(usize, AgentMessage, Role)>, KppError> {
    let mut read = Vec::new();
    let mut addressed: HashSet<String> = HashSet::new();
    for (i, m) in messages.iter().enumerate().rev() {
        let Some(item) = agent_message(m) else {
            continue;
        };
        let message = AgentMessage::read(item)?;
        let own = message
            .author
            .as_ref()
            .is_some_and(|author| addressed.contains(author));
        addressed.extend(message.recipient.clone());
        read.push((i, message, if own { Role::Assistant } else { Role::User }));
    }
    read.reverse();
    Ok(read)
}

fn agent_messages(messages: &[Message], provider: &str) -> Result<Vec<Converted>, KppError> {
    read_agent_messages(messages)?
        .into_iter()
        .map(|(i, message, role)| {
            let mut lost = false;
            let text = agent_text(&message, provider, |_| {
                if role == Role::User && message.is_task() && is_open(messages, i) {
                    return Err(encrypted_task(provider));
                }
                lost = true;
                Ok(message.unreadable())
            })?;
            Ok(Converted {
                at: i,
                message: Some(Message::new(role, vec![Block::text(text)])),
                note: Note::of(message.name(i), lost),
            })
        })
        .collect()
}

const PLAN: &str = "A ChatGPT plan";

// OpenAI takes call ids of up to 64 characters; the rest is room for a part's number.
const MAX_CALL_ID: usize = 60;

fn raw_item(role: Role, item: &Value) -> Result<Message, KppError> {
    let raw = RawJson::from_serialize(item).map_err(|e| {
        KppError::invalid_request(format!("A Codex `agent_message` cannot be sent: {e}."))
            .with_param("input")
    })?;
    let mut m = Message::new(role, vec![Block::Unknown(RawItem::new(DIALECT, raw))]);
    m.extras = Extras::new(DIALECT).with_form(RAW_ITEM, true.into());
    Ok(m)
}

/// Turns Codex's `agent_message` items into items the Responses route of a ChatGPT plan takes,
/// each where it stood, and names them. Readable text becomes a message, as for other providers.
/// OpenAI encrypts the text a model writes with Codex's `collaboration` tools and reads it only
/// in an `agent_message` or in the arguments of a call to one of those tools. So ciphertext goes
/// as the `message` of a `send_message` call, followed by the call's output and, for a message
/// this agent received, a user message with Codex's header that points to the call.
pub(super) fn agent_messages_for_plan(
    messages: &mut Vec<Message>,
) -> Result<Vec<String>, KppError> {
    let read = read_agent_messages(messages)?;
    if read.is_empty() {
        return Ok(Vec::new());
    }
    let mut names = Vec::with_capacity(read.len());
    let mut out = Vec::with_capacity(messages.len() + 2 * read.len());
    let mut read = read.into_iter().peekable();
    let mut call_ids = HashSet::new();
    for (i, m) in std::mem::take(messages).into_iter().enumerate() {
        let Some((_, message, role)) = read.next_if(|(at, _, _)| *at == i) else {
            out.push(m);
            continue;
        };
        let (author, recipient) = message.between();
        // The same history has to become the same bytes on every turn, or the prompt cache misses.
        let call_id = message
            .id
            .as_deref()
            .map(|id| format!("call_{id}"))
            .filter(|id| id.len() <= MAX_CALL_ID)
            .unwrap_or_else(|| format!("call_agent_message_{i}"));
        let mut calls = 0_usize;
        let text = agent_text(&message, PLAN, |ciphertext| {
            calls += 1;
            let mut call_id = if calls == 1 {
                call_id.clone()
            } else {
                format!("{call_id}_{calls}")
            };
            // OpenAI refuses two calls with one id, as two messages with the same id would give.
            if !call_ids.insert(call_id.clone()) {
                call_id = format!("call_agent_message_{i}_{calls}");
            }
            let arguments = json!({ "target": recipient, "message": ciphertext }).to_string();
            out.push(raw_item(
                Role::Assistant,
                &json!({
                    "type": "function_call",
                    "call_id": call_id,
                    "namespace": "collaboration",
                    "name": "send_message",
                    "arguments": arguments,
                }),
            )?);
            out.push(raw_item(
                Role::User,
                &json!({
                    "type": "function_call_output",
                    "call_id": call_id,
                    "output": "Delivered.",
                }),
            )?);
            Ok(format!(
                "The `message` of the `send_message` call above, which {author} wrote to {recipient}."
            ))
        })?;
        if calls == 0 || role == Role::User {
            out.push(Message::new(role, vec![Block::text(text)]));
        }
        names.push(message.name(i));
    }
    *messages = out;
    Ok(names)
}

// Text from outside that Codex adds to a conversation, such as a thread's goal, an approved plan
// or a hook's output: a `function_call_output` that answers no call, so it has no `call_id`.
// OpenAI's Responses API takes it; the others want the id of a call.
#[derive(Deserialize)]
struct StandaloneOutput<'a> {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(borrow)]
    output: StringOr<crate::read::Piece<'a>>,
}

fn standalone_output(m: &Message) -> Option<&RawItem> {
    let [Block::Unknown(item)] = m.blocks.as_slice() else {
        return None;
    };
    let standalone = item_type(item).as_deref() == Some("function_call_output")
        && field_of(item.raw.as_raw(), "call_id").is_none_or(|id| id.get() == "null");
    standalone.then_some(item)
}

#[derive(Deserialize)]
struct CustomOutput {
    call_id: String,
    #[serde(default)]
    name: Option<String>,
}

// What a script reports while Codex's `exec` still runs it: further `custom_tool_call_output`
// items for a call that has its output, each with the tool's name. OpenAI takes them; the others
// take one result for each call. The output without a name is the call's own.
// https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/core/src/tools/code_mode/delegate.rs
fn reports(messages: &[Message]) -> HashSet<usize> {
    let mut answers: HashMap<String, (usize, bool)> = HashMap::new();
    let mut named = Vec::new();
    for (i, m) in messages.iter().enumerate() {
        let [Block::Unknown(item)] = m.blocks.as_slice() else {
            continue;
        };
        if item_type(item).as_deref() != Some("custom_tool_call_output") {
            continue;
        }
        let Ok(output) = item.raw.parse::<CustomOutput>() else {
            continue;
        };
        let has_name = output.name.is_some();
        if has_name {
            named.push((i, output.call_id.clone()));
        }
        let answer = answers.entry(output.call_id).or_insert((i, has_name));
        if answer.1 && !has_name {
            *answer = (i, false);
        }
    }
    named
        .into_iter()
        .filter(|(i, call)| answers.get(call).is_some_and(|(at, _)| at != i))
        .map(|(i, _)| i)
        .collect()
}

const MAX_TAG_CHARS: usize = 128;

// A tag's name as Codex makes one, `untrusted_content` for a name without a character it takes.
fn tag_name(name: &str) -> String {
    let tag: String = name
        .chars()
        .map(|c| if c == ' ' { '_' } else { c })
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
        .take(MAX_TAG_CHARS)
        .collect();
    if tag.is_empty() {
        "untrusted_content".to_owned()
    } else {
        tag
    }
}

// The words Codex itself uses for a model that doesn't take these items, one user message
// `<external_goal_objective>…</external_goal_objective>`:
// https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/core/src/context/world_state/additional_context.rs
fn outside_blocks(o: StandaloneOutput<'_>, origin: &Origin) -> (Vec<Block>, bool) {
    let mut blocks = decode_parts(o.output, TextKind::Input, origin);
    let lost = server_items::without_encrypted_parts(&mut blocks);
    let tag = tag_name(o.name.as_deref().unwrap_or_default());
    let (open, close) = (format!("<external_{tag}>"), format!("</external_{tag}>"));
    match blocks.first_mut() {
        Some(Block::Text(t)) => t.text.insert_str(0, &open),
        _ => blocks.insert(0, Block::text(open)),
    }
    match blocks.last_mut() {
        Some(Block::Text(t)) => t.text.push_str(&close),
        _ => blocks.push(Block::text(close)),
    }
    (blocks, lost)
}

fn standalone_outputs(messages: &[Message]) -> Result<Vec<Converted>, KppError> {
    let mut converted = Vec::new();
    let reports = reports(messages);
    for (i, m) in messages.iter().enumerate() {
        let (item, what) = match m.blocks.as_slice() {
            [Block::Unknown(item)] if reports.contains(&i) => (
                item,
                "A further `custom_tool_call_output` input item of a call",
            ),
            _ => match standalone_output(m) {
                Some(item) => (
                    item,
                    "A `function_call_output` input item without a `call_id`",
                ),
                None => continue,
            },
        };
        let output: StandaloneOutput<'_> = serde_json::from_str(item.raw.get()).map_err(|e| {
            KppError::invalid_request(format!("{what} can't be read: {e}.")).with_param("input")
        })?;
        let id = output.id.clone().unwrap_or_else(|| format!("at {i}"));
        let (blocks, lost) = outside_blocks(output, &item.origin);
        converted.push(Converted {
            at: i,
            message: Some(Message::new(Role::User, blocks)),
            note: Note::of(format!("tool output {id}"), lost),
        });
    }
    Ok(converted)
}

enum Link {
    Call(String),
    Result(String),
}

#[derive(Deserialize)]
struct ItemIds {
    #[serde(default)]
    call_id: Option<String>,
    #[serde(default)]
    id: Option<String>,
}

fn link(block: &Block) -> Option<Link> {
    match block {
        Block::ToolCall(c) => Some(Link::Call(c.id.clone())),
        Block::ToolResult(r) => Some(Link::Result(r.call_id.clone())),
        Block::Unknown(item) => {
            let ty = item_type(item)?;
            let ids = item.raw.parse::<ItemIds>().ok()?;
            if ty.ends_with("_call") {
                ids.call_id.or(ids.id).map(Link::Call)
            } else if ty.ends_with("_output") {
                ids.call_id.or(ids.id).map(Link::Result)
            } else {
                None
            }
        }
        _ => None,
    }
}

// Whether the decoder would have read `next` into the message before it, had no item stood
// between them.
fn continues(prev: &Message, next: &Message) -> bool {
    let raw = |m: &Message| m.extras.form_flag(DIALECT, RAW_ITEM);
    prev.role == next.role
        && prev.role != Role::System
        && !raw(prev)
        && !raw(next)
        && !next.extras.form.contains_key(EMPTY_AT)
        && (next.extras.is_empty()
            || (prev.extras.is_empty() && !prev.blocks.iter().any(is_content)))
}

fn rejoin(prev: &mut Message, next: Message) {
    prev.blocks.extend(next.blocks);
    if prev.extras.is_empty() {
        prev.extras = next.extras;
    }
}

/// The conversation without the items `leaves` names, as the decoder would have read it without
/// them.
pub(super) fn without(messages: Vec<Message>, leaves: impl Fn(&Message) -> bool) -> Vec<Message> {
    let mut out: Vec<Message> = Vec::with_capacity(messages.len());
    let mut parted = false;
    for m in messages {
        if leaves(&m) {
            parted = true;
            continue;
        }
        match out.last_mut() {
            Some(prev) if parted && continues(prev, &m) => rejoin(prev, m),
            _ => out.push(m),
        }
        parted = false;
    }
    out
}

// What stands in a user's message after its last result: what the user says next.
fn after_results(m: &mut Message) -> Option<Message> {
    let end = 1 + m
        .blocks
        .iter()
        .rposition(|b| matches!(b, Block::ToolResult(_)))?;
    if end == m.blocks.len() || m.extras.form.contains_key(EMPTY_AT) {
        return None;
    }
    let mut rest = Message::new(m.role, m.blocks.split_off(end));
    rest.extras = std::mem::take(&mut m.extras);
    Some(rest)
}

#[derive(Default)]
struct Placing {
    out: Vec<Message>,
    // The calls whose results are still to come, and where in `out` the first of them stands.
    open: HashSet<String>,
    first_open: usize,
    held: Vec<Message>,
    parted: bool,
}

impl Placing {
    fn converted(&mut self, message: Message) {
        if self.open.is_empty() {
            self.out.push(message);
        } else if message.role == Role::Assistant {
            self.before_open_calls(message);
            self.parted = true;
        } else {
            self.held.push(message);
            self.parted = true;
        }
    }

    // Behind the results, what an agent wrote itself could end the conversation, and a model that
    // continues such an ending, or refuses one, would not answer the results.
    fn before_open_calls(&mut self, message: Message) {
        let call = self.out.get_mut(self.first_open).and_then(|m| {
            let own =
                !m.extras.form_flag(DIALECT, RAW_ITEM) && !m.extras.form.contains_key(EMPTY_AT);
            let at = m
                .blocks
                .iter()
                .position(|b| matches!(b, Block::ToolCall(_)))?;
            own.then_some((m, at))
        });
        match call {
            Some((m, at)) => {
                m.blocks.splice(at..at, message.blocks);
            }
            None => {
                self.out.insert(self.first_open, message);
                self.first_open += 1;
            }
        }
    }

    fn sent(&mut self, mut m: Message, answered_later: impl Fn(&str) -> bool) {
        let waiting = !self.open.is_empty();
        for l in m.blocks.iter().filter_map(link) {
            match l {
                Link::Call(id) if answered_later(&id) => {
                    self.open.insert(id);
                }
                Link::Call(_) => {}
                Link::Result(id) => {
                    self.open.remove(&id);
                }
            }
        }
        let next = (self.open.is_empty() && !self.held.is_empty())
            .then(|| after_results(&mut m))
            .flatten();
        match self.out.last_mut() {
            Some(prev) if self.parted && continues(prev, &m) => rejoin(prev, m),
            _ => self.out.push(m),
        }
        self.parted = false;
        if !waiting {
            self.first_open = self.out.len().saturating_sub(1);
        }
        if self.open.is_empty() {
            self.out.append(&mut self.held);
        }
        self.out.extend(next);
    }
}

// Puts each converted message where its item stood. Between a call and its result, where every
// provider wants nothing else, one the agent received goes behind the results, and one it wrote
// before the calls.
fn place(messages: Vec<Message>, converted: Vec<Converted>) -> Vec<Message> {
    let mut answered: HashMap<String, usize> = HashMap::new();
    for (i, m) in messages.iter().enumerate() {
        for l in m.blocks.iter().filter_map(link) {
            if let Link::Result(id) = l {
                answered.insert(id, i);
            }
        }
    }
    let mut converted = converted.into_iter().peekable();
    let mut placing = Placing::default();
    for (i, m) in messages.into_iter().enumerate() {
        match converted.next_if(|c| c.at == i) {
            Some(Converted {
                message: Some(message),
                ..
            }) => placing.converted(message),
            Some(_) => placing.parted = true,
            None => placing.sent(m, |id| answered.get(id).is_some_and(|at| *at > i)),
        }
    }
    placing.out.append(&mut placing.held);
    placing.out
}

/// Turns the input items only OpenAI reads into messages for every other provider: Codex's
/// `agent_message`, a `function_call_output` that answers no call, what a running script
/// reports, and what OpenAI makes itself and `reads` doesn't name ([`super::server_items`]).
pub(crate) fn openai_items_as_messages(
    d: &mut Draft<'_>,
    provider: &str,
    reads: Reads,
) -> Result<(), KppError> {
    let messages = &d.get().messages;
    let mut converted = agent_messages(messages, provider)?;
    converted.extend(standalone_outputs(messages)?);
    converted.extend(server_items::converted(messages, provider, reads)?);
    if converted.is_empty() {
        return Ok(());
    }
    converted.sort_by_key(|c| c.at);
    let mut notes = Vec::with_capacity(converted.len());
    for c in &mut converted {
        notes.push(std::mem::replace(&mut c.note, Note::Adapted(String::new())));
    }
    let r = d.edit();
    r.messages = place(std::mem::take(&mut r.messages), converted);
    for note in notes {
        match note {
            Note::Adapted(name) => d.adapt(name),
            Note::LeftOut(name) => d.leave_out(name),
        }
    }
    Ok(())
}

/// Leaves out the turns of a model that hold only its reasoning, where `target` can't take that
/// reasoning back: nothing would be left of them but an empty message, which providers such as
/// Kimi refuse.
pub(crate) fn without_unsaid_turns(d: &mut Draft<'_>, target: &Origin) {
    let unsaid = |m: &Message| {
        m.role == Role::Assistant
            && !m.extras.is_from(target.dialect)
            && !m.blocks.is_empty()
            && m.blocks
                .iter()
                .all(|b| matches!(b, Block::Reasoning(r) if !reasoning_replayable(r, target)))
    };
    if d.get().messages.iter().any(unsaid) {
        d.edit().messages.retain(|m| !unsaid(m));
    }
}

/// Keeps a request to a provider that takes only `allowed` input item types within them:
/// Codex's local shell items become function calls and their outputs, and any other type
/// the provider doesn't take is refused, naming the provider, before the request is sent.
pub(crate) fn only_items(
    d: &mut Draft<'_>,
    allowed: &[&str],
    provider: &str,
) -> Result<(), KppError> {
    let mut refused = None;
    let mut convert = false;
    // The gateway resolves references to reasoning and text before sending; a codec caller may not.
    if !allowed.contains(&"item_reference") && super::has_kept_reference(d.get()) {
        refused = Some("item_reference".to_owned());
    }
    for item in d
        .get()
        .messages
        .iter()
        .flat_map(|m| m.blocks.iter())
        .filter_map(|b| match b {
            Block::Unknown(item) => Some(item),
            _ => None,
        })
    {
        let Some(ty) = item_type(item) else {
            continue;
        };
        if allowed.contains(&ty.as_str()) {
            continue;
        }
        if matches!(ty.as_str(), "local_shell_call" | "local_shell_call_output") {
            convert = true;
        } else if refused.is_none() {
            refused = Some(ty);
        }
    }
    if let Some(ty) = refused {
        return Err(KppError::unsupported(
            format!("{ty} input items"),
            format!(
                "{provider} doesn't take `{ty}` input items; Kaeso can only send them to OpenAI."
            ),
        )
        .with_param("input"));
    }
    if convert {
        for block in d
            .edit()
            .messages
            .iter_mut()
            .flat_map(|m| m.blocks.iter_mut())
        {
            if let Block::Unknown(item) = block
                && matches!(
                    item_type(item).as_deref(),
                    Some("local_shell_call" | "local_shell_call_output")
                )
                && let Some(b) = converted(item)?
            {
                *block = b;
            }
        }
    }
    Ok(())
}
