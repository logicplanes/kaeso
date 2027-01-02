use indexmap::IndexMap;
use kaeso_kpp::{
    AudioBlock, Block, CacheWriteBreakdown, Citation, Extras, KppError, Opaque, OpaqueKind, Origin,
    RawItem, RawJson, RawUsage, ReasoningBlock, Reply, RequestKind, Response, Source, StopReason,
    TextBlock, Usage,
};
use serde_json::Value;
use serde_json::value::RawValue;

use super::DIALECT;
use super::convert::{
    add_nested, decode_tool_call, encode_tool_call, ext_nested, ext_with, extras_of,
    is_tool_call_item, note_kept_call, parse_ext, to_raw,
};
use super::profile::{CacheCounts, ReplyReasoning};
use super::wire::{
    ChatResponse, Choice, CompletionTokensDetails, PromptTokensDetails, ResponseMessage, UsageWire,
};
use crate::codec::{EgressCtx, EncodeCtx};
use crate::cost::Pricer;
use crate::cross::{ReplyPolicy, reply_policy};
use crate::wire::{Ext, StringOr, to_body};

pub(crate) const FORM_OBJECT: &str = "object";
pub(crate) const FORM_CONTENT_PARTS: &str = "content_parts";

// `content: ""` beside tool calls, as DeepSeek answers a tool turn, is no text block.
pub(crate) const FORM_EMPTY_CONTENT: &str = "empty_content";
pub(crate) const FORM_THINKING: &str = "thinking";
pub(crate) const FORM_REASONING_FIELD: &str = "reasoning_field";
pub(crate) const CHOICE: &str = "choice";
pub(crate) const MESSAGE: &str = "choice.message";
pub(super) const EXCLUDED_REASONING_KEYS: &[&str] = &[
    "reasoning_content",
    "reasoning",
    "reasoning_details",
    "encrypted_content",
];

