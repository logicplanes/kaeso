use std::borrow::Cow;

use kaeso_kpp::{
    Block, CountTokensResponse, KppError, Origin, Pass, RawJson, RawUsage, Reply, Response,
    StopReason, Usage,
};
use serde::Deserialize;
use serde_json::value::RawValue;
use serde_json::{Map, Value, json};

use super::blocks::{BlockEncoder, Dec, Side, decode_block, own_ext};
use super::common::{
    D, record_spelling, request_kind_name, spelling, stop_from_wire, stop_to_wire,
};
use super::error::decode_error;
use super::wire::{CacheCreationW, CountTokensRespW, MessageRespW, UsageW};
use crate::codec::{EgressCtx, EncodeCtx, HeaderList};
use crate::cost::Pricer;
use crate::wire::without_position;
use crate::wire::{Ext, Maybe, extra_for, extras_from, to_body, verbatim_from_form};
use crate::write::Written;
use kaeso_kpp::{Extras, RequestKind};

pub(crate) fn decode_response(
    status: u16,
    headers: &HeaderList,
    body: &[u8],
    ctx: &EgressCtx,
) -> Result<Reply, KppError> {
    if !(200..300).contains(&status) {
        return Err(decode_error(status, headers, body));
    }
    let origin = ctx.origin(D);
    match ctx.kind {
        RequestKind::CountTokens => {
            let w: Ext<CountTokensRespW> =
                Ext::from_slice(body).map_err(|e| provider_error(without_position(&e)))?;
            let mut r = CountTokensResponse::new(w.known.input_tokens);
            r.extras = extras_from(&origin, w.extra, w.verbatim);
            Ok(Reply::CountTokens(r))
        }
        RequestKind::Generate => {
            let w: Ext<MessageRespW<&RawValue, &RawValue>> =
                Ext::from_slice(body).map_err(|e| provider_error(without_position(&e)))?;
            let Ext {
                known: w,
                extra,
                verbatim,
            } = w;
            let dec = Dec::new(&origin, Some(ctx));
            let blocks = w
                .content
                .into_iter()
                .map(|b| decode_block(b, dec))
                .collect::<Result<Vec<_>, _>>()
                .map_err(provider_error)?;
            let mut extras = extras_from(&origin, extra, verbatim);
            let stop = decode_stop(&mut extras, "", w.stop_reason, w.stop_sequence, false);
            let mut r = Response::new(w.id, w.model, blocks);
            r.stop = stop.unwrap_or_default();
            r.usage = decode_usage(w.usage, &origin).map_err(provider_error)?;
            r.extras = extras;
            Ok(Reply::Generate(r))
        }
        other => Err(KppError::unsupported_by(
            request_kind_name(other).replace("request", "response"),
            D,
            "Anthropic Messages serves message generation (`/v1/messages`) and token counting (`/v1/messages/count_tokens`) only.",
        )),
    }
}

fn provider_error(e: String) -> KppError {
    KppError::provider(format!(
        "The provider sent a response that is not a valid Anthropic Messages response: {e}."
    ))
}

pub(crate) fn decode_stop(
    extras: &mut Extras,
    scope: &str,
    reason: Maybe<String>,
    sequence: Maybe<String>,
    nullable: bool,
) -> Option<StopReason> {
    let stop = reason
        .as_option()
        .map(|r| stop_from_wire(r, sequence.as_option().map(String::as_str)));
    match (&reason, nullable) {
        (Maybe::Value(r), _) => {
            if stop.as_ref().map(|s| stop_to_wire(s, true).0).as_deref() != Some(r.as_str()) {
                record_spelling(extras, scope, "stop_reason", Some(Value::String(r.clone())));
            }
        }
        (Maybe::Null, true) => {}
        (Maybe::Null, false) => record_spelling(extras, scope, "stop_reason", Some(Value::Null)),
        (Maybe::Absent, _) => record_spelling(extras, scope, "stop_reason", None),
    }
    let expected = match &stop {
        Some(StopReason::StopSequence(s)) => Maybe::Value(s.clone()),
        _ => Maybe::Null,
    };
    if sequence != expected {
        let actual = match sequence {
            Maybe::Absent => None,
            Maybe::Null => Some(Value::Null),
            Maybe::Value(s) => Some(Value::String(s)),
        };
        record_spelling(extras, scope, "stop_sequence", actual);
    }
    stop
}

