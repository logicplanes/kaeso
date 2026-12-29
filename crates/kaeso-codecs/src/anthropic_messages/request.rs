use kaeso_kpp::{
    Block, CacheHint, CacheTtl, Extras, FunctionTool, GenerateRequest, JsonSchemaSpec, KppError,
    Message, OpaqueKind, Origin, OutputSpec, RawItem, RawJson, ReasoningBlock, ReasoningConfig,
    ReasoningEffort, ReasoningMode, Request, RequestKind, Role, StreamMode, ToolChoice, ToolDef,
};
use serde_json::Value;
use serde_json::value::RawValue;

use super::blocks::{
    BlockEncoder, Dec, Side, decode_block, decode_cache, decode_content, empty_parameters,
    is_cache_mark, own_ext,
};
use super::check::check_reasoning;
use super::common::{D, internal, nested_ext, request_kind_name, to_raw, to_written};
use super::wire::{
    JsonFormatW, MessageW, MetadataW, OutputConfigW, Raw, RequestW, ThinkingConfigW, ThinkingW,
    ToolChoiceW, ToolW,
};
use super::{ANTHROPIC_VERSION, COUNT_TOKENS_PATH, MESSAGES_PATH, RAW_PREDICT_VERSION};
use crate::codec::{EgressCtx, EncodedRequest, HeaderList, is_forwarded_header};
use crate::cross::{self, reasoning_map};
use crate::inline_media::Media;
use crate::read::{self, Piece};
use crate::wire::without_position;
use crate::wire::{
    Ext, StringOr, add_nested_extra, extras_from, nested_extra_for, to_body_sized, type_tag,
    verbatim_from_form, verbatim_into_form,
};
use crate::write::Written;

const OBJECTS_FORM: &str = "objects";
const THINKING_BINDING_BETA: &str = "thinking-binding-controls-2026-08-01";
const BLOCK_BINDING: &str = "block_binding";
const SYSTEM_FORM: &str = "system";
const MAX_BREAKPOINTS: usize = 4;

fn invalid_body(detail: impl std::fmt::Display) -> KppError {
    KppError::invalid_request(format!(
        "The request body is not a valid Anthropic Messages request: {detail}."
    ))
}

type Body<'a> = (
    Ext<RequestW<Vec<Piece<'a>>, Raw>>,
    Vec<Ext<MessageW<Piece<'a>>>>,
);

// Messages are read borrowed from the body, after the request around them, and a message that
// doesn't parse is reported as the one parse of the body reported it, its position included.
fn parse_body(body: read::Body<'_>) -> Result<Body<'_>, KppError> {
    let parsed = match body.piece() {
        Some(piece) => Ext::quick(piece),
        None => std::str::from_utf8(body.bytes())
            .ok()
            .and_then(|text| Ext::from_text(text).ok()),
    };
    let body = body.bytes();
    let w: Ext<RequestW<Vec<Piece<'_>>, Raw>> = match parsed {
        Some(w) => w,
        None => {
            let raw: &RawValue = serde_json::from_slice(body)
                .map_err(|_| invalid_body("the body is not valid JSON"))?;
            Ext::from_raw(raw).map_err(|e| refused(raw, without_position(&e)))?
        }
    };
    let mut messages = Vec::with_capacity(w.known.messages.len());
    for m in &w.known.messages {
        match Ext::from_raw(*m) {
            Ok(m) => messages.push(m),
            Err(e) => {
                let raw: &RawValue = serde_json::from_slice(body)
                    .map_err(|_| invalid_body("the body is not valid JSON"))?;
                return Err(refused(raw, e.to_string()));
            }
        }
    }
    Ok((w, messages))
}

fn refused(raw: &RawValue, detail: String) -> KppError {
    match serde_json::from_str::<serde_json::Map<String, Value>>(raw.get()) {
        Ok(object) => describe(&object, detail),
        Err(_) if raw.get().starts_with('{') => invalid_body(detail),
        Err(_) => invalid_body("the body must be a JSON object"),
    }
}

fn describe(object: &serde_json::Map<String, Value>, detail: String) -> KppError {
    type Check = fn(&Value) -> bool;
    let int: Check = |v| v.as_u64().is_some_and(|n| u32::try_from(n).is_ok());
    let fields: &[(&str, Check, &str)] = &[
        ("model", Value::is_string, "a string"),
        ("messages", Value::is_array, "an array of messages"),
        ("max_tokens", int, "a non-negative integer"),
        (
            "system",
            |v| v.is_string() || v.is_array(),
            "a string or an array of text blocks",
        ),
        ("metadata", Value::is_object, "an object"),
        ("output_config", Value::is_object, "an object"),
        (
            "stop_sequences",
            |v| v.as_array().is_some_and(|a| a.iter().all(Value::is_string)),
            "an array of strings",
        ),
        ("stream", Value::is_boolean, "true or false"),
        ("temperature", Value::is_number, "a number"),
        ("top_p", Value::is_number, "a number"),
        ("top_k", int, "a non-negative integer"),
        ("thinking", Value::is_object, "an object"),
        ("tool_choice", Value::is_object, "an object"),
        ("tools", Value::is_array, "an array"),
    ];
    for (name, check, expected) in fields {
        match object.get(*name) {
            None if *name == "model" || *name == "messages" => {
                return invalid_body(format!("`{name}` is required")).with_param(*name);
            }
            Some(v) if !check(v) => {
                return invalid_body(format!("`{name}` must be {expected}")).with_param(*name);
            }
            _ => {}
        }
    }
    if let Some(messages) = object.get("messages").and_then(Value::as_array) {
        for (i, m) in messages.iter().enumerate() {
            let param = format!("messages[{i}]");
            let problem = match m {
                Value::Object(m) if !m.get("role").is_some_and(Value::is_string) => {
                    "needs a `role` string"
                }
                Value::Object(m)
                    if !m
                        .get("content")
                        .is_some_and(|c| c.is_string() || c.is_array()) =>
                {
                    "needs `content` as a string or an array of blocks"
                }
                Value::Object(_) => continue,
                _ => "must be an object",
            };
            return invalid_body(format!("message {i} {problem}")).with_param(param);
        }
    }
    invalid_body(detail)
}

