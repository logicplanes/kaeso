use kaeso_kpp::{
    Block, CacheHint, CacheTtl, Citation, DocumentBlock, ImageBlock, KppError, Opaque, OpaqueKind,
    Origin, RawItem, RawJson, ReasoningBlock, Source, TextBlock, ToolCallBlock, ToolResultBlock,
    VideoBlock,
};
use serde_json::value::RawValue;

use super::common::{
    D, Rewrites, empty_object, is_data_url, nested_ext, parse_base64_data_url, scoped, to_written,
    to_written_sized,
};
use super::wire::{
    BytesSourceW, CacheControlW, CitationsConfigW, DataSourceW, DocumentW, FileSourceW, ImageW,
    Raw, RedactedThinkingW, TextW, ThinkingW, ToolChangeW, ToolHandleW, ToolReferenceW,
    ToolResultW, ToolUseW, UrlSourceW,
};
use crate::codec::EgressCtx;
use crate::cross::{ReplyPolicy, reasoning_replayable, reasoning_reply_policy};
use crate::inline_media::Media;
use crate::limits::{Form, Scope};
use crate::read::Piece;
use crate::wire::{
    Ext, StringOr, Text, add_nested_extra, extra_for, extras_from, type_tag, verbatim_from_form,
    verbatim_into_form,
};
use crate::wire::{leading_type, without_position};
use crate::write::Written;
use serde_json::Value;

pub(crate) const CONTENT_FORM: &str = "content";

const EMPTY_SIGNATURE_FORM: &str = "empty_signature";

const CITATIONS_FORM: &str = "citations";

const MAX_TOOL_RESULT_DEPTH: u8 = 4;

#[derive(Clone, Copy)]
pub(crate) struct Dec<'a> {
    origin: &'a Origin,
    ctx: Option<&'a EgressCtx>,
    depth: u8,
}

impl<'a> Dec<'a> {
    pub(crate) fn new(origin: &'a Origin, ctx: Option<&'a EgressCtx>) -> Self {
        Dec {
            origin,
            ctx,
            depth: 0,
        }
    }

    fn nested(self) -> Result<Self, String> {
        if self.depth >= MAX_TOOL_RESULT_DEPTH {
            return Err(format!(
                "`tool_result` blocks nest more than {MAX_TOOL_RESULT_DEPTH} levels deep"
            ));
        }
        Ok(Dec {
            depth: self.depth + 1,
            ..self
        })
    }

    fn tool_id(&self, sent: &str) -> String {
        self.ctx
            .map_or(sent, |c| c.original_tool_id(sent))
            .to_owned()
    }

    fn tool_name(&self, sent: &str) -> String {
        self.ctx
            .map_or(sent, |c| c.original_tool_name(sent))
            .to_owned()
    }
}

pub(crate) fn decode_block<'a>(raw: impl Into<Piece<'a>>, dec: Dec<'_>) -> Result<Block, String> {
    let raw = raw.into();
    let leading = leading_type(raw).map(|t| block_kind(Some(t))).filter(|k| {
        matches!(
            k,
            BlockKind::Text | BlockKind::ToolUse | BlockKind::ToolResult | BlockKind::Thinking
        )
    });
    let Some(kind) = leading else {
        let ty = type_tag(raw).map_err(|e| without_position(&e))?;
        return decode_kind(raw, dec, block_kind(ty.as_deref()));
    };
    // These kinds parse the whole block, which fails on any repeated key; a repeated `type`
    // then reports what `type_tag` says, as it did before the leading one was trusted.
    decode_kind(raw, dec, kind).map_err(|e| match type_tag(raw) {
        Err(t) => without_position(&t),
        Ok(_) => e,
    })
}

