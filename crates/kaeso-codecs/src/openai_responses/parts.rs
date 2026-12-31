use kaeso_kpp::{
    Block, CacheHint, Citation, DocumentBlock, Extras, ImageBlock, KppError, Opaque, OpaqueKind,
    Origin, RawItem, RawJson, ReasoningBlock, RefusalBlock, Source, TextBlock, ToolCallBlock,
    ToolResultBlock,
};
use serde_json::value::RawValue;

use super::DIALECT;
use super::node::Node;
use super::overrides::{Key, Overrides, apply, string_key, text_parts_key};
use super::profile::ResponsesProfile;
use super::request::Names;
use super::wire;
use crate::cross::{ReplyPolicy, opaque_replayable, reasoning_replayable, reply_policy};
use crate::inline_media::Media;
use crate::read::Piece;
use crate::wire::{StringOr, type_tag};

pub(super) const BREAKPOINT: &str = "breakpoint";
pub(super) const ARGS_STRING: &str = "args_string";
pub(super) const ARGS_BLANK: &str = "args_blank";
pub(super) const PARTS: &str = "parts";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TextKind {
    Input,
    AssistantInput,
    Output,
}

// A data URL with parameters, or with data that isn't base64, stays as written: a link, or a
// part kept raw.
pub(super) fn parse_data_url(url: &str) -> Option<Result<Source, KppError>> {
    let parsed = crate::wire::parse_data_url(url).filter(|d| d.header.is_none())?;
    Some(Source::base64(parsed.media_type, parsed.data))
}

fn default_filename(media_type: &str) -> String {
    let ext = match media_type {
        "application/pdf" => "pdf",
        "text/plain" => "txt",
        "text/markdown" => "md",
        "text/csv" => "csv",
        "application/json" => "json",
        _ => "bin",
    };
    format!("document.{ext}")
}

pub(super) fn is_plain_text(block: &Block) -> Option<&str> {
    match block {
        Block::Text(t)
            if t.citations.is_empty()
                && !is_breakpoint(t.cache.as_ref())
                && (t.extras.is_empty() || !t.extras.is_from(DIALECT)) =>
        {
            Some(&t.text)
        }
        _ => None,
    }
}

fn is_breakpoint(cache: Option<&CacheHint>) -> bool {
    cache.is_some_and(|c| c.extras.form_flag(DIALECT, BREAKPOINT))
}

fn breakpoint_node(cache: Option<&CacheHint>) -> Option<Node> {
    is_breakpoint(cache).then(|| Node::obj().with("mode", Node::str("explicit")))
}

fn breakpoint_from(value: Option<&serde_json::Value>, origin: &Origin) -> Option<CacheHint> {
    match value {
        Some(serde_json::Value::Object(_)) => {
            let mut hint = CacheHint::new(None);
            hint.extras = Extras::new(origin.clone()).with_form(BREAKPOINT, true.into());
            Some(hint)
        }
        _ => None,
    }
}

fn annotations(text: &TextBlock) -> Node {
    Node::Arr(
        text.citations
            .iter()
            .filter(|c| reply_policy(Some(&c.origin), DIALECT) == ReplyPolicy::Keep)
            .map(|c| Node::raw(&c.raw))
            .collect(),
    )
}

pub(super) fn text_part(t: &TextBlock, kind: TextKind) -> Node {
    let node = match kind {
        TextKind::Input => Node::obj()
            .with("type", Node::str("input_text"))
            .with("text", Node::str(&t.text)),
        TextKind::AssistantInput => Node::obj()
            .with("type", Node::str("output_text"))
            .with("text", Node::str(&t.text))
            .with("annotations", annotations(t)),
        TextKind::Output => Node::obj()
            .with("type", Node::str("output_text"))
            .with("annotations", annotations(t))
            .with("logprobs", Node::Arr(Vec::new()))
            .with("text", Node::str(&t.text)),
    };
    node.with_opt("prompt_cache_breakpoint", breakpoint_node(t.cache.as_ref()))
}

pub(super) fn refusal_part(text: &str) -> Node {
    Node::obj()
        .with("type", Node::str("refusal"))
        .with("refusal", Node::str(text))
}

// An app's own spelling of a file, such as base64 without padding, is an override recorded
// against the canonical data URL; that one is written in place, so the override still applies.
fn data_url(s: &kaeso_kpp::Base64Source, extras: &Extras, key: &str, media: &mut Media) -> Node {
    let header = format!("data:{};base64", s.media_type);
    if super::overrides::has_canon(extras, DIALECT, key) {
        return Node::str(s.data_url_with(&header));
    }
    Node::str(media.data_url(s, &header))
}

