use kaeso_kpp::{
    Block, DecideRequest, DecisionInput, DialectId, Extras, GenerateRequest, HEADER_PREFIX,
    Instructions, KppError, Message, Opaque, OpaqueKind, Origin, OutputSpec, QuestionKind, RawJson,
    ReasoningBlock, ReasoningEffort, Request, Role, Source, StopReason, ToolChoice, ToolDef,
};
use serde_json::Value;

use crate::codec::UNLISTED_FAMILY;
use crate::wire::type_tag;

pub type Scope = &'static str;

pub const EXTRAS_ALLOWLIST: &[(DialectId, Scope, &str)] = &[
    (
        DialectId::AnthropicMessages,
        "request",
        "header:anthropic-beta",
    ),
    (
        DialectId::AnthropicMessages,
        "request",
        "header:anthropic-version",
    ),
    (DialectId::OpenAiChat, "request", "header:openai-beta"),
    (DialectId::OpenAiResponses, "request", "header:openai-beta"),
    (DialectId::OpenAiEmbeddings, "request", "header:openai-beta"),
    (DialectId::OpenAiDecisions, "request", "header:openai-beta"),
    (DialectId::AnthropicMessages, "request", "cache_control"),
    (
        DialectId::AnthropicMessages,
        "tool",
        "eager_input_streaming",
    ),
    (DialectId::AnthropicMessages, "reasoning", "display"),
    (DialectId::OpenAiChat, "image", "image_url.detail"),
    (DialectId::OpenAiChat, "image", "image_url.dimensions"),
    (DialectId::OpenAiChat, "document", "file.filename"),
    (DialectId::OpenAiChat, "request", "prompt_cache_key"),
    (DialectId::OpenAiResponses, "request", "prompt_cache_key"),
    (DialectId::OpenAiResponses, "request", "client_metadata"),
    (DialectId::OpenAiResponses, "image", "detail"),
    (DialectId::OpenAiResponses, "message", "phase"),
    (DialectId::OpenAiDecisions, "request", "prompt_cache_key"),
    (
        DialectId::OpenAiDecisions,
        "request",
        "prompt_cache_options",
    ),
    (DialectId::OpenAiDecisions, "request", "safety_identifier"),
    (DialectId::OpenAiDecisions, "image", "detail"),
    (DialectId::Gemini, "tool", "response"),
    (DialectId::Gemini, "tool", "responseJsonSchema"),
    (DialectId::GeminiDecisions, "image", "resolution"),
    (DialectId::GeminiDecisions, "video", "resolution"),
    (
        DialectId::SystemOne,
        "request",
        "header:typesafe-danger-zone-images",
    ),
    (
        DialectId::SystemOne,
        "request",
        "header:typesafe-danger-zone-long-context",
    ),
];

/// The type names of OpenAI Responses' hosted search tool, current and earlier versions.
pub const HOSTED_SEARCH_TYPES: &[&str] = &[
    "web_search",
    "web_search_2025_08_26",
    "web_search_preview",
    "web_search_preview_2025_03_11",
];

/// When a tool of another format is left out of a request instead of refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum LeftOutWhen {
    /// The target has no such tool.
    Always,
    /// The tool asks for cached pages only (`external_web_access: false`), and the
    /// target's search always reads live pages.
    CachedOnly,
}

/// Tools left out of a request on its way to a target: origin, tool type, target, when.
/// A Responses target leaves out only what its [`crate::openai_responses::ResponsesProfile`]
/// can't send.
pub const TOOLS_LEFT_OUT: &[(DialectId, &str, DialectId, LeftOutWhen)] = &[
    (
        DialectId::OpenAiResponses,
        "web_search",
        DialectId::OpenAiChat,
        LeftOutWhen::Always,
    ),
    (
        DialectId::AnthropicMessages,
        "web_search_20250305",
        DialectId::OpenAiChat,
        LeftOutWhen::Always,
    ),
    (
        DialectId::AnthropicMessages,
        "web_search_20260209",
        DialectId::OpenAiChat,
        LeftOutWhen::Always,
    ),
    (
        DialectId::AnthropicMessages,
        "web_search_20260318",
        DialectId::OpenAiChat,
        LeftOutWhen::Always,
    ),
    (
        DialectId::OpenAiResponses,
        "web_search",
        DialectId::Gemini,
        LeftOutWhen::Always,
    ),
    (
        DialectId::AnthropicMessages,
        "web_search_20250305",
        DialectId::Gemini,
        LeftOutWhen::Always,
    ),
    (
        DialectId::AnthropicMessages,
        "web_search_20260209",
        DialectId::Gemini,
        LeftOutWhen::Always,
    ),
    (
        DialectId::AnthropicMessages,
        "web_search_20260318",
        DialectId::Gemini,
        LeftOutWhen::Always,
    ),
    (
        DialectId::OpenAiResponses,
        "web_search",
        DialectId::AnthropicMessages,
        LeftOutWhen::CachedOnly,
    ),
    (
        DialectId::OpenAiResponses,
        "web_search",
        DialectId::OpenAiResponses,
        LeftOutWhen::CachedOnly,
    ),
];

pub fn leaves_out_tool(
    origin: DialectId,
    tool: &str,
    target: DialectId,
    cached_only: bool,
) -> bool {
    TOOLS_LEFT_OUT.iter().any(|(o, t, d, when)| {
        *o == origin
            && *t == tool
            && *d == target
            && match when {
                LeftOutWhen::Always => true,
                LeftOutWhen::CachedOnly => cached_only,
            }
    })
}

pub const CHAT_ASSISTANT_BOOKKEEPING: &[&str] = &["model_id"];

pub fn is_chat_bookkeeping(message: &Message, key: &str) -> bool {
    message.role == Role::Assistant
        && message.extras.is_from(DialectId::OpenAiChat)
        && CHAT_ASSISTANT_BOOKKEEPING.contains(&key)
}

pub mod reasoning_map {
    use kaeso_kpp::{ReasoningConfig, ReasoningEffort, ReasoningMode};

    pub(crate) const MIN_BUDGET: u32 = 1_024;
    pub const MEDIUM_FROM: u32 = 4_096;
    pub const HIGH_FROM: u32 = 16_384;
    pub(crate) const LOW_BUDGET: u32 = 2_048;
    pub(crate) const MEDIUM_BUDGET: u32 = 8_192;
    pub(crate) const HIGH_BUDGET: u32 = 24_576;

    pub fn effort_for_budget(budget_tokens: u32) -> ReasoningEffort {
        if budget_tokens < MEDIUM_FROM {
            ReasoningEffort::Low
        } else if budget_tokens < HIGH_FROM {
            ReasoningEffort::Medium
        } else {
            ReasoningEffort::High
        }
    }

    pub fn budget_for_effort(effort: &ReasoningEffort) -> Option<u32> {
        match effort {
            ReasoningEffort::Low => Some(LOW_BUDGET),
            ReasoningEffort::Medium => Some(MEDIUM_BUDGET),
            ReasoningEffort::High | ReasoningEffort::XHigh | ReasoningEffort::Max => {
                Some(HIGH_BUDGET)
            }
            _ => None,
        }
    }

    pub fn fit_budget(budget: u32, max_tokens: Option<u32>) -> Option<u32> {
        let ceiling = match max_tokens {
            Some(max) => max.checked_sub(1)?,
            None => budget,
        };
        let fitted = budget.min(ceiling);
        (fitted >= MIN_BUDGET).then_some(fitted)
    }

    pub fn budget_within(budget: u32, max_tokens: Option<u32>) -> (u32, Option<u32>) {
        match max_tokens {
            Some(max) if max <= MIN_BUDGET => (MIN_BUDGET, Some(max.saturating_add(MIN_BUDGET))),
            _ => (fit_budget(budget, max_tokens).unwrap_or(MIN_BUDGET), None),
        }
    }