pub(crate) fn encode_stop(
    stop: Option<&StopReason>,
    extras: &Extras,
    scope: &str,
) -> (Maybe<String>, Maybe<String>) {
    let own = extras.is_from(D);
    let wire = stop.map(|s| stop_to_wire(s, own));
    let reason = spelled(extras, scope, "stop_reason").unwrap_or_else(|| {
        wire.as_ref()
            .map_or(Maybe::Null, |(r, _)| Maybe::Value(r.clone()))
    });
    let sequence = spelled(extras, scope, "stop_sequence").unwrap_or_else(|| {
        match wire.and_then(|(_, s)| s) {
            Some(s) => Maybe::Value(s),
            None => Maybe::Null,
        }
    });
    (reason, sequence)
}

fn spelled(extras: &Extras, scope: &str, field: &str) -> Option<Maybe<String>> {
    Some(match spelling(extras, scope, field)? {
        None => Maybe::Absent,
        Some(Value::String(s)) => Maybe::Value(s),
        Some(_) => Maybe::Null,
    })
}

pub(crate) fn decode_usage(raw: &RawValue, origin: &Origin) -> Result<Usage, String> {
    decode_usage_with(raw, origin, None)
}

pub(crate) fn decode_usage_with(
    raw: &RawValue,
    origin: &Origin,
    base: Option<&Usage>,
) -> Result<Usage, String> {
    let w: UsageW = serde_json::from_str(raw.get())
        .map_err(|e| format!("invalid `usage`: {}", without_position(&e)))?;
    let value: Value = serde_json::from_str(raw.get()).map_err(|e| without_position(&e))?;
    let first = base;
    let base = first.map(|b| {
        if b.passes.is_empty() {
            Cow::Borrowed(b)
        } else {
            Cow::Owned(b.without_passes())
        }
    });
    let base = base.as_deref();
    let or_base = |v: Option<u64>, f: fn(&Usage) -> u64| v.or(base.map(f)).unwrap_or(0);
    let mut u = Usage::new(
        or_base(w.input_tokens, |b| b.input_tokens),
        or_base(w.output_tokens, |b| b.output_tokens),
    );
    u.cache_read_tokens = or_base(w.cache_read_input_tokens, |b| b.cache_read_tokens);
    u.cache_write_tokens = or_base(w.cache_creation_input_tokens, |b| b.cache_write_tokens);
    u.cache_write_breakdown = w
        .cache_creation
        .map(CacheCreationW::breakdown)
        .or_else(|| base.and_then(|b| b.cache_write_breakdown));
    u.reasoning_tokens = w.output_tokens_details.and_then(|d| d.thinking_tokens);
    // A stream's last usage counts every search of the reply, as the first one did up to then.
    u.web_searches = w
        .server_tool_use
        .and_then(|s| s.web_search_requests)
        .or_else(|| base.and_then(|b| b.web_searches))
        .filter(|n| *n > 0);
    // `standard` and `global` are the list price. Here and below, a last usage without the field
    // keeps what the first said.
    for (field, rate) in [("speed", FAST), ("inference_geo", US_ONLY)] {
        let applies = match value.get(field) {
            Some(says) => says.as_str() == Some(rate),
            None => base.is_some_and(|b| b.billed_as.iter().any(|r| r == rate)),
        };
        if applies {
            u.billed_as.push(rate.to_owned());
        }
    }
    // The counts above leave out a compaction and the advisor, which Anthropic bills too:
    // https://platform.claude.com/docs/en/build-with-claude/compaction-threshold#understanding-usage
    // https://platform.claude.com/docs/en/agents-and-tools/tool-use/advisor-tool
    let iterations = value.get("iterations");
    if let (None, Some(first)) = (iterations, first) {
        for pass in &first.passes {
            u.add_pass(*pass);
        }
        if first.billed_as.iter().any(|r| r == ADVISOR) {
            u.billed_as.push(ADVISOR.to_owned());
        }
    }
    for iteration in iterations.and_then(Value::as_array).into_iter().flatten() {
        match iteration.get("type").and_then(Value::as_str) {
            Some("compaction") => {
                if let Some(pass) = pass_of(iteration) {
                    u.add_pass(pass);
                }
            }
            // Billed at the advisor model's own prices, not at this model's.
            Some(ADVISOR) if !u.billed_as.iter().any(|r| r == ADVISOR) => {
                u.billed_as.push(ADVISOR.to_owned());
            }
            _ => {}
        }
    }
    u.raw = Some(RawUsage::new(origin.clone(), value));
    Ok(u)
}