fn image_part(b: &ImageBlock, media: &mut Media) -> Option<Node> {
    let node = Node::obj().with("type", Node::str("input_image"));
    let node = match &b.source {
        Source::Url(u) => node.with("image_url", Node::str(u)),
        Source::Base64(s) => node.with("image_url", data_url(s, &b.extras, "image_url", media)),
        Source::FileId(f) => node.with("file_id", Node::str(&f.id)),
        _ => return None,
    };
    let detail = crate::cross::openai_image_detail(&b.extras, DIALECT);
    Some(
        node.with_opt("detail", detail.as_ref().map(Node::raw))
            .with_opt("prompt_cache_breakpoint", breakpoint_node(b.cache.as_ref())),
    )
}

fn file_part(b: &DocumentBlock, media: &mut Media) -> Option<Node> {
    let node = Node::obj().with("type", Node::str("input_file"));
    let node = match &b.source {
        Source::Url(u) => node.with("file_url", Node::str(u)),
        Source::Base64(s) => node
            .with("filename", Node::str(default_filename(&s.media_type)))
            .with("file_data", data_url(s, &b.extras, "file_data", media)),
        Source::FileId(f) => node.with("file_id", Node::str(&f.id)),
        _ => return None,
    };
    Some(node.with_opt("prompt_cache_breakpoint", breakpoint_node(b.cache.as_ref())))
}

pub(super) fn canonical_part(block: &Block, kind: TextKind, media: &mut Media) -> Option<Node> {
    match block {
        Block::Text(t) => Some(text_part(t, kind)),
        Block::Refusal(r) => Some(refusal_part(&r.text)),
        Block::Image(b) => image_part(b, media),
        Block::Document(b) => file_part(b, media),
        Block::Unknown(item) if item.origin.is(DIALECT) => Some(Node::raw(&item.raw)),
        _ => None,
    }
}

pub(super) fn encode_part(block: &Block, kind: TextKind, media: &mut Media) -> Option<Node> {
    let mut node = canonical_part(block, kind, media)?;
    if let Some(extras) = block.extras() {
        super::overrides::apply(extras, DIALECT, "", &[], &mut node);
    }
    Some(node)
}

pub(super) fn is_content(block: &Block) -> bool {
    matches!(
        block,
        Block::Text(_)
            | Block::Refusal(_)
            | Block::Image(_)
            | Block::Document(_)
            | Block::Unknown(_)
    )
}

fn unknown(raw: Piece<'_>, origin: &Origin) -> Block {
    Block::Unknown(RawItem::new(origin.clone(), RawJson::from(raw)))
}

pub(super) fn decode_part<'a>(raw: impl Into<Piece<'a>>, kind: TextKind, origin: &Origin) -> Block {
    let raw: Piece<'a> = raw.into();
    let tag = type_tag(raw).ok().flatten();
    let typed = match tag.as_deref() {
        Some("input_text" | "output_text") => raw.read::<wire::TextPart>().map(|p| {
            let mut t = TextBlock::new(p.text);
            t.citations = p
                .annotations
                .unwrap_or_default()
                .iter()
                .map(|a| Citation::new(origin.clone(), RawJson::from(&**a)))
                .collect();
            t.cache = breakpoint_from(p.prompt_cache_breakpoint.as_ref(), origin);
            Block::Text(t)
        }),
        Some("refusal") => raw
            .read::<wire::RefusalPart>()
            .map(|p| Block::Refusal(RefusalBlock::new(p.refusal))),
        Some("input_image") => raw.read::<wire::ImagePart>().and_then(|p| {
            let source = match (p.image_url, p.file_id) {
                (Some(url), None) => match parse_data_url(&url) {
                    Some(source) => source.ok()?,
                    None => Source::Url(url),
                },
                (None, Some(id)) => Source::file_id(origin.clone(), id),
                _ => return None,
            };
            let mut b = ImageBlock::new(source);
            b.cache = breakpoint_from(p.prompt_cache_breakpoint.as_ref(), origin);
            Some(Block::Image(b))
        }),
        Some("input_file") => raw.read::<wire::FilePart>().and_then(|p| {
            let source = match (p.file_data, p.file_url, p.file_id) {
                (Some(data), None, None) => parse_data_url(&data)?.ok()?,
                (None, Some(url), None) => Source::Url(url),
                (None, None, Some(id)) => Source::file_id(origin.clone(), id),
                _ => return None,
            };
            let mut b = DocumentBlock::new(source);
            b.cache = breakpoint_from(p.prompt_cache_breakpoint.as_ref(), origin);
            Some(Block::Document(b))
        }),
        _ => None,
    };
    let Some(mut block) = typed else {
        return unknown(raw, origin);
    };
    set_extras(&mut block, Extras::new(origin.clone()));
    let overrides = part_keys(raw, &block, kind).or_else(|| {
        canonical_part(&block, kind, &mut Media::inline())
            .map(|canon| Overrides::diff(&canon, raw, &[]))
    });
    if let (Some(overrides), Some(extras)) = (overrides, extras_mut(&mut block)) {
        overrides.record(extras, "");
    }
    block
}

