use indexmap::IndexMap;
use kaeso_kpp::{
    AudioFormat, Block, Extras, GenerateRequest, KppError, Message, Modality, OpaqueKind,
    OutputSpec, RawJson, ReasoningBlock, ReasoningEffort, ReasoningMode, Role, Source, StreamMode,
    TextBlock, ToolChoice, ToolDef, ToolResultBlock,
};
use serde_json::Value;
use serde_json::value::RawValue;

use super::DIALECT;
use super::convert::{
    FORM_REFUSAL_PART, encode_audio_part, encode_file_part, encode_image_part, encode_refusal_part,
    encode_text_part, encode_tool_call, encode_video_part, ext_nested, ext_with, is_tool_call_item,
    nested_keys, safe_tool_name, to_raw, to_written,
};
use super::profile::{
    ChatProfile, EndUserField, OptionDefault, OutputLimit, ReplyReasoning, SeedField,
};
use super::request::{
    CONFLICT_KEYS, EMPTY_ARRAY, FORM_CONTENT, FORM_MAX_TOKENS, FORM_MESSAGE, FORM_MODALITIES_EMPTY,
    FORM_N, FORM_REASONING_EFFORT_SOURCE, FORM_REASONING_ENABLED, FORM_REASONING_EXCLUDE_FALSE,
    FORM_REPLAYED, FORM_RESPONSE_FORMAT_TEXT, FORM_ROLE, FORM_SCHEMA_ABSENT, FORM_STOP,
    FORM_STREAM_FALSE, FORM_STREAM_OPTIONS, FORM_STREAM_OPTIONS_OFF, FORM_USER, FUNCTION_ROLE,
    KEY_MAX_TOKENS_CONFLICT, MESSAGE_PREFIX, REPLAYED_REASONING, is_reasoning_object,
};
use super::response::{FORM_THINKING, encode_thinking_part};
use super::wire::{
    AssistantMessage, AudioParam, FunctionObject, FunctionToolWire, InstructionMessage,
    JsonSchemaWire, ReasoningParam, ResponseFormat, SentRequest, StreamOptions, ToolMessage,
    UserMessage,
};
use crate::codec::EgressCtx;
use crate::cross::{self, reasoning_replayable};
use crate::inline_media::Media;
use crate::verbosity;
use crate::wire::{Ext, StringOr};
use crate::write::Written;

pub(crate) const DEFAULT_SCHEMA_NAME: &str = "response";