/// The fallback model that answered in place of the one the request asked for, as the last
/// `fallback_message` of `usage.iterations` names it. A stream that falls back partway names the
/// first model in its `message_start`, so the reply's own model can't tell
/// (<https://platform.claude.com/docs/en/build-with-claude/refusals-and-fallback/server-side-fallback/responses>).
pub fn fallback_that_answered(usage: &Usage) -> Option<String> {
    let raw = usage.raw.as_ref().filter(|r| r.origin.is(D))?;
    let last = raw
        .value
        .get("iterations")?
        .as_array()?
        .iter()
        .rev()
        .find(|i| i.get("type").and_then(Value::as_str) == Some("fallback_message"))?;
    last.get("model")?.as_str().map(str::to_owned)
}

/// The models that declined before the one that answered, each with what it used, which
/// `usage` doesn't count. Anthropic bills each at its own prices
/// (<https://platform.claude.com/docs/en/build-with-claude/refusals-and-fallback/server-side-fallback>).
pub fn declined_attempts(usage: &Usage) -> Vec<(String, Usage)> {
    let (Some(answered), Some(raw)) = (fallback_that_answered(usage), usage.raw.as_ref()) else {
        return Vec::new();
    };
    let iterations = raw.value.get("iterations").and_then(Value::as_array);
    iterations
        .into_iter()
        .flatten()
        .filter(|i| {
            matches!(
                i.get("type").and_then(Value::as_str),
                Some("message" | "fallback_message")
            )
        })
        .filter_map(|i| {
            let model = i.get("model")?.as_str().filter(|m| **m != *answered)?;
            let used = decode_usage(
                &serde_json::value::to_raw_value(i).ok()?,
                &raw.origin.clone(),
            )
            .ok()?;
            Some((model.to_owned(), used))
        })
        .collect()
}

const FAST: &str = "fast";
const US_ONLY: &str = "us";
const ADVISOR: &str = "advisor_message";