// In a request, `text_part` and `refusal_part` hold what the part's own keys hold, but for the
// type, which follows the message's role, and the annotations, which only assistant text writes.
fn part_keys(raw: Piece<'_>, block: &Block, kind: TextKind) -> Option<Overrides> {
    let assistant = match kind {
        TextKind::Input => false,
        TextKind::AssistantInput => true,
        TextKind::Output => return None,
    };
    let (ty, required): (&str, &[&str]) = match block {
        Block::Text(t) if t.cache.is_none() => (
            if assistant {
                "output_text"
            } else {
                "input_text"
            },
            &["type", "text"],
        ),
        Block::Refusal(_) => ("refusal", &["type", "refusal"]),
        _ => return None,
    };
    let text = matches!(block, Block::Text(_));
    let mut annotations = false;
    let overrides = Overrides::by_keys(raw, required, |k, v| match k {
        "type" => string_key(v, ty),
        "text" if text => Key::Same,
        "refusal" if !text => Key::Same,
        "annotations" if text && assistant => {
            annotations = true;
            if v.trim_start().starts_with('[') {
                Key::Same
            } else {
                Key::Unsure
            }
        }
        "prompt_cache_breakpoint" if text => Key::Unsure,
        _ => Key::Extra,
    })?;
    Some(if text && assistant && !annotations {
        overrides.unset("annotations", serde_json::Value::Array(Vec::new()))
    } else {
        overrides
    })
}

pub(super) fn extras_mut(block: &mut Block) -> Option<&mut Extras> {
    match block {
        Block::Text(b) => Some(&mut b.extras),
        Block::Image(b) => Some(&mut b.extras),
        Block::Document(b) => Some(&mut b.extras),
        Block::ToolCall(b) => Some(&mut b.extras),
        Block::ToolResult(b) => Some(&mut b.extras),
        Block::Reasoning(b) => Some(&mut b.extras),
        Block::Refusal(b) => Some(&mut b.extras),
        _ => None,
    }
}

fn set_extras(block: &mut Block, extras: Extras) {
    if let Some(e) = extras_mut(block) {
        *e = extras;
    }
}

pub(super) fn decode_parts(
    content: StringOr<Piece<'_>>,
    kind: TextKind,
    origin: &Origin,
) -> Vec<Block> {
    match content {
        StringOr::String(s) => vec![Block::Text(TextBlock::new(s))],
        StringOr::List(parts) => parts
            .iter()
            .map(|p| decode_part(*p, kind, origin))
            .collect(),
    }
}

pub(super) fn single_string(blocks: &[&Block]) -> Option<String> {
    match blocks {
        [b] => is_plain_text(b).map(str::to_owned),
        _ => None,
    }
}

pub(super) fn content_node(
    blocks: &[&Block],
    kind: TextKind,
    owner: &Extras,
    media: &mut Media,
) -> Node {
    if !owner.form_flag(DIALECT, PARTS)
        && let Some(s) = single_string(blocks)
    {
        return Node::str(s);
    }
    Node::Arr(
        blocks
            .iter()
            .filter_map(|b| encode_part(b, kind, media))
            .collect(),
    )
}

pub(super) fn arguments_from(text: String, extras: &mut Extras) -> RawJson {
    if text.trim().is_empty() {
        extras.form.insert(ARGS_BLANK.to_owned(), text.into());
        return RawJson::empty_object();
    }
    if serde_json::from_str::<&RawValue>(&text).is_ok() {
        return RawJson::from_string(text).unwrap_or_else(|_| RawJson::null());
    }
    extras.form.insert(ARGS_STRING.to_owned(), true.into());
    RawJson::from_serialize(&text).unwrap_or_else(|_| RawJson::null())
}