pub(crate) fn encode_generate(
    req: &GenerateRequest,
    ctx: &mut EgressCtx,
    media: &mut Media,
) -> Result<Ext<SentRequest>, KppError> {
    let own = req.extras.is_from(DIALECT);
    let form = |key: &str| req.extras.form_value(DIALECT, key);
    let profile = ctx.chat_profile;
    let rules = profile.request;
    let mut names = Names { ctx };
    let mut w = SentRequest {
        model: req.model.clone(),
        ..SentRequest::default()
    };

    let s = &req.sampling;
    let number = |value: Option<f64>, key: &str| {
        crate::wire::spelled_number(value, key, &req.extras, DIALECT)
    };
    w.temperature = number(s.temperature, "temperature");
    let top_p = profile.sent_top_p(s.temperature, s.top_p);
    w.top_p = number(top_p, "top_p");
    let seed = s.seed.map(|seed| profile.checked_seed(seed)).transpose()?;
    if rules.seed == SeedField::Seed {
        w.seed = seed;
    }
    w.frequency_penalty = number(s.frequency_penalty, "frequency_penalty");
    w.presence_penalty = number(s.presence_penalty, "presence_penalty");
    if let Some(max) = s.max_output_tokens {
        match form(FORM_MAX_TOKENS).and_then(Value::as_str) {
            _ if rules.output_limit == OutputLimit::MaxTokens => w.max_tokens = Some(max),
            Some("max_tokens") => w.max_tokens = Some(max),
            Some("both") => {
                w.max_tokens = Some(max);
                w.max_completion_tokens = Some(max);
            }
            _ => w.max_completion_tokens = Some(max),
        }
    }
    let stop_form = form(FORM_STOP).and_then(Value::as_str);
    w.stop = match (s.stop.as_slice(), stop_form) {
        ([], Some("array")) => Some(StringOr::List(Vec::new())),
        ([], _) => None,
        ([one], Some("string")) if !rules.stop_list => Some(StringOr::String(one.clone())),
        (stops, _) => Some(StringOr::List(stops.to_vec())),
    };
    if form(FORM_N).is_some() {
        w.n = Some(1);
    }
    if let Some(user) = req.user.as_ref().filter(|_| rules.end_user) {
        if (own && req.extras.form_flag(DIALECT, FORM_USER))
            || rules.end_user_field == EndUserField::User
        {
            w.user = Some(user.clone());
        } else {
            w.safety_identifier = Some(user.clone());
        }
    }
    encode_stream(req, own, &mut w)?;
    encode_output(req, own, &mut w)?;
    encode_reasoning(req, &profile, &mut w);
    w.response_format = encode_response_format(req)?;
    for tool in &req.tools {
        match tool {
            ToolDef::Function(f) => {
                let function = FunctionObject {
                    name: names.send(&f.name),
                    description: f.description.clone(),
                    parameters: f
                        .parameters
                        .clone()
                        .or_else(|| rules.tool_parameters.then(no_parameters)),
                    strict: f.strict,
                };
                let wire = FunctionToolWire {
                    ty: "function".to_owned(),
                    function: ext_nested(function, &f.extras, "function"),
                };
                w.tools.push(to_raw(&ext_with(wire, &f.extras))?);
            }
            ToolDef::Unknown(item) if item.origin.is(DIALECT) => w.tools.push(item.raw.clone()),
            _ => {
                return Err(KppError::unsupported_by(
                    "tool",
                    DIALECT,
                    "Only function tools can be sent to it.",
                ));
            }
        }
    }
    w.tool_choice = match &req.tool_choice {
        None => None,
        Some(ToolChoice::Auto) => Some(to_raw("auto")?),
        Some(ToolChoice::None) => Some(to_raw("none")?),
        Some(ToolChoice::Required) => Some(to_raw("required")?),
        Some(ToolChoice::Tool(name)) => Some(to_raw(&serde_json::json!({
            "type": "function",
            "function": {"name": names.send(name)}
        }))?),
        Some(ToolChoice::Unknown(item)) if item.origin.is(DIALECT) => Some(item.raw.clone()),
        Some(_) => {
            return Err(KppError::unsupported_by(
                "tool_choice",
                DIALECT,
                "Use `auto`, `none`, `required` or a single named function.",
            ));
        }
    };
    w.parallel_tool_calls = req.parallel_tool_calls;

    encode_system(&req.system, rules.developer_role, &mut w.messages)?;
    for message in &req.messages {
        encode_message(message, &mut names, media, &mut w.messages)?;
    }
    if rules.partial_prefill && !own && ends_with_prefill(req) {
        mark_partial(&mut w.messages)?;
    }

    let (extra, verbatim) = super::convert::own_keys(&req.extras);
    let mut extra: IndexMap<String, RawJson> = extra
        .into_iter()
        .map(|(key, value)| {
            let wire = CONFLICT_KEYS
                .iter()
                .find(|(stored, _)| *stored == key)
                .map_or(key, |(_, wire)| (*wire).to_owned());
            (wire, value)
        })
        .collect();
    if let Some(v) = verbosity::of_responses(req).filter(|_| rules.verbosity) {
        extra.insert("verbosity".to_owned(), v.clone());
    }
    if let Some(k) = req.sampling.top_k.filter(|_| rules.top_k) {
        extra.insert("top_k".to_owned(), to_raw(&k)?);
    }
    if let Some(key) = cross::sibling_cache_key(&req.extras, DIALECT) {
        extra.insert(cross::OPENAI_CACHE_KEY.to_owned(), key.clone());
    }
    if let Some(format) = w.audio.as_ref().and_then(|a| a.known.format.as_deref()) {
        names.ctx.audio_format = Some(AudioFormat::from_wire(format));
    }
    let mut out = Ext::with(w, extra, verbatim);
    apply_profile(&profile, seed, &req.extras, &mut out)?;
    if profile.request.thinking_switch {
        switch_thinking(req, &mut out)?;
    }
    if profile.request.separate_reasoning
        && !out.verbatim.contains_key(SEPARATE_REASONING)
        && !out.extra.contains_key(SEPARATE_REASONING)
    {
        out.extra
            .insert(SEPARATE_REASONING.to_owned(), to_raw(&true)?);
    }
    if profile.request.thinking_type {
        switch_thinking_type(req, &mut out)?;
    }
    for default in profile.request.option_defaults {
        default_option(default, &mut out)?;
    }
    Ok(out)
}