pub(crate) fn decode_tool(
    raw: &RawValue,
    origin: &Origin,
    path: &str,
) -> Result<ToolDef, KppError> {
    // A tool that names no `type`, as an app's own tools don't, is read in one pass: the parse
    // keeps a `type` it meets, and only then is the tag read on its own, as it always was.
    let parsed = Ext::<ToolW>::from_raw(raw);
    if parsed.as_ref().map_or(true, |t| t.known._ty.is_some()) {
        let ty = type_tag(raw).ok().flatten();
        if ty.is_some() && ty.as_deref() != Some("custom") {
            return Ok(ToolDef::Unknown(RawItem::new(
                origin.clone(),
                RawJson::from(raw),
            )));
        }
    }
    let t: Ext<ToolW> = parsed.map_err(|e| {
        KppError::invalid_request(format!(
            "The request body is not a valid Anthropic Messages request: invalid tool: {}.",
            without_position(&e)
        ))
        .with_param(path)
    })?;
    let mut f = FunctionTool::new(t.known.name, Some(RawJson::from(t.known.input_schema)));
    f.description = t.known.description;
    f.strict = t.known.strict;
    f.cache = t.known.cache_control.map(|c| decode_cache(c, origin));
    f.extras = extras_from(origin, t.extra, t.verbatim);
    Ok(ToolDef::Function(f))
}

pub(crate) fn decode_request(
    kind: RequestKind,
    body: read::Body<'_>,
    headers: &HeaderList,
) -> Result<Request, KppError> {
    let origin = Origin::new(D);
    let (w, messages) = parse_body(body)?;
    let Ext {
        known: w,
        extra,
        verbatim,
    } = w;
    let invalid = |e: String, param: String| {
        KppError::invalid_request(format!(
            "The request body is not a valid Anthropic Messages request: {e}."
        ))
        .with_param(param)
    };
    let dec = Dec::new(&origin, None);
    if kind == RequestKind::Generate && w.max_tokens.is_none() {
        return Err(invalid_body("`max_tokens` is required").with_param("max_tokens"));
    }

    let mut req = GenerateRequest::new(w.model);
    req.extras = extras_from(&origin, extra, verbatim);
    for (name, value) in headers.iter() {
        if !is_forwarded_header(D, name) {
            continue;
        }
        if name.eq_ignore_ascii_case("anthropic-version") && value.trim() == ANTHROPIC_VERSION {
            continue;
        }
        req.extras.insert_header(name, value);
    }

    match w.system {
        None => {}
        Some(StringOr::String(s)) => {
            req.system = vec![kaeso_kpp::Block::text(s)];
            req.extras.form.insert(SYSTEM_FORM.into(), "string".into());
        }
        Some(StringOr::List(list)) => {
            if list.is_empty() {
                req.extras.form.insert(SYSTEM_FORM.into(), "array".into());
            }
            for (i, b) in list.iter().enumerate() {
                req.system
                    .push(decode_block(b, dec).map_err(|e| invalid(e, format!("system[{i}]")))?);
            }
        }
    }

    req.messages.reserve_exact(messages.len());
    for (i, m) in messages.into_iter().enumerate() {
        let role = match m.known.role.as_str() {
            "user" => Role::User,
            "assistant" => Role::Assistant,
            "system" => Role::System,
            other => {
                return Err(KppError::invalid_request(format!(
                    "Message {i} has role `{other}`; Anthropic Messages accepts `user`, `assistant` and `system`."
                ))
                .with_param(format!("messages[{i}].role")));
            }
        };
        let mut extras = extras_from(&origin, m.extra, m.verbatim);
        let blocks = decode_content(m.known.content, dec, &mut extras, "")
            .map_err(|e| invalid(e, format!("messages[{i}].content")))?;
        let mut message = Message::new(role, blocks);
        message.extras = extras;
        req.messages.push(message);
    }

    req.sampling.max_output_tokens = w.max_tokens;
    crate::wire::note_integers(
        &mut req.extras,
        &[
            ("temperature", w.temperature.as_ref()),
            ("top_p", w.top_p.as_ref()),
        ],
    );
    req.sampling.temperature = w.temperature.as_ref().and_then(serde_json::Number::as_f64);
    req.sampling.top_p = w.top_p.as_ref().and_then(serde_json::Number::as_f64);
    req.sampling.top_k = w.top_k;
    req.sampling.stop = w.stop_sequences;
    if w.stream == Some(true) {
        req.stream = StreamMode::on(true);
    }

    let mut objects = Vec::new();
    if let Some(m) = w.metadata {
        req.user = m.known.user_id;
        add_nested_extra(&mut req.extras, "metadata", m.extra);
        verbatim_into_form(&mut req.extras, "metadata", m.verbatim);
        objects.push(Value::from("metadata"));
    }

    let mut effort = None;
    if let Some(oc) = w.output_config {
        effort = oc.known.effort.map(|e| ReasoningEffort::from_wire(&e));
        if let Some(format) = oc.known.format {
            match decode_format(&format, &origin) {
                Some(spec) => req.output = OutputSpec::JsonSchema(spec),
                None => {
                    req.extras
                        .fields
                        .insert("output_config.format".into(), RawJson::from(format));
                }
            }
        }
        add_nested_extra(&mut req.extras, "output_config", oc.extra);
        verbatim_into_form(&mut req.extras, "output_config", oc.verbatim);
        objects.push(Value::from("output_config"));
    }
    if !objects.is_empty() {
        req.extras
            .form
            .insert(OBJECTS_FORM.into(), Value::Array(objects));
    }

    if w.thinking.is_some() || effort.is_some() {
        let mut reasoning = ReasoningConfig::default();
        reasoning.extras = Extras::new(origin.clone());
        if let Some(t) = w.thinking {
            reasoning.mode = Some(ReasoningMode::from_wire(&t.known.ty));
            reasoning.budget_tokens = t.known.budget_tokens;
            reasoning.extras = extras_from(&origin, t.extra, t.verbatim);
        }
        reasoning.effort = effort;
        req.reasoning = Some(reasoning);
    }

    if let Some(tc) = w.tool_choice {
        let choice = match (tc.known.ty.as_str(), &tc.known.name) {
            ("auto", None) => Some(ToolChoice::Auto),
            ("any", None) => Some(ToolChoice::Required),
            ("none", None) => Some(ToolChoice::None),
            ("tool", Some(name)) => Some(ToolChoice::Tool(name.clone())),
            _ => None,
        };
        match choice {
            Some(choice) => {
                req.tool_choice = Some(choice);
                req.parallel_tool_calls = tc.known.disable_parallel_tool_use.map(|d| !d);
                add_nested_extra(&mut req.extras, "tool_choice", tc.extra);
                verbatim_into_form(&mut req.extras, "tool_choice", tc.verbatim);
            }
            None => {
                let raw = to_raw(&tc)?;
                req.tool_choice = Some(ToolChoice::Unknown(RawItem::new(
                    origin.clone(),
                    RawJson::from(raw),
                )));
            }
        }
    }

    for (i, raw) in w.tools.iter().enumerate() {
        req.tools
            .push(decode_tool(raw, &origin, &format!("tools[{i}]"))?);
    }

    match kind {
        RequestKind::Generate => Ok(Request::Generate(req)),
        RequestKind::CountTokens => Ok(Request::CountTokens(req)),
        other => Err(KppError::unsupported_by(
            request_kind_name(other),
            D,
            "Anthropic Messages serves message generation (`/v1/messages`) and token counting (`/v1/messages/count_tokens`) only.",
        )),
    }
}

