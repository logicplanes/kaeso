use std::borrow::Cow;

use kaeso_kpp::{
    Block, DialectId, GenerateRequest, KppError, Message, RawJson, Request, Role, ToolCallBlock,
    ToolChoice, ToolDef,
};
use serde_json::{Map, Value};

use crate::codec::EgressCtx;
use crate::cross::{
    CHAT_ASSISTANT_BOOKKEEPING, OPENAI_CACHE_KEY, Setting, app_field, check_message_extras,
    is_chat_bookkeeping,
};
use crate::openai_chat::ChatProfile;
use crate::openai_responses::{
    InputItems, ReasoningReplay, carried, for_openai, freeform, history, namespaces, replay,
    search,
    server_items::{self, Reads},
};
use crate::wire::VERBATIM_FORM_KEY;
use crate::{
    inline_tools, neutral, output_schema, strict_tools, tool_patterns, tool_roots, tool_search,
    tool_thinking, verbosity, web_search,
};

const INPUT: &str = "input";

pub(crate) struct Draft<'a> {
    base: &'a GenerateRequest,
    edited: Option<GenerateRequest>,
    left_out: Vec<String>,
    adapted: Vec<String>,
    search_limit: Option<(&'static str, u64)>,
}

impl<'a> Draft<'a> {
    pub(crate) fn new(base: &'a GenerateRequest) -> Self {
        Draft {
            base,
            edited: None,
            left_out: Vec::new(),
            adapted: Vec::new(),
            search_limit: None,
        }
    }

    pub(crate) fn original(&self) -> &'a GenerateRequest {
        self.base
    }

    pub(crate) fn get(&self) -> &GenerateRequest {
        self.edited.as_ref().unwrap_or(self.base)
    }

    pub(crate) fn edit(&mut self) -> &mut GenerateRequest {
        self.edited.get_or_insert_with(|| self.base.clone())
    }

    pub(crate) fn replace(&mut self, edited: GenerateRequest) {
        self.edited = Some(edited);
    }

    pub(crate) fn leave_out(&mut self, path: String) {
        self.left_out.push(path);
    }

    pub(crate) fn adapt(&mut self, path: String) {
        self.adapted.push(path);
    }

    pub(crate) fn set_search_limit(&mut self, field: &'static str, limit: u64) {
        self.search_limit = Some((field, limit));
    }
}

pub(crate) struct Adapted<'a> {
    pub(crate) req: Cow<'a, Request>,
    pub(crate) left_out: Vec<String>,
    pub(crate) adapted: Vec<String>,
    pub(crate) search_limit: Option<(&'static str, u64)>,
}

impl std::ops::Deref for Adapted<'_> {
    type Target = Request;

    fn deref(&self) -> &Request {
        &self.req
    }
}

// Only OpenAI's Responses API takes `tool_choice` in a request without tools, such as a Codex
// helper call or a request whose tools were all left out on the way. `auto` and `none` change
// nothing there and are left out; a choice that forces a tool can't be met.
fn tool_choice_without_tools(d: &mut Draft<'_>) -> Result<(), KppError> {
    let r = d.get();
    if !r.tools.is_empty() {
        return Ok(());
    }
    match &r.tool_choice {
        Some(ToolChoice::Auto | ToolChoice::None) => {
            d.edit().tool_choice = None;
            d.leave_out("tool_choice".to_owned());
            Ok(())
        }
        Some(ToolChoice::Required | ToolChoice::Tool(_)) => Err(KppError::invalid_request(
            "`tool_choice` asks for a tool, but the request has no tools; send the tools or leave `tool_choice` out.",
        )
        .with_param("tool_choice")),
        _ => Ok(()),
    }
}

// Hosted and server tools of a provider that has none: it would ignore them without a word, or
// refuse them for a schema they don't have.
fn only_functions(r: &GenerateRequest, provider: &str) -> Result<(), KppError> {
    let Some(item) = r.tools.iter().find_map(|t| match t {
        ToolDef::Unknown(item) => Some(item),
        _ => None,
    }) else {
        return Ok(());
    };
    let ty = item
        .raw
        .to_value()
        .ok()
        .and_then(|v| v.get("type").and_then(Value::as_str).map(str::to_owned))
        .unwrap_or_default();
    Err(KppError::unsupported(
        format!("{ty} tool"),
        format!("{provider} takes only function tools, not `{ty}`; send a function tool instead."),
    )
    .with_param("tools"))
}