fn decode_kind(raw: Piece<'_>, dec: Dec<'_>, kind: BlockKind) -> Result<Block, String> {
    let origin = dec.origin;
    let unknown = || Block::Unknown(RawItem::new(origin.clone(), RawJson::from(raw)));
    let block = match kind {
        BlockKind::Text => {
            let w: Ext<TextW> = parse(raw, "text")?;
            let mut b = TextBlock::new(w.known.text);
            b.citations = w
                .known
                .citations
                .unwrap_or_default()
                .into_iter()
                .map(|c| Citation::new(origin.clone(), RawJson::from(c)))
                .collect();
            b.cache = w.known.cache_control.map(|c| decode_cache(c, origin));
            b.extras = extras_from(origin, w.extra, w.verbatim);
            Block::Text(b)
        }
        BlockKind::Image => {
            let w: Ext<ImageW<Piece<'_>>> = parse(raw, "image")?;
            let mut extras = extras_from(origin, w.extra, w.verbatim);
            let Some(source) = decode_source(w.known.source, origin, &mut extras, false)? else {
                return Ok(unknown());
            };
            let mut b = ImageBlock::new(source);
            b.cache = w.known.cache_control.map(|c| decode_cache(c, origin));
            b.extras = extras;
            Block::Image(b)
        }
        BlockKind::Video => {
            let w: Ext<ImageW<Piece<'_>>> = parse(raw, "video")?;
            let mut extras = extras_from(origin, w.extra, w.verbatim);
            let Some(source) = decode_source(w.known.source, origin, &mut extras, false)? else {
                return Ok(unknown());
            };
            let mut b = VideoBlock::new(source);
            b.cache = w.known.cache_control.map(|c| decode_cache(c, origin));
            b.extras = extras;
            Block::Video(b)
        }
        BlockKind::Document => {
            let w: Ext<DocumentW<Piece<'_>>> = parse(raw, "document")?;
            let mut extras = extras_from(origin, w.extra, w.verbatim);
            let Some(source) = decode_source(w.known.source, origin, &mut extras, true)? else {
                return Ok(unknown());
            };
            let mut b = DocumentBlock::new(source);
            b.title = w.known.title;
            b.context = w.known.context;
            if let Some(c) = w.known.citations {
                b.citations = c.known.enabled == Some(true);
                match c.known.enabled {
                    Some(true) => {}
                    Some(false) => {
                        extras.form.insert(CITATIONS_FORM.into(), "disabled".into());
                    }
                    None => {
                        extras.form.insert(CITATIONS_FORM.into(), "empty".into());
                    }
                }
                add_nested_extra(&mut extras, "citations", c.extra);
                verbatim_into_form(&mut extras, "citations", c.verbatim);
            }
            b.cache = w.known.cache_control.map(|c| decode_cache(c, origin));
            b.extras = extras;
            Block::Document(b)
        }
        BlockKind::ToolUse => {
            let mut w: Ext<ToolUseW> = parse(raw, "tool_use")?;
            if let Some(caller) = w.extra.get("caller")
                && caller.to_value().ok() == Some(serde_json::json!({"type": "direct"}))
                && let Some(caller) = w.extra.shift_remove("caller")
            {
                w.verbatim.insert("caller".to_owned(), caller);
            }
            let mut b = ToolCallBlock::new(
                dec.tool_id(&w.known.id),
                dec.tool_name(&w.known.name),
                RawJson::from(w.known.input),
            );
            b.cache = w.known.cache_control.map(|c| decode_cache(c, origin));
            b.extras = extras_from(origin, w.extra, w.verbatim);
            Block::ToolCall(b)
        }
        BlockKind::ToolResult => {
            let w: Ext<ToolResultW<Piece<'_>>> = parse(raw, "tool_result")?;
            let mut extras = extras_from(origin, w.extra, w.verbatim);
            let content = match w.known.content {
                None => Vec::new(),
                Some(c) => decode_content(c, dec.nested()?, &mut extras, "")?,
            };
            let mut b = ToolResultBlock::new(w.known.tool_use_id, content);
            b.is_error = w.known.is_error == Some(true);
            b.cache = w.known.cache_control.map(|c| decode_cache(c, origin));
            b.extras = extras;
            Block::ToolResult(b)
        }
        BlockKind::Thinking => {
            let w: Ext<ThinkingW> = parse(raw, "thinking")?;
            if let Some(block) = w
                .known
                .signature
                .as_deref()
                .and_then(crate::continuity::unwrap_reasoning)
            {
                return Ok(Block::Reasoning(block));
            }
            let mut b = ReasoningBlock::new(origin.clone());
            b.text.push(w.known.thinking);
            b.extras = extras_from(origin, w.extra, w.verbatim);
            match w.known.signature {
                Some(sig) if sig.is_empty() => {
                    b.extras
                        .form
                        .insert(EMPTY_SIGNATURE_FORM.into(), Value::Bool(true));
                }
                Some(sig) => b.opaque.push(Opaque::new(
                    origin.clone(),
                    OpaqueKind::AnthropicThinkingSignature,
                    sig,
                )),
                None => {}
            }
            Block::Reasoning(b)
        }
        BlockKind::RedactedThinking => {
            let w: Ext<RedactedThinkingW> = parse(raw, "redacted_thinking")?;
            let mut b = ReasoningBlock::new(origin.clone());
            b.opaque.push(Opaque::new(
                origin.clone(),
                OpaqueKind::AnthropicRedactedThinking,
                w.known.data,
            ));
            b.extras = extras_from(origin, w.extra, w.verbatim);
            Block::Reasoning(b)
        }
        BlockKind::Unknown => unknown(),
    };
    Ok(block)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BlockKind {
    Text,
    Image,
    Video,
    Document,
    ToolUse,
    ToolResult,
    Thinking,
    RedactedThinking,
    Unknown,
}

fn block_kind(ty: Option<&str>) -> BlockKind {
    match ty {
        Some("text") => BlockKind::Text,
        Some("image") => BlockKind::Image,
        Some("video") => BlockKind::Video,
        Some("document") => BlockKind::Document,
        Some("tool_use") => BlockKind::ToolUse,
        Some("tool_result") => BlockKind::ToolResult,
        Some("thinking") => BlockKind::Thinking,
        Some("redacted_thinking") => BlockKind::RedactedThinking,
        _ => BlockKind::Unknown,
    }
}

// `block_form` for a known `type`, where the form needs nothing else from the block.
pub(crate) fn block_form_of(ty: &str, depth: u8) -> Option<Form> {
    match block_kind(Some(ty)) {
        BlockKind::Image | BlockKind::Video | BlockKind::Document => None,
        BlockKind::Unknown => Some(Form::Raw),
        BlockKind::ToolResult if depth < MAX_TOOL_RESULT_DEPTH => {
            Some(Form::Nests(Scope::Anthropic(depth + 1)))
        }
        _ => Some(Form::Typed),
    }
}

pub(crate) fn block_form(raw: &RawValue, depth: u8) -> Form {
    #[derive(serde::Deserialize)]
    struct Probe<'a> {
        #[serde(borrow, default)]
        source: Option<&'a RawValue>,
    }
    let Ok(ty) = type_tag(raw) else {
        return Form::Raw;
    };
    let typed_source = |document| {
        serde_json::from_str::<Probe<'_>>(raw.get())
            .ok()
            .and_then(|p| p.source)
            .and_then(|source| type_tag(source).ok())
            .is_some_and(|ty| source_kind(ty.as_deref(), document).is_some())
    };
    match block_kind(ty.as_deref()) {
        BlockKind::Unknown => Form::Raw,
        BlockKind::Image | BlockKind::Video if !typed_source(false) => Form::Raw,
        BlockKind::Document if !typed_source(true) => Form::Raw,
        BlockKind::ToolResult if depth < MAX_TOOL_RESULT_DEPTH => {
            Form::Nests(Scope::Anthropic(depth + 1))
        }
        _ => Form::Typed,
    }
}