pub(crate) fn decode_response(body: &[u8], ctx: &EgressCtx) -> Result<Reply, KppError> {
    if ctx.kind != RequestKind::Generate {
        return Err(KppError::unsupported_by(
            super::kind_feature(ctx.kind),
            DIALECT,
            "Chat Completions only answers generation requests.",
        ));
    }
    let origin = ctx.origin(DIALECT);
    let wire: Ext<ChatResponse<&RawValue, RawJson>> = Ext::from_slice(body).map_err(|e| {
        KppError::provider(format!(
            "The provider sent a response that is not a valid OpenAI Chat Completions response: {}.",
            crate::wire::without_position(&e)
        ))
    })?;
    let Ext {
        known,
        extra,
        verbatim,
        ..
    } = wire;
    let mut extras = extras_of(&origin, extra, verbatim);
    match known.object.as_deref() {
        Some("chat.completion") => {}
        Some(other) => {
            extras
                .form
                .insert(FORM_OBJECT.to_owned(), Value::String(other.to_owned()));
        }
        None => {
            extras.form.insert(FORM_OBJECT.to_owned(), Value::Null);
        }
    }
    let raw_choice = match known.choices.as_slice() {
        [one] => *one,
        [] => {
            return Err(KppError::provider(
                "The provider sent an OpenAI Chat Completions response without any choice.",
            ));
        }
        _ => {
            // Kaeso refuses `n` above 1 when it decodes the request, so several choices are the provider's.
            return Err(crate::codec::several_choices(
                "The provider returned several choices for one request; Kaeso carries one.",
            ));
        }
    };
    let choice: Ext<Choice> = parse_ext(raw_choice, "choice", true)?;
    let Ext {
        known: choice,
        extra: c_extra,
        verbatim: c_verbatim,
        ..
    } = choice;
    if choice.index != 0 {
        extras
            .fields
            .insert(format!("{CHOICE}.index"), to_raw(&choice.index)?);
    }
    add_nested(&mut extras, CHOICE, c_extra, c_verbatim);
    let Ext {
        known: message,
        extra: mut m_extra,
        verbatim: mut m_verbatim,
        ..
    } = choice.message;
    let reasoning = take_reasoning_field(ctx.chat_profile.reply.reasoning_fields, &mut m_extra);
    let encrypted = encrypted_reasoning(ctx.chat_profile.reply.encrypted_reasoning, &m_extra);
    let audio = take_audio(&mut m_extra, ctx, &origin);
    let thinking = ctx.chat_profile.reply.reasoning == ReplyReasoning::ThinkingParts;
    if thinking
        && let Some(StringOr::List(parts)) = &message.content
        && !parts.iter().any(|p| plain_text_part(p).is_some())
    {
        m_verbatim.insert("content".to_owned(), RawJson::null());
    }
    add_nested(&mut extras, MESSAGE, m_extra, m_verbatim);

    let name_back = |n: &str| ctx.original_tool_name(n).to_owned();
    let mut blocks = Vec::new();
    if let Some((field, text)) = reasoning {
        let mut block = ReasoningBlock::new(origin.clone());
        block.text = vec![text];
        block.extras = Extras::new(origin.clone());
        block
            .extras
            .form
            .insert(FORM_REASONING_FIELD.to_owned(), Value::from(field));
        if let Some(data) = encrypted {
            block.opaque.push(Opaque::new(
                origin.clone(),
                OpaqueKind::OpenAiEncryptedReasoning,
                data,
            ));
        }
        blocks.push(Block::Reasoning(block));
    }
    let citations: Vec<Citation> = message
        .annotations
        .iter()
        .map(|a| Citation::new(origin.clone(), a.clone()))
        .collect();
    match message.content {
        Some(StringOr::String(text))
            if text.is_empty() && citations.is_empty() && !message.tool_calls.is_empty() =>
        {
            extras
                .form
                .insert(FORM_EMPTY_CONTENT.to_owned(), Value::Bool(true));
        }
        Some(StringOr::String(text)) => {
            let mut block = TextBlock::new(text);
            block.citations = citations;
            block.extras = Extras::new(origin.clone());
            blocks.push(Block::Text(block));
        }
        Some(StringOr::List(parts)) => {
            if !thinking {
                extras
                    .form
                    .insert(FORM_CONTENT_PARTS.to_owned(), Value::Bool(true));
            }
            for part in parts {
                match read_part(&part) {
                    ChatPart::Text(text) => {
                        let mut block = TextBlock::new(text);
                        block.extras = Extras::new(origin.clone());
                        blocks.push(Block::Text(block));
                    }
                    ChatPart::Thinking(thought) if thinking => {
                        let mut block = ReasoningBlock::new(origin.clone());
                        block.text = thought.text;
                        block.extras = Extras::new(origin.clone());
                        block.extras.form.insert(
                            FORM_REASONING_FIELD.to_owned(),
                            Value::from(REASONING_CONTENT),
                        );
                        block
                            .extras
                            .form
                            .insert(FORM_THINKING.to_owned(), Value::Object(thought.rest));
                        blocks.push(Block::Reasoning(block));
                    }
                    ChatPart::Thinking(_) | ChatPart::Other => {
                        blocks.push(Block::Unknown(RawItem::new(origin.clone(), part)));
                    }
                }
            }
            if !citations.is_empty() {
                extras.fields.insert(
                    format!("{MESSAGE}.annotations"),
                    to_raw(&message.annotations)?,
                );
            }
        }
        None if !citations.is_empty() => {
            extras.fields.insert(
                format!("{MESSAGE}.annotations"),
                to_raw(&message.annotations)?,
            );
        }
        None => {}
    }
    if let Some(audio) = audio {
        blocks.push(Block::Audio(audio));
    }
    if let Some(refusal) = message.refusal {
        let mut block = kaeso_kpp::RefusalBlock::new(refusal);
        block.extras = Extras::new(origin.clone());
        blocks.push(Block::Refusal(block));
    }
    for (i, call) in message.tool_calls.iter().enumerate() {
        let generated = super::stream::generated_call_id(&known.id, i);
        let block = decode_tool_call(call, &origin, true, &name_back, Some(generated))?;
        note_kept_call(&mut extras, &block);
        blocks.push(block);
    }
    let Some(finish) = choice.finish_reason else {
        return Err(KppError::provider(
            "The provider sent an OpenAI Chat Completions response without a `finish_reason`.",
        ));
    };
    let mut response = Response::new(known.id, known.model, blocks);
    response.stop = decode_finish(&finish);
    if let Some(usage) = known.usage {
        response.usage = decode_usage(
            &usage,
            ctx.chat_profile.reply.cache_counts,
            &response.model,
            &origin,
        )?;
        let tier = extras
            .fields
            .get("service_tier")
            .map(kaeso_kpp::RawJson::get);
        crate::cost::note_tier(&mut response.usage, tier);
    }
    response.extras = extras;
    Ok(Reply::Generate(response))
}

