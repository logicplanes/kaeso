use kaeso_kpp::{DialectId, KppError, ToolChoice, ToolDef};
use serde_json::Value;

use crate::adapt::Draft;
use crate::cross::{self, Setting};
use crate::wire::VERBATIM_FORM_KEY;

/// How a provider's Anthropic Messages API differs from Anthropic's own.
///
/// [`MessagesProfile::ANTHROPIC`] sends a request as the app wrote it. Other providers
/// start from [`MessagesProfile::compatible`] and refuse what they accept without acting
/// on it, so an app never gets an answer that quietly ignored part of its request.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct MessagesProfile {
    /// The provider's name, used in error messages.
    pub provider: &'static str,
    /// Request fields the provider ignores, by their Anthropic names: `top_k`,
    /// `stop_sequences`, or a top-level field an Anthropic app sent, such as `container`.
    /// A request that sets one is refused, except `top_k`, a sampling hint, and a field that
    /// may be left out when the request crosses formats, such as Claude Code's
    /// `context_management` that only clears thinking; those are left out and named in
    /// `left_out`.
    pub refused_fields: &'static [&'static str],
    /// Sampling fields the provider always sets to one value of its own, with that value:
    /// `temperature` or `top_p`. A request with another value is refused.
    pub fixed_sampling: &'static [(&'static str, FixedValue)],
    /// Whether `tool_choice` may force a tool or forbid tools; otherwise only `auto` is sent,
    /// and any other choice is refused.
    pub forced_tool_choice: bool,
    /// Whether the provider serves the Messages API as Google's `rawPredict`, as Gemini
    /// Enterprise Agent Platform does for Claude models: a generation goes to
    /// `{base_path}/{model}:rawPredict` (`:streamRawPredict` when it streams) without
    /// `model` in the body, a token count to `{base_path}/count-tokens:rawPredict` with
    /// it, and both bodies carry the platform's `anthropic_version`
    /// ([`EgressCtx::base_path`](crate::EgressCtx::base_path)).
    pub raw_predict: bool,
    /// The media types of the `video` content blocks the provider takes, as MiniMax does
    /// (`{"type": "video", "source": …}`); empty for a provider without video blocks, which
    /// refuses them. URL sources pass whatever they point to.
    pub video_media_types: &'static [&'static str],
    /// Whether a model of the provider can't think while a tool is forced, as DeepSeek's
    /// models can't; Kaeso then sends such a request with thinking disabled.
    pub forced_tool_without_thinking: bool,
    /// Whether the provider takes `type: "custom"`, which an app may write on its own tools,
    /// as Anthropic's API does. A provider that reads `type` only as a server tool's, as
    /// DeepSeek does, gets the app's tools without it; they mean the same.
    pub custom_tool_type: bool,
    /// Whether the provider streams a tool's input as Claude writes it when a tool sets
    /// `eager_input_streaming`, as Anthropic's API, Amazon Bedrock and Google Cloud do
    /// (<https://platform.claude.com/docs/en/agents-and-tools/tool-use/fine-grained-tool-streaming>).
    /// Kaeso then sets it on the tools of a streamed request from another format, whose apps
    /// expect a call's arguments as they are written, as OpenAI's APIs stream them. A
    /// provider without it buffers each argument until Claude has written all of it.
    pub eager_input_streaming: bool,
    /// Whether the provider needs a thinking block in every assistant message with a tool
    /// call while it thinks, as DeepSeek does (400 "The `content[].thinking` in the thinking
    /// mode must be passed back to the API"). A message whose thinking it didn't write, such
    /// as another model's after a switch or an alias fallback, gets an empty one.
    pub thinking_on_tool_turns: bool,
    /// Whether the provider takes Anthropic's server tools and the other tools without an
    /// `input_schema`. Otherwise a web search is left out, as for Chat Completions, and any other
    /// is refused.
    pub server_tools: bool,
    /// The starts of the ids of models that refuse tools with `strict: true`; their tools go
    /// without it.
    pub loose_tools: &'static [&'static str],
    /// Whether the provider may serve Claude, so that a thinking signature of a model the
    /// catalogue gives no family may be Claude's own. Otherwise apps get it sealed, as another
    /// model's.
    pub serves_claude: bool,
}

/// The video media types MiniMax takes in a `video` block's base64 source: `MediaSource`'s
/// video formats in MiniMax's OpenAPI document
/// (<https://platform.minimax.io/docs/api-reference/text/api/openapi-chat-anthropic.json>).
pub const MINIMAX_VIDEO_MEDIA_TYPES: &[&str] = &[
    "video/mp4",
    "video/avi",
    "video/x-msvideo",
    "video/mov",
    "video/x-matroska",
];