pub(crate) fn decode_content(
    content: StringOr<Piece<'_>>,
    dec: Dec<'_>,
    extras: &mut kaeso_kpp::Extras,
    scope: &str,
) -> Result<Vec<Block>, String> {
    match content {
        StringOr::String(s) => {
            extras
                .form
                .insert(scoped(scope, CONTENT_FORM), "string".into());
            Ok(vec![Block::text(s)])
        }
        StringOr::List(list) => {
            if list.is_empty() {
                extras
                    .form
                    .insert(scoped(scope, CONTENT_FORM), "array".into());
            }
            crate::wire::read_each(&list, |b| decode_block(*b, dec))
        }
    }
}

pub(crate) fn tool_reference(item: &RawItem) -> Option<(String, Block)> {
    if !item.origin.is(D) {
        return None;
    }
    let w: Ext<ToolReferenceW> = Ext::from_raw(item.raw.as_raw()).ok()?;
    if w.known.ty != "tool_reference" {
        return None;
    }
    let mut b = TextBlock::new(w.known.tool_name.clone());
    b.cache = w.known.cache_control.map(|c| decode_cache(c, &item.origin));
    b.extras = extras_from(&item.origin, w.extra, w.verbatim);
    Some((w.known.tool_name, Block::Text(b)))
}

