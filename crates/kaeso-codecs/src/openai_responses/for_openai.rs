//! What Codex writes into a request for OpenAI alone. It decides by the provider's name in its
//! `config.toml`, so a gateway set as `openai_base_url` gets it too, whatever model answers:
//! <https://github.com/openai/codex/blob/rust-v0.180.0/codex-rs/core/src/client.rs>.

use std::borrow::Cow;

use indexmap::IndexMap;
use kaeso_kpp::{
    Block, DialectId, Extras, GenerateRequest, Message, RawItem, RawJson, ReasoningConfig,
    ReasoningEffort, Role, ToolCallBlock,
};
use serde::Deserialize;
use serde_json::value::RawValue;

use super::DIALECT;
use super::history::{item_type, looks_encrypted, without};
use super::request::{ENCRYPTED, NO_OBJECT, OBJECT};
use super::server_items::SUMMARIES;
use crate::adapt::Draft;
use crate::codec::EgressCtx;
use crate::cross::{cache_setting_crosses, is_openai_family, openai_encrypted};
use crate::wire::entries_of;

// Codex's record of an item: its turn, when it was written, and what its parts are.
const METADATA: &str = "internal_chat_message_metadata_passthrough";
// The tokens of a message or a call for OpenAI to read again, beside its text or arguments.
const TOKENS: &str = "encrypted_content";
// The names of the arguments OpenAI encrypted in a call.
const ENCRYPTED_ARGUMENTS: &str = "encrypted_function_args";
// When the summaries of the model's reasoning come in the stream.
const SUMMARY_DELIVERY: &str = "stream_options.reasoning_summary_delivery";
const INCLUDE: &str = "include";
const INCLUDE_TOKENS: &str = "output.encrypted_content";
/// An item that changes the reasoning effort from there on, so that the start of the request, and
/// with it the prompt cache, stays as it was.
const CONFIGURATION_UPDATE: &str = "configuration_update";

// Which of its earlier reasoning a model from GPT-5.6 on sees again. Codex asks for all of it under
// any name of the provider.
const CONTEXT: &str = "context";

// How fast OpenAI answers and for what price. Codex asks for `flex` whatever the model, and for
// `priority`, its fast mode, only where the model's entry in its catalogue lists that tier.
const TIER: &str = "service_tier";
// Standard processing where a project's setting could choose another tier. Codex never sends it, and
// it is refused as from any other app.
const STANDARD_TIER: &str = "default";
// How long OpenAI keeps the cache of a request. Codex names no other setting of it.
const CACHE: &str = "prompt_cache_options";
// Programs of OpenAI's that a person chose, which Codex sends by default only to the provider with the
// id `openai`, and the country of a ChatGPT sign-in, for a provider named OpenAI with no key of its own.
const FOR_OPENAI: [&str; 2] = ["access_programs", "request_country"];

const LOST_ARGUMENT: &str = "[This text is encrypted, and only OpenAI's models can read it.]";

#[derive(Clone, Copy)]
struct Others {
    // Another Responses provider, which may return tokens of its own.
    responses: bool,
}

// What the provider doesn't get, for `kaeso-left-out`. Codex's record of an item isn't named: only
// Codex reads it. Nor is the list of encrypted arguments, which says nothing once they are gone.
#[derive(Default)]
struct Gone {
    fields: Vec<&'static str>,
    calls: Vec<String>,
}

impl Gone {
    fn field(&mut self, key: &str) {
        for named in [TOKENS, SUMMARY_DELIVERY] {
            if key == named && !self.fields.contains(&named) {
                self.fields.push(named);
            }
        }
    }
}

impl Others {
    fn leaves_out(self, key: &str, value: &str) -> bool {
        match key {
            METADATA | ENCRYPTED_ARGUMENTS | SUMMARY_DELIVERY => true,
            TOKENS => {
                !self.responses
                    || serde_json::from_str::<Cow<'_, str>>(value)
                        .is_ok_and(|tokens| openai_encrypted(&tokens))
            }
            _ => false,
        }
    }

    fn touches(self, extras: &Extras) -> bool {
        extras.is_from(DIALECT)
            && extras
                .fields
                .iter()
                .any(|(key, value)| self.leaves_out(key, value.get()))
    }