/// A sampling value a provider always uses, in thousandths, so a profile stays `Eq`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct FixedValue {
    /// The value times 1000, such as `950` for `0.95`.
    pub thousandths: u32,
}

impl FixedValue {
    /// The value `thousandths / 1000`.
    pub const fn thousandths(thousandths: u32) -> Self {
        FixedValue { thousandths }
    }

    fn holds(self, value: f64) -> bool {
        (value * 1000.0 - f64::from(self.thousandths)).abs() < 1e-6
    }

    fn written(self) -> String {
        let whole = self.thousandths / 1000;
        let rest = self.thousandths % 1000;
        if rest == 0 {
            whole.to_string()
        } else {
            format!("{whole}.{rest:03}")
                .trim_end_matches('0')
                .to_owned()
        }
    }
}

impl MessagesProfile {
    /// Anthropic's Messages API.
    pub const ANTHROPIC: MessagesProfile = MessagesProfile {
        provider: "Anthropic",
        refused_fields: &[],
        fixed_sampling: &[],
        forced_tool_choice: true,
        raw_predict: false,
        video_media_types: &[],
        forced_tool_without_thinking: false,
        custom_tool_type: true,
        eager_input_streaming: true,
        thinking_on_tool_turns: false,
        server_tools: true,
        loose_tools: &[],
        serves_claude: true,
    };

    /// Another provider's Messages API, as Anthropic's until a setting says otherwise, except
    /// that tools are sent without `eager_input_streaming`
    /// ([`MessagesProfile::eager_input_streaming`]).
    pub const fn compatible(provider: &'static str) -> Self {
        MessagesProfile {
            provider,
            eager_input_streaming: false,
            ..MessagesProfile::ANTHROPIC
        }
    }

    /// The provider streams a tool's input as Claude writes it
    /// ([`MessagesProfile::eager_input_streaming`]).
    #[must_use]
    pub const fn with_eager_input_streaming(mut self) -> Self {
        self.eager_input_streaming = true;
        self
    }

    /// Refuses these fields; each call replaces the list.
    #[must_use]
    pub const fn refusing(mut self, fields: &'static [&'static str]) -> Self {
        self.refused_fields = fields;
        self
    }

    /// The provider samples at these values whatever the request says; each call replaces
    /// the list.
    #[must_use]
    pub const fn sampling_fixed_at(
        mut self,
        values: &'static [(&'static str, FixedValue)],
    ) -> Self {
        self.fixed_sampling = values;
        self
    }

    /// The provider serves the Messages API as Google's `rawPredict`
    /// ([`MessagesProfile::raw_predict`]).
    #[must_use]
    pub const fn raw_predict(mut self) -> Self {
        self.raw_predict = true;
        self
    }

    /// The provider takes `video` content blocks of these media types
    /// ([`MessagesProfile::video_media_types`]).
    #[must_use]
    pub const fn with_video(mut self, media_types: &'static [&'static str]) -> Self {
        self.video_media_types = media_types;
        self
    }

    /// A model of the provider can't think while a tool is forced
    /// ([`MessagesProfile::forced_tool_without_thinking`]).
    #[must_use]
    pub const fn forced_tool_without_thinking(mut self) -> Self {
        self.forced_tool_without_thinking = true;
        self
    }

    /// The provider needs a thinking block on every assistant tool call
    /// ([`MessagesProfile::thinking_on_tool_turns`]).
    #[must_use]
    pub const fn thinking_on_tool_turns(mut self) -> Self {
        self.thinking_on_tool_turns = true;
        self
    }

    /// The provider refuses `type: "custom"` on an app's tools
    /// ([`MessagesProfile::custom_tool_type`]).
    #[must_use]
    pub const fn without_custom_tool_type(mut self) -> Self {
        self.custom_tool_type = false;
        self
    }

    /// The provider chooses tools itself: only `tool_choice` `auto` is sent.
    #[must_use]
    pub const fn auto_tool_choice_only(mut self) -> Self {
        self.forced_tool_choice = false;
        self
    }

    /// The provider takes only tools with an `input_schema` ([`MessagesProfile::server_tools`]).
    #[must_use]
    pub const fn without_server_tools(mut self) -> Self {
        self.server_tools = false;
        self
    }

    /// Models whose ids start with one of `prefixes` refuse strict tools
    /// ([`MessagesProfile::loose_tools`]).
    #[must_use]
    pub const fn loose_tools(mut self, prefixes: &'static [&'static str]) -> Self {
        self.loose_tools = prefixes;
        self
    }

    /// The provider never serves Claude ([`MessagesProfile::serves_claude`]).
    #[must_use]
    pub const fn without_claude(mut self) -> Self {
        self.serves_claude = false;
        self
    }

    fn refused(&self, param: &str) -> KppError {
        KppError::unsupported(
            param,
            format!(
                "`{param}` is not supported by {}; remove it from the request.",
                self.provider
            ),
        )
        .with_param(param)
    }
}