pub(crate) enum ToolChange {
    Added(ToolHandle),
    Removed(ToolHandle),
}

pub(crate) struct ToolHandle {
    pub(crate) tool: ToolReferent,
    pub(crate) cache: Option<CacheHint>,
}

pub(crate) enum ToolReferent {
    Reference(String),
    Definition(Raw),
    Other(String),
}

fn unknown_field(what: &str, w: &Ext<impl serde::Serialize>) -> Result<(), String> {
    match w.extra.keys().chain(w.verbatim.keys()).next() {
        Some(key) => Err(format!("`{key}` on {what}")),
        None => Ok(()),
    }
}

fn tool_referent(raw: &RawValue) -> Result<ToolReferent, String> {
    let w: Ext<ToolHandleW> = Ext::from_raw(raw).map_err(|e| without_position(&e))?;
    if w.known.ty != "tool_reference" && w.known.ty != "tool_definition" {
        return Ok(ToolReferent::Other(w.known.ty));
    }
    unknown_field(&format!("its `{}` tool", w.known.ty), &w)?;
    match (w.known.ty.as_str(), w.known.name, w.known.definition) {
        ("tool_reference", Some(name), None) => Ok(ToolReferent::Reference(name)),
        ("tool_definition", None, Some(definition)) => Ok(ToolReferent::Definition(definition)),
        ("tool_reference", _, _) => Err("a `tool_reference` without a `name`".to_owned()),
        _ => Err("a `tool_definition` without a `definition`".to_owned()),
    }
}

pub(crate) fn tool_change(item: &RawItem) -> Option<Result<ToolChange, String>> {
    if !item.origin.is(D) {
        return None;
    }
    let ty = type_tag(item.raw.as_raw()).ok().flatten()?;
    if ty != "tool_addition" && ty != "tool_removal" {
        return None;
    }
    let read = || {
        let w: Ext<ToolChangeW> =
            Ext::from_raw(item.raw.as_raw()).map_err(|e| without_position(&e))?;
        unknown_field("the block", &w)?;
        let handle = ToolHandle {
            tool: tool_referent(&w.known.tool)?,
            cache: w.known.cache_control.map(|c| decode_cache(c, &item.origin)),
        };
        Ok(match ty.as_str() {
            "tool_addition" => ToolChange::Added(handle),
            _ => ToolChange::Removed(handle),
        })
    };
    Some(read())
}

fn parse<'a, T: serde::Deserialize<'a> + serde::Serialize>(
    raw: Piece<'a>,
    what: &str,
) -> Result<Ext<T>, String> {
    Ext::from_raw(raw).map_err(|e| format!("invalid `{what}` block: {}", without_position(&e)))
}