const AUDIO: &str = "audio";
const NO_MEDIA_TYPE: &str = "application/octet-stream";

// `message.audio` (`ChatCompletionResponseMessage.audio`) carries no format; the request named
// it, so the media type comes from there.
fn take_audio(
    extra: &mut IndexMap<String, RawJson>,
    ctx: &EgressCtx,
    origin: &Origin,
) -> Option<AudioBlock> {
    let raw = extra.get(AUDIO)?;
    let mut fields: IndexMap<String, RawJson> = raw.parse().ok()?;
    let data = fields.shift_remove("data")?.parse::<String>().ok()?;
    let transcript = match fields.get("transcript").map(|t| t.parse::<String>()) {
        Some(Ok(t)) => {
            fields.shift_remove("transcript");
            Some(t)
        }
        Some(Err(_)) => return None,
        None => None,
    };
    let media_type = ctx
        .audio_format
        .as_ref()
        .and_then(kaeso_kpp::AudioFormat::media_type)
        .unwrap_or(NO_MEDIA_TYPE);
    let source = Source::base64(media_type, data).ok()?;
    extra.shift_remove(AUDIO);
    let mut block = AudioBlock::new(source);
    block.transcript = transcript;
    block.extras = Extras::new(origin.clone());
    block.extras.fields = fields;
    Some(block)
}

// Chat holds one audio per reply; Gemini's 16-bit PCM pieces join into it, other audio after
// the first is left out.
fn reply_audio(resp: &Response, created: u64) -> Result<Option<RawJson>, KppError> {
    let audio: Vec<&AudioBlock> = resp
        .blocks
        .iter()
        .filter_map(|b| match b {
            Block::Audio(a) => Some(a),
            _ => None,
        })
        .collect();
    let Some(first) = audio.first() else {
        return Ok(None);
    };
    let Source::Base64(source) = &first.source else {
        return Ok(None);
    };
    let pieces: Vec<&bytes::Bytes> = audio
        .iter()
        .take_while(
            |a| matches!(&a.source, Source::Base64(s) if crate::media::is_pcm16(&s.media_type)),
        )
        .filter_map(|a| match &a.source {
            Source::Base64(s) => Some(&s.data),
            _ => None,
        })
        .collect();
    let data = if pieces.len() > 1 {
        crate::media::join_bytes(pieces)
    } else {
        source.data.clone()
    };
    let transcript: String = audio
        .iter()
        .filter_map(|a| a.transcript.as_deref())
        .collect();
    let mut out: IndexMap<String, RawJson> = IndexMap::new();
    if let Some(fields) = first.extras.fields_for(DIALECT) {
        out.extend(fields.clone());
    } else {
        out.insert("id".to_owned(), to_raw(&format!("audio_{}", resp.id))?);
        out.insert("expires_at".to_owned(), to_raw(&created)?);
    }
    out.insert(
        "data".to_owned(),
        to_raw(&kaeso_kpp::Base64Text::new(&data))?,
    );
    if first.transcript.is_some() || !first.extras.is_from(DIALECT) {
        out.insert("transcript".to_owned(), to_raw(&transcript)?);
    }
    Ok(Some(to_raw(&out)?))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReasoningOutput {
    Default,
    Include,
    /// Another format's reasoning as `reasoning_content`, for an app that sent `reasoning_effort`.
    Content,
    Exclude,
}

impl ReasoningOutput {
    pub(crate) fn foreign_field(self) -> &'static str {
        match self {
            ReasoningOutput::Content => REASONING_CONTENT,
            _ => "reasoning",
        }
    }

    pub(crate) fn shows_foreign(self) -> bool {
        matches!(self, ReasoningOutput::Include | ReasoningOutput::Content)
    }
}

pub(crate) fn chat_reasoning_output(ctx: &EncodeCtx) -> ReasoningOutput {
    let Some(kaeso_kpp::Request::Generate(req)) = ctx.request.as_deref() else {
        return ReasoningOutput::Default;
    };
    let Some(cfg) = &req.reasoning else {
        return ReasoningOutput::Default;
    };
    if cfg.exclude {
        ReasoningOutput::Exclude
    } else if super::request::is_reasoning_object(cfg) {
        ReasoningOutput::Include
    } else if crate::cross::wants_chat_reasoning_content(cfg) {
        ReasoningOutput::Content
    } else {
        ReasoningOutput::Default
    }
}