pub(crate) fn for_target<'a>(
    req: &'a Request,
    target: DialectId,
    ctx: &EgressCtx,
) -> Result<Adapted<'a>, KppError> {
    let (Request::Generate(r) | Request::CountTokens(r)) = req else {
        return Ok(Adapted {
            req: Cow::Borrowed(req),
            left_out: Vec::new(),
            adapted: Vec::new(),
            search_limit: None,
        });
    };
    let profile = ctx.responses_profile;
    let mut draft = Draft::new(r);
    // First, so that every later step finds these tools where it looks for a request's tools, and
    // nothing that only OpenAI takes.
    if !carried::reads_items(target, &profile) {
        for_openai::left_out(&mut draft, target, ctx);
        carried::join(&mut draft)?;
        search::as_function(&mut draft)?;
    }
    if target != DialectId::Gemini {
        crate::gemini::declarations::for_foreign(&mut draft);
        crate::gemini::schema::for_foreign(&mut draft);
    }
    neutral::left_out(&mut draft, target, ctx);
    crate::openai_chat::names::left_out(&mut draft, target, ctx);
    inline_tools::for_foreign(&mut draft, target)?;
    top_k_left_out(&mut draft, target, ctx);
    match target {
        DialectId::AnthropicMessages => {
            if ctx.messages_profile.server_tools {
                web_search::for_anthropic(&mut draft)?;
                web_search::for_claude(&mut draft);
            } else {
                web_search::left_out(&mut draft, target)?;
            }
            freeform::as_functions(&mut draft, target)?;
            // After the search mapping, which decides whether the provider gets a server tool, and
            // the freeform tools, which become the function tools a forced choice names.
            if ctx.messages_profile.forced_tool_without_thinking {
                tool_thinking::off_for_forced_tools(&mut draft, target);
            }
            history::openai_items_as_messages(&mut draft, "Anthropic", Reads::Nothing)?;
            history::as_function_calls(&mut draft)?;
            server_items::encrypted_results(&mut draft);
            server_items::audio_parts(&mut draft, "Anthropic")?;
            object_arguments(&mut draft, target)?;
            fold_later_system(&mut draft, target)?;
            crate::anthropic_messages::apply_profile(&mut draft, &ctx.messages_profile)?;
        }
        DialectId::OpenAiChat => {
            web_search::for_chat(&mut draft)?;
            freeform::as_functions(&mut draft, target)?;
            if ctx.chat_profile.request.forced_tool_without_thinking {
                tool_thinking::off_for_forced_tools(&mut draft, target);
            }
            let provider = named_as(ctx.chat_profile.provider, "Chat Completions");
            history::openai_items_as_messages(&mut draft, provider, Reads::Nothing)?;
            history::as_function_calls(&mut draft)?;
            server_items::encrypted_results(&mut draft);
            server_items::audio_parts(&mut draft, provider)?;
            history::without_unsaid_turns(&mut draft, &ctx.target(target));
            let refused = ctx.chat_profile.request.refused_fields;
            if refused.contains(&PARALLEL_TOOL_CALLS) {
                without_parallel_calls_field(&mut draft);
            }
            if ctx.chat_profile.request.leading_system_only {
                fold_later_system(&mut draft, target)?;
            } else {
                place_system_for_chat(&mut draft, target);
            }
            media_after_tool_results(&mut draft);
        }
        DialectId::Gemini => {
            web_search::for_gemini(&mut draft)?;
            history::openai_items_as_messages(&mut draft, "Gemini", Reads::Nothing)?;
            history::as_function_calls(&mut draft)?;
            server_items::encrypted_results(&mut draft);
            server_items::audio_parts(&mut draft, "Gemini")?;
            one_call_at_a_time(&mut draft);
            freeform::as_functions(&mut draft, target)?;
            object_arguments(&mut draft, target)?;
            fold_later_system(&mut draft, target)?;
        }
        DialectId::BedrockConverse => {
            web_search::left_out(&mut draft, target)?;
            history::openai_items_as_messages(&mut draft, "Amazon Bedrock", Reads::Nothing)?;
            history::as_function_calls(&mut draft)?;
            server_items::encrypted_results(&mut draft);
            server_items::audio_parts(&mut draft, "Amazon Bedrock")?;
            one_call_at_a_time(&mut draft);
            freeform::as_functions(&mut draft, target)?;
            object_arguments(&mut draft, target)?;
            fold_later_system(&mut draft, target)?;
        }
        DialectId::OpenAiResponses => {
            web_search::for_responses(&mut draft, profile)?;
            if profile.reasoning_replay == ReasoningReplay::WithoutNullContent {
                replay::without_null_reasoning_content(&mut draft);
            }
            // Before the freeform calls, whose outputs tell what a running script reports.
            if !matches!(profile.input_items, InputItems::AsSent) {
                let provider = named_as(profile.provider, "this provider");
                history::openai_items_as_messages(&mut draft, provider, Reads::of(&profile))?;
            }
            if !profile.custom_tools {
                history::custom_calls_as_function_calls(&mut draft)?;
            }
            if let InputItems::Only(allowed) = profile.input_items {
                history::only_items(&mut draft, allowed, profile.provider)?;
            }
            if !matches!(profile.input_items, InputItems::AsSent) && !profile.openai_items {
                server_items::encrypted_results(&mut draft);
            }
            if !profile.custom_tools {
                freeform::as_functions(&mut draft, target)?;
            }
        }
        _ => {}
    }
    if let Some(loaded) = tool_search::for_foreign(draft.get(), target)? {
        draft.replace(loaded);
    }
    if !ctx.takes_tool_namespaces(target) {
        namespaces::flatten(&mut draft, target)?;
    }
    // Before the steps that fit a strict tool's schema to the target's strict mode.
    strict_tools::loosened(&mut draft, target, ctx);
    tool_roots::for_target(&mut draft, target, ctx)?;
    match target {
        DialectId::AnthropicMessages => {
            output_schema::json_mode_by_instruction(&mut draft, target);
            output_schema::for_claude(&mut draft, matches!(req, Request::CountTokens(_)))?;
        }
        DialectId::BedrockConverse => output_schema::json_mode_by_instruction(&mut draft, target),
        DialectId::Gemini => output_schema::for_gemini(&mut draft)?,
        _ => {}
    }
    tool_patterns::for_chat(&mut draft, target, &ctx.chat_profile)?;
    match target {
        DialectId::OpenAiResponses if !profile.hosted_tools => {
            only_functions(draft.get(), profile.provider)?;
        }
        DialectId::AnthropicMessages if !ctx.messages_profile.server_tools => {
            only_functions(draft.get(), ctx.messages_profile.provider)?;
        }
        _ => {}
    }
    if !(target == DialectId::OpenAiResponses && profile.tool_choice_without_tools) {
        tool_choice_without_tools(&mut draft)?;
    }
    if target == DialectId::OpenAiChat
        && !ctx.chat_profile.request.message_bookkeeping
        && has_bookkeeping(draft.get())
    {
        strip_bookkeeping(draft.edit());
    }
    if target == DialectId::OpenAiChat
        && !ctx.chat_profile.request.empty_content_arrays
        && crate::openai_chat::has_empty_arrays(draft.get())
    {
        crate::openai_chat::spell_out_empty_arrays(draft.edit());
    }
    verbosity::left_out(&mut draft, target, &ctx.chat_profile);
    cache_key_left_out(&mut draft, target, &ctx.chat_profile);
    let Draft {
        edited,
        left_out,
        adapted,
        search_limit,
        ..
    } = draft;
    let req = match edited {
        None => Cow::Borrowed(req),
        Some(g) if matches!(req, Request::CountTokens(_)) => Cow::Owned(Request::CountTokens(g)),
        Some(g) => Cow::Owned(Request::Generate(g)),
    };
    Ok(Adapted {
        req,
        left_out,
        adapted,
        search_limit,
    })
}