fn decode_source(
    raw: Piece<'_>,
    origin: &Origin,
    extras: &mut kaeso_kpp::Extras,
    document: bool,
) -> Result<Option<Source>, String> {
    let ty = type_tag(raw).map_err(|e| without_position(&e))?;
    let err = |e: serde_json::Error| format!("invalid `source`: {}", without_position(&e));
    let Some(kind) = source_kind(ty.as_deref(), document) else {
        return Ok(None);
    };
    let (source, extra, verbatim) = match kind {
        SourceKind::Base64 => {
            let w: Ext<DataSourceW<Text>> = Ext::from_raw(raw).map_err(err)?;
            let source = Source::base64(w.known.media_type, w.known.data.as_str())
                .map_err(|_| "`source.data` is not valid base64".to_owned())?;
            (source, w.extra, w.verbatim)
        }
        SourceKind::Text => {
            let w: Ext<DataSourceW> = Ext::from_raw(raw).map_err(err)?;
            (
                Source::text(w.known.media_type, w.known.data),
                w.extra,
                w.verbatim,
            )
        }
        SourceKind::Url => {
            let w: Ext<UrlSourceW> = Ext::from_raw(raw).map_err(err)?;
            (Source::Url(w.known.url), w.extra, w.verbatim)
        }
        SourceKind::File => {
            let w: Ext<FileSourceW> = Ext::from_raw(raw).map_err(err)?;
            (
                Source::file_id(origin.clone(), w.known.file_id),
                w.extra,
                w.verbatim,
            )
        }
    };
    add_nested_extra(extras, "source", extra);
    verbatim_into_form(extras, "source", verbatim);
    Ok(Some(source))
}

enum SourceKind {
    Base64,
    Text,
    Url,
    File,
}

fn source_kind(ty: Option<&str>, document: bool) -> Option<SourceKind> {
    match ty {
        Some("base64") => Some(SourceKind::Base64),
        Some("text") if document => Some(SourceKind::Text),
        Some("url") => Some(SourceKind::Url),
        Some("file") => Some(SourceKind::File),
        _ => None,
    }
}

pub(crate) fn decode_cache(w: Ext<CacheControlW>, origin: &Origin) -> CacheHint {
    let ttl = w.known.ttl.map(|t| match t.as_str() {
        "5m" => CacheTtl::FiveMinutes,
        "1h" => CacheTtl::OneHour,
        _ => CacheTtl::Other(t),
    });
    let mut extras = extras_from(origin, w.extra, w.verbatim);
    if w.known.ty != "ephemeral"
        && let Ok(ty) = RawJson::from_serialize(&w.known.ty)
    {
        extras.fields.insert("type".into(), ty);
    }
    let mut hint = CacheHint::new(ttl);
    hint.extras = extras;
    hint
}

pub(crate) fn encode_cache(hint: &CacheHint) -> Ext<CacheControlW> {
    let mut extra = extra_for(&hint.extras, D);
    let ty = extra
        .shift_remove("type")
        .and_then(|t| t.parse::<String>().ok())
        .unwrap_or_else(|| "ephemeral".to_owned());
    let ttl = hint.ttl.as_ref().and_then(|t| match t {
        CacheTtl::FiveMinutes => Some("5m".to_owned()),
        CacheTtl::OneHour => Some("1h".to_owned()),
        CacheTtl::Other(s) => Some(s.clone()),
        _ => None,
    });
    Ext::with(
        CacheControlW { ty, ttl },
        extra,
        verbatim_from_form(&hint.extras, D, ""),
    )
}

pub(crate) fn is_cache_mark(value: &str) -> bool {
    serde_json::from_str::<Option<serde::de::IgnoredAny>>(value).is_ok_and(|v| v.is_some())
}

fn marks_cache(object: &str) -> bool {
    #[derive(serde::Deserialize)]
    struct Marked {
        cache_control: Option<serde::de::IgnoredAny>,
    }
    serde_json::from_str::<Marked>(object).is_ok_and(|m| m.cache_control.is_some())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Request,
    Reply,
}

pub(crate) struct BlockEncoder {
    pub(crate) target: Origin,
    pub(crate) side: Side,
    pub(crate) rewrites: Rewrites,
    pub(crate) breakpoints: usize,
    pub(crate) media: Media,
}

impl BlockEncoder {
    pub(crate) fn new(target: Origin, side: Side) -> Self {
        BlockEncoder {
            target,
            side,
            rewrites: Rewrites::default(),
            breakpoints: 0,
            media: match side {
                Side::Request => Media::deferred(),
                Side::Reply => Media::inline(),
            },
        }
    }

    pub(crate) fn cache(&mut self, hint: Option<&CacheHint>) -> Option<Ext<CacheControlW>> {
        let w = hint.map(encode_cache);
        self.breakpoints += usize::from(w.is_some());
        w
    }