pub(crate) fn encode_response(reply: &Reply, ctx: &EncodeCtx) -> Result<Vec<u8>, KppError> {
    let Reply::Generate(resp) = reply else {
        return Err(KppError::unsupported_by(
            super::kind_feature(reply.kind()),
            DIALECT,
            "A Chat Completions app can only receive chat completions.",
        ));
    };
    let own = resp.extras.is_from(DIALECT);
    let as_parts = own && resp.extras.form_flag(DIALECT, FORM_CONTENT_PARTS);
    let reasoning_out = chat_reasoning_output(ctx);
    let mut parts: Vec<RawJson> = Vec::new();
    let mut text: Option<String> = None;
    let mut citations = Vec::new();
    let mut refusal: Option<String> = None;
    let mut tool_calls = Vec::new();
    let mut reasoning: IndexMap<String, String> = IndexMap::new();
    for block in &resp.blocks {
        match block {
            Block::Reasoning(r) => match reasoning_out {
                ReasoningOutput::Exclude => {}
                _ if r.extras.is_from(DIALECT) && reasoning_field(r).is_some() => {
                    let thought = r.text.concat();
                    if let Some(field) = reasoning_field(r).filter(|_| !thought.is_empty()) {
                        let joined = reasoning.entry(field.to_owned()).or_default();
                        if !joined.is_empty() {
                            joined.push_str("\n\n");
                        }
                        joined.push_str(&thought);
                    }
                }
                out if out.shows_foreign() => {
                    let thought = r
                        .summary
                        .iter()
                        .chain(r.text.iter())
                        .filter(|t| !t.is_empty())
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("\n\n");
                    if !thought.is_empty() {
                        let joined = reasoning
                            .entry(reasoning_out.foreign_field().to_owned())
                            .or_default();
                        if !joined.is_empty() {
                            joined.push_str("\n\n");
                        }
                        joined.push_str(&thought);
                    }
                }
                _ => {}
            },
            Block::Text(t) => {
                if as_parts {
                    parts.push(to_raw(
                        &serde_json::json!({"type": "text", "text": t.text}),
                    )?);
                } else {
                    text.get_or_insert_with(String::new).push_str(&t.text);
                }
                citations.extend(
                    t.citations
                        .iter()
                        .filter(|c| c.origin.is(DIALECT))
                        .map(|c| c.raw.clone()),
                );
            }
            Block::Refusal(r) => refusal.get_or_insert_with(String::new).push_str(&r.text),
            Block::ToolCall(call) => tool_calls.push(encode_tool_call(call, &call.name)?),
            Block::Unknown(item)
                if reply_policy(Some(&item.origin), DIALECT) == ReplyPolicy::Keep
                    && is_tool_call_item(item, &resp.extras) =>
            {
                tool_calls.push(item.raw.clone());
            }
            Block::Unknown(item) if as_parts && item.origin.is(DIALECT) => {
                parts.push(item.raw.clone());
            }
            Block::Unknown(_) | Block::Image(_) | Block::Document(_) | Block::ToolResult(_) => {}
            _ => {}
        }
    }
    let content = if as_parts {
        Some(StringOr::List(parts))
    } else {
        text.map(StringOr::String).or_else(|| {
            (own && resp.extras.form_flag(DIALECT, FORM_EMPTY_CONTENT))
                .then(|| StringOr::String(String::new()))
        })
    };
    let message = ResponseMessage {
        role: "assistant".to_owned(),
        content,
        refusal,
        tool_calls,
        annotations: citations,
    };
    let mut message = ext_nested(message, &resp.extras, MESSAGE);
    if reasoning_out == ReasoningOutput::Exclude {
        for key in EXCLUDED_REASONING_KEYS {
            message.extra.shift_remove(*key);
            message.verbatim.shift_remove(*key);
        }
    }
    if let Some(audio) = reply_audio(resp, ctx.created_at.unwrap_or(0))? {
        message.extra.insert(AUDIO.to_owned(), audio);
    }
    for (field, text) in reasoning {
        let text = to_raw(&text)?;
        message.extra.entry(field).or_insert(text);
    }
    let mut choice = ext_nested(
        Choice {
            index: 0,
            message: Ext::new(ResponseMessage::default()),
            finish_reason: Some(encode_finish(&resp.stop, own).to_owned()),
        },
        &resp.extras,
        CHOICE,
    );
    let mut wire = ext_with(
        ChatResponse {
            id: resp.id.clone(),
            object: Some("chat.completion".to_owned()),
            model: resp.model.clone(),
            choices: Vec::new(),
            usage: Some(priced_usage(&resp.usage, ctx.pricer.as_ref())),
        },
        &resp.extras,
    );
    if own {
        if let Some(index) = choice.extra.shift_remove("index") {
            choice.known.index = index.parse().unwrap_or(0);
        }
        match resp.extras.form_value(DIALECT, FORM_OBJECT) {
            Some(Value::String(object)) => wire.known.object = Some(object.clone()),
            Some(_) => wire.known.object = None,
            None => {}
        }
    } else {
        let null = kaeso_kpp::RawJson::null;
        if message.known.content.is_none() {
            message.verbatim.insert("content".to_owned(), null());
        }
        if message.known.refusal.is_none() {
            message.verbatim.insert("refusal".to_owned(), null());
        }
        if message.known.annotations.is_empty() {
            message.verbatim.insert(
                "annotations".to_owned(),
                kaeso_kpp::RawJson::from_string("[]".to_owned())
                    .unwrap_or_else(|_| kaeso_kpp::RawJson::null()),
            );
        }
        choice.verbatim.insert("logprobs".to_owned(), null());
    }
    if !wire.extra.contains_key("created") {
        wire.extra
            .insert("created".to_owned(), to_raw(&ctx.created_at.unwrap_or(0))?);
    }
    choice.known.message = message;
    wire.known.choices = vec![choice];
    if own && resp.usage == Usage::default() && resp.usage.raw.is_none() {
        wire.known.usage = None;
    }
    to_body(&wire)
}