    pub fn openai_effort(cfg: &ReasoningConfig) -> Option<ReasoningEffort> {
        if let Some(effort) = &cfg.effort {
            return Some(effort.clone());
        }
        if cfg.mode == Some(ReasoningMode::Disabled) {
            return Some(ReasoningEffort::None);
        }
        cfg.budget_tokens.map(effort_for_budget)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn budget_to_effort_follows_the_table() {
            assert_eq!(effort_for_budget(1_024), ReasoningEffort::Low);
            assert_eq!(effort_for_budget(4_095), ReasoningEffort::Low);
            assert_eq!(effort_for_budget(4_096), ReasoningEffort::Medium);
            assert_eq!(effort_for_budget(16_383), ReasoningEffort::Medium);
            assert_eq!(effort_for_budget(16_384), ReasoningEffort::High);
            assert_eq!(effort_for_budget(64_000), ReasoningEffort::High);
        }

        #[test]
        fn effort_to_budget_follows_the_table_and_the_api_limits() {
            assert_eq!(budget_for_effort(&ReasoningEffort::Low), Some(2_048));
            assert_eq!(budget_for_effort(&ReasoningEffort::Medium), Some(8_192));
            for e in [
                ReasoningEffort::High,
                ReasoningEffort::XHigh,
                ReasoningEffort::Max,
            ] {
                assert_eq!(budget_for_effort(&e), Some(24_576));
            }
            assert_eq!(budget_for_effort(&ReasoningEffort::Minimal), None);
            assert_eq!(budget_for_effort(&ReasoningEffort::None), None);
            assert_eq!(fit_budget(24_576, Some(16_000)), Some(15_999));
            assert_eq!(fit_budget(2_048, Some(64_000)), Some(2_048));
            assert_eq!(fit_budget(2_048, Some(1_025)), Some(1_024));
            assert_eq!(fit_budget(2_048, Some(1_024)), None);
            assert_eq!(fit_budget(2_048, None), Some(2_048));
            assert_eq!(budget_within(24_576, Some(16_000)), (15_999, None));
            assert_eq!(budget_within(8_192, None), (8_192, None));
            assert_eq!(budget_within(2_048, Some(1_025)), (1_024, None));
            assert_eq!(budget_within(2_048, Some(1_024)), (1_024, Some(2_048)));
            assert_eq!(budget_within(8_192, Some(200)), (1_024, Some(1_224)));
        }

        #[test]
        fn openai_effort_prefers_explicit_effort_then_off_then_budget() {
            let mut c = ReasoningConfig::default();
            assert_eq!(openai_effort(&c), None);
            c.mode = Some(ReasoningMode::Disabled);
            assert_eq!(openai_effort(&c), Some(ReasoningEffort::None));
            c.mode = Some(ReasoningMode::Enabled);
            c.budget_tokens = Some(10_000);
            assert_eq!(openai_effort(&c), Some(ReasoningEffort::Medium));
            c.effort = Some(ReasoningEffort::High);
            assert_eq!(openai_effort(&c), Some(ReasoningEffort::High));
        }
    }
}

// A Chat Completions app that asks for reasoning with `reasoning_effort` alone reads thinking as
// `reasoning_content`, as DeepSeek, vLLM and the Grok Build TUI write it. Only Claude is asked for
// it: OpenAI refuses reasoning summaries to organizations it hasn't verified.
pub(crate) fn wants_chat_reasoning_content(cfg: &kaeso_kpp::ReasoningConfig) -> bool {
    cfg.extras.is_from(DialectId::OpenAiChat)
        && !cfg.exclude
        && !crate::openai_chat::is_reasoning_object(cfg)
        && cfg
            .effort
            .as_ref()
            .is_some_and(|e| *e != ReasoningEffort::None)
}

pub(crate) fn wants_chat_reasoning(cfg: &kaeso_kpp::ReasoningConfig) -> bool {
    if cfg.exclude || !crate::openai_chat::is_reasoning_object(cfg) {
        return false;
    }
    cfg.effort
        .as_ref()
        .is_some_and(|e| *e != ReasoningEffort::None)
        || cfg.budget_tokens.is_some()
        || matches!(
            cfg.mode,
            Some(kaeso_kpp::ReasoningMode::Enabled | kaeso_kpp::ReasoningMode::Adaptive)
        )
}

pub fn is_allowlisted(origin: DialectId, scope: &str, key: &str) -> bool {
    EXTRAS_ALLOWLIST
        .iter()
        .any(|(d, sc, k)| *d == origin && *sc == scope && *k == key)
}

pub fn is_droppable_value(origin: DialectId, scope: &str, key: &str, value: &RawJson) -> bool {
    match (origin, scope, key) {
        (DialectId::AnthropicMessages, "request", "context_management") => {
            only_thinking_edits(value)
        }
        (DialectId::OpenAiResponses, "request", "text.verbosity") => {
            matches!(value.parse::<String>().as_deref(), Ok("low" | "high"))
        }
        (DialectId::OpenAiChat, "image", "providerOptions") => grok_build_options(value),
        (
            DialectId::OpenAiChat,
            "text" | "message" | "tool_call" | "tool_result",
            "cache_control",
        )
        | (DialectId::OpenAiChat, "text", "message.cache_control") => {
            crate::openai_chat::cache_control_hint(value).is_some()
        }
        _ => false,
    }
}

// Grok Build (formerly Cursor) records an attached image's media type for its own backend,
// `{"cursor": {"mimeType": "image/png"}}`, which the data URL carries too.
fn grok_build_options(value: &RawJson) -> bool {
    matches!(
        value.parse::<serde_json::Map<String, serde_json::Value>>(),
        Ok(options) if !options.is_empty() && options.keys().all(|k| k == "cursor")
    )
}

/// Request fields that ask for nothing at these values, by origin, key and value as JSON text:
/// each is the value the API uses when the field is absent, as its specification states. A
/// target or provider that would refuse the field leaves it out instead and names it in
/// `kaeso-left-out`; a penalty of `0` is left out the same way.
pub const NEUTRAL_VALUES: &[(DialectId, &str, &str)] = &[
    (DialectId::OpenAiChat, "logprobs", "false"),
    (DialectId::OpenAiChat, "top_logprobs", "0"),
    (DialectId::OpenAiChat, "logit_bias", "{}"),
    (DialectId::OpenAiChat, "metadata", "{}"),
    (DialectId::OpenAiChat, "store", "false"),
    (DialectId::OpenAiChat, "service_tier", "\"auto\""),
    (DialectId::OpenAiChat, "verbosity", "\"medium\""),
    (DialectId::AnthropicMessages, "service_tier", "\"auto\""),
    // No message thread, as without the field (`anthropic_messages::asks_for_thread`).
    (DialectId::AnthropicMessages, "thread", "null"),
];

/// Whether `value` of the request field `key` from `origin` is on [`NEUTRAL_VALUES`].
pub fn is_neutral_value(origin: DialectId, key: &str, value: &RawJson) -> bool {
    NEUTRAL_VALUES
        .iter()
        .filter(|(d, k, _)| *d == origin && *k == key)
        .any(|(_, _, neutral)| {
            let neutral = serde_json::from_str::<Value>(neutral);
            matches!((neutral, value.to_value()), (Ok(n), Ok(sent)) if same_value(&n, &sent))
        })
}

// `0` and `0.0` are different `Value`s; an app may write either.
fn same_value(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        _ => a == b,
    }
}

pub(crate) const OPENAI_CACHE_KEY: &str = "prompt_cache_key";

pub(crate) const OPENAI_CACHE_SETTINGS: &[&str] =
    &["prompt_cache_retention", "prompt_cache_options"];

const LONGEST_SHORT_CACHE_SECONDS: u64 = 300;

fn is_openai_generation(dialect: DialectId) -> bool {
    matches!(dialect, DialectId::OpenAiChat | DialectId::OpenAiResponses)
}