fn decode_format(raw: &Raw, origin: &Origin) -> Option<JsonSchemaSpec> {
    if type_tag(raw).ok().flatten().as_deref() != Some("json_schema") {
        return None;
    }
    let f: Ext<JsonFormatW> = Ext::from_raw(raw).ok()?;
    let mut spec = JsonSchemaSpec::new(RawJson::from(f.known.schema));
    spec.extras = extras_from(origin, f.extra, f.verbatim);
    Some(spec)
}

pub(crate) fn encode_request(
    req: &Request,
    ctx: &mut EgressCtx,
) -> Result<EncodedRequest, KppError> {
    let (r, path) = match req {
        Request::Generate(r) => (r, MESSAGES_PATH),
        Request::CountTokens(r) => (r, COUNT_TOKENS_PATH),
        other => {
            return Err(KppError::unsupported_by(
                request_kind_name(other.kind()),
                D,
                "Anthropic Messages serves message generation (`/v1/messages`) and token counting (`/v1/messages/count_tokens`) only.",
            ));
        }
    };
    let own = r.extras.is_from(D);
    let adjusted;
    let r = if !own && cache_hints(r) > 0 {
        adjusted = app_hints_for_anthropic(r);
        &adjusted
    } else {
        r
    };
    let count_only = matches!(req, Request::CountTokens(_)) && !own;
    let mut enc = BlockEncoder::new(ctx.target(D), Side::Request);
    let mut w: RequestW = RequestW {
        model: r.model.clone(),
        ..RequestW::default()
    };

    let breakpoint = (matches!(req, Request::Generate(_)) && !own)
        .then(|| cross_format_breakpoint(r))
        .flatten();
    let marked_system;
    let system = match &breakpoint {
        Some(hint) => {
            marked_system = with_last_breakpoint(&r.system, hint);
            &marked_system
        }
        None => &r.system,
    };
    let last_cacheable_message = breakpoint.as_ref().and_then(|_| {
        r.messages
            .iter()
            .rposition(|m| m.blocks.iter().any(takes_cache_control))
    });
    let system_form = r.extras.form_str(D, SYSTEM_FORM);
    w.system = if system_form == Some("string")
        && let [kaeso_kpp::Block::Text(t)] = system.as_slice()
        && t.cache.is_none()
        && t.citations.is_empty()
        && t.extras.is_empty()
    {
        Some(StringOr::String(t.text.clone()))
    } else {
        let list = enc.blocks(system)?;
        (!list.is_empty() || system_form == Some("array")).then_some(StringOr::List(list))
    };

    let is_count = matches!(req, Request::CountTokens(_));
    let reasoning = r
        .reasoning
        .as_ref()
        .filter(|_| !is_count || check_reasoning(r).is_ok());
    let output = &r.output;
    let mut plan = match reasoning {
        Some(c) => thinking_plan(c, r.sampling.max_output_tokens, ctx, is_count)?,
        None => ThinkingPlan::default(),
    };
    let enabled = plan
        .thinking
        .as_ref()
        .is_some_and(|t| t.known.ty == "enabled");
    let forced = matches!(
        r.tool_choice,
        Some(ToolChoice::Required | ToolChoice::Tool(_))
    );
    if enabled
        && (tool_turn_lacks_thinking(r, &ctx.target(D))
            || (forced && !reasoning.is_some_and(|c| c.extras.is_from(D))))
    {
        plan = ThinkingPlan::default();
    }
    let had_thinking = plan.thinking.is_some();
    let rebuilt = rebuilt_thinking(r, &mut plan, reasoning, ctx, forced, own, is_count)?;
    let added_thinking = !had_thinking && plan.thinking.is_some();
    if own {
        match rebuilt {
            Rebuilt::Bound => ctx.adapted.push("thinking".to_owned()),
            Rebuilt::Dropped => ctx.left_out.extend(app_thinking_paths(r, &ctx.target(D))),
            Rebuilt::None => {}
        }
    }
    for (index, m) in r.messages.iter().enumerate() {
        let role = match m.role {
            Role::User => "user",
            Role::Assistant => "assistant",
            Role::System => "system",
            _ => {
                return Err(KppError::unsupported_by(
                    "message role",
                    D,
                    "This version of Kaeso does not know the role of this message; Anthropic accepts user, assistant and system messages.",
                ));
            }
        };
        let kept: Vec<Block>;
        let blocks = if rebuilt == Rebuilt::Dropped {
            kept = m
                .blocks
                .iter()
                .filter(|b| !matches!(b, Block::Reasoning(rb) if replays_as_thinking(rb, &ctx.target(D))))
                .cloned()
                .collect();
            &kept
        } else {
            &m.blocks
        };
        let marked_message;
        let blocks = match &breakpoint {
            Some(hint) if last_cacheable_message == Some(index) => {
                marked_message = with_last_breakpoint(blocks, hint);
                &marked_message
            }
            _ => blocks,
        };
        let Some(mut content) = enc.content(blocks, &m.extras, "")? else {
            continue;
        };
        if matches!(&content, StringOr::List(l) if l.is_empty()) && !m.blocks.is_empty() {
            continue;
        }
        if ctx.messages_profile.thinking_on_tool_turns
            && m.role == Role::Assistant
            && let StringOr::List(parts) = &mut content
        {
            with_thinking_before_tool_use(parts)?;
        }
        w.messages.push(own_ext(
            MessageW {
                role: role.to_owned(),
                content,
            },
            &m.extras,
        ));
    }

    if !count_only {
        w.max_tokens = r.sampling.max_output_tokens;
        w.temperature =
            crate::wire::spelled_number(r.sampling.temperature, "temperature", &r.extras, D);
        w.top_p = crate::wire::spelled_number(r.sampling.top_p, "top_p", &r.extras, D);
        w.top_k = r.sampling.top_k;
        w.stop_sequences = r.sampling.stop.clone();
        if !r.stream.is_off() {
            w.stream = Some(true);
        }
    }
    if let Some(m) = plan.max_tokens {
        w.max_tokens = Some(m);
    }
    let thinking_on = plan
        .thinking
        .as_ref()
        .is_some_and(|t| t.known.ty == "enabled" || t.known.ty == "adaptive");
    // An Anthropic-format app's own `thinking` keeps the sampling settings it went with; thinking
    // Kaeso adds goes without them, as Claude takes none beside it.
    if thinking_on
        && ((rebuilt == Rebuilt::Bound && (!own || added_thinking))
            || reasoning.is_some_and(|c| !c.extras.is_from(D)))
    {
        if own {
            let set = [
                ("temperature", w.temperature.is_some()),
                ("top_p", w.top_p.is_some()),
                ("top_k", w.top_k.is_some()),
            ];
            ctx.left_out.extend(
                set.iter()
                    .filter(|(_, set)| *set)
                    .map(|(name, _)| (*name).to_owned()),
            );
        }
        w.temperature = None;
        w.top_p = None;
        w.top_k = None;
    }

    let objects: Vec<&str> = r
        .extras
        .form_value(D, OBJECTS_FORM)
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let present = |name: &str| {
        objects.contains(&name)
            || !nested_extra_for(&r.extras, D, name).is_empty()
            || !verbatim_from_form(&r.extras, D, name).is_empty()
    };

    let user = if count_only { None } else { r.user.clone() };
    if user.is_some() || present("metadata") {
        w.metadata = Some(nested_ext(
            MetadataW { user_id: user },
            &r.extras,
            "metadata",
        ));
    }

    let (thinking, effort) = (plan.thinking, plan.effort);
    let format = match output {
        OutputSpec::JsonSchema(spec) => Some(to_raw(&own_ext(
            JsonFormatW {
                ty: "json_schema".into(),
                schema: spec.schema.clone().into_inner(),
            },
            &spec.extras,
        ))?),
        _ => None,
    };
    if effort.is_some() || format.is_some() || present("output_config") {
        w.output_config = Some(nested_ext(
            OutputConfigW { effort, format },
            &r.extras,
            "output_config",
        ));
    }
    w.thinking = thinking;

    w.tool_choice = match &r.tool_choice {
        Some(ToolChoice::Unknown(item)) => {
            Some(serde_json::from_str::<Ext<ToolChoiceW>>(item.raw.get()).map_err(internal)?)
        }
        Some(choice) => {
            let (ty, name) = match choice {
                ToolChoice::Auto => ("auto", None),
                ToolChoice::Required => ("any", None),
                ToolChoice::None => ("none", None),
                ToolChoice::Tool(n) => ("tool", Some(enc.name(n))),
                _ => ("auto", None),
            };
            let disable = match choice {
                ToolChoice::None if !own => None,
                _ => r.parallel_tool_calls.map(|p| !p),
            };
            Some(nested_ext(
                ToolChoiceW {
                    ty: ty.to_owned(),
                    name,
                    disable_parallel_tool_use: disable,
                },
                &r.extras,
                "tool_choice",
            ))
        }
        None if r.parallel_tool_calls == Some(false) => Some(Ext::new(ToolChoiceW {
            ty: "auto".into(),
            name: None,
            disable_parallel_tool_use: Some(true),
        })),
        None => None,
    };

    let last_function = r
        .tools
        .iter()
        .rposition(|t| matches!(t, ToolDef::Function(_)));
    let eager =
        !own && !count_only && !r.stream.is_off() && ctx.messages_profile.eager_input_streaming;
    for (i, t) in r.tools.iter().enumerate() {
        match t {
            ToolDef::Function(f) => {
                let cache = f
                    .cache
                    .as_ref()
                    .or(breakpoint.as_ref().filter(|_| last_function == Some(i)));
                let w_tool = ToolW {
                    name: enc.name(&f.name),
                    description: f.description.clone(),
                    input_schema: f
                        .parameters
                        .as_ref()
                        .map_or_else(empty_parameters, |p| p.clone().into_inner()),
                    cache_control: enc.cache(cache),
                    strict: f.strict,
                    ..ToolW::default()
                };
                let mut tool = own_ext(w_tool, &f.extras);
                if eager {
                    tool.extra.insert(
                        "eager_input_streaming".to_owned(),
                        RawJson::from_serialize(&true).map_err(internal)?,
                    );
                }
                w.tools.push(to_written(&tool)?);
            }
            ToolDef::Unknown(item) => w.tools.push(enc.passed_through(&item.raw)),
            _ => {
                return Err(KppError::unsupported_by(
                    "tool definition",
                    D,
                    "This version of Kaeso cannot write this kind of tool as an Anthropic tool.",
                ));
            }
        }
    }

    let raw_predict = ctx.messages_profile.raw_predict;
    let generation = matches!(req, Request::Generate(_));
    let path = if raw_predict {
        raw_predict_path(ctx, &w.model, generation, w.stream == Some(true))?
    } else {
        crate::codec::under_api_root(ctx, path)
    };
    let mut ext = own_ext(w, &r.extras);
    if raw_predict {
        if generation {
            ext.known.model.clear();
        }
        if !ext.extra.contains_key("anthropic_version") {
            let version = RawJson::from_string(format!("\"{RAW_PREDICT_VERSION}\""))
                .map_err(|e| KppError::provider(e.to_string()))?;
            ext.extra.insert("anthropic_version".to_owned(), version);
        }
    }
    let media = std::mem::replace(&mut enc.media, Media::inline());
    let body = media.finish(to_body_sized(&ext, body_capacity(&ext.known))?)?;
    if matches!(req, Request::Generate(_)) {
        let automatic = own
            && r.extras
                .fields
                .get("cache_control")
                .is_some_and(|v| is_cache_mark(v.get()));
        ctx.cache_breakpoints = Some(enc.breakpoints + usize::from(automatic));
    }
    ctx.tool_ids.extend(enc.rewrites.ids);
    ctx.tool_names.extend(enc.rewrites.names);
    let betas: &[&str] = match rebuilt {
        Rebuilt::Bound => &[THINKING_BINDING_BETA],
        _ => &[],
    };
    Ok(EncodedRequest::post_json(
        path,
        request_headers(&r.extras, betas),
        body,
    ))
}

