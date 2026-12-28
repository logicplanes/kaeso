//! The text in what Kaeso passes on as an app or a provider wrote it: items it has no form for,
//! fields it doesn't know, citations and transcripts.

use kaeso_codecs::raw_text::{self, Piece};
use kaeso_core::assembler::Replaced;
use kaeso_kpp::{Block, Extras, HEADER_PREFIX, QuestionKind, RawJson, Request};

// Fields beside a request's messages, or beside a reply's text, that set or name something, and
// a reply's repeat of the request. A field missing here is read.
const SETTINGS: &[&str] = &[
    "access_programs",
    "action",
    "amazon-bedrock-guardrailConfig",
    "apply_text_normalization",
    "aspect_ratio",
    "background",
    "billing",
    "cache_control",
    "cachedContent",
    "client_metadata",
    "complexity",
    "container",
    "content_type",
    "context_length_exceeded_behavior",
    "context_management",
    "conversation",
    "embedContentConfig",
    "embedding_type",
    "function_call",
    "functions",
    "generationConfig",
    "generationId",
    "include",
    "incomplete_details",
    "inference_geo",
    "input_fidelity",
    "input_transformations",
    "input_type",
    "instructions",
    "labels",
    "language_preference",
    "last_updated_after_filter",
    "mcp_servers",
    "media",
    "metadata",
    "models",
    "modelStatus",
    "moderation",
    "output_config",
    "output_dtype",
    "output_format",
    "outputFormat",
    "previous_response_id",
    "prompt_annotations",
    "prompt_cache_key",
    "prompt_cache_options",
    "prompt_cache_retention",
    "prompt_filter_results",
    "prompt_mode",
    "promptFeedback",
    "provider",
    "providerOptions",
    "quality",
    "reasoning_format",
    "reasoning_history",
    "resolution",
    "response_format",
    "safety_identifier",
    "safety_model",
    "safetySettings",
    "search_after_date_filter",
    "search_domain_filter",
    "search_language_filter",
    "search_mode",
    "search_parameters",
    "search_recency_filter",
    "service_tier",
    "serviceTier",
    "stream_options",
    "style",
    "system_fingerprint",
    "task",
    "taskType",
    "text",
    "tool_choice",
    "tools",
    "transforms",
    "truncate",
    "truncation",
    "user",
    "venice_parameters",
    "verbosity",
    "web_search_options",
    "x_groq",
];