    fn clean(self, extras: &mut Extras, gone: &mut Gone) -> bool {
        let touched = self.touches(extras);
        if touched {
            extras.fields.retain(|key, value| {
                let goes = self.leaves_out(key, value.get());
                if goes {
                    gone.field(key);
                }
                !goes
            });
        }
        touched
    }

    fn item(self, item: &RawItem, gone: &mut Gone) -> Option<RawJson> {
        let raw = item.raw.get();
        if !item.origin.is(DIALECT) || !(raw.contains(METADATA) || raw.contains(TOKENS)) {
            return None;
        }
        // These hold nothing but their encrypted text.
        let ty = item_type(item)?;
        let sealed =
            ["reasoning", TOKENS].contains(&ty.as_str()) || SUMMARIES.contains(&ty.as_str());
        let entries = entries_of(item.raw.as_raw())?;
        let all = entries.len();
        let kept: IndexMap<_, _> = entries
            .into_iter()
            .filter(|(key, value)| {
                let goes = !(sealed && key == TOKENS) && self.leaves_out(key, value.get());
                if goes {
                    gone.field(key);
                }
                !goes
            })
            .collect();
        (kept.len() < all)
            .then(|| RawJson::from_serialize(&kept).ok())
            .flatten()
    }

    fn touches_block(self, block: &Block) -> bool {
        match block {
            Block::ToolCall(c) => self.touches(&c.extras),
            Block::ToolResult(r) => self.touches(&r.extras),
            Block::Reasoning(r) => r.extras.fields.contains_key(METADATA),
            Block::Unknown(item) => self.item(item, &mut Gone::default()).is_some(),
            _ => false,
        }
    }

    fn clean_block(self, block: &mut Block, gone: &mut Gone) {
        match block {
            Block::ToolCall(c) => {
                if let Some(readable) = without_encrypted_arguments(c) {
                    c.arguments = readable;
                    gone.calls.push(format!("tool call {}", c.id));
                }
                self.clean(&mut c.extras, gone);
            }
            Block::ToolResult(r) => {
                self.clean(&mut r.extras, gone);
            }
            Block::Reasoning(r) => {
                r.extras.fields.shift_remove(METADATA);
            }
            Block::Unknown(item) => {
                if let Some(raw) = self.item(item, gone) {
                    item.raw = raw;
                }
            }
            _ => {}
        }
    }
}

fn without_encrypted_arguments(call: &ToolCallBlock) -> Option<RawJson> {
    if !call.extras.is_from(DIALECT) {
        return None;
    }
    let names = call.extras.fields.get(ENCRYPTED_ARGUMENTS)?;
    without_ciphertext(&call.arguments, &names.parse::<Vec<String>>().ok()?)
}

// Codex may name an argument that holds readable text, which then stays.
fn without_ciphertext(arguments: &RawJson, names: &[String]) -> Option<RawJson> {
    let note = RawJson::from_serialize(LOST_ARGUMENT).ok()?;
    let mut lost = false;
    let readable: IndexMap<Cow<'_, str>, &RawValue> = entries_of(arguments.as_raw())?
        .into_iter()
        .map(|(name, value)| {
            let encrypted = names.iter().any(|n| *n == name)
                && serde_json::from_str::<Cow<'_, str>>(value.get())
                    .is_ok_and(|text| looks_encrypted(&text));
            lost |= encrypted;
            (name, if encrypted { note.as_raw() } else { value })
        })
        .collect();
    lost.then(|| RawJson::from_serialize(&readable).ok())
        .flatten()
}