fn takes_object(c: &ToolCallBlock, target: DialectId) -> bool {
    !c.extras.is_from(target) && !c.arguments.is_object()
}

fn calls_without_object(
    r: &GenerateRequest,
    target: DialectId,
) -> impl Iterator<Item = &ToolCallBlock> {
    r.messages
        .iter()
        .flat_map(|m| &m.blocks)
        .filter_map(move |b| match b {
            Block::ToolCall(c) if takes_object(c, target) => Some(c),
            _ => None,
        })
}

pub(crate) fn as_object(arguments: &RawJson) -> Result<RawJson, KppError> {
    let invalid = |e: serde_json::Error| {
        KppError::invalid_request(format!("A tool call's arguments cannot be sent: {e}."))
    };
    match arguments.to_value().map_err(invalid)? {
        Value::Null => Ok(RawJson::empty_object()),
        value => {
            RawJson::from_serialize(&Map::from_iter([(INPUT.to_owned(), value)])).map_err(invalid)
        }
    }
}

// Anthropic refuses a whole request when one `tool_use.input` in its history is not an
// object; calls other formats made with text, arrays or `null` would leave the thread stuck.
fn object_arguments(d: &mut Draft<'_>, target: DialectId) -> Result<(), KppError> {
    let ids: Vec<String> = calls_without_object(d.get(), target)
        .map(|c| c.id.clone())
        .collect();
    if ids.is_empty() {
        return Ok(());
    }
    for block in d
        .edit()
        .messages
        .iter_mut()
        .flat_map(|m| m.blocks.iter_mut())
    {
        if let Block::ToolCall(c) = block
            && takes_object(c, target)
        {
            c.arguments = as_object(&c.arguments)?;
        }
    }
    for id in ids {
        d.adapt(format!("tool call {id}"));
    }
    Ok(())
}