pub(super) fn arguments_text(call: &ToolCallBlock) -> String {
    if call.extras.is_from(DIALECT)
        && let Some(blank) = call.extras.form_str(DIALECT, ARGS_BLANK)
    {
        return blank.to_owned();
    }
    let wrapped = call.extras.form_flag(DIALECT, ARGS_STRING)
        || (!call.extras.is_from(DIALECT) && call.arguments.get().trim_start().starts_with('"'));
    if wrapped && let Ok(s) = call.arguments.parse::<String>() {
        return s;
    }
    call.arguments.get().to_owned()
}

pub(super) fn function_call_item(
    call_id: &str,
    name: &str,
    arguments: &str,
    id_status: Option<(&str, &str)>,
) -> Node {
    let mut node = Node::obj();
    if let Some((id, _)) = id_status {
        node.insert("id", Node::str(id));
    }
    node.insert("type", Node::str("function_call"));
    if let Some((_, status)) = id_status {
        node.insert("status", Node::str(status));
    }
    node.with("arguments", Node::str(arguments))
        .with("call_id", Node::str(call_id))
        .with("name", Node::str(name))
}

pub(super) fn decode_function_call<'a>(
    raw: impl Into<Piece<'a>>,
    origin: &Origin,
    id_status: Option<(&str, &str)>,
) -> Option<ToolCallBlock> {
    let raw: Piece<'a> = raw.into();
    let w: wire::FunctionCallItem = raw.read()?;
    let keys = id_status.is_none().then(|| {
        Overrides::by_keys(raw, &["type"], |k, v| match k {
            "type" => string_key(v, "function_call"),
            "arguments" | "call_id" | "name" => Key::Same,
            _ => Key::Extra,
        })
    });
    let overrides = keys.flatten().unwrap_or_else(|| {
        let canon = function_call_item(&w.call_id, &w.name, &w.arguments, id_status);
        Overrides::diff(&canon, raw, &[])
    });
    let mut extras = Extras::new(origin.clone());
    let args = arguments_from(w.arguments, &mut extras);
    overrides.record(&mut extras, "");
    strip_kaeso_id(&mut extras);
    let mut call = ToolCallBlock::new(w.call_id, w.name, args);
    call.extras = extras;
    Some(call)
}

pub(super) fn function_call_output_item(
    call_id: &str,
    result: &ToolResultBlock,
    media: &mut Media,
) -> Node {
    let blocks: Vec<&Block> = result.content.iter().collect();
    let output = if blocks.is_empty() && !result.extras.form_flag(DIALECT, PARTS) {
        Node::str("")
    } else {
        content_node(&blocks, TextKind::Input, &result.extras, media)
    };
    Node::obj()
        .with("type", Node::str("function_call_output"))
        .with("call_id", Node::str(call_id))
        .with("output", output)
}

pub(super) fn decode_function_call_output<'a>(
    raw: impl Into<Piece<'a>>,
    origin: &Origin,
) -> Option<ToolResultBlock> {
    let raw: Piece<'a> = raw.into();
    let w: wire::FunctionCallOutputItem<'_> = raw.read()?;
    let is_list = matches!(w.output, StringOr::List(_));
    let content = decode_parts(w.output, TextKind::Input, origin);
    let mut result = ToolResultBlock::new(w.call_id, content);
    result.extras = Extras::new(origin.clone());
    if is_list {
        let blocks: Vec<&Block> = result.content.iter().collect();
        if blocks.is_empty() || single_string(&blocks).is_some() {
            result.extras.form.insert(PARTS.to_owned(), true.into());
        }
    }
    Overrides::by_keys(raw, &["type"], |k, v| match k {
        "type" => string_key(v, "function_call_output"),
        "call_id" | "output" => Key::Same,
        _ => Key::Extra,
    })
    .unwrap_or_else(|| {
        let canon = function_call_output_item(&result.call_id, &result, &mut Media::inline());
        Overrides::diff(&canon, raw, &["output"])
    })
    .record(&mut result.extras, "");
    Some(result)
}

pub(super) fn reasoning_item(
    id: Option<&str>,
    summary: &[String],
    encrypted: Option<&str>,
    text: &[String],
) -> Node {
    let part = |ty: &str, t: &str| {
        Node::obj()
            .with("type", Node::str(ty))
            .with("text", Node::str(t))
    };
    let mut node = Node::obj();
    if let Some(id) = id {
        node.insert("id", Node::str(id));
    }
    node.insert("type", Node::str("reasoning"));
    node.insert(
        "summary",
        Node::Arr(summary.iter().map(|s| part("summary_text", s)).collect()),
    );
    if let Some(enc) = encrypted {
        node.insert("encrypted_content", Node::str(enc));
    }
    if !text.is_empty() {
        node.insert(
            "content",
            Node::Arr(text.iter().map(|s| part("reasoning_text", s)).collect()),
        );
    }
    node
}