pub(crate) fn cache_setting_crosses(
    origin: DialectId,
    target: DialectId,
    scope: &str,
    key: &str,
) -> bool {
    scope == "request"
        && target == DialectId::AnthropicMessages
        && is_openai_generation(origin)
        && OPENAI_CACHE_SETTINGS.contains(&key)
}

fn openai_cache_fields(extras: &Extras) -> Option<&indexmap::IndexMap<String, RawJson>> {
    extras
        .origin
        .as_ref()
        .filter(|o| is_openai_generation(o.dialect))
        .map(|_| &extras.fields)
}

fn cache_options(extras: &Extras) -> Option<serde_json::Map<String, Value>> {
    openai_cache_fields(extras)?
        .get("prompt_cache_options")?
        .parse()
        .ok()
}

pub(crate) fn openai_cache_is_explicit(extras: &Extras) -> bool {
    cache_options(extras).is_some_and(|o| o.get("mode").and_then(Value::as_str) == Some("explicit"))
}

pub(crate) fn openai_cache_outlives_five_minutes(extras: &Extras) -> bool {
    let retained = openai_cache_fields(extras)
        .and_then(|f| f.get("prompt_cache_retention"))
        .and_then(|r| r.parse::<String>().ok())
        .is_some_and(|r| r == "24h");
    let ttl = cache_options(extras)
        .and_then(|o| {
            o.get("ttl")
                .and_then(Value::as_str)
                .and_then(duration_seconds)
        })
        .is_some_and(|s| s > LONGEST_SHORT_CACHE_SECONDS);
    retained || ttl
}

fn duration_seconds(text: &str) -> Option<u64> {
    let split = text.find(|c: char| !c.is_ascii_digit())?;
    let (number, unit) = text.split_at(split);
    let number: u64 = number.parse().ok()?;
    let scale = match unit {
        "s" => 1,
        "m" => 60,
        "h" => 3_600,
        "d" => 86_400,
        _ => return None,
    };
    number.checked_mul(scale)
}

pub(crate) fn sibling_cache_key(extras: &Extras, target: DialectId) -> Option<&RawJson> {
    let origin = extras.origin.as_ref()?.dialect;
    (origin != target && is_openai_generation(origin) && is_openai_generation(target))
        .then(|| extras.fields.get(OPENAI_CACHE_KEY))
        .flatten()
}

fn only_thinking_edits(value: &RawJson) -> bool {
    let Ok(Value::Object(config)) = serde_json::from_str::<Value>(value.get()) else {
        return false;
    };
    let Some(Value::Array(edits)) = config.get("edits") else {
        return false;
    };
    config.len() == 1
        && !edits.is_empty()
        && edits.iter().all(|e| {
            e.get("type")
                .and_then(Value::as_str)
                .is_some_and(|t| t.starts_with("clear_thinking_"))
        })
}

// Claude Code repeats the request's `output_config` on its mid-conversation system messages.
pub(crate) fn check_message_extras(
    r: &GenerateRequest,
    m: &Message,
    target: DialectId,
    path: &str,
) -> Result<(), KppError> {
    let effort = r
        .reasoning
        .as_ref()
        .and_then(|c| c.effort.as_ref())
        .map(ReasoningEffort::as_wire);
    let own_system = m.role == Role::System && m.extras.is_from(DialectId::AnthropicMessages);
    check_extras_with(&m.extras, target, path, "message", |key, value| {
        (own_system && key == "output_config" && repeats_effort(value, effort))
            || is_chat_bookkeeping(m, key)
    })
}

fn repeats_effort(value: &RawJson, effort: Option<&str>) -> bool {
    let Ok(Value::Object(config)) = serde_json::from_str::<Value>(value.get()) else {
        return false;
    };
    config.iter().all(|(k, v)| match (k.as_str(), effort) {
        ("effort", Some(effort)) => v.as_str() == Some(effort),
        _ => false,
    })
}

pub(crate) fn claude_code_hint(origin: DialectId, scope: &str, key: &str) -> Option<&'static str> {
    let pre_release = match (origin, scope) {
        (DialectId::AnthropicMessages, "request") => {
            key == "context_management" || key == "output_config.task_budget"
        }
        (DialectId::AnthropicMessages, "tool") => true,
        _ => false,
    };
    pre_release.then_some(
        "Remove it, or send the request to a model served through its original format. From Claude Code, set `CLAUDE_CODE_DISABLE_EXPERIMENTAL_BETAS=1` to stop sending it.",
    )
}

// A 400 whose message carries this token makes Claude Code send the request again without the
// beta value and keep it out (https://code.claude.com/docs/en/llm-gateway-protocol, "Retry
// without a rejected beta value").
pub(crate) fn rejected_beta(
    origin: DialectId,
    scope: &str,
    key: &str,
    extras: &Extras,
) -> Option<String> {
    let prefix = match (origin, scope, key) {
        (DialectId::AnthropicMessages, "request", "context_management") => "context-management-",
        (DialectId::AnthropicMessages, "request", "output_config.task_budget") => "task-budgets-",
        _ => return None,
    };
    let (_, betas) = extras
        .headers()
        .find(|(name, _)| *name == "anthropic-beta")?;
    let value = betas.split(',').map(str::trim).find(|beta| {
        beta.starts_with(prefix) && beta.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    })?;
    Some(format!("capability_rejected: beta_header:{value}"))
}

fn file_store(dialect: DialectId) -> &'static str {
    match dialect {
        DialectId::AnthropicMessages => "anthropic",
        DialectId::Gemini | DialectId::GeminiEmbeddings | DialectId::GeminiDecisions => "google",
        _ => "openai",
    }
}

pub fn file_id_usable(origin: &Origin, target: &Origin) -> bool {
    file_store(origin.dialect) == file_store(target.dialect) && same_provider(origin, target)
}

/// Whether `target` can verify `opaque`: the same dialect, and the provider that issued it, or
/// for a Claude model's thinking signatures any platform that serves Claude. Data whose origin
/// names no provider or model family, such as an app's own history, goes to any provider of
/// its dialect.
pub fn opaque_replayable(opaque: &Opaque, target: &Origin) -> bool {
    opaque.origin.dialect == target.dialect && same_signer(&opaque.origin, target)
}

/// Whether `target` can take `block` back as its own reasoning: see [`opaque_replayable`].
pub fn reasoning_replayable(block: &ReasoningBlock, target: &Origin) -> bool {
    let origin_ok = block
        .origin
        .as_ref()
        .is_some_and(|o| o.dialect == target.dialect && same_signer(o, target));
    origin_ok && block.opaque.iter().all(|o| opaque_replayable(o, target))
}

// OpenAI's `encrypted_content` is a Fernet token: the version byte 0x80, then a big-endian
// timestamp, so it starts with `gAAAAA` (https://github.com/fernet/spec/blob/master/Spec.md).
pub(crate) fn openai_encrypted(data: &str) -> bool {
    data.starts_with("gAAAAA")
}

/// Whether a model family of the catalogue is one of Claude's, such as `claude-opus`.
pub fn is_claude_family(family: &str) -> bool {
    family == "claude" || family.starts_with("claude-")
}

/// Whether a model family of the catalogue is one of OpenAI's own, such as `gpt-luna`: `gpt-oss` is
/// open, and other providers run it.
pub(crate) fn is_openai_family(family: &str) -> bool {
    let of = |name| in_family(family, name);
    (of("gpt") && !of("gpt-oss")) || of("o")
}

fn in_family(family: &str, name: &str) -> bool {
    family
        .strip_prefix(name)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
}

fn claude(o: &Origin) -> Option<bool> {
    o.family.as_deref().map(is_claude_family)
}

/// Whether `target` is a Claude model the catalogue knows.
pub(crate) fn claude_model(target: &Origin) -> bool {
    claude(target) == Some(true)
}

