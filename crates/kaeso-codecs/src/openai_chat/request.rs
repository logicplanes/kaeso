use kaeso_kpp::{
    AudioFormat, AudioOutput, Block, CacheHint, Extras, FunctionTool, GenerateRequest,
    JsonSchemaSpec, KppError, Message, Modality, Origin, OutputSpec, RawItem, RawJson,
    ReasoningBlock, ReasoningConfig, ReasoningEffort, ReasoningMode, Request, RequestKind, Role,
    StreamMode, ToolChoice, ToolDef, ToolResultBlock,
};
use serde_json::Value;
use serde_json::value::RawValue;

use super::DIALECT;
use super::convert::{
    AsPiece, PartContext, add_nested, decode_part, decode_tool_call, extras_of, form_str,
    note_kept_call, parse_ext, to_raw,
};
use super::wire::{
    AssistantMessage, AudioParam, ChatRequest, FunctionToolWire, InstructionMessage,
    NamedToolChoice, ReasoningParam, ResponseFormat, ToolMessage, UserMessage, role_tag,
};
use crate::codec::{HeaderList, is_forwarded_header};
use crate::limits::{Form, Scope};
use crate::read::{Body, Piece};
use crate::wire::{Ext, StringOr, push_tightly, type_tag, verbatim_into_form};

pub(crate) const FORM_MAX_TOKENS: &str = "max_tokens";
pub(crate) const FORM_STOP: &str = "stop";
pub(crate) const FORM_N: &str = "n";
pub(crate) const FORM_STREAM_FALSE: &str = "stream_false";
pub(crate) const FORM_STREAM_OPTIONS: &str = "stream_options";
pub(crate) const FORM_STREAM_OPTIONS_OFF: &str = "stream_options_off";
pub(crate) const FORM_USER: &str = "user";
pub(crate) const FORM_RESPONSE_FORMAT_TEXT: &str = "response_format_text";
pub(crate) const FORM_SCHEMA_ABSENT: &str = "schema_absent";
pub(crate) const FORM_MESSAGE: &str = "message";
pub(crate) const FORM_MODALITIES_EMPTY: &str = "modalities_empty";
pub(crate) const FORM_ROLE: &str = "role";
pub(crate) const FORM_CONTENT: &str = "content";
// OpenAI wants at least one part, but apps replay a call-only turn as `content: []`:
// https://github.com/langchain-ai/langchainjs/issues/11416
pub(crate) const EMPTY_ARRAY: &str = "array-empty";
pub(crate) const FUNCTION_ROLE: &str = "function";
pub(crate) const FORM_REPLAYED: &str = "replayed";
pub(crate) const FORM_REASONING_OBJECT: &str = "reasoning_object";
pub(crate) const FORM_REASONING_EFFORT_SOURCE: &str = "effort_source";
pub(crate) const FORM_REASONING_ENABLED: &str = "enabled";
pub(crate) const FORM_REASONING_EXCLUDE_FALSE: &str = "exclude_false";
pub(crate) const REPLAYED_REASONING: &[&str] =
    &["reasoning_content", "reasoning", "reasoning_details"];

pub(crate) fn is_reasoning_object(cfg: &ReasoningConfig) -> bool {
    cfg.extras.form_flag(DIALECT, FORM_REASONING_OBJECT)
}

pub(crate) const KEY_MAX_TOKENS_CONFLICT: &str = "max_tokens (differs from max_completion_tokens)";
pub(crate) const KEY_USER_CONFLICT: &str = "user (sent alongside safety_identifier)";
pub(crate) const CONFLICT_KEYS: &[(&str, &str)] = &[
    (KEY_MAX_TOKENS_CONFLICT, "max_tokens"),
    (KEY_USER_CONFLICT, "user"),
];

pub(crate) const MESSAGE_PREFIX: &str = "message";

pub(crate) fn decode_request(
    kind: RequestKind,
    body: Body<'_>,
    headers: &HeaderList,
) -> Result<Request, KppError> {
    if kind != RequestKind::Generate {
        return Err(KppError::unsupported_by(
            super::kind_feature(kind),
            DIALECT,
            "OpenAI Chat Completions only has `POST /v1/chat/completions`.",
        ));
    }
    let origin = Origin::new(DIALECT);
    let wire: Ext<ChatRequest<Vec<Piece<'_>>>> = match body.piece() {
        Some(piece) => Ext::from_raw(piece),
        None => Ext::from_slice(body.bytes()),
    }
    .map_err(|e| describe(body.bytes(), &e))?;
    let mut req = decode_generate(wire, &origin)?;
    for (name, value) in headers.iter() {
        if is_forwarded_header(DIALECT, name) {
            req.extras.insert_header(name, value);
        }
    }
    Ok(Request::Generate(req))
}