fn encode_reasoning(req: &GenerateRequest, profile: &ChatProfile, w: &mut SentRequest) {
    let Some(cfg) = &req.reasoning else {
        return;
    };
    if profile.request.reasoning_object && is_reasoning_object(cfg) {
        let effort_source = cfg.extras.form_str(DIALECT, FORM_REASONING_EFFORT_SOURCE);
        let effort_wire = cfg.effort.as_ref().map(|e| e.as_wire().to_owned());
        let obj_effort = if effort_source == Some("top_level") {
            None
        } else {
            effort_wire.clone()
        };
        if matches!(effort_source, Some("top_level" | "both")) {
            w.reasoning_effort = effort_wire;
        }
        let reasoning_active = matches!(
            cfg.mode,
            Some(ReasoningMode::Adaptive | ReasoningMode::Enabled)
        ) || cfg.effort.is_some()
            || cfg.budget_tokens.is_some();
        let enabled = match cfg.extras.form_value(DIALECT, FORM_REASONING_ENABLED) {
            Some(Value::Bool(false)) => {
                (cfg.mode == Some(ReasoningMode::Disabled)).then_some(false)
            }
            Some(Value::Bool(true)) => reasoning_active.then_some(true),
            _ => match cfg.mode {
                Some(ReasoningMode::Disabled) => Some(false),
                Some(ReasoningMode::Adaptive) if obj_effort.is_none() => Some(true),
                _ => None,
            },
        };
        let exclude = if cfg.exclude {
            Some(true)
        } else if cfg.extras.form_flag(DIALECT, FORM_REASONING_EXCLUDE_FALSE) {
            Some(false)
        } else {
            None
        };
        let param = ReasoningParam {
            effort: obj_effort,
            max_tokens: cfg.budget_tokens,
            enabled,
            exclude,
        };
        w.reasoning = Some(ext_with(param, &cfg.extras));
        return;
    }
    w.reasoning_effort =
        crate::cross::reasoning_map::openai_effort(cfg).map(|e| e.as_wire().to_owned());
}

fn default_option(default: &OptionDefault, out: &mut Ext<SentRequest>) -> Result<(), KppError> {
    if out.verbatim.contains_key(default.object) {
        return Ok(());
    }
    let mut object: IndexMap<&str, &RawValue> = match out.extra.get(default.object) {
        None => IndexMap::new(),
        Some(sent) if sent.is_object() => sent.parse().map_err(|e| bug(default, e))?,
        Some(_) => return Ok(()),
    };
    if object.contains_key(default.key) {
        return Ok(());
    }
    let value: &RawValue = serde_json::from_str(default.value).map_err(|e| bug(default, e))?;
    object.insert(default.key, value);
    let written = to_raw(&object)?;
    out.extra.insert(default.object.to_owned(), written);
    Ok(())
}

fn bug(default: &OptionDefault, e: serde_json::Error) -> KppError {
    KppError::provider(format!(
        "Kaeso could not write `{}.{}` ({e}). This is a bug in Kaeso; please report it.",
        default.object, default.key
    ))
}

// Volcengine Ark turns thinking off only with `thinking: {"type": "disabled"}`: its models think
// by default, and `reasoning_effort` doesn't mean the same on every model (`minimal` turns Seed's
// thinking off but is `low` on DeepSeek V4.1 Flash). Thinking turned off, or an effort of `none`
// or `minimal`, goes as the switch alone; thinking turned on without an effort goes as
// `{"type": "enabled"}` beside the effort a budget maps to; an effort alone stays
// `reasoning_effort` (https://docs.volcengine.com/docs/zh/ark/deep-thinking.md).
fn switch_thinking_type(req: &GenerateRequest, out: &mut Ext<SentRequest>) -> Result<(), KppError> {
    let Some(r) = &req.reasoning else {
        return Ok(());
    };
    let off = match r.effort.as_ref() {
        Some(e) => matches!(e, ReasoningEffort::None | ReasoningEffort::Minimal),
        None => r.mode == Some(ReasoningMode::Disabled),
    };
    let on = r.effort.is_none()
        && (r.budget_tokens.is_some()
            || matches!(
                r.mode,
                Some(ReasoningMode::Enabled | ReasoningMode::Adaptive)
            ));
    if !off && !on {
        return Ok(());
    }
    if off {
        out.known.reasoning_effort = None;
    }
    if !out.verbatim.contains_key("thinking") {
        let kind = if off { "disabled" } else { "enabled" };
        out.extra
            .entry("thinking".to_owned())
            .or_insert(to_raw(&serde_json::json!({ "type": kind }))?);
    }
    Ok(())
}

// An app that sets `separate_reasoning` itself keeps its own value.
const SEPARATE_REASONING: &str = "separate_reasoning";

// Qwen turns thinking on and off with `enable_thinking` and caps it with `thinking_budget`;
// `reasoning_effort` alone neither turns it on nor sets a budget for most of its models.
fn switch_thinking(req: &GenerateRequest, out: &mut Ext<SentRequest>) -> Result<(), KppError> {
    let Some(r) = &req.reasoning else {
        return Ok(());
    };
    let effort = r.effort.as_ref();
    let off = match effort {
        Some(e) => matches!(e, ReasoningEffort::None | ReasoningEffort::Minimal),
        None => r.mode == Some(ReasoningMode::Disabled),
    };
    let on = effort.is_some()
        || r.budget_tokens.is_some()
        || matches!(
            r.mode,
            Some(ReasoningMode::Enabled | ReasoningMode::Adaptive)
        );
    if !off && !on {
        return Ok(());
    }
    let mut set = |key: &str, value: RawJson| {
        if !out.verbatim.contains_key(key) {
            out.extra.entry(key.to_owned()).or_insert(value);
        }
    };
    set("enable_thinking", to_raw(&!off)?);
    if off {
        out.known.reasoning_effort = None;
    } else if effort.is_none() {
        out.known.reasoning_effort = None;
        if let Some(budget) = r.budget_tokens {
            set("thinking_budget", to_raw(&budget)?);
        }
    }
    Ok(())
}