// Claude's thinking signatures verify on every platform that serves Claude and nowhere else
// (https://platform.claude.com/docs/en/build-with-claude/thinking#thinking-encryption); a Claude
// model drops another Claude model's blocks it can't read instead of refusing them.
fn same_signer(a: &Origin, b: &Origin) -> bool {
    use Vendor::Anthropic;
    let responses = a.dialect == DialectId::OpenAiResponses;
    match (vendor(a), vendor(b)) {
        (Some(Anthropic), Some(Anthropic)) if a.dialect == DialectId::AnthropicMessages => true,
        // A gateway passes `encrypted_content` on to whichever vendor's model answers.
        (Some(x), Some(y)) if x != y && (responses || x == Anthropic || y == Anthropic) => false,
        _ => same_provider(a, b),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Vendor {
    Anthropic,
    OpenAi,
    Xai,
    Other,
}

// `None` for a model the catalogue gives no family: it may be any vendor's.
fn vendor(o: &Origin) -> Option<Vendor> {
    let family = o.family.as_deref().filter(|f| *f != UNLISTED_FAMILY)?;
    Some(if is_claude_family(family) {
        Vendor::Anthropic
    } else if is_openai_family(family) {
        Vendor::OpenAi
    } else if in_family(family, "grok") {
        Vendor::Xai
    } else {
        Vendor::Other
    })
}

fn same_provider(a: &Origin, b: &Origin) -> bool {
    match (&a.provider, &b.provider) {
        (Some(x), Some(y)) => x == y,
        _ => true,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Setting {
    OutputLimit,
    StopSequences,
    OutputFormat,
    Reasoning,
    ReasoningEffort,
    Modalities,
    Voice,
    AudioFormat,
    FrequencyPenalty,
    PresencePenalty,
    TopK,
}

pub(crate) fn app_field(r: &GenerateRequest, setting: Setting, target: DialectId) -> &'static str {
    use DialectId::{AnthropicMessages as A, Gemini as G, OpenAiChat as C};
    let app = r.extras.origin.as_ref().map_or(target, |o| o.dialect);
    match (setting, app) {
        (Setting::OutputLimit, G) => "generationConfig.maxOutputTokens",
        (Setting::StopSequences, G) => "generationConfig.stopSequences",
        (Setting::OutputFormat, G) if matches!(r.output, OutputSpec::JsonObject) => {
            "generationConfig.responseMimeType"
        }
        (Setting::OutputFormat, G) => "generationConfig.responseJsonSchema",
        (Setting::Reasoning, G) => "generationConfig.thinkingConfig",
        (Setting::ReasoningEffort, G) => "generationConfig.thinkingConfig.thinkingLevel",
        (Setting::OutputLimit, A) => "max_tokens",
        (Setting::OutputLimit, C) => crate::openai_chat::output_limit_field(r),
        (Setting::OutputLimit, _) => "max_output_tokens",
        (Setting::StopSequences, A) => "stop_sequences",
        (Setting::StopSequences, _) => "stop",
        (Setting::OutputFormat, A) => "output_config.format",
        (Setting::OutputFormat, C) => "response_format",
        (Setting::OutputFormat, _) => "text.format",
        (Setting::Reasoning, A) => "thinking",
        (Setting::Reasoning, C) if crate::openai_chat::uses_reasoning_object(r) => "reasoning",
        (Setting::Reasoning, C) => "reasoning_effort",
        (Setting::Reasoning, _) => "reasoning",
        (Setting::ReasoningEffort, A) => "output_config.effort",
        (Setting::ReasoningEffort, C) if crate::openai_chat::uses_reasoning_object(r) => {
            "reasoning.effort"
        }
        (Setting::ReasoningEffort, C) => "reasoning_effort",
        (Setting::ReasoningEffort, _) => "reasoning.effort",
        (Setting::Modalities, G) => "generationConfig.responseModalities",
        (Setting::Modalities, _) => "modalities",
        (Setting::Voice, G) => "generationConfig.speechConfig",
        (Setting::Voice, _) => "audio.voice",
        (Setting::AudioFormat, G) => "generationConfig.responseFormat.audio",
        (Setting::AudioFormat, _) => "audio.format",
        (Setting::FrequencyPenalty, G) => "generationConfig.frequencyPenalty",
        (Setting::FrequencyPenalty, _) => "frequency_penalty",
        (Setting::PresencePenalty, G) => "generationConfig.presencePenalty",
        (Setting::PresencePenalty, _) => "presence_penalty",
        (Setting::TopK, G) => "generationConfig.topK",
        (Setting::TopK, _) => "top_k",
    }
}

/// Refuses output modalities other than text, and audio settings, for a target that replies with
/// text only; `what` is how its replies are described.
pub(crate) fn check_text_only(
    r: &GenerateRequest,
    target: DialectId,
    what: &str,
) -> Result<(), KppError> {
    if let Some(m) = r
        .output_modalities
        .iter()
        .find(|m| **m != kaeso_kpp::Modality::Text)
    {
        return Err(KppError::unsupported_by(
            format!("{} output", m.as_wire()),
            target,
            format!(
                "{what} hold text only; send the request to a model of a format that writes it."
            ),
        )
        .with_param(app_field(r, Setting::Modalities, target)));
    }
    if r.audio_output.is_some() {
        return Err(KppError::unsupported_by(
            "audio output settings",
            target,
            format!("{what} hold text only; remove the audio settings."),
        )
        .with_param(app_field(r, Setting::Voice, target)));
    }
    Ok(())
}

/// The resolution hint of an image from the other OpenAI format: Chat's `image_url.detail` and
/// Responses' `detail` take the same values, `low`, `high` and `auto`, Responses also
/// `original`. `None` when the image came from elsewhere or `target` doesn't take the value.
pub(crate) fn openai_image_detail(extras: &Extras, target: DialectId) -> Option<RawJson> {
    let (from, key, values): (_, _, &[&str]) = match target {
        DialectId::OpenAiResponses => (
            DialectId::OpenAiChat,
            "image_url.detail",
            &["low", "high", "auto", "original"],
        ),
        DialectId::OpenAiChat => (
            DialectId::OpenAiResponses,
            "detail",
            &["low", "high", "auto"],
        ),
        _ => return None,
    };
    let detail = extras.fields_for(from)?.get(key)?;
    let value = detail.parse::<String>().ok()?;
    values.contains(&value.as_str()).then(|| detail.clone())
}

/// The request's output schema as JSON Schema, or `None` when it asks for no schema. A Gemini
/// app's `responseSchema`, an OpenAPI `Schema`, is translated as for any other dialect.
pub fn output_json_schema(r: &GenerateRequest) -> Option<RawJson> {
    let OutputSpec::JsonSchema(spec) = &r.output else {
        return None;
    };
    Some(match r.extras.form_str(DialectId::Gemini, "schema") {
        Some("responseSchema") => crate::gemini::schema::to_json_schema(&spec.schema),
        _ => spec.schema.clone(),
    })
}

/// Refuses what `target` can't take from a request as it stands. [`crate::dispatch::check`] first
/// adapts the request to the target, leaving out [`NEUTRAL_VALUES`] and the other data
/// [cross-format](https://docs.kaeso.app/development/kpp/cross-format) names, so it accepts some
/// requests this refuses.
pub fn check_foreign(req: &Request, target: &Origin) -> Result<(), KppError> {
    match req {
        Request::Generate(r) | Request::CountTokens(r) => check_generate(r, target),
        Request::Embed(r) => check_extras(&r.extras, target.dialect, "", "request"),
        Request::Decide(r) => check_decide(r, target),
        Request::Rerank(r) => check_rerank(r, target),
        other => Err(KppError::unsupported_by(
            format!("{:?} request", other.kind()),
            target.dialect,
            "",
        )),
    }
}

// Checks one part of a request with its path written only for an error: whether a check fails
// doesn't depend on the path, so a request that passes formats no path at all.
pub(crate) fn at(
    check: impl Fn(&str) -> Result<(), KppError>,
    path: impl FnOnce() -> String,
) -> Result<(), KppError> {
    check("").or_else(|_| check(&path()))
}

fn check_rerank(r: &kaeso_kpp::RerankRequest, target: &Origin) -> Result<(), KppError> {
    check_extras(&r.extras, target.dialect, "", "request")?;
    for (i, d) in r.documents.iter().enumerate() {
        at(
            |path| check_extras(&d.extras, target.dialect, path, "document"),
            || format!("documents[{i}]"),
        )?;
    }
    Ok(())
}

fn check_decide(r: &DecideRequest, target: &Origin) -> Result<(), KppError> {
    let dialect = target.dialect;
    check_extras(&r.extras, dialect, "", "request")?;
    if let DecisionInput::Messages(messages) = &r.input {
        for (mi, m) in messages.iter().enumerate() {
            let path = format!("input[{mi}]");
            check_extras(&m.extras, dialect, &path, "message")?;
            for (bi, b) in m.blocks.iter().enumerate() {
                check_decision_block(b, target, &format!("{path}.blocks[{bi}]"))?;
            }
        }
    }
    for (reference, asset) in &r.assets {
        let path = format!("assets.{reference}");
        check_source(&asset.source, target, &path)?;
        check_extras(&asset.extras, dialect, &path, "asset")?;
    }
    for (qi, q) in r.questions.iter().enumerate() {
        let path = format!("questions[{qi}]");
        check_extras(&q.extras, dialect, &path, "question")?;
        if let Some(Instructions::Blocks(blocks)) = &q.instructions {
            for (bi, b) in blocks.iter().enumerate() {
                check_decision_block(b, target, &format!("{path}.instructions[{bi}]"))?;
            }
        }
        match &q.kind {
            QuestionKind::Predicate(p) => check_extras(&p.extras, dialect, &path, "criteria")?,
            QuestionKind::Choice(c) => {
                for (oi, o) in c.options.iter().enumerate() {
                    check_extras(
                        &o.extras,
                        dialect,
                        &format!("{path}.options[{oi}]"),
                        "option",
                    )?;
                }
            }
            QuestionKind::Score(s) => {
                for (li, l) in s.levels.iter().enumerate() {
                    check_extras(&l.extras, dialect, &format!("{path}.levels[{li}]"), "level")?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

// A decision input may hold JSON parts, which no generation format takes.
fn check_decision_block(block: &Block, target: &Origin, path: &str) -> Result<(), KppError> {
    match block {
        Block::Json(j) => check_extras(&j.extras, target.dialect, path, "json"),
        other => check_block(other, target, path),
    }
}

fn check_generate(r: &GenerateRequest, target: &Origin) -> Result<(), KppError> {
    let dialect = target.dialect;
    check_extras(&r.extras, dialect, "", "request")?;
    if let Some(audio) = &r.audio_output {
        check_extras(&audio.extras, dialect, "audio_output", "audio_output")?;
    }
    for (i, b) in r.system.iter().enumerate() {
        at(|p| check_block(b, target, p), || format!("system[{i}]"))?;
    }
    for (mi, m) in r.messages.iter().enumerate() {
        at(
            |path| {
                check_message_extras(r, m, dialect, path)?;
                for (bi, b) in m.blocks.iter().enumerate() {
                    at(
                        |p| check_block(b, target, p),
                        || format!("{path}.blocks[{bi}]"),
                    )?;
                }
                Ok(())
            },
            || format!("messages[{mi}]"),
        )?;
    }
    let gemini_paths = crate::gemini::declarations::wire_paths(r);
    let tool_path = |i: usize| {
        gemini_paths
            .get(i)
            .cloned()
            .flatten()
            .unwrap_or_else(|| format!("tools[{i}]"))
    };
    for (i, t) in r.tools.iter().enumerate() {
        match t {
            ToolDef::Function(f) => at(
                |path| check_extras(&f.extras, dialect, path, "tool"),
                || tool_path(i),
            )?,
            ToolDef::Unknown(item) => {
                if !item.origin.is(dialect) {
                    let path = tool_path(i);
                    let ty = type_tag(item.raw.as_raw()).ok().flatten();
                    let name = ty.as_deref().unwrap_or("non-function");
                    let hint = match &ty {
                        Some(ty) if item.origin.is(DialectId::AnthropicMessages) => format!(
                            "Input tag '{ty}' found using 'type' is not a function tool, and only function tools can be sent to another API format. Remove the tool, or send the request to a model served through its original format."
                        ),
                        _ => "Only function tools can be sent to another API format. Remove the tool, or send the request to a model served through its original format.".to_owned(),
                    };
                    return Err(foreign(
                        format!("{name} tool"),
                        &item.origin,
                        dialect,
                        &path,
                        &hint,
                    ));
                }
            }
            _ => {
                return Err(KppError::unsupported_by("tool", dialect, "").with_param(tool_path(i)));
            }
        }
    }
    if let Some(ToolChoice::Unknown(item)) = &r.tool_choice
        && !item.origin.is(dialect)
    {
        let ty = type_tag(item.raw.as_raw())
            .ok()
            .flatten()
            .or_else(|| item.raw.parse::<String>().ok());
        return Err(foreign(
            format!("tool_choice `{}`", ty.as_deref().unwrap_or("unknown")),
            &item.origin,
            dialect,
            "tool_choice",
            "Use `auto`, `none`, `required` or a single named tool instead.",
        ));
    }
    if let kaeso_kpp::OutputSpec::JsonSchema(spec) = &r.output {
        check_extras(&spec.extras, dialect, "output", "output")?;
    }
    if let Some(reasoning) = &r.reasoning {
        check_extras(&reasoning.extras, dialect, "reasoning", "reasoning")?;
    }
    Ok(())
}

fn check_block(block: &Block, target: &Origin, path: &str) -> Result<(), KppError> {
    let dialect = target.dialect;
    match block {
        Block::Reasoning(_) | Block::Text(_)
            if dialect != DialectId::OpenAiResponses
                && crate::openai_responses::reference(block).is_some() =>
        {
            let id = crate::openai_responses::reference(block).unwrap_or_default();
            Err(foreign(
                format!("`item_reference` `{id}`"),
                &Origin::new(DialectId::OpenAiResponses),
                dialect,
                path,
                if matches!(block, Block::Text(_)) {
                    "Send the message itself in `input`, as SDKs do with `store: false`."
                } else {
                    "Send the reasoning item itself in `input`, as SDKs do with `store: false`."
                },
            ))
        }
        Block::Reasoning(_) => Ok(()),
        Block::Unknown(item) => {
            if item.origin.is(dialect) {
                return Ok(());
            }
            let ty = type_tag(item.raw.as_raw()).ok().flatten();
            if ty.is_none()
                && let Some(role) = role_of(&item.raw)
            {
                return Err(foreign(
                    format!("`{role}` message"),
                    &item.origin,
                    dialect,
                    path,
                    "Remove the message, or send the request to a model served through its original format.",
                ));
            }
            Err(foreign(
                format!("{} content block", ty.as_deref().unwrap_or("unknown")),
                &item.origin,
                dialect,
                path,
                "Remove the block, or send the request to a model served through its original format.",
            ))
        }
        Block::Text(t) => {
            if let Some(c) = t.citations.iter().find(|c| !c.origin.is(dialect)) {
                return Err(foreign(
                    "citations".to_owned(),
                    &c.origin,
                    dialect,
                    path,
                    "Remove the citations from earlier assistant turns.",
                ));
            }
            check_extras(&t.extras, dialect, path, "text")
        }
        Block::Image(b) => {
            check_source(&b.source, target, path)?;
            check_extras(&b.extras, dialect, path, "image")
        }
        Block::Document(b) => {
            check_source(&b.source, target, path)?;
            check_extras(&b.extras, dialect, path, "document")
        }
        Block::Audio(b) => {
            check_source(&b.source, target, path)?;
            check_extras(&b.extras, dialect, path, "audio")
        }
        Block::Video(b) => {
            check_source(&b.source, target, path)?;
            check_extras(&b.extras, dialect, path, "video")
        }
        Block::ToolResult(r) => {
            check_extras(&r.extras, dialect, path, "tool_result")?;
            for (i, b) in r.content.iter().enumerate() {
                check_block(b, target, &format!("{path}.content[{i}]"))?;
            }
            Ok(())
        }
        Block::ToolCall(c) => check_extras(&c.extras, dialect, path, "tool_call"),
        Block::Refusal(r) => check_extras(&r.extras, dialect, path, "refusal"),
        other => Err(
            KppError::unsupported_by(format!("{} block", other.kind()), dialect, "")
                .with_param(path),
        ),
    }
}

fn role_of(raw: &RawJson) -> Option<String> {
    match serde_json::from_str::<Value>(raw.get()).ok()?.get("role")? {
        Value::String(role) => Some(role.clone()),
        _ => None,
    }
}

fn check_source(source: &Source, target: &Origin, path: &str) -> Result<(), KppError> {
    if let Source::FileId(f) = source
        && !file_id_usable(&f.origin, target)
    {
        return Err(foreign(
            "file id".to_owned(),
            &f.origin,
            target.dialect,
            path,
            &format!(
                "Provider file ids (here `{}`) only work with the provider that issued them. Send the file inline (base64 or URL) instead.",
                f.id
            ),
        ));
    }
    Ok(())
}

pub fn check_extras(
    extras: &Extras,
    target: DialectId,
    path: &str,
    scope: Scope,
) -> Result<(), KppError> {
    check_extras_with(extras, target, path, scope, |_, _| false)
}

fn check_extras_with(
    extras: &Extras,
    target: DialectId,
    path: &str,
    scope: Scope,
    droppable: impl Fn(&str, &RawJson) -> bool,
) -> Result<(), KppError> {
    let Some(origin) = &extras.origin else {
        if let Some(key) = extras.fields.keys().next() {
            return Err(KppError::invalid_request(format!(
                "`{key}` has no origin; build `Extras` with `Extras::new(origin)`."
            ))
            .with_param(path));
        }
        return Ok(());
    };
    for (key, value) in extras.fields.iter().filter(|_| !extras.is_from(target)) {
        if is_allowlisted(origin.dialect, scope, key)
            || is_droppable_value(origin.dialect, scope, key, value)
            || cache_setting_crosses(origin.dialect, target, scope, key)
            || droppable(key, value)
        {
            continue;
        }
        let sent = match origin.dialect {
            DialectId::Gemini => key.strip_prefix(crate::gemini::COUNT_EXTRA).unwrap_or(key),
            _ => key,
        };
        let feature = match sent.strip_prefix(HEADER_PREFIX) {
            Some(header) => format!("{header} header"),
            None if path.is_empty() => sent.to_owned(),
            None => format!("{path}.{sent}"),
        };
        let mut err = foreign(
            feature,
            origin,
            target,
            path,
            claude_code_hint(origin.dialect, scope, key).unwrap_or(
                "Remove it, or send the request to a model served through its original format.",
            ),
        );
        if let Some(token) = rejected_beta(origin.dialect, scope, key, extras) {
            err.message = format!("{} {token}", err.message);
        }
        return Err(err);
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReplyPolicy {
    Keep,
    Carry,
    Omit,
    /// Shown as the provider sent it, with its signature or encrypted content replaced by a
    /// reasoning blob that names where it came from ([`sealed_reasoning`]).
    Seal,
}

pub fn reply_policy(origin: Option<&Origin>, target: DialectId) -> ReplyPolicy {
    match origin {
        Some(o) if o.is(target) => ReplyPolicy::Keep,
        Some(_) => ReplyPolicy::Omit,
        None => ReplyPolicy::Keep,
    }
}

/// Whether another format's stop reason says that the model's output broke off or didn't fit its
/// schema, so that an app must neither use the text nor run the tool calls: Claude's
/// `schema_enforcement_failed`, Gemini's malformed or missing pieces, and Converse's.
pub(crate) fn stopped_broken(reason: &str) -> bool {
    matches!(
        reason,
        "schema_enforcement_failed"
            | "MALFORMED_FUNCTION_CALL"
            | "MALFORMED_RESPONSE"
            | "UNEXPECTED_TOOL_CALL"
            | "TOO_MANY_TOOL_CALLS"
            | "MISSING_THOUGHT_SIGNATURE"
            | "malformed_tool_use"
            | "malformed_model_output"
    )
}

/// The stop reason of another format's reply for an app whose format says with it that tools are
/// to be run or that the model refused. OpenAI's formats say both in the message: Chat
/// Completions ends a call the app forced with `stop`, and a refusal too. `refused` means text:
/// some providers send an empty `refusal` with every reply.
pub(crate) fn stop_told_by_blocks(stop: &StopReason, calls: bool, refused: bool) -> StopReason {
    match stop {
        StopReason::EndTurn if calls => StopReason::ToolUse,
        StopReason::EndTurn if refused => StopReason::Refusal,
        other => other.clone(),
    }
}

pub fn reasoning_reply_policy(origin: Option<&Origin>, target: DialectId) -> ReplyPolicy {
    match reply_policy(origin, target) {
        ReplyPolicy::Keep if origin.is_some_and(sealed_reasoning) => ReplyPolicy::Seal,
        ReplyPolicy::Omit
            if matches!(
                target,
                DialectId::OpenAiResponses | DialectId::AnthropicMessages
            ) =>
        {
            ReplyPolicy::Carry
        }
        other => other,
    }
}

/// Whether reasoning of `origin` reaches an app of its own dialect sealed: with its signature or
/// encrypted content in a reasoning blob, because the app would send the raw data back as the
/// format's own vendor's, and so to a provider that refuses it. That is reasoning of a known
/// model on Anthropic Messages that isn't Claude, such as DeepSeek's, and on OpenAI Responses
/// from a provider other than OpenAI, such as xAI's. [`EgressCtx::target`] says for which
/// providers a model without a family counts as known.
///
/// [`EgressCtx::target`]: crate::EgressCtx::target
pub fn sealed_reasoning(origin: &Origin) -> bool {
    match origin.dialect {
        DialectId::AnthropicMessages => claude(origin) == Some(false),
        DialectId::OpenAiResponses => {
            origin.family.is_some() && origin.provider.as_deref().is_some_and(|p| p != "openai")
        }
        _ => false,
    }
}

pub fn reply_opaque_visible(opaque: &Opaque, target: DialectId) -> bool {
    opaque.origin.is(target)
        && matches!(
            (target, opaque.kind),
            (
                DialectId::AnthropicMessages,
                OpaqueKind::AnthropicThinkingSignature | OpaqueKind::AnthropicRedactedThinking
            ) | (
                DialectId::OpenAiResponses,
                OpaqueKind::OpenAiEncryptedReasoning | OpaqueKind::OpenAiReasoningItemId
            ) | (DialectId::Gemini, OpaqueKind::GeminiThoughtSignature)
        )
}

pub(crate) fn foreign(
    feature: String,
    origin: &Origin,
    target: DialectId,
    path: &str,
    hint: &str,
) -> KppError {
    let named = if feature.contains('`') {
        feature.clone()
    } else {
        format!("`{feature}`")
    };
    let source = origin.dialect.display_name();
    let article = if source.starts_with(['A', 'E', 'I', 'O', 'U']) {
        "an"
    } else {
        "a"
    };
    let message = format!(
        "{named} comes from {article} {source} request and has no equivalent in {}. {hint}",
        target.display_name(),
    );
    let err = KppError::unsupported(feature, message);
    if path.is_empty() {
        err
    } else {
        err.with_param(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaeso_kpp::{
        Citation, DocumentBlock, ErrorKind, FunctionTool, Message, RawItem, RawJson, Role,
        TextBlock,
    };
    use serde_json::json;

    const A: DialectId = DialectId::AnthropicMessages;
    const C: DialectId = DialectId::OpenAiChat;
    const R: DialectId = DialectId::OpenAiResponses;

    fn raw(s: &str) -> RawJson {
        RawJson::from_string(s.to_owned()).unwrap()
    }

    fn check(r: GenerateRequest, target: DialectId) -> Result<(), KppError> {
        check_foreign(&Request::Generate(r), &Origin::new(target))
    }

    #[test]
    fn app_fields_follow_the_dialect_the_request_came_from() {
        let from = |app: Option<DialectId>| {
            let mut r = GenerateRequest::new("m");
            r.extras.origin = app.map(Origin::new);
            r
        };
        let names = |r: &GenerateRequest| {
            [
                Setting::OutputLimit,
                Setting::StopSequences,
                Setting::OutputFormat,
                Setting::Reasoning,
                Setting::ReasoningEffort,
            ]
            .map(|s| app_field(r, s, R))
        };
        assert_eq!(
            names(&from(Some(A))),
            [
                "max_tokens",
                "stop_sequences",
                "output_config.format",
                "thinking",
                "output_config.effort"
            ]
        );
        assert_eq!(
            names(&from(Some(C))),
            [
                "max_completion_tokens",
                "stop",
                "response_format",
                "reasoning_effort",
                "reasoning_effort"
            ]
        );
        let expected_responses = [
            "max_output_tokens",
            "stop",
            "text.format",
            "reasoning",
            "reasoning.effort",
        ];
        assert_eq!(names(&from(Some(R))), expected_responses);
        assert_eq!(names(&from(None)), expected_responses);
        let mut legacy = from(Some(C));
        legacy
            .extras
            .form
            .insert("max_tokens".into(), json!("max_tokens"));
        assert_eq!(app_field(&legacy, Setting::OutputLimit, A), "max_tokens");
        assert_eq!(
            app_field(&from(None), Setting::OutputLimit, A),
            "max_tokens"
        );
    }

    #[test]
    fn extras_without_an_origin_say_how_to_build_them() {
        let extras = Extras::default().with_field("top_k", raw("1"));
        let e = check_extras(&extras, C, "", "request").unwrap_err();
        assert_eq!(
            e.message,
            "`top_k` has no origin; build `Extras` with `Extras::new(origin)`."
        );
        assert_eq!(e.kind, ErrorKind::InvalidRequest);
        let own = Extras::new(A).with_field("top_k", raw("1"));
        assert!(check_extras(&own, A, "", "request").is_ok());
    }

    #[test]
    fn context_management_crosses_only_when_it_only_clears_thinking() {
        let cm = |v: &str| is_droppable_value(A, "request", "context_management", &raw(v));
        assert!(cm(
            r#"{"edits":[{"type":"clear_thinking_20251015","keep":"all"}]}"#
        ));
        assert!(cm(
            r#"{"edits":[{"type":"clear_thinking_20251015","keep":{"type":"thinking_turns","value":2}}]}"#
        ));
        assert!(!cm(r#"{"edits":[]}"#));
        assert!(!cm(r#"{}"#));
        assert!(!cm(r#"{"edits":[{"type":"clear_tool_uses_20250919"}]}"#));
        assert!(!cm(
            r#"{"edits":[{"type":"clear_thinking_20251015"},{"type":"compact_20260112"}]}"#
        ));
        assert!(!cm(
            r#"{"edits":[{"type":"clear_thinking_20251015"}],"x":1}"#
        ));
        assert!(!is_droppable_value(
            R,
            "request",
            "context_management",
            &raw(r#"{"edits":[{"type":"clear_thinking_20251015"}]}"#)
        ));
    }

    #[test]
    fn per_message_output_config_crosses_only_when_it_repeats_the_effort() {
        assert!(repeats_effort(
            &raw(r#"{"effort":"medium"}"#),
            Some("medium")
        ));
        assert!(repeats_effort(&raw("{}"), None));
        assert!(!repeats_effort(
            &raw(r#"{"effort":"high"}"#),
            Some("medium")
        ));
        assert!(!repeats_effort(&raw(r#"{"effort":"medium"}"#), None));
        assert!(!repeats_effort(
            &raw(r#"{"effort":"medium","x":1}"#),
            Some("medium")
        ));
        assert!(!repeats_effort(&raw("null"), Some("medium")));
    }

    #[test]
    fn same_dialect_extras_pass_and_foreign_ones_fail() {
        let mut r = GenerateRequest::new("m").with_message(Message::user("hi"));
        r.extras = Extras::new(A).with_field("service_tier", raw("\"auto\""));
        check(r.clone(), A).unwrap();
        let e = check(r, C).unwrap_err();
        assert_eq!(e.unsupported_feature(), Some("service_tier"));
        assert!(e.message.contains("Anthropic Messages"));
        assert!(e.message.contains("OpenAI Chat Completions"));
    }

    #[test]
    fn form_markers_never_block_and_unbound_fields_always_do() {
        let mut r = GenerateRequest::new("m").with_message(Message::user("hi"));
        r.messages[0].extras = Extras::new(A).with_form("content", json!("string"));
        check(r.clone(), C).unwrap();
        r.messages[0].extras = Extras::default().with_field("x", raw("1"));
        assert_eq!(
            check(r, A).unwrap_err().param.as_deref(),
            Some("messages[0]")
        );
    }

    #[test]
    fn allowlisted_fields_cross_silently_only_in_their_scope() {
        let mut r = GenerateRequest::new("m").with_message(Message::user("hi"));
        let mut e = Extras::new(A).with_field("cache_control", raw(r#"{"type":"ephemeral"}"#));
        e.insert_header(
            "anthropic-beta",
            "claude-code-20250219,interleaved-thinking-2025-05-14",
        );
        r.extras = e;
        check(r.clone(), C).unwrap();

        r.messages[0].extras = Extras::new(A).with_field("cache_control", raw("{}"));
        assert_eq!(
            check(r, C).unwrap_err().unsupported_feature(),
            Some("messages[0].cache_control")
        );
        let mut file = DocumentBlock::new(Source::base64("application/pdf", "JVBERi0=").unwrap());
        file.extras = Extras::new(R).with_field("detail", raw("\"high\""));
        let r = GenerateRequest::new("m")
            .with_message(Message::new(Role::User, vec![Block::Document(file)]));
        assert!(
            check(r, C).is_err(),
            "`detail` is only allowlisted on images"
        );
    }

    #[test]
    fn foreign_headers_are_named_as_headers() {
        let mut r = GenerateRequest::new("m").with_message(Message::user("hi"));
        let mut e = Extras::new(A);
        e.insert_header("x-future-header", "x");
        r.extras = e;
        let err = check(r, C).unwrap_err();
        assert_eq!(err.unsupported_feature(), Some("x-future-header header"));
    }

    #[test]
    fn unknown_blocks_tools_and_choices_are_bound() {
        let unknown = Block::Unknown(RawItem::new(
            A,
            raw(r#"{"type":"server_tool_use","id":"x"}"#),
        ));
        let r =
            GenerateRequest::new("m").with_message(Message::new(Role::Assistant, vec![unknown]));
        check(r.clone(), A).unwrap();
        let e = check(r, C).unwrap_err();
        assert_eq!(
            e.unsupported_feature(),
            Some("server_tool_use content block")
        );
        assert_eq!(e.param.as_deref(), Some("messages[0].blocks[0]"));

        let r = GenerateRequest::new("m").with_tool(ToolDef::Unknown(RawItem::new(
            A,
            raw(r#"{"type":"web_search_20250305","name":"web_search"}"#),
        )));
        let e = check(r, C).unwrap_err();
        assert_eq!(e.unsupported_feature(), Some("web_search_20250305 tool"));

        let mut r = GenerateRequest::new("m");
        r.tool_choice = Some(ToolChoice::Unknown(RawItem::new(
            C,
            raw(r#"{"type":"allowed_tools"}"#),
        )));
        let e = check(r, A).unwrap_err();
        assert_eq!(e.unsupported_feature(), Some("tool_choice `allowed_tools`"));
    }

    #[test]
    fn file_ids_follow_the_file_store_and_provider() {
        let req = |origin: Origin| {
            let doc = Block::Document(DocumentBlock::new(Source::file_id(origin, "file-abc")));
            GenerateRequest::new("m").with_message(Message::new(
                Role::User,
                vec![Block::tool_result("c", vec![doc], false)],
            ))
        };
        let e = check(req(Origin::new(C)), A).unwrap_err();
        assert_eq!(e.param.as_deref(), Some("messages[0].blocks[0].content[0]"));
        assert_eq!(e.unsupported_feature(), Some("file id"));
        assert!(e.message.contains("file-abc"));
        check(req(Origin::new(C)), R).unwrap();
        let azure = Origin::new(C).with_provider("azure");
        check_foreign(
            &Request::Generate(req(azure.clone())),
            &Origin::new(R).with_provider("azure"),
        )
        .unwrap();
        assert!(
            check_foreign(
                &Request::Generate(req(azure)),
                &Origin::new(R).with_provider("openai"),
            )
            .is_err()
        );
    }

    #[test]
    fn foreign_citations_fail() {
        let mut cited = TextBlock::new("x");
        cited.citations = vec![Citation::new(A, raw(r#"{"type":"char_location"}"#))];
        let r = GenerateRequest::new("m")
            .with_message(Message::new(Role::Assistant, vec![Block::Text(cited)]));
        assert_eq!(
            check(r, C).unwrap_err().unsupported_feature(),
            Some("citations")
        );
    }

    #[test]
    fn reasoning_is_left_to_the_encoder_with_replay_rules() {
        let mut reasoning = ReasoningBlock::new(A);
        reasoning.text.push("t".into());
        reasoning
            .opaque
            .push(Opaque::new(A, OpaqueKind::AnthropicThinkingSignature, "s"));
        reasoning.extras = Extras::new(A).with_field("x", raw("1"));
        let r = GenerateRequest::new("m").with_message(Message::new(
            Role::Assistant,
            vec![Block::Reasoning(reasoning.clone())],
        ));
        check(r, C).unwrap();
        assert!(reasoning_replayable(&reasoning, &Origin::new(A)));
        assert!(!reasoning_replayable(&reasoning, &Origin::new(C)));
        let mut from_bedrock = reasoning.clone();
        from_bedrock.origin = Some(Origin::new(A).with_provider("bedrock"));
        from_bedrock.opaque[0].origin = Origin::new(A).with_provider("bedrock");
        assert!(!reasoning_replayable(
            &from_bedrock,
            &Origin::new(A).with_provider("anthropic")
        ));
    }

    #[test]
    fn tool_and_config_extras_are_checked() {
        let mut f = FunctionTool::new("f", None);
        f.extras = Extras::new(C).with_field("custom", raw("true"));
        let r = GenerateRequest::new("m").with_tool(ToolDef::Function(f));
        assert_eq!(
            check(r, A).unwrap_err().unsupported_feature(),
            Some("tools[0].custom")
        );
    }

    #[test]
    fn reply_policy_keeps_own_and_omits_foreign() {
        assert_eq!(reply_policy(Some(&Origin::new(A)), A), ReplyPolicy::Keep);
        assert_eq!(reply_policy(Some(&Origin::new(A)), C), ReplyPolicy::Omit);
        assert_eq!(reply_policy(None, C), ReplyPolicy::Keep);
        let sig = Opaque::new(A, OpaqueKind::AnthropicThinkingSignature, "s");
        assert!(reply_opaque_visible(&sig, A));
        assert!(!reply_opaque_visible(&sig, C));
    }

    fn of(dialect: DialectId, provider: &str, family: &str) -> Origin {
        Origin::new(dialect)
            .with_provider(provider)
            .with_family(family)
    }

    fn signed(origin: &Origin) -> ReasoningBlock {
        let mut r = ReasoningBlock::new(origin.clone());
        r.text.push("t".into());
        r.opaque.push(Opaque::new(
            origin.clone(),
            OpaqueKind::AnthropicThinkingSignature,
            "s",
        ));
        r
    }

    #[test]
    fn claude_signatures_replay_on_every_platform_that_serves_claude_and_nowhere_else() {
        let opus = signed(&of(A, "anthropic", "claude-opus"));
        assert!(reasoning_replayable(
            &opus,
            &of(A, "amazon-bedrock", "claude-sonnet")
        ));
        assert!(reasoning_replayable(
            &opus,
            &of(A, "openrouter", "claude-haiku")
        ));
        assert!(!reasoning_replayable(
            &opus,
            &of(A, "deepseek", "deepseek-flash")
        ));
        assert!(!reasoning_replayable(&opus, &of(A, "openrouter", "kimi")));
        assert!(reasoning_replayable(&opus, &Origin::new(A)));
        assert!(!reasoning_replayable(
            &opus,
            &Origin::new(A).with_provider("custom")
        ));

        let deepseek = signed(&of(A, "deepseek", "deepseek-flash"));
        assert!(reasoning_replayable(
            &deepseek,
            &of(A, "deepseek", "deepseek-pro")
        ));
        assert!(!reasoning_replayable(
            &deepseek,
            &of(A, "anthropic", "claude-opus")
        ));
        assert!(!reasoning_replayable(
            &deepseek,
            &of(A, "moonshotai", "kimi")
        ));

        let unknown = signed(&Origin::new(A));
        for target in [
            of(A, "anthropic", "claude-opus"),
            of(A, "deepseek", "deepseek-flash"),
        ] {
            assert!(reasoning_replayable(&unknown, &target));
        }
    }

    #[test]
    fn reasoning_is_sealed_where_its_app_would_send_it_back_as_another_vendors() {
        let sealed = |o: Origin| reasoning_reply_policy(Some(&o), o.dialect);
        let r = DialectId::OpenAiResponses;
        assert_eq!(
            sealed(of(A, "deepseek", "deepseek-flash")),
            ReplyPolicy::Seal
        );
        assert_eq!(sealed(of(A, "openrouter", "kimi")), ReplyPolicy::Seal);
        assert_eq!(sealed(of(A, "anthropic", "claude-opus")), ReplyPolicy::Keep);
        assert_eq!(
            sealed(of(A, "openrouter", "claude-sonnet")),
            ReplyPolicy::Keep
        );
        assert_eq!(
            sealed(Origin::new(A).with_provider("deepseek")),
            ReplyPolicy::Keep
        );
        assert_eq!(sealed(of(r, "xai", "grok")), ReplyPolicy::Seal);
        assert_eq!(sealed(of(r, "azure", "gpt-luna")), ReplyPolicy::Seal);
        assert_eq!(sealed(of(r, "openai", "gpt-luna")), ReplyPolicy::Keep);
        assert_eq!(
            sealed(Origin::new(r).with_provider("xai")),
            ReplyPolicy::Keep
        );
        assert_eq!(
            sealed(of(C, "deepseek", "deepseek-flash")),
            ReplyPolicy::Keep
        );
        assert_eq!(
            reasoning_reply_policy(Some(&of(A, "deepseek", "deepseek-flash")), r),
            ReplyPolicy::Carry
        );
        assert!(is_claude_family("claude-mythos"));
        assert!(!is_claude_family("claudette"));
    }
}