fn pass_of(iteration: &Value) -> Option<Pass> {
    let w = UsageW::deserialize(iteration).ok()?;
    let mut pass = Pass::default();
    pass.input_tokens = w.input_tokens.unwrap_or(0);
    pass.cache_read_tokens = w.cache_read_input_tokens.unwrap_or(0);
    pass.cache_write_tokens = w.cache_creation_input_tokens.unwrap_or(0);
    pass.cache_write_breakdown = w.cache_creation.map(CacheCreationW::breakdown);
    pass.output_tokens = w.output_tokens.unwrap_or(0);
    (pass != Pass::default()).then_some(pass)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum UsageShape {
    Full,
    Delta,
}

pub(crate) fn encode_usage(u: &Usage, shape: UsageShape) -> Value {
    if let Some(raw) = u.raw_for(D) {
        return raw.clone();
    }
    let mut m = Map::new();
    m.insert("input_tokens".into(), u.input_tokens.into());
    m.insert(
        "cache_creation_input_tokens".into(),
        u.cache_write_tokens.into(),
    );
    m.insert("cache_read_input_tokens".into(), u.cache_read_tokens.into());
    if shape == UsageShape::Full {
        m.insert(
            "cache_creation".into(),
            u.cache_write_breakdown.map_or(Value::Null, |b| {
                json!({
                    "ephemeral_5m_input_tokens": b.ephemeral_5m,
                    "ephemeral_1h_input_tokens": b.ephemeral_1h,
                })
            }),
        );
    }
    m.insert("output_tokens".into(), u.output_tokens.into());
    if let Some(r) = u.reasoning_tokens {
        m.insert(
            "output_tokens_details".into(),
            json!({ "thinking_tokens": r }),
        );
    }
    Value::Object(m)
}

pub(crate) fn encode_response(reply: &Reply, ctx: &EncodeCtx) -> Result<Vec<u8>, KppError> {
    match reply {
        Reply::Generate(r) => to_body(&encode_message(r, ctx.pricer.as_ref())?),
        Reply::CountTokens(c) => to_body(&own_ext(
            CountTokensRespW {
                input_tokens: c.input_tokens,
            },
            &c.extras,
        )),
        other => Err(KppError::unsupported_by(
            request_kind_name(other.kind()).replace("request", "response"),
            D,
            "Anthropic Messages serves message generation (`/v1/messages`) and token counting (`/v1/messages/count_tokens`) only.",
        )),
    }
}

fn encode_message(
    r: &Response,
    pricer: Option<&Pricer>,
) -> Result<Ext<MessageRespW<Written, Value>>, KppError> {
    let own = r.extras.is_from(D);
    let mut enc = BlockEncoder::new(Origin::new(D), Side::Reply);
    let stop = if own {
        r.stop.clone()
    } else {
        let has = |f: fn(&Block) -> bool| r.blocks.iter().any(f);
        crate::cross::stop_told_by_blocks(
            &r.stop,
            has(|b| matches!(b, Block::ToolCall(_))),
            has(|b| matches!(b, Block::Refusal(r) if !r.text.is_empty())),
        )
    };
    let searches = crate::web_search::for_anthropic_reply(&r.blocks);
    let blocks = searches.as_deref().unwrap_or(&r.blocks);
    let early = !own
        && !matches!(
            stop_to_wire(&stop, false).0.as_str(),
            "end_turn" | "tool_use"
        );
    let cut = early.then(|| without_cut_arguments(blocks)).flatten();
    let content = enc.blocks(cut.as_deref().unwrap_or(blocks))?;
    let (stop_reason, stop_sequence) = encode_stop(Some(&stop), &r.extras, "");
    let searches = crate::web_search::completed_searches(&r.blocks);
    let usage = crate::cost::priced(
        with_web_searches(encode_usage(&r.usage, UsageShape::Full), &r.usage, searches),
        &r.usage,
        pricer,
        crate::cost::SNAKE,
    );
    let mut extra = extra_for(&r.extras, D);
    if !own {
        add_default(&mut extra, "type", "\"message\"");
        add_default(&mut extra, "role", "\"assistant\"");
        add_default(&mut extra, "stop_details", "null");
    }
    Ok(Ext::with(
        MessageRespW {
            id: r.id.clone(),
            model: r.model.clone(),
            content,
            stop_reason,
            stop_sequence,
            usage,
        },
        extra,
        verbatim_from_form(&r.extras, D, ""),
    ))
}

// A reply that stops early can break off in its last call, whose arguments KPP then keeps as a
// JSON string. Its `input` is empty, so that no app takes the arguments that did arrive for all of
// them. (From a stream, an Anthropic SDK keeps those that were complete.)
fn without_cut_arguments(blocks: &[Block]) -> Option<Vec<Block>> {
    let mut blocks = match blocks.last() {
        Some(Block::ToolCall(c)) if c.arguments.get().starts_with('"') => blocks.to_vec(),
        _ => return None,
    };
    if let Some(Block::ToolCall(c)) = blocks.last_mut() {
        c.arguments = RawJson::empty_object();
    }
    Some(blocks)
}

pub(crate) fn with_web_searches(mut usage: Value, u: &Usage, searches: u64) -> Value {
    if searches > 0
        && u.raw_for(D).is_none()
        && let Value::Object(m) = &mut usage
    {
        m.insert(
            "server_tool_use".into(),
            json!({ "web_search_requests": searches }),
        );
    }
    usage
}

pub(crate) fn add_default(extra: &mut indexmap::IndexMap<String, RawJson>, key: &str, json: &str) {
    if !extra.contains_key(key)
        && let Ok(v) = RawJson::from_string(json.to_owned())
    {
        extra.insert(key.to_owned(), v);
    }
}