fn apply_profile(
    profile: &ChatProfile,
    seed: Option<i64>,
    extras: &Extras,
    out: &mut Ext<SentRequest>,
) -> Result<(), KppError> {
    if !profile.request.stream_options {
        if let Some(options) = out.known.stream_options.take()
            && let Some(key) = options.extra.keys().chain(options.verbatim.keys()).next()
        {
            let param = format!("stream_options.{key}");
            return Err(KppError::unsupported(
                &param,
                format!(
                    "`{param}` is not supported by {}; remove it from the request.",
                    profile.provider
                ),
            )
            .with_param(param));
        }
        rename_null(&mut out.verbatim, "stream_options", None);
    }
    if profile.request.greedy_top_p && out.known.top_p.is_some() {
        out.verbatim.shift_remove("top_p");
    }
    if profile.request.output_limit == OutputLimit::MaxTokens {
        if extras
            .fields_for(DIALECT)
            .is_some_and(|f| f.contains_key(KEY_MAX_TOKENS_CONFLICT))
        {
            return Err(KppError::unsupported(
                "max_tokens",
                format!(
                    "{} takes one output limit; send `max_tokens` or `max_completion_tokens`, not both with different values.",
                    profile.provider
                ),
            )
            .with_param("max_tokens"));
        }
        rename_null(
            &mut out.verbatim,
            "max_completion_tokens",
            Some("max_tokens"),
        );
    }
    if profile.request.seed == SeedField::RandomSeed {
        let sent_seed = seed.is_some() || out.verbatim.contains_key("seed");
        let sent_random_seed =
            out.extra.contains_key("random_seed") || out.verbatim.contains_key("random_seed");
        if sent_seed && sent_random_seed {
            return Err(KppError::unsupported(
                "seed",
                format!(
                    "{} takes one seed; send `seed` or `random_seed`, not both.",
                    profile.provider
                ),
            )
            .with_param("seed"));
        }
        rename_null(&mut out.verbatim, "seed", Some("random_seed"));
        if let Some(seed) = seed {
            out.extra.insert("random_seed".to_owned(), to_raw(&seed)?);
        }
    }
    if profile.request.end_user && profile.request.end_user_field == EndUserField::User {
        // Groq refuses `safety_identifier` and takes one `user`: an app that sent both keys gets
        // the id from `safety_identifier` there.
        out.extra.shift_remove("user");
        if out.known.user.is_some() {
            out.verbatim.shift_remove("user");
        }
        rename_null(&mut out.verbatim, "safety_identifier", Some("user"));
    }
    if !profile.request.end_user {
        out.extra.shift_remove("user");
        rename_null(&mut out.verbatim, "user", None);
        rename_null(&mut out.verbatim, "safety_identifier", None);
    }
    Ok(())
}

fn ends_with_prefill(req: &GenerateRequest) -> bool {
    req.messages.last().is_some_and(|last| {
        last.role == Role::Assistant && !last.blocks.iter().any(|b| matches!(b, Block::ToolCall(_)))
    })
}

fn mark_partial(messages: &mut [Written]) -> Result<(), KppError> {
    let Some(last) = messages.last_mut() else {
        return Ok(());
    };
    let mut message: IndexMap<String, &serde_json::value::RawValue> =
        serde_json::from_str(last.get()).map_err(|e| {
            KppError::provider(format!(
                "Kaeso could not read the message it built ({e}). This is a bug in Kaeso; please report it."
            ))
        })?;
    let partial = RawJson::from_string("true".to_owned()).map_err(|e| {
        KppError::provider(format!(
            "Kaeso could not build `partial` ({e}). This is a bug in Kaeso; please report it."
        ))
    })?;
    let partial = partial.into_inner();
    message.insert("partial".to_owned(), &partial);
    let marked = to_written(&message)?;
    *last = marked;
    Ok(())
}

fn rename_null(verbatim: &mut IndexMap<String, RawJson>, from: &str, to: Option<&str>) {
    if let Some(null) = verbatim.shift_remove(from)
        && let Some(to) = to
    {
        verbatim.entry(to.to_owned()).or_insert(null);
    }
}

// OpenAI reads a function without `parameters` as one without parameters; Mistral answers it
// with a 422 and takes the empty object schema that says the same.
fn no_parameters() -> RawJson {
    RawJson::from_string(r#"{"type":"object","properties":{}}"#.to_owned())
        .unwrap_or_else(|_| RawJson::empty_object())
}

struct Names<'a> {
    ctx: &'a mut EgressCtx,
}