fn describe(body: &[u8], err: &serde_json::Error) -> KppError {
    type Check = fn(&str) -> bool;
    fn is_null(s: &str) -> bool {
        s == "null"
    }
    fn is_str(s: &str) -> bool {
        s.starts_with('"')
    }
    let string: Check = |s| is_null(s) || is_str(s);
    let int: Check = |s| is_null(s) || serde_json::from_str::<u32>(s).is_ok();
    let count: Check = |s| is_null(s) || serde_json::from_str::<u64>(s).is_ok();
    let signed: Check = |s| is_null(s) || serde_json::from_str::<i64>(s).is_ok();
    let number: Check = |s| is_null(s) || serde_json::from_str::<serde_json::Number>(s).is_ok();
    let boolean: Check = |s| is_null(s) || matches!(s, "true" | "false");
    let array: Check = |s| s.starts_with('[');
    let list: Check = |s| is_null(s) || s.starts_with('[');
    let object: Check = |s| is_null(s) || s.starts_with('{');
    let stop: Check = |s| {
        is_null(s) || is_str(s) || serde_json::from_str::<Vec<std::borrow::Cow<'_, str>>>(s).is_ok()
    };
    let choice: Check = |s| is_null(s) || is_str(s) || s.starts_with('{');
    let fields: &[(&str, Check, &str)] = &[
        ("model", is_str, "a string"),
        ("messages", array, "an array of messages"),
        ("temperature", number, "a number"),
        ("top_p", number, "a number"),
        ("frequency_penalty", number, "a number"),
        ("presence_penalty", number, "a number"),
        (
            "max_completion_tokens",
            int,
            "an integer from 0 to 4294967295",
        ),
        ("max_tokens", int, "an integer from 0 to 4294967295"),
        ("n", count, "a positive integer"),
        ("seed", signed, "an integer"),
        ("stop", stop, "a string or an array of strings"),
        ("reasoning_effort", string, "a string"),
        ("reasoning", object, "an object"),
        ("user", string, "a string"),
        ("safety_identifier", string, "a string"),
        ("parallel_tool_calls", boolean, "true or false"),
        ("stream", boolean, "true or false"),
        ("stream_options", object, "an object"),
        ("tools", list, "an array of tools"),
        ("tool_choice", choice, "a string or an object"),
        ("response_format", object, "an object"),
        ("modalities", list, "an array of strings"),
        ("audio", object, "an object"),
    ];
    let invalid = |text: String| {
        KppError::invalid_request(format!(
            "The request body is not a valid OpenAI Chat Completions request: {text}."
        ))
    };
    let Some(entries) = serde_json::from_slice::<&RawValue>(body)
        .ok()
        .and_then(crate::wire::entries_of)
    else {
        return invalid(crate::wire::without_position(err));
    };
    for (name, check, expected) in fields {
        match entries.iter().find(|(k, _)| k == *name) {
            Some((_, v)) if !check(v.get().trim()) => {
                return invalid(format!("`{name}` must be {expected}")).with_param(*name);
            }
            None if matches!(*name, "model" | "messages") => {
                return invalid(format!("`{name}` is required")).with_param(*name);
            }
            _ => {}
        }
    }
    if let Some(reasoning) = entries
        .iter()
        .find(|(k, _)| k == "reasoning")
        .and_then(|(_, v)| crate::wire::entries_of(v))
    {
        let subfields: &[(&str, Check, &str)] = &[
            ("effort", string, "a string"),
            ("max_tokens", int, "an integer from 1 to 4294967295"),
            ("enabled", boolean, "true or false"),
            ("exclude", boolean, "true or false"),
        ];
        for (name, check, expected) in subfields {
            if let Some((_, v)) = reasoning.iter().find(|(k, _)| k == *name)
                && !check(v.get().trim())
            {
                let param = format!("reasoning.{name}");
                return invalid(format!("`{param}` must be {expected}")).with_param(param);
            }
        }
    }
    invalid(crate::wire::without_position(err))
}

fn decode_generate(
    wire: Ext<ChatRequest<Vec<Piece<'_>>>>,
    origin: &Origin,
) -> Result<GenerateRequest, KppError> {
    let Ext {
        known: w,
        extra,
        verbatim,
        ..
    } = wire;
    let mut req = GenerateRequest::new(w.model);
    req.extras = extras_of(origin, extra, verbatim);
    crate::wire::note_integers(
        &mut req.extras,
        &[
            ("temperature", w.temperature.as_ref()),
            ("top_p", w.top_p.as_ref()),
            ("frequency_penalty", w.frequency_penalty.as_ref()),
            ("presence_penalty", w.presence_penalty.as_ref()),
        ],
    );
    let form = &mut req.extras.form;

    match w.n {
        None => {}
        Some(1) => {
            form.insert(FORM_N.to_owned(), Value::from(1));
        }
        Some(0) => {
            return Err(KppError::invalid_request("`n` must be at least 1.").with_param("n"));
        }
        Some(_) => {
            return Err(KppError::unsupported(
                "n",
                "Kaeso returns one choice per request, so `n` must be 1 or left out; send several requests for more choices.",
            )
            .with_param("n"));
        }
    }

    let float = |n: &Option<serde_json::Number>| n.as_ref().and_then(serde_json::Number::as_f64);
    let s = &mut req.sampling;
    s.temperature = float(&w.temperature);
    s.top_p = float(&w.top_p);
    s.seed = w.seed;
    s.frequency_penalty = float(&w.frequency_penalty);
    s.presence_penalty = float(&w.presence_penalty);
    match (w.max_completion_tokens, w.max_tokens) {
        (Some(a), None) => s.max_output_tokens = Some(a),
        (None, Some(b)) => {
            s.max_output_tokens = Some(b);
            form.insert(FORM_MAX_TOKENS.to_owned(), form_str("max_tokens"));
        }
        (Some(a), Some(b)) => {
            s.max_output_tokens = Some(a);
            if a == b {
                form.insert(FORM_MAX_TOKENS.to_owned(), form_str("both"));
            } else {
                req.extras
                    .fields
                    .insert(KEY_MAX_TOKENS_CONFLICT.to_owned(), to_raw(&b)?);
            }
        }
        (None, None) => {}
    }
    let form = &mut req.extras.form;
    match w.stop {
        Some(StringOr::String(stop)) => {
            req.sampling.stop = vec![stop];
            form.insert(FORM_STOP.to_owned(), form_str("string"));
        }
        Some(StringOr::List(stops)) => {
            if stops.is_empty() {
                form.insert(FORM_STOP.to_owned(), form_str("array"));
            }
            req.sampling.stop = stops;
        }
        None => {}
    }

    match (w.user, w.safety_identifier) {
        (user, Some(id)) => {
            req.user = Some(id);
            if let Some(user) = user {
                req.extras
                    .fields
                    .insert(KEY_USER_CONFLICT.to_owned(), to_raw(&user)?);
            }
        }
        (Some(user), None) => {
            req.user = Some(user);
            form.insert(FORM_USER.to_owned(), Value::Bool(true));
        }
        (None, None) => {}
    }

    decode_stream(&mut req, w.stream, w.stream_options)?;
    if let Some(modalities) = w.modalities {
        if modalities.is_empty() {
            req.extras
                .form
                .insert(FORM_MODALITIES_EMPTY.to_owned(), Value::Bool(true));
        }
        req.output_modalities = modalities.iter().map(|m| Modality::from_wire(m)).collect();
    }
    if let Some(audio) = w.audio {
        req.audio_output = Some(decode_audio_param(audio, origin)?);
    }

    let effort = anthropic_effort(&mut req.extras, w.reasoning_effort, w.reasoning.as_ref())?;
    req.reasoning = decode_reasoning(effort, w.reasoning, origin)?;
    if let Some(format) = w.response_format {
        decode_response_format(&mut req, &format, origin)?;
    }
    for tool in &w.tools {
        req.tools.push(decode_tool(tool, origin)?);
    }
    req.tool_choice = w
        .tool_choice
        .map(|c| decode_tool_choice(&c, origin))
        .transpose()?;
    req.parallel_tool_calls = w.parallel_tool_calls;

    decode_messages(&mut req, &w.messages, origin)?;
    Ok(req)
}