pub(crate) fn decode_finish(finish: &str) -> StopReason {
    match finish {
        "stop" => StopReason::EndTurn,
        "length" => StopReason::MaxTokens,
        "tool_calls" => StopReason::ToolUse,
        "content_filter" => StopReason::ContentFilter,
        other => StopReason::Other(other.to_owned()),
    }
}

const FINISH_REASONS: &[&str] = &[
    "stop",
    "length",
    "tool_calls",
    "content_filter",
    "function_call",
];

pub(crate) fn encode_finish(stop: &StopReason, own: bool) -> &str {
    match stop {
        StopReason::MaxTokens => "length",
        StopReason::ToolUse => "tool_calls",
        StopReason::ContentFilter | StopReason::Refusal => "content_filter",
        StopReason::Other(other) if own || FINISH_REASONS.contains(&other.as_str()) => other,
        StopReason::Other(other) => match other.as_str() {
            "max_tokens" | "max_output_tokens" | "model_context_window_exceeded" => "length",
            "tool_use" => "tool_calls",
            "refusal" => "content_filter",
            other if crate::cross::stopped_broken(other) => "length",
            _ => "stop",
        },
        _ => "stop",
    }
}

pub(crate) fn priced_usage(usage: &Usage, pricer: Option<&Pricer>) -> Value {
    crate::cost::priced(encode_usage(usage), usage, pricer, crate::cost::SNAKE)
}

/// A usage object on the wire, such as one in a chunk the decoder kept whole, with the cost of
/// its counts; `None` when Kaeso can't read the counts.
pub(crate) fn priced_wire_usage(wire: &Value, pricer: &Pricer) -> Option<Value> {
    if !wire.is_object() {
        return None;
    }
    let typed = serde_json::from_value::<UsageWire>(wire.clone()).ok()?;
    let mut usage = usage_from_wire(&typed, CacheCounts::Details, "");
    usage.raw = Some(RawUsage::new(Origin::new(DIALECT), wire.clone()));
    Some(crate::cost::priced(
        wire.clone(),
        &usage,
        Some(pricer),
        crate::cost::SNAKE,
    ))
}

pub(crate) fn decode_usage(
    raw: &kaeso_kpp::RawJson,
    cache: CacheCounts,
    model: &str,
    origin: &Origin,
) -> Result<Usage, KppError> {
    let wire: UsageWire = raw.parse().map_err(|e| {
        KppError::provider(format!(
            "The provider sent an OpenAI Chat Completions usage object that Kaeso cannot read: {}.",
            crate::wire::without_position(&e)
        ))
    })?;
    let value: Value = raw.to_value().unwrap_or(Value::Null);
    let mut usage = usage_from_wire(&wire, cache, model);
    usage.raw = Some(RawUsage::new(origin.clone(), value));
    Ok(usage)
}