pub(super) type Visit<'v> = &'v mut dyn FnMut(Piece<'_>) -> Option<String>;

fn raw_texts(path: &str, raw: &RawJson, out: &mut Vec<String>) {
    out.extend(raw_text::texts(path, raw));
}

fn rewrite(path: &str, raw: &mut RawJson, visit: Visit<'_>) -> bool {
    match raw_text::replace(path, raw, visit) {
        Some(new) => {
            *raw = new;
            true
        }
        None => false,
    }
}

fn rewrite_text(text: &mut String, visit: Visit<'_>) -> bool {
    match (!text.is_empty())
        .then(|| visit(Piece::Text(text)))
        .flatten()
    {
        Some(new) => {
            *text = new;
            true
        }
        None => false,
    }
}

fn extras_mut(block: &mut Block) -> Option<&mut Extras> {
    match block {
        Block::Text(b) => Some(&mut b.extras),
        Block::Image(b) => Some(&mut b.extras),
        Block::Document(b) => Some(&mut b.extras),
        Block::Audio(b) => Some(&mut b.extras),
        Block::Video(b) => Some(&mut b.extras),
        Block::ToolCall(b) => Some(&mut b.extras),
        Block::ToolResult(b) => Some(&mut b.extras),
        Block::Refusal(b) => Some(&mut b.extras),
        Block::Json(b) => Some(&mut b.extras),
        _ => None,
    }
}

/// The texts of a block beside the one its form holds, in the order `rewrite_block` visits them.
pub(super) fn block_texts(block: &Block) -> Vec<String> {
    let mut out = Vec::new();
    match block {
        Block::Unknown(item) => raw_texts("", &item.raw, &mut out),
        Block::Text(t) => {
            for citation in &t.citations {
                raw_texts("", &citation.raw, &mut out);
            }
        }
        Block::Document(d) => {
            let named = d.title.iter().chain(&d.context);
            out.extend(named.filter(|t| !t.is_empty()).cloned());
        }
        Block::Audio(a) => out.extend(a.transcript.clone().filter(|t| !t.is_empty())),
        Block::Reasoning(_) => return out,
        _ => {}
    }
    if let Some(extras) = block.extras() {
        for (key, raw) in &extras.fields {
            raw_texts(key, raw, &mut out);
        }
    }
    out
}

pub(super) fn rewrite_block(block: &mut Block, visit: Visit<'_>) -> bool {
    let mut changed = false;
    match block {
        Block::Unknown(item) => changed |= rewrite("", &mut item.raw, visit),
        Block::Text(t) => {
            for citation in &mut t.citations {
                changed |= rewrite("", &mut citation.raw, visit);
            }
        }
        Block::Document(d) => {
            for text in d.title.iter_mut().chain(&mut d.context) {
                changed |= rewrite_text(text, visit);
            }
        }
        Block::Audio(a) => {
            if let Some(text) = a.transcript.as_mut() {
                changed |= rewrite_text(text, visit);
            }
        }
        _ => {}
    }
    if let Some(extras) = extras_mut(block) {
        for (key, raw) in &mut extras.fields {
            changed |= rewrite(key, raw, visit);
        }
    }
    changed
}

/// The texts in the fields of a message Kaeso doesn't know.
pub(super) fn message_texts(extras: &Extras) -> Vec<String> {
    let mut out = Vec::new();
    for (key, raw) in &extras.fields {
        raw_texts(key, raw, &mut out);
    }
    out
}

pub(super) fn rewrite_message(extras: &mut Extras, visit: Visit<'_>) -> bool {
    let mut changed = false;
    for (key, raw) in &mut extras.fields {
        changed |= rewrite(key, raw, visit);
    }
    changed
}

// Forwarded headers, such as `anthropic-beta`, lie among a request's fields too.
fn sets_something(path: &str) -> bool {
    path.starts_with(HEADER_PREFIX)
        || path
            .split('.')
            .next()
            .is_some_and(|key| SETTINGS.contains(&key))
}

/// The texts in the fields of a whole request or reply Kaeso doesn't know, such as a predicted
/// output or a prompt's variables.
pub(super) fn root_texts(extras: &Extras) -> Vec<String> {
    let mut out = Vec::new();
    for (key, raw) in &extras.fields {
        if !sets_something(key) {
            raw_texts(key, raw, &mut out);
        }
    }
    out
}

pub(super) fn rewrite_root(extras: &mut Extras, visit: Visit<'_>) -> bool {
    let mut changed = false;
    for (key, raw) in &mut extras.fields {
        if !sets_something(key) {
            changed |= rewrite(key, raw, visit);
        }
    }
    changed
}

/// The texts in fields of a held stream that a later chunk replaced; the app gets them all.
pub(super) fn replaced_texts(replaced: &Replaced) -> Vec<String> {
    let mut out = Vec::new();
    for (path, raw) in replaced {
        if !sets_something(path) {
            raw_texts(path, raw, &mut out);
        }
    }
    out
}

// Where a request other than a conversation keeps the fields Kaeso doesn't know.
fn beside(req: &Request) -> Vec<&Extras> {
    match req {
        Request::Embed(r) => vec![&r.extras],
        Request::Rerank(r) => [&r.extras]
            .into_iter()
            .chain(r.documents.iter().map(|d| &d.extras))
            .collect(),
        Request::Decide(r) => {
            let mut out = vec![&r.extras];
            for q in &r.questions {
                out.push(&q.extras);
                match &q.kind {
                    QuestionKind::Predicate(p) => out.push(&p.extras),
                    QuestionKind::Choice(c) => out.extend(c.options.iter().map(|o| &o.extras)),
                    QuestionKind::Score(s) => out.extend(s.levels.iter().map(|l| &l.extras)),
                    _ => {}
                }
            }
            out
        }
        Request::Image(r) => [&r.extras]
            .into_iter()
            .chain(r.images.iter().map(|i| &i.extras))
            .collect(),
        Request::Video(r) => [&r.extras]
            .into_iter()
            .chain(r.images.iter().map(|i| &i.extras))
            .collect(),
        Request::Speech(r) => [&r.extras]
            .into_iter()
            .chain(r.dialogue.iter().map(|l| &l.extras))
            .collect(),
        _ => Vec::new(),
    }
}

fn beside_mut(req: &mut Request) -> Vec<&mut Extras> {
    match req {
        Request::Embed(r) => vec![&mut r.extras],
        Request::Rerank(r) => [&mut r.extras]
            .into_iter()
            .chain(r.documents.iter_mut().map(|d| &mut d.extras))
            .collect(),
        Request::Decide(r) => {
            let mut out = vec![&mut r.extras];
            for q in &mut r.questions {
                out.push(&mut q.extras);
                match &mut q.kind {
                    QuestionKind::Predicate(p) => out.push(&mut p.extras),
                    QuestionKind::Choice(c) => {
                        out.extend(c.options.iter_mut().map(|o| &mut o.extras));
                    }
                    QuestionKind::Score(s) => {
                        out.extend(s.levels.iter_mut().map(|l| &mut l.extras));
                    }
                    _ => {}
                }
            }
            out
        }
        Request::Image(r) => [&mut r.extras]
            .into_iter()
            .chain(r.images.iter_mut().map(|i| &mut i.extras))
            .collect(),
        Request::Video(r) => [&mut r.extras]
            .into_iter()
            .chain(r.images.iter_mut().map(|i| &mut i.extras))
            .collect(),
        Request::Speech(r) => [&mut r.extras]
            .into_iter()
            .chain(r.dialogue.iter_mut().map(|l| &mut l.extras))
            .collect(),
        _ => Vec::new(),
    }
}

pub(super) fn beside_texts(req: &Request) -> Vec<String> {
    beside(req).into_iter().flat_map(root_texts).collect()
}

pub(super) fn rewrite_beside(req: &mut Request, visit: Visit<'_>) -> bool {
    let mut changed = false;
    for extras in beside_mut(req) {
        changed |= rewrite_root(extras, &mut *visit);
    }
    changed
}