pub(crate) struct DecodedOpenRouterReasoning {
    pub(crate) effort: Option<ReasoningEffort>,
    pub(crate) mode: Option<ReasoningMode>,
    pub(crate) budget_tokens: Option<u32>,
    pub(crate) exclude: bool,
    pub(crate) effort_source: Option<&'static str>,
}

pub(crate) fn decode_openrouter_reasoning_fields(
    top_effort: Option<String>,
    obj_effort: Option<String>,
    max_tokens: Option<u32>,
    enabled: Option<bool>,
    exclude: Option<bool>,
) -> Result<DecodedOpenRouterReasoning, KppError> {
    if max_tokens == Some(0) {
        return Err(KppError::invalid_request(
            "`reasoning.max_tokens` must be at least 1; use `reasoning.enabled: false` or `reasoning.effort: \"none\"` to turn reasoning off.",
        )
        .with_param("reasoning.max_tokens"));
    }
    let (effort, effort_source) = match (top_effort, obj_effort) {
        (Some(top), Some(obj)) if top != obj => {
            return Err(KppError::invalid_request(
                "`reasoning_effort` and `reasoning.effort` have different values; send only one.",
            )
            .with_param("reasoning.effort"));
        }
        (Some(top), Some(_)) => (Some(top), Some("both")),
        (Some(top), None) => (Some(top), Some("top_level")),
        (None, Some(obj)) => (Some(obj), None),
        (None, None) => (None, None),
    };
    if effort.is_some() && max_tokens.is_some() {
        let (msg, param) = if effort_source == Some("top_level") {
            (
                "`reasoning_effort` cannot be combined with `reasoning.max_tokens`; send only one.",
                "reasoning.max_tokens",
            )
        } else {
            (
                "`reasoning` cannot set both `effort` and `max_tokens`; send only one.",
                "reasoning",
            )
        };
        return Err(KppError::invalid_request(msg).with_param(param));
    }
    let mode = match enabled {
        Some(false) => {
            if max_tokens.is_some() || effort.as_deref().is_some_and(|e| e != "none") {
                return Err(KppError::invalid_request(
                    "`reasoning.enabled: false` cannot be combined with `effort` or `max_tokens`.",
                )
                .with_param("reasoning.enabled"));
            }
            Some(ReasoningMode::Disabled)
        }
        Some(true) => {
            if effort.as_deref() == Some("none") {
                return Err(KppError::invalid_request(
                    "`reasoning.enabled: true` conflicts with `effort: \"none\"`.",
                )
                .with_param("reasoning.enabled"));
            }
            if max_tokens.is_some() {
                Some(ReasoningMode::Enabled)
            } else if effort.is_none() {
                Some(ReasoningMode::Adaptive)
            } else {
                None
            }
        }
        None => max_tokens.map(|_| ReasoningMode::Enabled),
    };
    Ok(DecodedOpenRouterReasoning {
        effort: effort.as_deref().map(ReasoningEffort::from_wire),
        mode,
        budget_tokens: max_tokens,
        exclude: exclude == Some(true),
        effort_source,
    })
}