fn usage_from_wire(wire: &UsageWire, cache: CacheCounts, model: &str) -> Usage {
    let details = wire.prompt_tokens_details.as_ref();
    let (top_read, top_written) = match cache {
        CacheCounts::TopLevel { .. } => (
            wire.cache_read_input_tokens,
            wire.cache_created_input_tokens,
        ),
        _ => (None, None),
    };
    let beside = cache.beside(model);
    let prompt = if beside {
        wire.prompt_tokens
            .saturating_add(top_read.unwrap_or(0))
            .saturating_add(top_written.unwrap_or(0))
    } else {
        wire.prompt_tokens
    };
    // For a model whose prompt leaves the cache out, the top-level counts are the ones it adds;
    // the details beside them may say 0.
    let from_details = details.and_then(|d| d.cached_tokens).or(wire.cached_tokens);
    let written_in_details = details.and_then(|d| d.cache_write_tokens);
    let (cached, written) = if beside {
        (
            top_read.or(from_details),
            top_written.or(written_in_details),
        )
    } else {
        (
            from_details.or(top_read),
            written_in_details.or(top_written),
        )
    };
    let cached = cached.unwrap_or(0).min(prompt);
    let written = written.unwrap_or(0).min(prompt.saturating_sub(cached));
    let reasoning = wire
        .completion_tokens_details
        .as_ref()
        .and_then(|d| d.reasoning_tokens);
    let mut usage = Usage::new(
        prompt.saturating_sub(cached).saturating_sub(written),
        output_tokens(wire, reasoning.unwrap_or(0)),
    );
    usage.cache_read_tokens = cached;
    usage.cache_write_tokens = written;
    // The 5-minute and 1-hour split is Claude's; DigitalOcean files an OpenAI model's 24-hour
    // writes under `ephemeral_1h_input_tokens` too, which its one write price covers.
    if beside && written > 0 {
        usage.cache_write_breakdown = wire.cache_creation.as_ref().map(|c| {
            CacheWriteBreakdown::new(c.ephemeral_5m_input_tokens, c.ephemeral_1h_input_tokens)
        });
    }
    usage.reasoning_tokens = reasoning;
    usage.input_audio_tokens = details.and_then(|d| d.audio_tokens);
    usage.output_audio_tokens = wire
        .completion_tokens_details
        .as_ref()
        .and_then(|d| d.audio_tokens);
    usage
}

fn output_tokens(wire: &UsageWire, reasoning: u64) -> u64 {
    let counted = wire.prompt_tokens.saturating_add(wire.completion_tokens);
    let beside = counted.saturating_add(reasoning);
    if reasoning > 0 && wire.total_tokens == beside && wire.total_tokens != counted {
        wire.completion_tokens.saturating_add(reasoning)
    } else {
        wire.completion_tokens
    }
}

pub(crate) fn encode_usage(usage: &Usage) -> Value {
    let prompt = usage.total_input_tokens();
    let mut details = PromptTokensDetails {
        cached_tokens: Some(usage.cache_read_tokens),
        cache_write_tokens: None,
        audio_tokens: usage.input_audio_tokens,
    };
    if usage.cache_write_tokens > 0 {
        details.cache_write_tokens = Some(usage.cache_write_tokens);
    }
    let wire = UsageWire {
        prompt_tokens: prompt,
        completion_tokens: usage.output_tokens,
        total_tokens: prompt.saturating_add(usage.output_tokens),
        cached_tokens: None,
        cache_read_input_tokens: None,
        cache_created_input_tokens: None,
        cache_creation: None,
        prompt_tokens_details: Some(details),
        completion_tokens_details: (usage.reasoning_tokens.is_some()
            || usage.output_audio_tokens.is_some())
        .then_some(CompletionTokensDetails {
            reasoning_tokens: usage.reasoning_tokens,
            audio_tokens: usage.output_audio_tokens,
        }),
    };
    let typed = serde_json::to_value(&wire).unwrap_or(Value::Null);
    let Some(raw) = usage.raw_for(DIALECT) else {
        return typed;
    };
    if let Ok(raw_wire) = serde_json::from_value::<UsageWire>(raw.clone()) {
        let mut same = usage_from_wire(&raw_wire, CacheCounts::Details, "");
        same.raw = usage.raw.clone();
        if same == *usage {
            return raw.clone();
        }
    }
    let mut merged = raw.clone();
    overlay(&mut merged, typed);
    merged
}