fn foreign_system(d: &Draft<'_>, target: DialectId) -> Result<bool, KppError> {
    if d.get().extras.is_from(target) {
        return Ok(false);
    }
    let mut any = false;
    let r = d.get();
    for (i, m) in r.messages.iter().enumerate() {
        if m.role == Role::System {
            check_message_extras(r, m, target, &format!("messages[{i}]"))?;
            any = true;
        }
    }
    Ok(any)
}

fn leading_results(m: &Message) -> usize {
    m.blocks
        .iter()
        .take_while(|b| matches!(b, Block::ToolResult(_)))
        .count()
}

// Anthropic takes a system message only right after a user turn and right before an
// assistant turn, and not on every model (Claude Sonnet 5 refuses them), while OpenAI apps
// place developer messages anywhere, typically before the user turn they introduce.
// https://platform.claude.com/docs/en/build-with-claude/mid-conversation-system-messages
// Qwen's chat template on Cerebras refuses any system message after the first turn.
fn fold_later_system(d: &mut Draft<'_>, target: DialectId) -> Result<(), KppError> {
    if !foreign_system(d, target)? {
        return Ok(());
    }
    let r = d.edit();
    let leading = r
        .messages
        .iter()
        .take_while(|m| m.role == Role::System)
        .count();
    for m in r.messages.drain(..leading) {
        r.system.extend(m.blocks);
    }
    let last = r.messages.len().saturating_sub(1);
    let mut held: Vec<Block> = Vec::new();
    let mut out: Vec<Message> = Vec::with_capacity(r.messages.len());
    for (i, mut m) in std::mem::take(&mut r.messages).into_iter().enumerate() {
        if m.role == Role::System {
            held.extend(m.blocks);
            continue;
        }
        if !held.is_empty() && m.role == Role::User {
            let at = leading_results(&m);
            m.blocks.splice(at..at, held.drain(..));
        } else if !held.is_empty() && m.role == Role::Assistant && i == last {
            // A final assistant message is a prefill that Anthropic continues; text after it
            // would turn it into a finished turn.
            match out.iter_mut().rev().find(|m| m.role == Role::User) {
                Some(user) => user.blocks.append(&mut held),
                None => out.push(Message::new(Role::User, std::mem::take(&mut held))),
            }
        }
        out.push(m);
    }
    if !held.is_empty() {
        match out.last_mut() {
            Some(last) if last.role == Role::User => last.blocks.append(&mut held),
            _ => out.push(Message::new(Role::User, held)),
        }
    }
    r.messages = out;
    Ok(())
}