/// Leaves out of a request for any provider that can't be OpenAI what Codex writes for OpenAI alone:
/// its record of each item, the encrypted tokens beside readable text and when the summaries of the
/// reasoning come. A note takes the place of an argument that is encrypted, and an effort changed in
/// the conversation becomes the request's ([`apply_effort_changes`]). The setting
/// `reasoning.context` stays with OpenAI's models at any Responses provider ([`keeps_context`]).
/// Some settings stay with every Responses provider and go no further ([`without_settings`]).
pub(crate) fn left_out(d: &mut Draft<'_>, target: DialectId, ctx: &EgressCtx) {
    let responses = target == DIALECT;
    if responses && ctx.responses_profile.openai_items {
        return;
    }
    let others = Others { responses };
    let mut gone = Gone::default();
    let touches =
        |m: &Message| others.touches(&m.extras) || m.blocks.iter().any(|b| others.touches_block(b));
    if d.get().messages.iter().any(touches) {
        let r = d.edit();
        let mut recorded = Vec::with_capacity(r.messages.len());
        for m in &mut r.messages {
            recorded.push(others.clean(&mut m.extras, &mut gone));
            for block in &mut m.blocks {
                others.clean_block(block, &mut gone);
            }
        }
        if !responses {
            into_system(r, &recorded);
        }
    }
    if others.touches(&d.get().extras) {
        others.clean(&mut d.edit().extras, &mut gone);
    }
    for call in gone.calls {
        d.leave_out(call);
    }
    for field in gone.fields {
        d.leave_out(field.to_owned());
    }
    include_no_tokens(d);
    if d.get().messages.iter().any(|m| update(m).is_some()) {
        apply_effort_changes(d.edit());
    }
    if !(responses && keeps_context(&d.get().model, ctx)) {
        without_context(d);
    }
    if !responses {
        without_settings(d, target, ctx);
    }
}

// These are meant for OpenAI, whatever model answers, and none crosses into another format, also where
// the provider has tiers of its own: they have prices of their own, and a spend budget reads a tier
// only in the provider's format. Claude's cache follows [`CACHE`] instead. On the way to OpenAI itself,
// for a model it serves through Chat Completions, they stay refused rather than vanish.
fn without_settings(d: &mut Draft<'_>, target: DialectId, ctx: &EgressCtx) {
    if target == DialectId::OpenAiChat && ctx.provider.as_deref() == Some("openai") {
        return;
    }
    let extras = &d.get().extras;
    if !extras.is_from(DIALECT) {
        return;
    }
    let goes = |key: &str, value: &RawJson| match key {
        TIER => value
            .parse::<String>()
            .is_ok_and(|tier| tier != STANDARD_TIER),
        CACHE => !cache_setting_crosses(DIALECT, target, "request", key),
        _ => FOR_OPENAI.contains(&key),
    };
    let gone: Vec<String> = extras
        .fields
        .iter()
        .filter(|(key, value)| goes(key, value))
        .map(|(key, _)| key.clone())
        .collect();
    if gone.is_empty() {
        return;
    }
    let fields = &mut d.edit().extras.fields;
    for key in &gone {
        fields.shift_remove(key);
    }
    for key in gone {
        d.leave_out(key);
    }
}

// Where the provider's encrypted reasoning can't be told from OpenAI's, a model the catalogue gives
// no family goes by its id, such as OrcaRouter's `gpt-5.6-luna`.
fn keeps_context(model: &str, ctx: &EgressCtx) -> bool {
    if let Some(family) = &ctx.family {
        return is_openai_family(family);
    }
    let name = model.rsplit('/').next().unwrap_or(model);
    let numbered = |rest: &str| rest.starts_with(|c: char| c.is_ascii_digit());
    ctx.responses_profile.may_encrypt_like_openai()
        && (is_openai_family(name) || name.strip_prefix('o').is_some_and(numbered))
}

fn without_context(d: &mut Draft<'_>) {
    let asks = |cfg: &ReasoningConfig| {
        cfg.extras.is_from(DIALECT) && cfg.extras.fields.contains_key(CONTEXT)
    };
    if !d.get().reasoning.as_ref().is_some_and(asks) {
        return;
    }
    let r = d.edit();
    if let Some(cfg) = &mut r.reasoning {
        super::plan::forget(&mut cfg.extras, |path| path == CONTEXT);
        if cfg.extras.form.shift_remove(OBJECT).is_some()
            && cfg.extras.fields.is_empty()
            && cfg.effort.is_none()
        {
            // The setting was all the app's `reasoning` held, and no effort came from a stored
            // prompt or from the conversation.
            if cfg.include_encrypted {
                cfg.extras.form.insert(NO_OBJECT.to_owned(), true.into());
            } else {
                r.reasoning = None;
            }
        }
    }
    d.leave_out(format!("reasoning.{CONTEXT}"));
}

// Codex's instructions are developer messages at the start of the conversation, which the decoder
// reads as the system prompt when they carry nothing else.
fn into_system(r: &mut GenerateRequest, recorded: &[bool]) {
    let plain = |m: &Message| {
        m.role == Role::System
            && m.extras.fields.is_empty()
            && m.blocks.iter().all(|b| matches!(b, Block::Text(_)))
    };
    let leading = r
        .messages
        .iter()
        .zip(recorded)
        .take_while(|(m, recorded)| **recorded && plain(m))
        .count();
    for m in r.messages.drain(..leading) {
        r.system.extend(m.blocks);
    }
}