impl Names<'_> {
    fn send(&mut self, name: &str) -> String {
        safe_tool_name(name, &mut self.ctx.tool_names)
    }
}

// Chat asks for audio as `["text", "audio"]`, its text being the audio's transcript, and needs
// a voice and a format with it (`CreateChatCompletionRequest.audio`); streams take `pcm16` only.
fn encode_output(req: &GenerateRequest, own: bool, w: &mut SentRequest) -> Result<(), KppError> {
    if own {
        if !req.output_modalities.is_empty() || req.extras.form_flag(DIALECT, FORM_MODALITIES_EMPTY)
        {
            w.modalities = Some(
                req.output_modalities
                    .iter()
                    .map(|m| m.as_wire().to_owned())
                    .collect(),
            );
        }
    } else if req.output_modalities.contains(&Modality::Audio) {
        w.modalities = Some(vec!["text".to_owned(), "audio".to_owned()]);
    } else if !req.output_modalities.is_empty() {
        w.modalities = Some(vec!["text".to_owned()]);
    }
    let Some(audio) = &req.audio_output else {
        return Ok(());
    };
    if !own && !req.output_modalities.contains(&Modality::Audio) {
        return Ok(());
    }
    let format = match (&audio.format, own) {
        (Some(f), _) => Some(f.as_wire().to_owned()),
        (None, true) => None,
        (None, false) if req.stream.is_off() => Some(AudioFormat::Wav.as_wire().to_owned()),
        (None, false) => Some(AudioFormat::Pcm16.as_wire().to_owned()),
    };
    let voice = match &audio.voice {
        Some(v) => Some(to_raw(v)?),
        None => None,
    };
    w.audio = Some(ext_with(AudioParam { voice, format }, &audio.extras));
    Ok(())
}

fn encode_stream(req: &GenerateRequest, own: bool, w: &mut SentRequest) -> Result<(), KppError> {
    let form = |key: &str| req.extras.form_value(DIALECT, key);
    match req.stream {
        StreamMode::On { include_usage, .. } => {
            w.stream = Some(true);
            let spelling = form(FORM_STREAM_OPTIONS).and_then(Value::as_str);
            let (extra, verbatim) = nested_keys(&req.extras, "stream_options");
            w.stream_options = if !own {
                Some(Ext::new(StreamOptions {
                    include_usage: Some(true),
                }))
            } else {
                match spelling {
                    Some("absent") if !include_usage => None,
                    Some("absent") => Some(Ext::new(StreamOptions {
                        include_usage: Some(true),
                    })),
                    Some("no_include_usage") => Some(Ext::with(
                        StreamOptions {
                            include_usage: include_usage.then_some(true),
                        },
                        extra,
                        verbatim,
                    )),
                    _ => Some(Ext::with(
                        StreamOptions {
                            include_usage: Some(include_usage),
                        },
                        extra,
                        verbatim,
                    )),
                }
            };
        }
        _ => {
            if own && req.extras.form_flag(DIALECT, FORM_STREAM_FALSE) {
                w.stream = Some(false);
            }
            if let Some(value) = form(FORM_STREAM_OPTIONS_OFF) {
                let raw = to_raw(value)?;
                w.stream_options = Ext::from_raw(raw.as_raw()).ok();
            }
        }
    }
    Ok(())
}

fn encode_response_format(req: &GenerateRequest) -> Result<Option<RawJson>, KppError> {
    let nested = |ty: &str| {
        let format = ResponseFormat {
            ty: ty.to_owned(),
            json_schema: None,
        };
        to_raw(&ext_nested(format, &req.extras, "response_format"))
    };
    match &req.output {
        OutputSpec::Text => {
            if req.extras.form_flag(DIALECT, FORM_RESPONSE_FORMAT_TEXT) {
                Ok(Some(nested("text")?))
            } else {
                Ok(None)
            }
        }
        OutputSpec::JsonObject => Ok(Some(nested("json_object")?)),
        OutputSpec::JsonSchema(spec) => {
            let absent = spec.extras.form_flag(DIALECT, FORM_SCHEMA_ABSENT);
            let own = spec.extras.is_from(DIALECT);
            let js = JsonSchemaWire {
                name: match (&spec.name, own) {
                    (Some(name), _) => Some(name.clone()),
                    (None, true) => None,
                    (None, false) => Some(DEFAULT_SCHEMA_NAME.to_owned()),
                },
                description: spec.description.clone(),
                schema: (!absent).then(|| spec.schema.clone()),
                strict: spec.strict,
            };
            let format = ResponseFormat {
                ty: "json_schema".to_owned(),
                json_schema: Some(ext_nested(js, &spec.extras, "json_schema")),
            };
            Ok(Some(to_raw(&ext_with(format, &spec.extras))?))
        }
        _ => Err(KppError::unsupported_by(
            "response format",
            DIALECT,
            "Use text, a JSON object or a JSON schema.",
        )),
    }
}