    pub(crate) fn passed_through(&mut self, raw: &RawJson) -> Written {
        self.breakpoints += usize::from(marks_cache(raw.get()));
        raw.into()
    }

    fn id(&mut self, id: &str) -> String {
        match self.side {
            Side::Request => self.rewrites.id(id),
            Side::Reply => id.to_owned(),
        }
    }

    pub(crate) fn name(&mut self, name: &str) -> String {
        match self.side {
            Side::Request => self.rewrites.name(name),
            Side::Reply => name.to_owned(),
        }
    }

    pub(crate) fn blocks(&mut self, blocks: &[Block]) -> Result<Vec<Written>, KppError> {
        let mut out = Vec::with_capacity(blocks.len());
        for b in blocks {
            if let Some(raw) = self.block(b)? {
                out.push(raw);
            }
        }
        Ok(out)
    }

    pub(crate) fn content(
        &mut self,
        blocks: &[Block],
        extras: &kaeso_kpp::Extras,
        scope: &str,
    ) -> Result<Option<StringOr<Written>>, KppError> {
        let form = extras.form_str(D, &scoped(scope, CONTENT_FORM));
        if form == Some("string")
            && let [Block::Text(t)] = blocks
            && t.cache.is_none()
            && t.citations.is_empty()
            && t.extras.is_empty()
        {
            return Ok(Some(StringOr::String(t.text.clone())));
        }
        let list = self.blocks(blocks)?;
        if list.is_empty() && form != Some("array") {
            return Ok(None);
        }
        Ok(Some(StringOr::List(list)))
    }

    pub(crate) fn block(&mut self, block: &Block) -> Result<Option<Written>, KppError> {
        let own = block.extras().is_some_and(|e| e.is_from(D));
        if self.side == Side::Reply
            && !own
            && matches!(
                block,
                Block::Image(_)
                    | Block::Document(_)
                    | Block::Audio(_)
                    | Block::Video(_)
                    | Block::ToolResult(_)
            )
        {
            return Ok(None);
        }
        if let Block::Text(t) = block
            && self.side == Side::Request
            && t.text.is_empty()
            && t.cache.is_none()
            && t.citations.is_empty()
            && !t.extras.is_from(D)
        {
            return Ok(None);
        }
        let raw = match block {
            Block::Text(t) => {
                let citations: Vec<&RawJson> = t
                    .citations
                    .iter()
                    .filter(|c| c.origin.is(D))
                    .map(|c| &c.raw)
                    .collect();
                let w = TextW {
                    ty: "text",
                    text: t.text.as_str(),
                    cache_control: self.cache(t.cache.as_ref()),
                    citations: (!citations.is_empty()).then_some(citations),
                };
                to_written_sized(&own_ext(w, &t.extras), t.text.len())?
            }
            Block::Image(b) => {
                let source = self.source(&b.source, &b.extras, false)?;
                let w = ImageW {
                    ty: "image".into(),
                    source,
                    cache_control: self.cache(b.cache.as_ref()),
                };
                to_written(&own_ext(w, &b.extras))?
            }
            Block::Video(b) => {
                let source = self.source(&b.source, &b.extras, false)?;
                let w = ImageW {
                    ty: "video".into(),
                    source,
                    cache_control: self.cache(b.cache.as_ref()),
                };
                to_written(&own_ext(w, &b.extras))?
            }
            Block::Document(b) => {
                let source = self.source(&b.source, &b.extras, true)?;
                let form = b.extras.form_str(D, CITATIONS_FORM);
                let enabled = match (b.citations, form) {
                    (true, _) => Some(Some(true)),
                    (false, Some("disabled")) => Some(Some(false)),
                    (false, Some("empty")) => Some(None),
                    (false, _) => None,
                };
                let w = DocumentW {
                    ty: "document".into(),
                    source,
                    title: b.title.clone(),
                    context: b.context.clone(),
                    citations: enabled.map(|enabled| {
                        nested_ext(CitationsConfigW { enabled }, &b.extras, "citations")
                    }),
                    cache_control: self.cache(b.cache.as_ref()),
                };
                to_written(&own_ext(w, &b.extras))?
            }
            Block::ToolCall(c) => {
                if self.side == Side::Reply && !own && !c.arguments.is_object() {
                    return Err(KppError::provider(format!(
                        "The provider returned arguments for the tool call `{}` that are not a JSON object, which an Anthropic Messages reply cannot carry; send the request again, or raise `max_tokens` if the reply was cut off.",
                        c.name
                    )));
                }
                let w = ToolUseW {
                    ty: "tool_use".into(),
                    id: self.id(&c.id),
                    name: self.name(&c.name),
                    input: c.arguments.clone().into_inner(),
                    cache_control: self.cache(c.cache.as_ref()),
                };
                to_written(&own_ext(w, &c.extras))?
            }
            Block::ToolResult(r) => {
                let content = self.content(&r.content, &r.extras, "")?;
                let w = ToolResultW {
                    ty: "tool_result".into(),
                    tool_use_id: self.id(&r.call_id),
                    content,
                    is_error: r.is_error.then_some(true),
                    cache_control: self.cache(r.cache.as_ref()),
                };
                to_written(&own_ext(w, &r.extras))?
            }
            Block::Reasoning(r) => return self.reasoning(r),
            Block::Refusal(r) => match self.side {
                Side::Reply => to_written(&TextW::<_, Raw> {
                    ty: "text",
                    text: r.text.as_str(),
                    cache_control: None,
                    citations: None,
                })?,
                Side::Request => {
                    return Err(KppError::unsupported_by(
                        "refusal block",
                        D,
                        "Anthropic has no refusal content block. Remove the refusal from the conversation history or replace it with text.",
                    ));
                }
            },
            Block::Unknown(item) => {
                if item.origin.is(D) {
                    self.passed_through(&item.raw)
                } else if self.side == Side::Reply {
                    return Ok(None);
                } else {
                    return Err(KppError::unsupported_by(
                        "unknown content block",
                        D,
                        "It comes from another API format.",
                    ));
                }
            }
            other => {
                return Err(KppError::unsupported_by(
                    format!("{} block", other.kind()),
                    D,
                    "This version of Kaeso cannot write this kind of content as Anthropic Messages content.",
                ));
            }
        };
        Ok(Some(raw))
    }