fn decode_reasoning(
    reasoning_effort: Option<String>,
    reasoning: Option<Ext<ReasoningParam>>,
    origin: &Origin,
) -> Result<Option<ReasoningConfig>, KppError> {
    let Some(ext) = reasoning else {
        return Ok(reasoning_effort.map(|effort| {
            let mut cfg = ReasoningConfig::default();
            cfg.effort = Some(ReasoningEffort::from_wire(&effort));
            cfg.extras = Extras::new(origin.clone());
            cfg
        }));
    };
    let Ext {
        known,
        extra,
        verbatim,
    } = ext;
    let decoded = decode_openrouter_reasoning_fields(
        reasoning_effort,
        known.effort,
        known.max_tokens,
        known.enabled,
        known.exclude,
    )?;
    let mut cfg = ReasoningConfig::default();
    cfg.effort = decoded.effort;
    cfg.mode = decoded.mode;
    cfg.budget_tokens = decoded.budget_tokens;
    cfg.exclude = decoded.exclude;
    cfg.extras = extras_of(origin, extra, verbatim);
    cfg.extras
        .form
        .insert(FORM_REASONING_OBJECT.to_owned(), Value::Bool(true));
    if let Some(src) = decoded.effort_source {
        cfg.extras
            .form
            .insert(FORM_REASONING_EFFORT_SOURCE.to_owned(), form_str(src));
    }
    if let Some(enabled) = known.enabled {
        cfg.extras
            .form
            .insert(FORM_REASONING_ENABLED.to_owned(), Value::Bool(enabled));
    }
    if known.exclude == Some(false) {
        cfg.extras
            .form
            .insert(FORM_REASONING_EXCLUDE_FALSE.to_owned(), Value::Bool(true));
    }
    Ok(Some(cfg))
}

// `voice` is a built-in voice's name or a custom voice `{"id": …}` (`VoiceIdsOrCustomVoice`);
// a custom voice exists only at OpenAI, so it stays an extra.
fn decode_audio_param(audio: Ext<AudioParam>, origin: &Origin) -> Result<AudioOutput, KppError> {
    let Ext {
        known,
        mut extra,
        verbatim,
        ..
    } = audio;
    let voice = match known.voice {
        Some(raw) => match raw.parse::<String>() {
            Ok(name) => Some(name),
            Err(_) => {
                extra.insert("voice".to_owned(), raw);
                None
            }
        },
        None => None,
    };
    let mut out = AudioOutput::new(voice, known.format.as_deref().map(AudioFormat::from_wire));
    out.extras = extras_of(origin, extra, verbatim);
    Ok(out)
}

fn decode_stream(
    req: &mut GenerateRequest,
    stream: Option<bool>,
    options: Option<Ext<super::wire::StreamOptions>>,
) -> Result<(), KppError> {
    if stream == Some(true) {
        let include_usage = match options {
            None => {
                req.extras
                    .form
                    .insert(FORM_STREAM_OPTIONS.to_owned(), form_str("absent"));
                false
            }
            Some(options) => {
                let Ext {
                    known,
                    extra,
                    verbatim,
                    ..
                } = options;
                add_nested(&mut req.extras, "stream_options", extra, verbatim);
                if known.include_usage.is_none() {
                    req.extras
                        .form
                        .insert(FORM_STREAM_OPTIONS.to_owned(), form_str("no_include_usage"));
                }
                known.include_usage.unwrap_or(false)
            }
        };
        req.stream = StreamMode::on(include_usage);
    } else {
        if stream == Some(false) {
            req.extras
                .form
                .insert(FORM_STREAM_FALSE.to_owned(), Value::Bool(true));
        }
        if let Some(options) = options {
            let value = to_raw(&options)?.to_value().unwrap_or(Value::Null);
            req.extras
                .form
                .insert(FORM_STREAM_OPTIONS_OFF.to_owned(), value);
        }
    }
    Ok(())
}

fn decode_response_format(
    req: &mut GenerateRequest,
    raw: &RawJson,
    origin: &Origin,
) -> Result<(), KppError> {
    let ty = type_tag(raw.as_raw()).ok().flatten();
    if !matches!(ty.as_deref(), Some("text" | "json_object" | "json_schema")) {
        req.extras
            .fields
            .insert("response_format".to_owned(), raw.clone());
        return Ok(());
    }
    let format: Ext<ResponseFormat> = parse_ext(raw.as_raw(), "response_format", false)?;
    let Ext {
        known,
        extra,
        verbatim,
        ..
    } = format;
    match known.ty.as_str() {
        "json_schema" => {
            let Some(schema) = known.json_schema else {
                return Err(KppError::invalid_request(
                    "`response_format` of type `json_schema` needs a `json_schema` object.",
                )
                .with_param("response_format"));
            };
            let Ext {
                known: js,
                extra: js_extra,
                verbatim: js_verbatim,
                ..
            } = schema;
            let absent = js.schema.is_none();
            let mut spec = JsonSchemaSpec::new(js.schema.unwrap_or_else(RawJson::empty_object));
            spec.name = js.name;
            spec.description = js.description;
            spec.strict = js.strict;
            spec.extras = extras_of(origin, extra, verbatim);
            add_nested(&mut spec.extras, "json_schema", js_extra, js_verbatim);
            if absent {
                spec.extras
                    .form
                    .insert(FORM_SCHEMA_ABSENT.to_owned(), Value::Bool(true));
            }
            req.output = OutputSpec::JsonSchema(spec);
        }
        other => {
            if let Some(js) = known.json_schema {
                req.extras
                    .fields
                    .insert("response_format.json_schema".to_owned(), to_raw(&js)?);
            }
            add_nested(&mut req.extras, "response_format", extra, verbatim);
            if other == "json_object" {
                req.output = OutputSpec::JsonObject;
            } else {
                req.extras
                    .form
                    .insert(FORM_RESPONSE_FORMAT_TEXT.to_owned(), Value::Bool(true));
            }
        }
    }
    Ok(())
}