impl Default for MessagesProfile {
    fn default() -> Self {
        MessagesProfile::ANTHROPIC
    }
}

const D: DialectId = DialectId::AnthropicMessages;

pub(crate) fn apply(d: &mut Draft<'_>, profile: &MessagesProfile) -> Result<(), KppError> {
    let r = d.get();
    for (field, value) in profile.fixed_sampling {
        let sent = match *field {
            "temperature" => r.sampling.temperature,
            "top_p" => r.sampling.top_p,
            _ => None,
        };
        if let Some(sent) = sent
            && !value.holds(sent)
        {
            let at = value.written();
            return Err(KppError::unsupported(
                *field,
                format!(
                    "{} always samples at `{field}` {at}; remove `{field}` or set it to {at}.",
                    profile.provider
                ),
            )
            .with_param(*field));
        }
    }
    if !profile.forced_tool_choice
        && let Some(choice) = &r.tool_choice
        && !matches!(choice, ToolChoice::Auto)
    {
        return Err(KppError::unsupported(
            "tool_choice",
            format!(
                "{} chooses tools itself; remove `tool_choice` or set it to `auto`.",
                profile.provider
            ),
        )
        .with_param("tool_choice"));
    }
    let own = r.extras.is_from(D);
    let mut left_out = Vec::new();
    for field in profile.refused_fields {
        match *field {
            "stop_sequences" if !r.sampling.stop.is_empty() => {
                return Err(profile.refused(cross::app_field(r, Setting::StopSequences, D)));
            }
            "top_k" | "stop_sequences" => {}
            other if own => {
                let Some(value) = r.extras.fields.get(other) else {
                    continue;
                };
                if cross::is_droppable_value(D, "request", other, value) {
                    left_out.push(other.to_owned());
                    continue;
                }
                let mut err = profile.refused(other);
                if let Some(hint) = cross::claude_code_hint(D, "request", other) {
                    err.message = format!("{} {hint}", err.message);
                }
                if let Some(token) = cross::rejected_beta(D, "request", other, &r.extras) {
                    err.message = format!("{} {token}", err.message);
                }
                return Err(err);
            }
            _ => {}
        }
    }
    // A null `thread` asks for no thread, and no provider documents it: Anthropic's message threads
    // name only `create` and `continue`, and other providers may refuse a key they don't know.
    if own
        && r.extras
            .fields
            .get(super::THREAD)
            .is_some_and(|thread| thread.get() == "null")
    {
        left_out.push(super::THREAD.to_owned());
    }
    for field in left_out {
        d.edit().extras.fields.shift_remove(&field);
        d.leave_out(field);
    }
    if !profile.custom_tool_type {
        without_custom_tool_type(d);
    }
    Ok(())
}

const TYPE: &str = "type";

fn custom_type(extras: &kaeso_kpp::Extras) -> bool {
    matches!(
        extras.form.get(VERBATIM_FORM_KEY),
        Some(Value::Object(kept)) if kept.get(TYPE).and_then(Value::as_str) == Some("custom")
    )
}

// DeepSeek answers a client tool's `type: "custom"` with a 422 (https://api-docs.deepseek.com/
// guides/anthropic_api#tools); the decoder keeps it as form, so leaving it out drops nothing.
fn without_custom_tool_type(d: &mut Draft<'_>) {
    let typed = |t: &ToolDef| matches!(t, ToolDef::Function(f) if custom_type(&f.extras));
    if !d.get().tools.iter().any(typed) {
        return;
    }
    for tool in &mut d.edit().tools {
        let ToolDef::Function(f) = tool else {
            continue;
        };
        if let Some(Value::Object(kept)) = f.extras.form.get_mut(VERBATIM_FORM_KEY) {
            kept.retain(|key, value| key != TYPE || value.as_str() != Some("custom"));
            if kept.is_empty() {
                f.extras.form.shift_remove(VERBATIM_FORM_KEY);
            }
        }
    }
}