    fn reasoning(&mut self, r: &ReasoningBlock) -> Result<Option<Written>, KppError> {
        let keep = match self.side {
            Side::Request => replays_to(r, &self.target),
            Side::Reply => match reasoning_reply_policy(r.origin.as_ref(), D) {
                ReplyPolicy::Keep => true,
                ReplyPolicy::Seal if !signed(r) => true,
                ReplyPolicy::Carry | ReplyPolicy::Seal => {
                    let w = ThinkingW {
                        ty: "thinking".into(),
                        thinking: carried_thinking(r),
                        signature: Some(crate::continuity::wrap_reasoning(r)),
                    };
                    return Ok(Some(to_written(&w)?));
                }
                _ => false,
            },
        };
        if !keep {
            return Ok(None);
        }
        if let Some(redacted) = r.opaque_of(OpaqueKind::AnthropicRedactedThinking) {
            let w = RedactedThinkingW {
                ty: "redacted_thinking".into(),
                data: redacted.data.clone(),
            };
            return Ok(Some(to_written(&own_ext(w, &r.extras))?));
        }
        let signature = match r
            .opaque_of(OpaqueKind::AnthropicThinkingSignature)
            .filter(|o| !o.data.is_empty())
        {
            Some(o) => Some(o.data.clone()),
            None if r.extras.form_flag(D, EMPTY_SIGNATURE_FORM) => Some(String::new()),
            None if r.extras.is_from(D) => None,
            None => return Ok(None),
        };
        let w = ThinkingW {
            ty: "thinking".into(),
            thinking: r.text.concat(),
            signature,
        };
        Ok(Some(to_written(&own_ext(w, &r.extras))?))
    }