// The platform serves Claude at `…/publishers/anthropic/models/{model}:rawPredict` and
// `:streamRawPredict`, and counts tokens at `…/models/count-tokens:rawPredict` with the model in
// the body (https://docs.cloud.google.com/gemini-enterprise-agent-platform/models/partner-models/claude/count-tokens).
// The body's size from the parts already written, with room for the fields around them: grown
// from nothing, a long conversation's body is copied about twice over while it is written.
pub(super) fn body_capacity(w: &RequestW) -> usize {
    let content = |c: &StringOr<Written>| match c {
        StringOr::String(s) => s.len() + s.len() / 4 + 2,
        StringOr::List(blocks) => blocks.iter().map(|b| b.get().len() + 1).sum::<usize>() + 2,
    };
    let messages: usize = w
        .messages
        .iter()
        .map(|m| content(&m.known.content) + 40)
        .sum();
    let tools: usize = w.tools.iter().map(|t| t.get().len() + 1).sum();
    messages + tools + w.system.as_ref().map_or(0, content) + 1024
}

fn raw_predict_path(
    ctx: &EgressCtx,
    model: &str,
    generation: bool,
    stream: bool,
) -> Result<String, KppError> {
    let base = ctx.base_path.as_deref().ok_or_else(|| {
        KppError::provider("this provider's Messages API needs the publisher's models path")
    })?;
    if !generation {
        return Ok(format!("{base}/count-tokens:rawPredict"));
    }
    if model.is_empty() || matches!(model, "." | "..") {
        return Err(KppError::invalid_request(format!(
            "The model id `{model}` can't be part of a URL; use the model's real id."
        ))
        .with_param("model")
        .with_status(400));
    }
    let mut path = format!("{base}/");
    for b in model.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~' | b'@') {
            path.push(char::from(b));
        } else {
            path.push_str(&format!("%{b:02X}"));
        }
    }
    path.push_str(if stream {
        ":streamRawPredict"
    } else {
        ":rawPredict"
    });
    Ok(path)
}