fn calls_tools(m: &Message) -> bool {
    m.role == Role::Assistant && m.blocks.iter().any(|b| matches!(b, Block::ToolCall(_)))
}

fn only_results(m: &Message) -> bool {
    m.role == Role::User && !m.blocks.is_empty() && leading_results(m) == m.blocks.len()
}

// Chat Completions wants a call's `tool` messages right after the assistant message that
// made it: Mistral answers a system message between them with a 400
// `invalid_request_message_order` ("Unexpected role 'tool' after role 'system'").
fn place_system_for_chat(d: &mut Draft<'_>, target: DialectId) {
    let r = d.get();
    if r.extras.is_from(target) || !r.messages.iter().any(|m| m.role == Role::System) {
        return;
    }
    let r = d.edit();
    let mut out: Vec<Message> = Vec::with_capacity(r.messages.len());
    let mut deferred: Vec<Message> = Vec::new();
    let mut awaiting_results = false;
    for mut m in std::mem::take(&mut r.messages) {
        match m.role {
            Role::System if awaiting_results => deferred.push(m),
            Role::User if awaiting_results && !deferred.is_empty() => {
                let at = leading_results(&m);
                if at == m.blocks.len() {
                    out.push(m);
                    continue;
                }
                if at > 0 {
                    let rest = m.blocks.split_off(at);
                    out.push(m.clone());
                    m.blocks = rest;
                }
                out.append(&mut deferred);
                out.push(m);
                awaiting_results = false;
            }
            Role::System => out.push(m),
            _ => {
                out.append(&mut deferred);
                awaiting_results = calls_tools(&m) || (awaiting_results && only_results(&m));
                out.push(m);
            }
        }
    }
    out.append(&mut deferred);
    r.messages = out;
}

const MEDIA_MOVED: &str = "The rest of this result is in the next message.";

fn is_media(block: &Block) -> bool {
    matches!(
        block,
        Block::Image(_) | Block::Document(_) | Block::Audio(_)
    )
}

fn returns_media(block: &Block) -> bool {
    matches!(block, Block::ToolResult(r) if r.content.iter().any(is_media))
}

// Chat Completions takes images and files only in user messages: a `tool` message's content
// is text (`ChatCompletionToolMessageParam`), and OpenAI and DeepSeek refuse anything else.
// The media a tool returned follow its results in the user message instead.
fn media_after_tool_results(d: &mut Draft<'_>) {
    if !d
        .get()
        .messages
        .iter()
        .any(|m| m.role == Role::User && m.blocks.iter().any(returns_media))
    {
        return;
    }
    let mut moved_from = Vec::new();
    for m in d.edit().messages.iter_mut() {
        if m.role != Role::User {
            continue;
        }
        let mut moved: Vec<Block> = Vec::new();
        let mut after_results = 0;
        for (i, block) in m.blocks.iter_mut().enumerate() {
            let Block::ToolResult(result) = block else {
                continue;
            };
            after_results = i + 1;
            if !result.content.iter().any(is_media) {
                continue;
            }
            let (media, kept): (Vec<Block>, Vec<Block>) = std::mem::take(&mut result.content)
                .into_iter()
                .partition(is_media);
            result.content = kept;
            result.content.push(Block::text(MEDIA_MOVED));
            moved.push(Block::text(format!(
                "The rest of the result of tool call `{}`:",
                result.call_id
            )));
            moved.extend(media);
            moved_from.push(result.call_id.clone());
        }
        m.blocks.splice(after_results..after_results, moved);
    }
    for id in moved_from {
        d.adapt(format!("tool result {id}"));
    }
}

fn null_bookkeeping(message: &Message) -> bool {
    message
        .extras
        .form_value(DialectId::OpenAiChat, VERBATIM_FORM_KEY)
        .and_then(Value::as_object)
        .is_some_and(|nulls| nulls.keys().any(|key| is_chat_bookkeeping(message, key)))
}

fn has_bookkeeping(r: &GenerateRequest) -> bool {
    r.messages.iter().any(|m| {
        m.extras
            .fields
            .keys()
            .any(|key| is_chat_bookkeeping(m, key))
            || null_bookkeeping(m)
    })
}