fn include_no_tokens(d: &mut Draft<'_>) {
    let extras = &d.get().extras;
    if !extras.is_from(DIALECT) {
        return;
    }
    let Some(mut include) = extras
        .fields
        .get(INCLUDE)
        .and_then(|i| i.parse::<Vec<String>>().ok())
        .filter(|i| i.iter().any(|v| v == INCLUDE_TOKENS))
    else {
        return;
    };
    include.retain(|v| v != INCLUDE_TOKENS);
    let fields = &mut d.edit().extras.fields;
    match RawJson::from_serialize(&include) {
        // The request itself says that it wants the encrypted reasoning.
        Ok(rest) if include.iter().any(|v| v != ENCRYPTED) => {
            fields.insert(INCLUDE.to_owned(), rest);
        }
        _ => {
            fields.shift_remove(INCLUDE);
        }
    }
    d.leave_out(INCLUDE_TOKENS.to_owned());
}

#[derive(Deserialize)]
struct Update {
    reasoning: Effort,
}

#[derive(Deserialize)]
struct Effort {
    effort: String,
}

fn update(m: &Message) -> Option<String> {
    let [Block::Unknown(item)] = m.blocks.as_slice() else {
        return None;
    };
    if item_type(item).as_deref() != Some(CONFIGURATION_UPDATE) {
        return None;
    }
    Some(item.raw.parse::<Update>().ok()?.reasoning.effort)
}

fn without_updates(r: &mut GenerateRequest) {
    r.messages = without(std::mem::take(&mut r.messages), |m| update(m).is_some());
}

/// The effort Codex sends for its persistent mode, in which a model works on until a deadline. Codex
/// itself writes the instructions and the deadline into the conversation. OpenAI refuses the value on
/// some accounts (<https://github.com/openai/codex/issues/67417>), and its guide to persistent
/// reasoning leaves the effort unset.
pub const PERSISTENT_EFFORT: &str = "disabled";

/// Whether the conversation changes the effort; otherwise [`apply_effort_changes`] changes nothing.
pub fn changes_effort(r: &GenerateRequest) -> bool {
    r.messages.iter().any(|m| update(m).is_some())
}

/// Whether the conversation changes to [`PERSISTENT_EFFORT`]; otherwise
/// [`settle_persistent_effort`] changes nothing.
pub fn changes_to_persistent_effort(r: &GenerateRequest) -> bool {
    r.messages.iter().any(to_persistent)
}

fn to_persistent(m: &Message) -> bool {
    update(m).is_some_and(|effort| effort == PERSISTENT_EFFORT)
}

/// Makes [`PERSISTENT_EFFORT`] the request's effort when the conversation changed to it last, for the
/// gateway to leave out, so that no effort from before the change counts. A change to it before
/// another one goes.
pub fn settle_persistent_effort(r: &mut GenerateRequest) {
    let last = r.messages.iter().rev().find(|m| update(m).is_some());
    if last.is_some_and(to_persistent) {
        apply_effort_changes(r);
    } else if changes_to_persistent_effort(r) {
        r.messages = without(std::mem::take(&mut r.messages), to_persistent);
    }
}

/// Gives the request the effort of its last `configuration_update` item and leaves these items
/// out. Codex keeps a thread's first effort in the request, so that its start stays in the prompt
/// cache, and says each later one in the conversation. Only OpenAI's API reads that; for any other
/// provider the effort has to be the request's before it is fitted to the model's levels.
///
/// Says whether there was such an item.
pub fn apply_effort_changes(r: &mut GenerateRequest) -> bool {
    let Some(effort) = r.messages.iter().rev().find_map(update) else {
        return false;
    };
    without_updates(r);
    let cfg = r.reasoning.get_or_insert_default();
    cfg.effort = Some(ReasoningEffort::from_wire(&effort));
    cfg.mode = None;
    cfg.budget_tokens = None;
    cfg.extras.form.shift_remove(NO_OBJECT);
    super::plan::forget(&mut cfg.extras, |path| path == "effort");
    true
}