fn decode_tool(raw: &RawJson, origin: &Origin) -> Result<ToolDef, KppError> {
    if type_tag(raw.as_raw()).ok().flatten().as_deref() != Some("function") {
        return Ok(ToolDef::Unknown(RawItem::new(origin.clone(), raw.clone())));
    }
    let tool: Ext<FunctionToolWire> = parse_ext(raw.as_raw(), "function tool", false)?;
    let Ext {
        known,
        extra,
        verbatim,
        ..
    } = tool;
    let Ext {
        known: f,
        extra: f_extra,
        verbatim: f_verbatim,
        ..
    } = known.function;
    let mut def = FunctionTool::new(f.name, f.parameters);
    def.description = f.description;
    def.strict = f.strict;
    def.extras = extras_of(origin, extra, verbatim);
    add_nested(&mut def.extras, "function", f_extra, f_verbatim);
    Ok(ToolDef::Function(def))
}

// Grok Build (formerly Cursor) writes Anthropic's `output_config.effort` into Chat Completions
// requests for Claude models; it means what `reasoning_effort` means, and is checked as such.
fn anthropic_effort(
    extras: &mut Extras,
    reasoning_effort: Option<String>,
    reasoning: Option<&Ext<ReasoningParam>>,
) -> Result<Option<String>, KppError> {
    let Some(raw) = extras.fields.get("output_config") else {
        return Ok(reasoning_effort);
    };
    let unsupported = |param: String| {
        KppError::unsupported(
            param.clone(),
            format!(
                "`{param}` is an Anthropic Messages setting that a Chat Completions request can't carry; a Chat Completions request may set only `output_config.effort`, which works as `reasoning_effort`."
            ),
        )
        .with_param(param)
    };
    let fields = match raw.to_value() {
        Ok(Value::Object(fields)) => fields,
        _ => return Err(unsupported("output_config".to_owned())),
    };
    if let Some(key) = fields.keys().find(|k| *k != "effort") {
        return Err(unsupported(format!("output_config.{key}")));
    }
    let Some(Value::String(effort)) = fields.get("effort") else {
        return Err(
            KppError::invalid_request("`output_config.effort` must be a string.")
                .with_param("output_config.effort"),
        );
    };
    let elsewhere = reasoning_effort
        .as_deref()
        .or_else(|| reasoning.and_then(|r| r.known.effort.as_deref()));
    if elsewhere.is_some_and(|e| e != effort) {
        return Err(KppError::invalid_request(
            "`output_config.effort` and the request's reasoning settings differ; send only one of them.",
        )
        .with_param("output_config.effort"));
    }
    let effort = effort.clone();
    extras.fields.shift_remove("output_config");
    Ok(reasoning_effort.or(Some(effort)))
}

// Grok Build also writes Anthropic's tool choice shape, `{"type": "auto"}`, for Claude models.
fn decode_anthropic_tool_choice(raw: &RawJson, tag: &str) -> Result<ToolChoice, KppError> {
    let refused = |text: &str| {
        KppError::invalid_request(format!(
            "`tool_choice` {text}; send `\"auto\"`, `\"none\"`, `\"required\"` or `{{\"type\": \"function\", \"function\": {{\"name\": …}}}}`."
        ))
        .with_param("tool_choice")
    };
    let Ok(Value::Object(fields)) = raw.to_value() else {
        return Err(refused("is not an object"));
    };
    let name = fields.get("name");
    if let Some(key) = fields
        .keys()
        .find(|k| !matches!(k.as_str(), "type" | "name"))
    {
        return Err(refused(&format!(
            "of type `{tag}` holds `{key}`, which Kaeso reads only in Anthropic Messages requests"
        )));
    }
    match (tag, name) {
        ("auto", None) => Ok(ToolChoice::Auto),
        ("none", None) => Ok(ToolChoice::None),
        ("any", None) => Ok(ToolChoice::Required),
        ("tool", Some(Value::String(name))) if !name.is_empty() => {
            Ok(ToolChoice::Tool(name.clone()))
        }
        ("tool", _) => Err(refused("of type `tool` needs the tool's `name`")),
        _ => Err(refused(&format!("of type `{tag}` takes no `name`"))),
    }
}

fn decode_tool_choice(raw: &RawJson, origin: &Origin) -> Result<ToolChoice, KppError> {
    let unknown = || ToolChoice::Unknown(RawItem::new(origin.clone(), raw.clone()));
    if let Ok(mode) = raw.parse::<String>() {
        return Ok(match mode.as_str() {
            "auto" => ToolChoice::Auto,
            "none" => ToolChoice::None,
            "required" => ToolChoice::Required,
            _ => unknown(),
        });
    }
    let tag = type_tag(raw.as_raw()).ok().flatten();
    if let Some(tag @ ("auto" | "none" | "any" | "tool")) = tag.as_deref() {
        return decode_anthropic_tool_choice(raw, tag);
    }
    if tag.as_deref() != Some("function") {
        return Ok(unknown());
    }
    let choice: Ext<NamedToolChoice> = parse_ext(raw.as_raw(), "tool_choice", false)?;
    let plain = choice.extra.is_empty()
        && choice.verbatim.is_empty()
        && choice.known.function.extra.is_empty()
        && choice.known.function.verbatim.is_empty();
    Ok(if plain {
        ToolChoice::Tool(choice.known.function.known.name)
    } else {
        unknown()
    })
}