fn cross_format_breakpoint(r: &GenerateRequest) -> Option<CacheHint> {
    if cache_hints(r) > 0 || cross::openai_cache_is_explicit(&r.extras) {
        return None;
    }
    let ttl = cross::openai_cache_outlives_five_minutes(&r.extras).then_some(CacheTtl::OneHour);
    Some(CacheHint::new(ttl))
}

fn cache_slot(b: &mut Block) -> Option<&mut Option<CacheHint>> {
    match b {
        Block::Text(t) if !t.text.is_empty() => Some(&mut t.cache),
        Block::Image(i) => Some(&mut i.cache),
        Block::Document(d) => Some(&mut d.cache),
        Block::ToolCall(c) => Some(&mut c.cache),
        Block::ToolResult(t) => Some(&mut t.cache),
        _ => None,
    }
}

pub(super) fn takes_cache_control(b: &Block) -> bool {
    match b {
        Block::Text(t) => !t.text.is_empty(),
        Block::Image(_) | Block::Document(_) | Block::ToolCall(_) | Block::ToolResult(_) => true,
        _ => false,
    }
}

fn each_block_hint(blocks: &mut [Block], visit: &mut impl FnMut(&mut Option<CacheHint>)) {
    for b in blocks {
        if let Block::ToolResult(t) = b {
            each_block_hint(&mut t.content, visit);
        }
        if let Some(slot) = cache_slot(b) {
            visit(slot);
        }
    }
}