fn instruction_role(written: Option<&str>, developer_role: bool) -> &str {
    match written {
        Some("developer") if !developer_role => "system",
        Some(role) => role,
        None => "system",
    }
}

fn encode_system(
    system: &[Block],
    developer_role: bool,
    out: &mut Vec<Written>,
) -> Result<(), KppError> {
    let mut groups: Vec<Vec<&Block>> = Vec::new();
    for block in system {
        let starts = block
            .extras()
            .is_some_and(|e| e.form_value(DIALECT, FORM_MESSAGE).is_some());
        match groups.last_mut() {
            Some(group) if !starts => group.push(block),
            _ => groups.push(vec![block]),
        }
    }
    for group in groups {
        let first = group.first().and_then(|b| b.extras());
        let marker = first.and_then(|e| e.form_value(DIALECT, FORM_MESSAGE));
        let role = instruction_role(
            marker.and_then(|m| m.get("role")).and_then(Value::as_str),
            developer_role,
        );
        let spelling = marker
            .and_then(|m| m.get("content"))
            .and_then(Value::as_str);
        let content = encode_text_content(&group, spelling)?;
        let message = InstructionMessage {
            role: role.to_owned(),
            content,
        };
        let wire = match first {
            Some(extras) => {
                let (extra, verbatim) = nested_keys(extras, MESSAGE_PREFIX);
                Ext::with(message, extra, verbatim)
            }
            None => Ext::new(message),
        };
        out.push(to_written(&wire)?);
    }
    Ok(())
}

fn encode_text_content(
    blocks: &[&Block],
    spelling: Option<&str>,
) -> Result<StringOr<RawJson>, KppError> {
    if empty_array(blocks, spelling) {
        return Ok(StringOr::List(Vec::new()));
    }
    if spelling != Some("array")
        && let [Block::Text(text)] = blocks
        && plain_text(text)
    {
        return Ok(StringOr::String(text.text.clone()));
    }
    if blocks.is_empty() && spelling != Some("array") {
        return Ok(StringOr::String(String::new()));
    }
    let mut parts = Vec::new();
    for block in blocks {
        parts.push(match block {
            Block::Text(t) => encode_text_part(t)?,
            Block::Unknown(item) if item.origin.is(DIALECT) => item.raw.clone(),
            other => {
                return Err(block_unsupported(
                    other,
                    "a system, developer or tool message",
                ));
            }
        });
    }
    Ok(StringOr::List(parts))
}

// `content: []` decodes to one empty text block; anything else in its place is written out.
fn empty_array(blocks: &[&Block], spelling: Option<&str>) -> bool {
    spelling == Some(EMPTY_ARRAY)
        && matches!(blocks, [Block::Text(t)] if t.text.is_empty() && plain_text(t))
}

fn plain_text(text: &TextBlock) -> bool {
    let (extra, verbatim) = super::convert::own_keys(&text.extras);
    super::convert::encode_breakpoint(text.cache.as_ref()).is_none()
        && extra.is_empty()
        && verbatim.is_empty()
}

fn content_form(message: &Message) -> Option<&str> {
    message.extras.form_str(DIALECT, FORM_CONTENT)
}

fn encode_message(
    message: &Message,
    names: &mut Names<'_>,
    media: &mut Media,
    out: &mut Vec<Written>,
) -> Result<(), KppError> {
    match message.role {
        Role::System => {
            let role = instruction_role(
                message.extras.form_str(DIALECT, FORM_ROLE),
                names.ctx.chat_profile.request.developer_role,
            );
            let blocks: Vec<&Block> = message
                .blocks
                .iter()
                .filter(|b| !matches!(b, Block::Reasoning(_)))
                .collect();
            let content = encode_text_content(&blocks, content_form(message))?;
            let wire = InstructionMessage {
                role: role.to_owned(),
                content,
            };
            out.push(to_written(&ext_with(wire, &message.extras))?);
        }
        Role::User => encode_user(message, media, out)?,
        Role::Assistant => out.push(encode_assistant(message, names)?),
        _ => {
            return Err(KppError::unsupported_by(
                "message role",
                DIALECT,
                "Messages must be user, assistant, system or developer messages.",
            ));
        }
    }
    Ok(())
}