pub(super) const KAESO_ID: &str = "kaeso_id";

fn reasoning_sendable(block: &ReasoningBlock) -> bool {
    !block.extras.form_flag(DIALECT, KAESO_ID)
        || block
            .opaque_of(OpaqueKind::OpenAiEncryptedReasoning)
            .is_some()
}

// A provider whose reasoning reaches apps sealed (`cross::sealed_reasoning`) never wrote an
// `encrypted_content` an app sends unsealed, such as a Claude thinking signature the Grok Build TUI
// copies into a Grok turn, and refuses it: 400 "Could not decrypt the provided encrypted_content".
pub(super) fn unsealed_for_a_sealing_target(block: &ReasoningBlock, target: &Origin) -> bool {
    crate::cross::sealed_reasoning(target)
        && block.opaque.iter().any(|o| {
            o.kind == OpaqueKind::OpenAiEncryptedReasoning
                && o.origin.provider.is_none()
                && o.origin.family.is_none()
        })
}

pub(super) fn is_kaeso_id(id: &str) -> bool {
    ["msg_kaeso_", "fc_kaeso_", "ctc_kaeso_", "rs_kaeso_"]
        .iter()
        .any(|p| id.starts_with(p))
}

pub(super) fn strip_kaeso_id(extras: &mut Extras) {
    if let Some(serde_json::Value::Object(set)) = extras.form.get_mut("set")
        && set
            .get("id")
            .and_then(serde_json::Value::as_str)
            .is_some_and(is_kaeso_id)
    {
        set.remove("id");
    }
}

fn opaque_for<'a>(block: &'a ReasoningBlock, kind: OpaqueKind, target: &Origin) -> Option<&'a str> {
    block
        .opaque
        .iter()
        .find(|o| o.kind == kind && opaque_replayable(o, target))
        .map(|o| o.data.as_str())
}

/// What the provider gets of a reasoning item, none if it would refuse the item or find nothing in
/// it. The reply names an item left out for no one's encryption.
pub(super) fn sent_reasoning(
    block: &ReasoningBlock,
    target: &Origin,
    stateless: bool,
    names: &mut Names<'_>,
) -> Option<Node> {
    let profile = names.responses_profile();
    let encrypted = block.opaque_of(OpaqueKind::OpenAiEncryptedReasoning);
    let readable =
        || readable_reasoning(block).filter(|_| profile.is_some_and(|p| p.readable_reasoning));
    if !reasoning_replayable(block, target) {
        let item = block.origin.as_ref().is_some_and(|o| o.dialect == DIALECT);
        return readable().filter(|_| item);
    }
    if !reasoning_sendable(block) || (stateless && encrypted.is_none()) {
        return None;
    }
    let refused = |p: ResponsesProfile| encrypted.is_some_and(|o| !p.takes_encrypted(&o.data));
    if unsealed_for_a_sealing_target(block, target) || profile.is_some_and(refused) {
        return readable();
    }
    if block.text.is_empty() && profile.is_some_and(|p| p.reasoning_needs_text) {
        let sent = readable_reasoning(block);
        if sent.is_none() {
            let id = opaque_for(block, OpaqueKind::OpenAiReasoningItemId, target);
            names.leave_out(id.map_or("reasoning".to_owned(), |id| format!("reasoning {id}")));
        }
        return sent;
    }
    let mut node = reasoning_node(block, target, None);
    apply(&block.extras, DIALECT, "", &[], &mut node);
    Some(node)
}

// A reasoning item with only what can be read of it, as one part of its `content`: llama.cpp
// refuses an item without one and, like vLLM, reads the first part alone.
// https://github.com/ggml-org/llama.cpp/blob/7d7f028753/tools/server/server-chat.cpp#L266
fn readable_reasoning(block: &ReasoningBlock) -> Option<Node> {
    let mut readable = block.text.concat();
    if readable.is_empty() {
        readable = block.summary.join("\n\n");
    }
    let id = block.opaque_of(OpaqueKind::OpenAiReasoningItemId);
    let id = id.map(|o| o.data.as_str());
    (!readable.trim().is_empty()).then(|| reasoning_item(id, &[], None, &[readable]))
}