fn overlay(base: &mut Value, top: Value) {
    match (base, top) {
        (Value::Object(b), Value::Object(t)) => {
            for (k, v) in t {
                match b.get_mut(&k) {
                    Some(slot) => overlay(slot, v),
                    None => {
                        b.insert(k, v);
                    }
                }
            }
        }
        (slot, top) => *slot = top,
    }
}

pub(crate) fn plain_text_part(part: &RawJson) -> Option<String> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct TextOnly {
        #[serde(rename = "type")]
        ty: String,
        text: String,
    }
    serde_json::from_str::<TextOnly>(part.get())
        .ok()
        .filter(|p| p.ty == "text")
        .map(|p| p.text)
}

pub(crate) fn take_reasoning_field(
    fields: &[&'static str],
    extra: &mut IndexMap<String, RawJson>,
) -> Option<(&'static str, String)> {
    fields.iter().find_map(|field| {
        let text = extra
            .get(*field)?
            .parse::<String>()
            .ok()
            .filter(|t| !t.is_empty())?;
        extra.shift_remove(*field);
        Some((*field, text))
    })
}

// The encrypted original of the reasoning stays in the message as well, so a Chat app gets it
// as written; the reasoning block carries a copy for the other formats.
pub(crate) fn encrypted_reasoning(
    field: Option<&'static str>,
    extra: &IndexMap<String, RawJson>,
) -> Option<String> {
    extra
        .get(field?)?
        .parse::<String>()
        .ok()
        .filter(|t| !t.is_empty())
}

pub(crate) fn take_empty_reasoning_field(
    fields: &[&'static str],
    extra: &mut IndexMap<String, RawJson>,
) -> Option<&'static str> {
    let field = fields.iter().copied().find(|field| {
        extra
            .get(*field)
            .and_then(|v| v.parse::<String>().ok())
            .is_some_and(|t| t.is_empty())
    })?;
    extra.shift_remove(field);
    Some(field)
}

fn reasoning_field(block: &ReasoningBlock) -> Option<&str> {
    block.extras.form_str(DIALECT, FORM_REASONING_FIELD)
}

pub(crate) const REASONING_CONTENT: &str = "reasoning_content";

pub(crate) enum ChatPart {
    Text(String),
    Thinking(Thought),
    Other,
}

pub(crate) fn read_part(part: &RawJson) -> ChatPart {
    if let Some(text) = plain_text_part(part) {
        return ChatPart::Text(text);
    }
    match thinking_part(part) {
        Some(thought) => ChatPart::Thinking(thought),
        None => ChatPart::Other,
    }
}

pub(crate) struct Thought {
    pub(crate) text: Vec<String>,
    pub(crate) rest: serde_json::Map<String, Value>,
}

// Mistral's ThinkChunk also holds reference chunks (https://docs.mistral.ai/openapi.yaml); only text
// is readable, so a chunk with anything else keeps its whole `thinking` array to go back as it came.
fn thinking_part(part: &RawJson) -> Option<Thought> {
    let Ok(Value::Object(mut fields)) = part.to_value() else {
        return None;
    };
    if fields.get("type").and_then(Value::as_str) != Some("thinking") {
        return None;
    }
    let Some(Value::Array(inner)) = fields.get("thinking") else {
        return None;
    };
    let text: Vec<String> = inner
        .iter()
        .filter_map(|item| plain_text_part(&RawJson::from_serialize(item).ok()?))
        .collect();
    if text.len() == inner.len() {
        fields.remove("thinking");
    }
    fields.remove("type");
    Some(Thought { text, rest: fields })
}

pub(crate) fn encode_thinking_part(
    text: &[String],
    rest: &serde_json::Map<String, Value>,
) -> Result<RawJson, KppError> {
    let mut part = serde_json::Map::new();
    part.insert("type".to_owned(), Value::from("thinking"));
    part.insert(
        "thinking".to_owned(),
        Value::Array(
            text.iter()
                .map(|t| serde_json::json!({"type": "text", "text": t}))
                .collect(),
        ),
    );
    for (key, value) in rest {
        part.insert(key.clone(), value.clone());
    }
    to_raw(&Value::Object(part))
}