fn each_hint(r: &mut GenerateRequest, visit: &mut impl FnMut(&mut Option<CacheHint>)) {
    for t in &mut r.tools {
        if let ToolDef::Function(f) = t {
            visit(&mut f.cache);
        }
    }
    each_block_hint(&mut r.system, visit);
    for m in &mut r.messages {
        each_block_hint(&mut m.blocks, visit);
    }
}

fn cache_hints(r: &GenerateRequest) -> usize {
    fn count(blocks: &[Block]) -> usize {
        blocks
            .iter()
            .map(|b| {
                usize::from(b.cache().is_some())
                    + match b {
                        Block::ToolResult(t) => count(&t.content),
                        _ => 0,
                    }
            })
            .sum()
    }
    let tools = r
        .tools
        .iter()
        .filter(|t| matches!(t, ToolDef::Function(f) if f.cache.is_some()))
        .count();
    tools + count(&r.system) + r.messages.iter().map(|m| count(&m.blocks)).sum::<usize>()
}

// Anthropic refuses `cache_control` on empty text, which is dropped; the text before it ends the
// same prefix: https://github.com/anthropics/claude-code/issues/54013
fn move_hints_off_empty_text(blocks: &mut [Block]) {
    let mut before: Option<&mut kaeso_kpp::TextBlock> = None;
    for b in blocks.iter_mut() {
        match b {
            Block::Text(t) if t.text.is_empty() => {
                if let (Some(hint), Some(text)) = (t.cache.take(), before.take()) {
                    text.cache.get_or_insert(hint);
                }
            }
            Block::Text(t) => before = Some(t),
            Block::ToolResult(t) => {
                move_hints_off_empty_text(&mut t.content);
                before = None;
            }
            _ => before = None,
        }
    }
}

pub(super) fn app_hints_for_anthropic(r: &GenerateRequest) -> GenerateRequest {
    let mut r = r.clone();
    move_hints_off_empty_text(&mut r.system);
    for m in &mut r.messages {
        move_hints_off_empty_text(&mut m.blocks);
    }
    let mut surplus = cache_hints(&r).saturating_sub(MAX_BREAKPOINTS);
    let long = cross::openai_cache_outlives_five_minutes(&r.extras);
    each_hint(&mut r, &mut |slot| {
        if slot.is_none() {
            return;
        }
        if surplus > 0 {
            *slot = None;
            surplus -= 1;
        } else if let Some(hint) = slot
            && long
            && hint.ttl.is_none()
        {
            hint.ttl = Some(CacheTtl::OneHour);
        }
    });
    r
}

fn with_last_breakpoint(blocks: &[Block], hint: &CacheHint) -> Vec<Block> {
    let mut marked = blocks.to_vec();
    if let Some(slot) = marked.iter_mut().rev().find_map(cache_slot) {
        *slot = Some(hint.clone());
    }
    marked
}

#[derive(Default)]
struct ThinkingPlan {
    thinking: Option<Ext<ThinkingConfigW>>,
    effort: Option<String>,
    max_tokens: Option<u32>,
}

fn thinking_plan(
    c: &ReasoningConfig,
    max_tokens: Option<u32>,
    ctx: &EgressCtx,
    is_count: bool,
) -> Result<ThinkingPlan, KppError> {
    let own = c.extras.is_from(D);
    let effort = c
        .effort
        .as_ref()
        .filter(|e| own || **e != ReasoningEffort::None);
    let unset = c.mode.is_none() && c.budget_tokens.is_none();
    let default_depth =
        !own && unset && c.effort.is_none() && c.summary.is_some() && ctx.reasoning == Some(true);
    let display = |thinking: &mut Ext<ThinkingConfigW>| -> Result<(), KppError> {
        if !own
            && !is_count
            && !c.exclude
            && (c.summary.is_some()
                || cross::wants_chat_reasoning(c)
                || (cross::wants_chat_reasoning_content(c) && cross::claude_model(&ctx.target(D))))
        {
            let value = RawJson::from_serialize("summarized").map_err(internal)?;
            thinking.extra.insert("display".to_owned(), value);
        }
        Ok(())
    };
    let budget = if default_depth {
        Some(reasoning_map::MEDIUM_BUDGET)
    } else {
        effort.and_then(reasoning_map::budget_for_effort)
    };
    if !own
        && ctx.adaptive_thinking == Some(false)
        && unset
        && let Some(budget) = budget
    {
        let (budget, raised) = reasoning_map::budget_within(budget, max_tokens);
        let mut thinking = own_ext(
            ThinkingConfigW {
                ty: "enabled".to_owned(),
                budget_tokens: Some(budget),
            },
            &c.extras,
        );
        display(&mut thinking)?;
        return Ok(ThinkingPlan {
            thinking: Some(thinking),
            effort: None,
            max_tokens: raised.filter(|_| !is_count),
        });
    }
    let ty = match &c.mode {
        Some(mode) => Some(mode.as_wire().to_owned()),
        None if c.budget_tokens.is_some() => Some("enabled".to_owned()),
        None if !own
            && matches!(
                effort,
                Some(
                    ReasoningEffort::Low
                        | ReasoningEffort::Medium
                        | ReasoningEffort::High
                        | ReasoningEffort::XHigh
                        | ReasoningEffort::Max
                )
            ) =>
        {
            Some("adaptive".to_owned())
        }
        None if default_depth => Some("adaptive".to_owned()),
        None => None,
    };
    let thinking = match ty {
        Some(ty) => {
            let on = ty == "enabled" || ty == "adaptive";
            let mut thinking = own_ext(
                ThinkingConfigW {
                    ty,
                    budget_tokens: c.budget_tokens,
                },
                &c.extras,
            );
            if on {
                display(&mut thinking)?;
            }
            Some(thinking)
        }
        None => None,
    };
    Ok(ThinkingPlan {
        thinking,
        effort: effort.map(|e| e.as_wire().to_owned()),
        max_tokens: None,
    })
}