pub(super) fn reasoning_node(
    block: &ReasoningBlock,
    target: &Origin,
    generated_id: Option<&str>,
) -> Node {
    let id = opaque_for(block, OpaqueKind::OpenAiReasoningItemId, target).or(generated_id);
    let enc = opaque_for(block, OpaqueKind::OpenAiEncryptedReasoning, target);
    reasoning_item(id, &block.summary, enc, &block.text)
}

pub(super) fn carried_summaries(block: &ReasoningBlock) -> Vec<String> {
    let text = block.text.concat();
    (!text.is_empty())
        .then_some(text)
        .into_iter()
        .chain(block.summary.iter().cloned())
        .collect()
}

pub(super) fn decode_reasoning<'a>(
    raw: impl Into<Piece<'a>>,
    origin: &Origin,
) -> Option<ReasoningBlock> {
    let raw: Piece<'a> = raw.into();
    let w: wire::ReasoningItem = raw.read()?;
    if let Some(block) = w
        .encrypted_content
        .as_deref()
        .and_then(crate::continuity::unwrap_reasoning)
    {
        return Some(block);
    }
    let has_summary = w.summary.is_some();
    let mut block = ReasoningBlock::new(origin.clone());
    block.summary = w
        .summary
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.text)
        .collect();
    block.text = w
        .content
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.text)
        .collect();
    if w.id.as_deref().is_some_and(is_kaeso_id) {
        block.extras.form.insert(KAESO_ID.to_owned(), true.into());
    }
    let kaeso = std::mem::take(&mut block.extras.form);
    block.extras = Extras::new(origin.clone());
    block.extras.form = kaeso;
    let present = |held: bool| if held { Key::Same } else { Key::Extra };
    let keys = Overrides::by_keys(raw, &["type", "summary"], |k, v| match k {
        "type" => string_key(v, "reasoning"),
        "id" => present(w.id.is_some()),
        "encrypted_content" => present(w.encrypted_content.is_some()),
        "summary" if has_summary => text_parts_key(v, "summary_text"),
        "summary" => Key::Unsure,
        "content" if block.text.is_empty() => Key::Extra,
        "content" => text_parts_key(v, "reasoning_text"),
        _ => Key::Extra,
    });
    keys.unwrap_or_else(|| {
        let canon = reasoning_item(
            w.id.as_deref(),
            &block.summary,
            w.encrypted_content.as_deref(),
            &block.text,
        );
        Overrides::diff(&canon, raw, &[])
    })
    .record(&mut block.extras, "");
    let id = w.id.filter(|id| !is_kaeso_id(id));
    let kept = [
        (OpaqueKind::OpenAiReasoningItemId, id),
        (OpaqueKind::OpenAiEncryptedReasoning, w.encrypted_content),
    ];
    block.opaque = kept
        .into_iter()
        .filter_map(|(kind, data)| Some(Opaque::new(origin.clone(), kind, data?)))
        .collect();
    Some(block)
}

pub(super) fn web_search_call_item(id: &str, status: &str, query: Option<&str>) -> Node {
    let node = Node::obj()
        .with("id", Node::str(id))
        .with("type", Node::str("web_search_call"))
        .with("status", Node::str(status));
    match query {
        Some(q) => node.with(
            "action",
            Node::obj()
                .with("type", Node::str("search"))
                .with("query", Node::str(q)),
        ),
        None => node,
    }
}

pub(super) fn generated_id(prefix: &str, response_id: &str, output_index: u32) -> String {
    let clean: String = response_id
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    format!("{prefix}_kaeso_{clean}_{output_index}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_urls() {
        assert_eq!(
            parse_data_url("data:image/png;base64,AAAA"),
            Some(Ok(Source::bytes("image/png", vec![0u8; 3])))
        );
        assert!(parse_data_url("data:image/png;base64,%%").is_some_and(|r| r.is_err()));
        assert_eq!(parse_data_url("data:image/png;charset=x;base64,AA"), None);
        assert_eq!(parse_data_url("https://x"), None);
        assert_eq!(parse_data_url("data:text/plain,hi"), None);
        assert_eq!(default_filename("application/pdf"), "document.pdf");
        assert_eq!(generated_id("msg", "msg_01AB-c", 2), "msg_kaeso_msg01ABc_2");
        assert!(is_kaeso_id("fc_kaeso_x_1"));
        assert!(is_kaeso_id("ctc_kaeso_x_1"));
        assert!(!is_kaeso_id("fc_0d9d96706c3569bb"));
    }
}