fn encode_user(
    message: &Message,
    media: &mut Media,
    out: &mut Vec<Written>,
) -> Result<(), KppError> {
    if message.extras.form_str(DIALECT, FORM_ROLE) == Some(FUNCTION_ROLE)
        && let [Block::Unknown(item)] = message.blocks.as_slice()
        && item.origin.is(DIALECT)
    {
        out.push((&item.raw).into());
        return Ok(());
    }
    let mut rest: Vec<&Block> = Vec::new();
    for block in &message.blocks {
        match block {
            Block::ToolResult(result) => out.push(encode_tool_message(result)?),
            Block::Reasoning(_) => {}
            other => rest.push(other),
        }
    }
    if rest.is_empty() {
        return Ok(());
    }
    let spelling = content_form(message);
    let content = match rest.as_slice() {
        blocks if empty_array(blocks, spelling) => StringOr::List(Vec::new()),
        [Block::Text(text)] if spelling != Some("array") && plain_text(text) => {
            StringOr::String(text.text.clone())
        }
        blocks => {
            let mut parts = Vec::new();
            for block in blocks {
                parts.push(match block {
                    Block::Text(t) => encode_text_part(t)?,
                    Block::Image(i) => encode_image_part(i, media)?,
                    Block::Document(d) => encode_file_part(d, media)?,
                    Block::Audio(a) => encode_audio_part(a, media)?,
                    Block::Video(v) => encode_video_part(v, media)?,
                    Block::Unknown(item) if item.origin.is(DIALECT) => item.raw.clone(),
                    other => return Err(block_unsupported(other, "a user message")),
                });
            }
            StringOr::List(parts)
        }
    };
    let wire = UserMessage {
        role: "user".to_owned(),
        content,
    };
    out.push(to_written(&ext_with(wire, &message.extras))?);
    Ok(())
}

fn encode_tool_message(result: &ToolResultBlock) -> Result<Written, KppError> {
    let blocks: Vec<&Block> = result.content.iter().collect();
    let spelling = result.extras.form_str(DIALECT, FORM_CONTENT);
    let wire = ToolMessage {
        role: "tool".to_owned(),
        content: encode_text_content(&blocks, spelling)?,
        tool_call_id: result.call_id.clone(),
    };
    to_written(&ext_with(wire, &result.extras))
}

fn encode_assistant(message: &Message, names: &mut Names<'_>) -> Result<Written, KppError> {
    let mut content: Vec<&Block> = Vec::new();
    let mut refusal: Option<String> = None;
    let mut tool_calls = Vec::new();
    let mut audio = None;
    let spoken: Vec<Block> = message
        .blocks
        .iter()
        .filter_map(|b| match b {
            Block::Audio(a) if !matches!(a.source, Source::FileId(_)) => {
                a.transcript.clone().map(Block::text)
            }
            _ => None,
        })
        .collect();
    let mut spoken = spoken.iter();
    for block in &message.blocks {
        match block {
            Block::Audio(a) => match &a.source {
                Source::FileId(f) => {
                    let mut fields = a.extras.fields_for(DIALECT).cloned().unwrap_or_default();
                    fields.shift_insert(0, "id".to_owned(), to_raw(&f.id)?);
                    audio = Some(to_raw(&fields)?);
                }
                _ => match spoken.next() {
                    Some(text) => content.push(text),
                    None => return Err(block_unsupported(block, "an assistant message")),
                },
            },
            Block::Text(_) => content.push(block),
            Block::Refusal(r) => {
                let part = r.extras.form_flag(DIALECT, FORM_REFUSAL_PART);
                if !part && refusal.is_none() {
                    refusal = Some(r.text.clone());
                } else {
                    content.push(block);
                }
            }
            Block::ToolCall(call) => {
                let name = names.send(&call.name);
                tool_calls.push(encode_tool_call(call, &name)?);
            }
            Block::Unknown(item) if item.origin.is(DIALECT) => {
                if is_tool_call_item(item, &message.extras) {
                    tool_calls.push(item.raw.clone());
                } else {
                    content.push(block);
                }
            }
            Block::Reasoning(_) => {}
            other => return Err(block_unsupported(other, "an assistant message")),
        }
    }
    let spelling = content_form(message);
    let annotations = content
        .iter()
        .filter_map(|b| match b {
            Block::Text(t) => Some(t.citations.iter()),
            _ => None,
        })
        .flatten()
        .filter(|c| c.origin.is(DIALECT))
        .map(|c| c.raw.clone())
        .collect();
    let mut wire = AssistantMessage {
        role: "assistant".to_owned(),
        refusal,
        tool_calls,
        annotations,
        ..AssistantMessage::default()
    };
    let mut wrapped = ext_with(AssistantMessage::default(), &message.extras);
    if let Some(audio) = audio {
        wrapped
            .extra
            .insert(super::request::AUDIO.to_owned(), audio);
    }
    wire.content = match content.as_slice() {
        [] if !message.extras.is_from(DIALECT)
            && wire.tool_calls.is_empty()
            && wire.refusal.is_none()
            && !wrapped.extra.contains_key(super::request::AUDIO) =>
        {
            Some(StringOr::String(String::new()))
        }
        [] if spelling == Some(EMPTY_ARRAY) => Some(StringOr::List(Vec::new())),
        [] => {
            if spelling != Some("absent") && !wrapped.verbatim.contains_key("content") {
                wrapped
                    .verbatim
                    .insert("content".to_owned(), RawJson::null());
            }
            None
        }
        [Block::Text(text)] if spelling != Some("array") && plain_text(text) => {
            Some(StringOr::String(text.text.clone()))
        }
        blocks => {
            let mut parts = Vec::new();
            for block in blocks {
                parts.push(match block {
                    Block::Text(t) => encode_text_part(t)?,
                    Block::Refusal(r) => encode_refusal_part(r)?,
                    Block::Unknown(item) => item.raw.clone(),
                    other => return Err(block_unsupported(other, "an assistant message")),
                });
            }
            Some(StringOr::List(parts))
        }
    };
    let target = names.ctx.target(DIALECT);
    let replayed: Vec<&ReasoningBlock> = message
        .blocks
        .iter()
        .filter_map(|b| match b {
            Block::Reasoning(r) if reasoning_replayable(r, &target) => Some(r),
            _ => None,
        })
        .collect();
    let profile = names.ctx.chat_profile;
    if profile.reply.reasoning == ReplyReasoning::ThinkingParts {
        thoughts_into_content(&replayed, &mut wire, &mut wrapped)?;
    } else {
        for r in replayed {
            if let Some(Value::Object(fields)) = r.extras.form_value(DIALECT, FORM_REPLAYED) {
                for (key, value) in fields {
                    let key = replayed_key(&profile, fields, key, value);
                    wrapped
                        .extra
                        .entry(key.to_owned())
                        .or_insert(to_raw(value)?);
                }
            } else if let Some(field) = profile.reply.reasoning_fields.first()
                && !r.text.concat().is_empty()
            {
                wrapped
                    .extra
                    .entry((*field).to_owned())
                    .or_insert(to_raw(&r.text.concat())?);
            }
            if let Some(field) = profile.reply.encrypted_reasoning
                && let Some(o) = r.opaque.iter().find(|o| {
                    o.kind == OpaqueKind::OpenAiEncryptedReasoning && o.origin.is(DIALECT)
                })
            {
                wrapped
                    .extra
                    .entry(field.to_owned())
                    .or_insert(to_raw(&o.data)?);
            }
        }
    }
    if profile.request.reasoning_on_tool_calls
        && !wire.tool_calls.is_empty()
        && let Some(field) = profile.reply.reasoning_fields.first()
    {
        wrapped
            .extra
            .entry((*field).to_owned())
            .or_insert(to_raw(&"")?);
    }
    wrapped.known = wire;
    to_written(&wrapped)
}