fn continued_tool_turn(r: &GenerateRequest) -> Option<&Message> {
    let last = r.messages.iter().rev().find(|m| m.role != Role::System)?;
    let returns_results = last.role == Role::User
        && last
            .blocks
            .iter()
            .any(|b| matches!(b, Block::ToolResult(_)));
    let turn = r
        .messages
        .iter()
        .rev()
        .find(|m| m.role == Role::Assistant)?;
    (returns_results && turn.blocks.iter().any(|b| matches!(b, Block::ToolCall(_)))).then_some(turn)
}

fn with_thinking_before_tool_use(parts: &mut Vec<Written>) -> Result<(), KppError> {
    #[derive(serde::Deserialize)]
    struct Typed<'a> {
        #[serde(rename = "type", borrow)]
        ty: Option<std::borrow::Cow<'a, str>>,
    }
    let kind = |raw: &Written| {
        serde_json::from_str::<Typed<'_>>(raw.get())
            .ok()
            .and_then(|t| t.ty)
            .map(std::borrow::Cow::into_owned)
    };
    let kinds: Vec<Option<String>> = parts.iter().map(kind).collect();
    let calls = kinds.iter().any(|k| k.as_deref() == Some("tool_use"));
    let thinks = kinds
        .iter()
        .any(|k| matches!(k.as_deref(), Some("thinking" | "redacted_thinking")));
    if calls && !thinks {
        let empty = ThinkingW {
            ty: "thinking".into(),
            thinking: String::new(),
            signature: Some(String::new()),
        };
        parts.insert(0, to_written(&empty)?);
    }
    Ok(())
}

fn tool_turn_lacks_thinking(r: &GenerateRequest, target: &Origin) -> bool {
    let Some(turn) = continued_tool_turn(r) else {
        return false;
    };
    let first = turn
        .blocks
        .iter()
        .find(|b| !matches!(b, Block::Reasoning(rb) if !replays_as_thinking(rb, target)));
    !matches!(first, Some(Block::Reasoning(_)))
}