fn strip_bookkeeping(r: &mut GenerateRequest) {
    for message in &mut r.messages {
        if message.role != Role::Assistant || !message.extras.is_from(DialectId::OpenAiChat) {
            continue;
        }
        let extras = &mut message.extras;
        extras
            .fields
            .retain(|key, _| !CHAT_ASSISTANT_BOOKKEEPING.contains(&key.as_str()));
        if let Some(Value::Object(nulls)) = extras.form.get_mut(VERBATIM_FORM_KEY) {
            nulls.retain(|key, _| !CHAT_ASSISTANT_BOOKKEEPING.contains(&key.as_str()));
            if nulls.is_empty() {
                extras.form.shift_remove(VERBATIM_FORM_KEY);
            }
        }
    }
}

fn cache_key_left_out(d: &mut Draft<'_>, target: DialectId, chat: &ChatProfile) {
    if target != DialectId::OpenAiChat || chat.request.cache_key {
        return;
    }
    let from_responses = d.get().extras.is_from(DialectId::OpenAiResponses);
    if from_responses && d.get().extras.fields.contains_key(OPENAI_CACHE_KEY) {
        d.edit().extras.fields.shift_remove(OPENAI_CACHE_KEY);
        d.leave_out(OPENAI_CACHE_KEY.to_owned());
    }
}

// Refusals say what only OpenAI can do and who can't. Chat Completions at OpenAI and a custom
// provider have OpenAI's profile, and "OpenAI can't" would contradict the rest of the sentence.
fn named_as(provider: &'static str, otherwise: &'static str) -> &'static str {
    if provider == "OpenAI" {
        otherwise
    } else {
        provider
    }
}

const PARALLEL_TOOL_CALLS: &str = "parallel_tool_calls";

// `parallel_tool_calls: true` only allows parallel calls, so a provider without the field
// honours it; Codex sends it on every request, and refusing it would refuse all of Codex.
fn without_parallel_calls_field(d: &mut Draft<'_>) {
    if d.get().parallel_tool_calls == Some(true) {
        d.edit().parallel_tool_calls = None;
        d.leave_out(PARALLEL_TOOL_CALLS.to_owned());
    }
    one_call_at_a_time(d);
}

const ONE_CALL: &str =
    "Call at most one tool in each reply, and wait for its result before you call the next.";

// Codex sends `parallel_tool_calls: false` for every model it has no entry for, so a model whose
// provider has no such setting is asked in words. An app in another format that sends it means
// it, and is told that the provider can't promise it.
fn one_call_at_a_time(d: &mut Draft<'_>) {
    let r = d.get();
    if r.parallel_tool_calls != Some(false) || !r.extras.is_from(DialectId::OpenAiResponses) {
        return;
    }
    let calls = !r.tools.is_empty() && !matches!(r.tool_choice, Some(ToolChoice::None));
    let out = d.edit();
    out.parallel_tool_calls = None;
    if calls {
        out.system.push(Block::text(ONE_CALL));
        d.adapt(PARALLEL_TOOL_CALLS.to_owned());
    } else {
        d.leave_out(PARALLEL_TOOL_CALLS.to_owned());
    }
}

const TOP_K: &str = "top_k";

// Gemini CLI sends `topK` with every request, with no switch per model, and Google itself
// ignores it on its newest models (`GenerationConfig.topK`); a target without top-k sampling,
// or a provider that ignores it, answers without it instead of refusing the app.
fn top_k_left_out(d: &mut Draft<'_>, target: DialectId, ctx: &EgressCtx) {
    if d.get().sampling.top_k.is_none() || takes_top_k(target, ctx) {
        return;
    }
    let r = d.get();
    let field = if crate::gemini::request::wrapped_count(r) {
        "generateContentRequest.generationConfig.topK"
    } else {
        app_field(r, Setting::TopK, target)
    };
    d.edit().sampling.top_k = None;
    d.leave_out(field.to_owned());
}

fn takes_top_k(target: DialectId, ctx: &EgressCtx) -> bool {
    match target {
        DialectId::AnthropicMessages => !ctx.messages_profile.refused_fields.contains(&TOP_K),
        DialectId::OpenAiChat => ctx.chat_profile.request.top_k,
        DialectId::OpenAiResponses | DialectId::BedrockConverse => false,
        _ => true,
    }
}