fn decode_messages(
    req: &mut GenerateRequest,
    messages: &[Piece<'_>],
    origin: &Origin,
) -> Result<(), KppError> {
    let mut leading = true;
    for (i, &raw) in messages.iter().enumerate() {
        let param = || format!("messages[{i}]");
        let role = role_tag(raw)
            .map_err(|e| invalid_message(i, &e.to_string()))?
            .ok_or_else(|| invalid_message(i, "the message has no `role`"))?;
        match role.as_str() {
            "system" | "developer" => {
                let msg: Ext<InstructionMessage> =
                    parse_ext(raw, "system message", false).map_err(|e| e.with_param(param()))?;
                let blocks =
                    decode_content(msg.known.content.clone(), PartContext::TextOnly, origin)
                        .map_err(|e| with_param(e, param()))?;
                let spelling = content_spelling(&msg.known.content);
                if leading && matches!(blocks.first(), Some(b) if b.extras().is_some()) {
                    push_leading_system(req, msg, blocks, spelling, origin);
                } else {
                    leading = false;
                    let Ext {
                        known,
                        extra,
                        verbatim,
                        ..
                    } = msg;
                    let mut blocks = blocks;
                    carry_cache(message_cache(&extra), &mut blocks);
                    let mut message = Message::new(Role::System, blocks);
                    message.extras = extras_of(origin, extra, verbatim);
                    if known.role == "developer" {
                        message
                            .extras
                            .form
                            .insert(FORM_ROLE.to_owned(), form_str("developer"));
                    }
                    mark_array(&mut message.extras, spelling);
                    req.messages.push(message);
                }
            }
            "user" => {
                leading = false;
                let msg: Ext<UserMessage<Piece<'_>>> =
                    parse_ext(raw, "user message", false).map_err(|e| e.with_param(param()))?;
                let Ext {
                    known,
                    extra,
                    verbatim,
                    ..
                } = msg;
                let spelling = content_spelling(&known.content);
                let mut blocks = decode_content(known.content, PartContext::User, origin)
                    .map_err(|e| with_param(e, param()))?;
                carry_cache(message_cache(&extra), &mut blocks);
                let mut message = Message::new(Role::User, blocks);
                message.extras = extras_of(origin, extra, verbatim);
                mark_array(&mut message.extras, spelling);
                req.messages.push(message);
            }
            "assistant" => {
                leading = false;
                let message = decode_assistant(raw, origin).map_err(|e| with_param(e, param()))?;
                req.messages.push(message);
            }
            "tool" => {
                leading = false;
                let block = decode_tool_message(raw, origin).map_err(|e| with_param(e, param()))?;
                let merge = req.messages.last().is_some_and(|m| {
                    m.role == Role::User
                        && !m.blocks.is_empty()
                        && m.blocks.iter().all(|b| matches!(b, Block::ToolResult(_)))
                        && i > 0
                        && previous_is_tool(messages, i)
                });
                match req.messages.last_mut() {
                    Some(last) if merge => push_tightly(&mut last.blocks, block),
                    _ => {
                        let mut message = Message::new(Role::User, vec![block]);
                        message.extras = Extras::new(origin.clone());
                        req.messages.push(message);
                    }
                }
            }
            "function" => {
                leading = false;
                let mut message = Message::new(
                    Role::User,
                    vec![Block::Unknown(RawItem::new(origin.clone(), raw.into()))],
                );
                message.extras =
                    Extras::new(origin.clone()).with_form(FORM_ROLE, form_str(FUNCTION_ROLE));
                req.messages.push(message);
            }
            other => {
                return Err(invalid_message(i, &format!("unknown role `{other}`")));
            }
        }
    }
    Ok(())
}

pub(crate) fn message_form(raw: &RawValue) -> Form {
    let parts = match role_tag(raw).ok().flatten().as_deref() {
        Some("system" | "developer" | "tool") => PartContext::TextOnly,
        Some("user") => PartContext::User,
        Some("assistant") => PartContext::Assistant,
        _ => return Form::Raw,
    };
    Form::Nests(Scope::Chat(parts))
}

fn previous_is_tool(messages: &[Piece<'_>], i: usize) -> bool {
    i.checked_sub(1)
        .and_then(|p| messages.get(p))
        .and_then(|m| role_tag(*m).ok().flatten())
        .is_some_and(|r| r == "tool")
}

fn invalid_message(i: usize, why: &str) -> KppError {
    KppError::invalid_request(format!(
        "Message {i} is not a valid OpenAI Chat Completions message: {why}."
    ))
    .with_param(format!("messages[{i}]"))
}

fn with_param(err: KppError, param: String) -> KppError {
    if err.param.is_some() {
        err
    } else {
        err.with_param(param)
    }
}

fn empty_array_marker(extras: &Extras) -> bool {
    extras.is_from(DIALECT)
        && extras.form.get(FORM_CONTENT).and_then(Value::as_str) == Some(EMPTY_ARRAY)
}

fn leading_marker(block: &Block) -> Option<&serde_json::Map<String, Value>> {
    block.extras()?.form.get(FORM_MESSAGE)?.as_object()
}

pub(crate) fn has_empty_arrays(r: &GenerateRequest) -> bool {
    r.system
        .iter()
        .any(|b| leading_marker(b).and_then(|m| m.get("content")?.as_str()) == Some(EMPTY_ARRAY))
        || r.messages.iter().any(|m| {
            empty_array_marker(&m.extras)
                || m.blocks
                    .iter()
                    .any(|b| matches!(b, Block::ToolResult(t) if empty_array_marker(&t.extras)))
        })
}

// OpenAI refuses `content: []`, so a Chat provider without `with_empty_content_arrays()` gets the
// empty content OpenAI documents: `null` on an assistant message, `""` on any other.
pub(crate) fn spell_out_empty_arrays(r: &mut GenerateRequest) {
    for block in &mut r.system {
        if let Some(Value::Object(marker)) =
            block_extras_mut(block).and_then(|e| e.form.get_mut(FORM_MESSAGE))
            && marker.get("content").and_then(Value::as_str) == Some(EMPTY_ARRAY)
        {
            marker.insert("content".to_owned(), form_str("string"));
        }
    }
    for message in &mut r.messages {
        if empty_array_marker(&message.extras) {
            message.extras.form.shift_remove(FORM_CONTENT);
        }
        for block in &mut message.blocks {
            if let Block::ToolResult(t) = block
                && empty_array_marker(&t.extras)
            {
                t.extras.form.shift_remove(FORM_CONTENT);
            }
        }
    }
}

fn mark_array(extras: &mut Extras, spelling: &str) {
    if spelling != "string" {
        extras
            .form
            .insert(FORM_CONTENT.to_owned(), form_str(spelling));
    }
}

fn content_spelling<T>(content: &StringOr<T>) -> &'static str {
    match content {
        StringOr::String(_) => "string",
        StringOr::List(parts) if parts.is_empty() => EMPTY_ARRAY,
        StringOr::List(_) => "array",
    }
}

fn decode_content<C: AsPiece>(
    content: StringOr<C>,
    ctx: PartContext,
    origin: &Origin,
) -> Result<Vec<Block>, KppError> {
    match content {
        StringOr::String(text) => Ok(vec![text_block(text, origin)]),
        // A message without parts says nothing, as an empty string does; the form keeps `[]`.
        StringOr::List(parts) if parts.is_empty() => Ok(vec![text_block(String::new(), origin)]),
        StringOr::List(parts) => {
            crate::wire::read_each(&parts, |p| decode_part(p.piece(), ctx, origin))
        }
    }
}

fn text_block(text: String, origin: &Origin) -> Block {
    let mut block = kaeso_kpp::TextBlock::new(text);
    block.extras = Extras::new(origin.clone());
    Block::Text(block)
}

fn push_leading_system(
    req: &mut GenerateRequest,
    msg: Ext<InstructionMessage>,
    mut blocks: Vec<Block>,
    spelling: &str,
    origin: &Origin,
) {
    let Ext {
        known,
        mut extra,
        mut verbatim,
        ..
    } = msg;
    super::convert::nulls_to_verbatim(&mut extra, &mut verbatim);
    carry_cache(message_cache(&extra), &mut blocks);
    if let Some(extras) = blocks.first_mut().and_then(block_extras_mut) {
        if extras.origin.is_none() {
            extras.origin = Some(origin.clone());
        }
        let mut marker = serde_json::Map::new();
        marker.insert("role".to_owned(), form_str(&known.role));
        marker.insert("content".to_owned(), form_str(spelling));
        extras
            .form
            .insert(FORM_MESSAGE.to_owned(), Value::Object(marker));
        crate::wire::add_nested_extra(extras, MESSAGE_PREFIX, extra);
        verbatim_into_form(extras, MESSAGE_PREFIX, verbatim);
    }
    req.system.extend(blocks);
}

pub(crate) fn block_extras_mut(block: &mut Block) -> Option<&mut Extras> {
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

// An earlier audio reply, by the id OpenAI keeps it under (`ChatCompletionRequestAssistantMessage
// .audio`); the id works only at OpenAI, as a file id does.
fn replayed_audio(extras: &mut Extras, origin: &Origin) -> Option<kaeso_kpp::AudioBlock> {
    let raw = extras.fields.get(AUDIO)?;
    let mut fields: indexmap::IndexMap<String, RawJson> = raw.parse().ok()?;
    let id = fields.shift_remove("id")?.parse::<String>().ok()?;
    extras.fields.shift_remove(AUDIO);
    let mut block = kaeso_kpp::AudioBlock::new(kaeso_kpp::Source::file_id(origin.clone(), id));
    block.extras = Extras::new(origin.clone());
    block.extras.fields = fields;
    Some(block)
}

pub(crate) const AUDIO: &str = "audio";

fn decode_assistant(raw: Piece<'_>, origin: &Origin) -> Result<Message, KppError> {
    let msg: Ext<AssistantMessage> = parse_ext(raw, "assistant message", false)?;
    let Ext {
        known,
        extra,
        verbatim,
        ..
    } = msg;
    let content_absent = known.content.is_none() && !verbatim.contains_key("content");
    let cache = message_cache(&extra);
    let mut extras = extras_of(origin, extra, verbatim);
    let mut blocks = Vec::new();
    if let Some(thought) = replayed_reasoning(&mut extras, origin) {
        push_tightly(&mut blocks, Block::Reasoning(thought));
    }
    match known.content {
        Some(StringOr::String(text)) => {
            push_tightly(&mut blocks, text_block(text, origin));
        }
        // No content, as `null` is: Grok Build replays a call-only turn as `content: []`.
        Some(StringOr::List(parts)) if parts.is_empty() => {
            extras
                .form
                .insert(FORM_CONTENT.to_owned(), form_str(EMPTY_ARRAY));
        }
        Some(StringOr::List(parts)) => {
            for part in &parts {
                push_tightly(
                    &mut blocks,
                    decode_part(part.into(), PartContext::Assistant, origin)?,
                );
            }
            extras
                .form
                .insert(FORM_CONTENT.to_owned(), form_str("array"));
        }
        None if content_absent => {
            extras
                .form
                .insert(FORM_CONTENT.to_owned(), form_str("absent"));
        }
        None => {}
    }
    if let Some(refusal) = known.refusal {
        let mut block = kaeso_kpp::RefusalBlock::new(refusal);
        block.extras = Extras::new(origin.clone());
        push_tightly(&mut blocks, Block::Refusal(block));
    }
    if let Some(audio) = replayed_audio(&mut extras, origin) {
        push_tightly(&mut blocks, Block::Audio(audio));
    }
    if !known.annotations.is_empty() {
        let citations = known
            .annotations
            .iter()
            .map(|a| kaeso_kpp::Citation::new(origin.clone(), a.clone()));
        match blocks.iter_mut().find_map(|b| match b {
            Block::Text(t) => Some(t),
            _ => None,
        }) {
            Some(text) => text.citations.extend(citations),
            None => {
                extras
                    .fields
                    .insert("annotations".to_owned(), to_raw(&known.annotations)?);
            }
        }
    }
    for call in &known.tool_calls {
        let block = decode_tool_call(call, origin, false, &|n| n.to_owned(), None)?;
        note_kept_call(&mut extras, &block);
        push_tightly(&mut blocks, block);
    }
    carry_cache(cache, &mut blocks);
    let mut message = Message::new(Role::Assistant, blocks);
    message.extras = extras;
    Ok(message)
}

// Kilo Code and OpenCode mark Claude breakpoints as provider options, which AI SDK's
// OpenAI-compatible provider writes onto the message or the tool call instead of a part.
fn message_cache(extra: &indexmap::IndexMap<String, RawJson>) -> Option<CacheHint> {
    extra
        .get("cache_control")
        .and_then(super::convert::cache_control_hint)
}

fn carry_cache(hint: Option<CacheHint>, blocks: &mut [Block]) {
    let Some(hint) = hint else { return };
    if let Some(slot) = blocks.iter_mut().rev().find_map(cache_slot)
        && slot.is_none()
    {
        *slot = Some(hint);
    }
}

fn cache_slot(block: &mut Block) -> Option<&mut Option<CacheHint>> {
    match block {
        Block::Text(b) => Some(&mut b.cache),
        Block::Image(b) => Some(&mut b.cache),
        Block::Document(b) => Some(&mut b.cache),
        Block::Audio(b) => Some(&mut b.cache),
        Block::Video(b) => Some(&mut b.cache),
        Block::ToolCall(b) => Some(&mut b.cache),
        Block::ToolResult(b) => Some(&mut b.cache),
        Block::Json(b) => Some(&mut b.cache),
        _ => None,
    }
}

fn replayed_reasoning(extras: &mut Extras, origin: &Origin) -> Option<ReasoningBlock> {
    let sent: Vec<(&str, Value)> = REPLAYED_REASONING
        .iter()
        .filter_map(|key| Some((*key, extras.fields.shift_remove(*key)?.to_value().ok()?)))
        .collect();
    if sent.is_empty() {
        return None;
    }
    let (text, summary) = sent
        .iter()
        .find_map(|(key, value)| readable(key, value))
        .unwrap_or_default();
    let mut block = ReasoningBlock::new(origin.clone());
    block.text = text;
    block.summary = summary;
    block.extras = Extras::new(origin.clone());
    let fields: serde_json::Map<String, Value> = sent
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect();
    block
        .extras
        .form
        .insert(FORM_REPLAYED.to_owned(), Value::Object(fields));
    Some(block)
}

// OpenRouter's `reasoning_details` items: `reasoning.text` (`text`), `reasoning.summary`
// (`summary`) and `reasoning.encrypted` (`data`, not readable).
fn readable(key: &str, value: &Value) -> Option<(Vec<String>, Vec<String>)> {
    let read = |items: &[Value], ty: &str, field: &str| -> Vec<String> {
        items
            .iter()
            .filter(|item| item.get("type").and_then(Value::as_str) == Some(ty))
            .filter_map(|item| item.get(field)?.as_str().map(str::to_owned))
            .filter(|text| !text.is_empty())
            .collect()
    };
    match (key, value) {
        ("reasoning_details", Value::Array(items)) => {
            let text = read(items, "reasoning.text", "text");
            let summary = read(items, "reasoning.summary", "summary");
            (!text.is_empty() || !summary.is_empty()).then_some((text, summary))
        }
        (_, Value::String(text)) if !text.is_empty() => Some((vec![text.clone()], Vec::new())),
        _ => None,
    }
}

fn decode_tool_message(raw: Piece<'_>, origin: &Origin) -> Result<Block, KppError> {
    let msg: Ext<ToolMessage> = parse_ext(raw, "tool message", false)?;
    let Ext {
        known,
        extra,
        verbatim,
        ..
    } = msg;
    let spelling = content_spelling(&known.content);
    let content = decode_content(known.content, PartContext::TextOnly, origin)?;
    let mut result = ToolResultBlock::new(known.tool_call_id, content);
    result.cache = message_cache(&extra);
    result.extras = extras_of(origin, extra, verbatim);
    mark_array(&mut result.extras, spelling);
    Ok(Block::ToolResult(result))
}