// A Chat app replays the reasoning it got under its own provider's key, such as the Grok Build
// TUI's `reasoning_content`; a provider that refuses message keys it doesn't read takes only its own.
fn replayed_key<'a>(
    profile: &'a ChatProfile,
    replayed: &serde_json::Map<String, Value>,
    key: &'a str,
    value: &Value,
) -> &'a str {
    let Some(own) = profile.reply.reasoning_fields.first() else {
        return key;
    };
    let renamed = profile.request.replay_reasoning_as_read
        && ["reasoning_content", "reasoning"].contains(&key)
        && value.is_string()
        && !profile.reply.reasoning_fields.contains(&key)
        && !replayed.contains_key(*own);
    if renamed { own } else { key }
}

fn thoughts_into_content(
    replayed: &[&ReasoningBlock],
    wire: &mut AssistantMessage,
    wrapped: &mut Ext<AssistantMessage>,
) -> Result<(), KppError> {
    let no_rest = serde_json::Map::new();
    let mut parts = Vec::new();
    for r in replayed {
        let rest = r
            .extras
            .form_value(DIALECT, FORM_THINKING)
            .and_then(Value::as_object)
            .unwrap_or(&no_rest);
        let text = if r.text.is_empty() {
            &r.summary
        } else {
            &r.text
        };
        if text.iter().all(String::is_empty) && !rest.contains_key("thinking") {
            continue;
        }
        parts.push(encode_thinking_part(text, rest)?);
    }
    for key in REPLAYED_REASONING {
        wrapped.verbatim.shift_remove(*key);
    }
    if parts.is_empty() {
        return Ok(());
    }
    match wire.content.take() {
        Some(StringOr::String(text)) if !text.is_empty() => {
            parts.push(to_raw(&serde_json::json!({"type": "text", "text": text}))?);
        }
        Some(StringOr::List(rest)) => parts.extend(rest),
        Some(StringOr::String(_)) | None => {}
    }
    wrapped.verbatim.shift_remove("content");
    wire.content = Some(StringOr::List(parts));
    Ok(())
}

fn block_unsupported(block: &Block, place: &str) -> KppError {
    KppError::unsupported(
        format!("{} block in {place}", block.kind()),
        format!(
            "OpenAI Chat Completions cannot carry a {} block in {place}.",
            block.kind()
        ),
    )
}