    fn source(
        &mut self,
        source: &Source,
        extras: &kaeso_kpp::Extras,
        document: bool,
    ) -> Result<Written, KppError> {
        let raw = match source {
            Source::Base64(s) => to_written(&nested_ext(
                BytesSourceW {
                    ty: "base64",
                    media_type: &s.media_type,
                    data: self.media.base64(s),
                },
                extras,
                "source",
            ))?,
            Source::Text(s) if document => to_written(&nested_ext(
                DataSourceW {
                    ty: "text".into(),
                    media_type: s.media_type.clone(),
                    data: s.data.clone(),
                },
                extras,
                "source",
            ))?,
            Source::Url(url) if is_data_url(url) && !extras.is_from(D) => {
                let Some((media_type, data)) = parse_base64_data_url(url) else {
                    return Err(KppError::unsupported_by(
                        "data URL without base64 encoding",
                        D,
                        "Send the file as a base64 data URL or as base64 data.",
                    ));
                };
                to_written(&DataSourceW {
                    ty: "base64".into(),
                    media_type,
                    data,
                })?
            }
            Source::Url(url) => to_written(&nested_ext(
                UrlSourceW {
                    ty: "url".into(),
                    url: url.clone(),
                },
                extras,
                "source",
            ))?,
            Source::FileId(f) if f.origin.is(D) || self.side == Side::Request => {
                to_written(&nested_ext(
                    FileSourceW {
                        ty: "file".into(),
                        file_id: f.id.clone(),
                    },
                    extras,
                    "source",
                ))?
            }
            Source::Text(_) => {
                return Err(KppError::unsupported_by(
                    "text image source",
                    D,
                    "Send the image as base64 data, a URL or an Anthropic file id.",
                ));
            }
            Source::FileId(_) => {
                return Err(KppError::unsupported_by(
                    "file id from another provider",
                    D,
                    "Provider file ids only work with the provider that issued them.",
                ));
            }
            _ => {
                return Err(KppError::unsupported_by(
                    "content source",
                    D,
                    "This version of Kaeso cannot write this kind of source as Anthropic Messages content.",
                ));
            }
        };
        Ok(raw)
    }
}

pub(crate) fn own_ext<T>(known: T, extras: &kaeso_kpp::Extras) -> Ext<T> {
    Ext::with(
        known,
        extra_for(extras, D),
        verbatim_from_form(extras, D, ""),
    )
}

pub(crate) fn empty_parameters() -> Raw {
    RawValue::from_string(r#"{"type":"object","properties":{}}"#.to_owned())
        .unwrap_or_else(|_| empty_object())
}

/// Whether a request to `target` takes `r` back as a thinking block: reasoning `target` can
/// verify, no OpenAI encrypted reasoning that an app moved into a thinking signature, and for
/// a Claude model only signed or redacted thinking, as Claude refuses any other, and none with a
/// signature that can't be Claude's.
pub(crate) fn replays_to(r: &ReasoningBlock, target: &Origin) -> bool {
    let claude = crate::cross::claude_model(target);
    reasoning_replayable(r, target)
        && (signed(r) || !claude)
        && !r.opaque.iter().any(|o| {
            o.kind == OpaqueKind::AnthropicThinkingSignature
                && (crate::cross::openai_encrypted(&o.data) || (claude && hexadecimal(&o.data)))
        })
}

// Claude signs with base64 of several hundred bytes. vLLM signs with a UUID and MiniMax with a
// hash, both in hexadecimal digits.
fn hexadecimal(signature: &str) -> bool {
    signature
        .bytes()
        .all(|b| b.is_ascii_hexdigit() || b == b'-')
}

/// Whether `r` carries a non-empty signature or redacted data, which only its writer can verify.
pub(crate) fn signed(r: &ReasoningBlock) -> bool {
    r.opaque_of(OpaqueKind::AnthropicRedactedThinking).is_some()
        || r.opaque_of(OpaqueKind::AnthropicThinkingSignature)
            .is_some_and(|o| !o.data.is_empty())
}

pub(crate) fn carried_thinking(r: &ReasoningBlock) -> String {
    r.summary
        .iter()
        .chain(r.text.iter())
        .filter(|t| !t.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join("\n\n")
}