fn replays_as_thinking(b: &ReasoningBlock, target: &Origin) -> bool {
    super::blocks::replays_to(b, target)
        && (b.opaque_of(OpaqueKind::AnthropicRedactedThinking).is_some()
            || b.opaque_of(OpaqueKind::AnthropicThinkingSignature)
                .is_some_and(|o| !o.data.is_empty()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rebuilt {
    None,
    Bound,
    Dropped,
}

fn rebuilt_thinking(
    r: &GenerateRequest,
    plan: &mut ThinkingPlan,
    reasoning: Option<&ReasoningConfig>,
    ctx: &EgressCtx,
    forced: bool,
    own: bool,
    is_count: bool,
) -> Result<Rebuilt, KppError> {
    let target = ctx.target(D);
    let replays = r
        .messages
        .iter()
        .flat_map(|m| &m.blocks)
        .any(|b| matches!(b, Block::Reasoning(rb) if replays_as_thinking(rb, &target)));
    if !replays || ctx.adaptive_thinking == Some(false) {
        return Ok(Rebuilt::None);
    }
    let off = reasoning.is_some_and(|c| {
        c.effort == Some(ReasoningEffort::None) || c.mode == Some(ReasoningMode::Disabled)
    });
    if ctx.thinking_binding != Some(true) {
        return Ok(Rebuilt::None);
    }
    // Only where the request proves its tools changed, or Claude refused its thinking already:
    // Anthropic asks gateways not to hide the prefix check's 400 otherwise
    // (preserved-thinking/change-tools-or-instructions).
    if own {
        return if !reasoning.is_some_and(chose_binding)
            && (ctx.thinking_unbound || calls_undeclared_tools(r))
        {
            app_thinking_bound(plan, forced || off)
        } else {
            Ok(Rebuilt::None)
        };
    }
    if is_count {
        return Ok(Rebuilt::None);
    }
    let thinking = match &mut plan.thinking {
        Some(t) if t.known.ty == "adaptive" => t,
        None if !forced && !off => plan.thinking.insert(Ext::new(ThinkingConfigW {
            ty: "adaptive".to_owned(),
            budget_tokens: None,
        })),
        Some(t) if t.known.ty == "enabled" && continued_tool_turn(r).is_some() => {
            *plan = ThinkingPlan::default();
            return Ok(Rebuilt::Dropped);
        }
        _ => return Ok(Rebuilt::Dropped),
    };
    drop_unbound(thinking)?;
    Ok(Rebuilt::Bound)
}

fn drop_unbound(thinking: &mut Ext<ThinkingConfigW>) -> Result<(), KppError> {
    let binding = RawJson::from_serialize(&serde_json::json!({
        "prefix_mismatch_behavior": "drop_block"
    }))
    .map_err(internal)?;
    thinking.extra.insert(BLOCK_BINDING.to_owned(), binding);
    Ok(())
}

fn chose_binding(c: &ReasoningConfig) -> bool {
    c.extras.is_from(D) && c.extras.fields.contains_key(BLOCK_BINDING)
}

/// The signature of the first signed or redacted thinking block an Anthropic Messages app's own
/// request replays, when the app left `thinking.block_binding` to Claude. Claude signs each
/// block once, so it names the conversation; after [`refuses_unbound_thinking`], the
/// conversation's requests can go with [`EgressCtx::thinking_unbound`].
pub fn unbound_thinking_id(r: &GenerateRequest) -> Option<&str> {
    if !r.extras.is_from(D) || r.reasoning.as_ref().is_some_and(chose_binding) {
        return None;
    }
    r.messages
        .iter()
        .flat_map(|m| &m.blocks)
        .find_map(|b| match b {
            Block::Reasoning(rb) => rb
                .opaque_of(OpaqueKind::AnthropicThinkingSignature)
                .or_else(|| rb.opaque_of(OpaqueKind::AnthropicRedactedThinking))
                .map(|o| o.data.as_str())
                .filter(|data| !data.is_empty()),
            _ => None,
        })
}

/// Whether Claude refused a request's signed thinking because something before it, such as an
/// earlier message, `system` or `tools`, changed since Claude wrote it (preserved thinking's
/// prefix check). Claude drops such blocks instead for a request sent with
/// [`EgressCtx::thinking_unbound`].
pub fn refuses_unbound_thinking(err: &KppError) -> bool {
    err.status == Some(400)
        && err
            .message
            .contains("Invalid `signature` in `thinking` block")
        && err.message.contains("bound to a different conversation")
}

// Claude refuses thinking written under another `tools` list (preserved thinking's prefix check),
// so it drops such blocks instead; `disabled` and `between_tools` refuse the setting.
fn app_thinking_bound(plan: &mut ThinkingPlan, off_or_forced: bool) -> Result<Rebuilt, KppError> {
    let thinking = match &mut plan.thinking {
        Some(t) if t.known.ty == "adaptive" || t.known.ty == "enabled" => t,
        None if !off_or_forced => plan.thinking.insert(Ext::new(ThinkingConfigW {
            ty: "adaptive".to_owned(),
            budget_tokens: None,
        })),
        _ => return Ok(Rebuilt::Dropped),
    };
    drop_unbound(thinking)?;
    Ok(Rebuilt::Bound)
}

fn app_thinking_paths(r: &GenerateRequest, target: &Origin) -> Vec<String> {
    r.messages
        .iter()
        .enumerate()
        .flat_map(|(mi, m)| {
            m.blocks
                .iter()
                .enumerate()
                .filter(
                    |(_, b)| matches!(b, Block::Reasoning(rb) if replays_as_thinking(rb, target)),
                )
                .map(move |(bi, _)| format!("messages[{mi}].content[{bi}]"))
        })
        .collect()
}

fn calls_undeclared_tools(r: &GenerateRequest) -> bool {
    #[derive(serde::Deserialize)]
    struct Named {
        name: String,
    }
    let named = |raw: &str| serde_json::from_str::<Named>(raw).ok().map(|n| n.name);
    let mut declared: std::collections::HashSet<String> = r
        .tools
        .iter()
        .filter_map(|t| match t {
            ToolDef::Function(f) => Some(f.name.clone()),
            ToolDef::Unknown(item) => named(item.raw.get()),
            _ => None,
        })
        .collect();
    for b in r.messages.iter().flat_map(|m| &m.blocks) {
        if let Block::Unknown(item) = b
            && let Some(Ok(super::ToolChange::Added(handle))) = super::tool_change(item)
            && let super::ToolReferent::Definition(raw) = handle.tool
            && let Some(name) = named(raw.get())
        {
            declared.insert(name);
        }
    }
    r.messages
        .iter()
        .flat_map(|m| &m.blocks)
        .any(|b| matches!(b, Block::ToolCall(c) if !declared.contains(&c.name)))
}

fn request_headers(extras: &Extras, betas: &[&str]) -> HeaderList {
    let mut headers = HeaderList::new().with("content-type", "application/json");
    let mut version = ANTHROPIC_VERSION.to_owned();
    let mut forwarded = Vec::new();
    if extras.is_from(D) {
        for (name, value) in extras.headers() {
            if name == "anthropic-version" {
                if is_newer_version(&value) {
                    version = value;
                }
            } else if is_forwarded_header(D, name) {
                forwarded.push((name.to_owned(), value));
            }
        }
    }
    let sent = |beta: &&str| {
        forwarded.iter().any(|(name, value)| {
            name == "anthropic-beta" && value.split(',').any(|b| b.trim() == *beta)
        })
    };
    let mut added = betas
        .iter()
        .filter(|b| !sent(b))
        .copied()
        .collect::<Vec<_>>()
        .join(",");
    for (name, value) in &mut forwarded {
        if name == "anthropic-beta" && !added.is_empty() {
            value.push(',');
            value.push_str(&std::mem::take(&mut added));
        }
    }
    if !added.is_empty() {
        forwarded.push(("anthropic-beta".to_owned(), added));
    }
    headers.push("anthropic-version", version);
    for (name, value) in forwarded {
        headers.push(name, value);
    }
    headers
}

pub(crate) fn is_newer_version(value: &str) -> bool {
    let value = value.trim();
    let well_formed = value.len() == 10
        && value.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        });
    let field = |range: std::ops::Range<usize>| value.get(range).and_then(|f| f.parse::<u8>().ok());
    let valid_date = matches!(field(5..7), Some(1..=12)) && matches!(field(8..10), Some(1..=31));
    well_formed && valid_date && value > ANTHROPIC_VERSION
}
