use kaeso_kpp::{
    Block, Extras, GenerateRequest, KppError, Origin, ReasoningEffort, ReasoningMode, Request,
    Source, ToolDef,
};

use super::common::{D, is_data_url, parse_base64_data_url, request_kind_name};
use super::profile::MessagesProfile;
use crate::cross::{Setting, app_field, at, check_foreign};

const IMAGE_MEDIA_TYPES: [&str; 4] = ["image/jpeg", "image/png", "image/gif", "image/webp"];

pub(crate) fn check(
    req: &Request,
    target: &Origin,
    profile: &MessagesProfile,
) -> Result<(), KppError> {
    check_foreign(req, target)?;
    let (r, generate) = match req {
        Request::Generate(r) => (r, true),
        Request::CountTokens(r) => (r, false),
        other => {
            return Err(KppError::unsupported_by(
                request_kind_name(other.kind()),
                D,
                "Anthropic Messages serves message generation and token counting only.",
            ));
        }
    };
    if generate && r.sampling.max_output_tokens.is_none() {
        let field = app_field(r, Setting::OutputLimit, D);
        return Err(KppError::invalid_request(format!(
            "Anthropic Messages requires an output limit. Set `{field}` for the request."
        ))
        .with_param(field));
    }
    if !r.extras.is_from(D) {
        check_cache_lifetimes(r)?;
    }
    if generate {
        crate::cross::check_text_only(r, D, "Anthropic Messages replies")?;
        check_sampling(r)?;
        check_reasoning(r)?;
    }
    for (i, b) in r.system.iter().enumerate() {
        let param = format!("system[{i}]");
        if !matches!(b, Block::Text(_) | Block::Unknown(_)) {
            return Err(KppError::unsupported_by(
                format!("{} block in the system prompt", b.kind()),
                D,
                "The Anthropic system prompt holds text only.",
            )
            .with_param(param));
        }
        check_block(b, &param, profile)?;
    }
    for (mi, m) in r.messages.iter().enumerate() {
        for (bi, b) in m.blocks.iter().enumerate() {
            at(
                |param| check_block(b, param, profile),
                || format!("messages[{mi}].blocks[{bi}]"),
            )?;
        }
    }
    for (i, t) in r.tools.iter().enumerate() {
        if let ToolDef::Function(f) = t
            && f.parameters.as_ref().is_some_and(|p| !p.is_object())
        {
            return Err(KppError::unsupported_by(
                "tool parameters that are not a JSON object schema",
                D,
                "Anthropic requires `input_schema` to be an object schema.",
            )
            .with_param(format!("tools[{i}]")));
        }
    }
    Ok(())
}

fn check_sampling(r: &GenerateRequest) -> Result<(), KppError> {
    let s = &r.sampling;
    let unsupported = [
        ("seed", s.seed.is_some()),
        ("frequency_penalty", s.frequency_penalty.is_some()),
        ("presence_penalty", s.presence_penalty.is_some()),
    ];
    if let Some((name, _)) = unsupported.iter().find(|(_, set)| *set) {
        return Err(KppError::unsupported_by(
            *name,
            D,
            format!("Remove `{name}` or route the request to an OpenAI model."),
        )
        .with_param(*name));
    }
    if let Some(t) = s.temperature
        && !(0.0..=1.0).contains(&t)
    {
        return Err(KppError::unsupported_by(
            format!("temperature {t}"),
            D,
            "Anthropic accepts a temperature from 0 to 1.",
        )
        .with_param("temperature"));
    }
    Ok(())
}

fn base64_media_type(source: &Source, extras: &Extras) -> Result<Option<String>, ()> {
    match source {
        Source::Base64(s) => Ok(Some(s.media_type.clone())),
        Source::Url(u) if is_data_url(u) && !extras.is_from(D) => {
            parse_base64_data_url(u).map(|(m, _)| Some(m)).ok_or(())
        }
        _ => Ok(None),
    }
}

pub(crate) fn check_reasoning(r: &GenerateRequest) -> Result<(), KppError> {
    let Some(c) = &r.reasoning else {
        return Ok(());
    };
    let own = c.extras.is_from(D);
    let refuse = |setting: Setting, feature: &str, hint: &str| {
        Err(KppError::unsupported_by(feature, D, hint).with_param(app_field(r, setting, D)))
    };
    let fail = |feature: &str, hint: &str| refuse(Setting::Reasoning, feature, hint);
    let fail_effort = |feature: &str, hint: &str| refuse(Setting::ReasoningEffort, feature, hint);
    if c.include_encrypted && own {
        return fail(
            "reasoning.include_encrypted",
            "Encrypted reasoning is an OpenAI Responses feature; Anthropic returns signed thinking blocks instead.",
        );
    }
    if c.summary.is_some() && own {
        return fail(
            "reasoning.summary",
            "Anthropic has no reasoning summary setting. Remove it.",
        );
    }
    match &c.effort {
        Some(ReasoningEffort::None)
            if !own
                && matches!(c.mode, None | Some(ReasoningMode::Disabled))
                && c.budget_tokens.is_none() => {}
        Some(e @ (ReasoningEffort::None | ReasoningEffort::Minimal)) => {
            return fail_effort(
                &format!("reasoning effort `{}`", e.as_wire()),
                "Anthropic effort levels are low, medium, high, xhigh and max.",
            );
        }
        Some(ReasoningEffort::Other(e)) if !own => {
            return fail_effort(
                &format!("reasoning effort `{e}`"),
                "Anthropic effort levels are low, medium, high, xhigh and max.",
            );
        }
        _ => {}
    }
    match (&c.mode, c.budget_tokens) {
        (Some(ReasoningMode::Enabled), None) => fail(
            "reasoning without budget_tokens",
            "Anthropic `enabled` thinking needs `budget_tokens`. Set a budget, or send only an effort level and Kaeso chooses the thinking setting for the model.",
        ),
        (Some(m @ (ReasoningMode::Adaptive | ReasoningMode::Disabled)), Some(_)) => fail(
            "reasoning.budget_tokens",
            &format!(
                "Anthropic `{}` thinking takes no budget. Remove `budget_tokens`, or use `enabled` thinking.",
                if *m == ReasoningMode::Adaptive {
                    "adaptive"
                } else {
                    "disabled"
                }
            ),
        ),
        (Some(ReasoningMode::Other(m)), _) if !own => fail(
            &format!("reasoning mode `{m}`"),
            "Anthropic thinking types are enabled, adaptive and disabled.",
        ),
        _ => Ok(()),
    }
}

fn check_block(block: &Block, param: &str, profile: &MessagesProfile) -> Result<(), KppError> {
    let fail = |feature: String, hint: &str| {
        Err(KppError::unsupported_by(feature, D, hint).with_param(param))
    };
    match block {
        Block::Refusal(_) => fail(
            "refusal block".into(),
            "Anthropic has no refusal content block. Remove the refusal from the conversation history or replace it with text.",
        ),
        Block::Image(b) => match (&b.source, base64_media_type(&b.source, &b.extras)) {
            (_, Err(())) => fail(
                "data URL without base64 encoding".into(),
                "Send the image as a base64 data URL or as base64 data.",
            ),
            (_, Ok(Some(m))) if !IMAGE_MEDIA_TYPES.contains(&m.as_str()) => fail(
                format!("image media type `{m}`"),
                "Anthropic accepts JPEG, PNG, GIF and WebP images.",
            ),
            (Source::Text(_), _) => fail(
                "text image source".into(),
                "Send the image as base64, a URL or a file id.",
            ),
            _ => Ok(()),
        },
        Block::Document(b) => match (&b.source, base64_media_type(&b.source, &b.extras)) {
            (_, Err(())) => fail(
                "data URL without base64 encoding".into(),
                "Send the document as a base64 data URL or as base64 data.",
            ),
            (_, Ok(Some(m))) if m != "application/pdf" => fail(
                format!("document media type `{m}`"),
                "Anthropic accepts PDF documents as base64, URL or file, and plain-text documents as text.",
            ),
            (Source::Text(s), _) if s.media_type != "text/plain" => fail(
                format!("text document media type `{}`", s.media_type),
                "Anthropic text documents must be `text/plain`.",
            ),
            _ => Ok(()),
        },
        Block::Audio(_) => fail(
            "audio block".into(),
            "Anthropic has no audio content block; send a transcript of the audio as text instead.",
        ),
        Block::Video(_) if profile.video_media_types.is_empty() => fail(
            "video block".into(),
            "Anthropic has no video content block; send frames of the video as images, or route the request to a model that takes video.",
        ),
        Block::Video(b) => match (&b.source, base64_media_type(&b.source, &b.extras)) {
            (_, Err(())) => fail(
                "data URL without base64 encoding".into(),
                "Send the video as a base64 data URL or as base64 data.",
            ),
            (_, Ok(Some(m))) if !profile.video_media_types.contains(&m.as_str()) => {
                Err(KppError::unsupported(
                    format!("video media type `{m}`"),
                    format!(
                        "Video media type `{m}` is not supported by {}; send {}.",
                        profile.provider,
                        profile.video_media_types.join(", ")
                    ),
                )
                .with_param(param))
            }
            (Source::Url(_), _) => Ok(()),
            (Source::Base64(_), _) => Ok(()),
            _ => Err(KppError::unsupported(
                "video source",
                format!(
                    "{} takes videos as base64 data or a URL; send the video one of those ways.",
                    profile.provider
                ),
            )
            .with_param(param)),
        },
        Block::ToolCall(c) if !c.arguments.is_object() => fail(
            "tool call arguments that are not a JSON object".into(),
            "Anthropic `tool_use.input` must be a JSON object.",
        ),
        Block::ToolResult(t) => {
            for (i, b) in t.content.iter().enumerate() {
                at(
                    |p| check_result_block(b, p, profile),
                    || format!("{param}.content[{i}]"),
                )?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn check_result_block(
    block: &Block,
    param: &str,
    profile: &MessagesProfile,
) -> Result<(), KppError> {
    if !matches!(
        block,
        Block::Text(_) | Block::Image(_) | Block::Document(_) | Block::Unknown(_)
    ) {
        return Err(KppError::unsupported_by(
            format!("{} block in a tool result", block.kind()),
            D,
            "Anthropic tool results hold text, images and documents.",
        )
        .with_param(param));
    }
    check_block(block, param, profile)
}

// Anthropic takes one-hour cache breakpoints before five-minute ones in tools, system and
// messages order, and refuses the whole request otherwise
// (fixtures/anthropic_messages/errors/recorded-full-params.json). Another format's app can set
// each breakpoint's lifetime, so Kaeso names the one out of order among those Claude receives.
fn check_cache_lifetimes(r: &GenerateRequest) -> Result<(), KppError> {
    let mixed = |hints: &[(String, bool)]| {
        hints.iter().any(|(_, long)| *long) && hints.iter().any(|(_, long)| !*long)
    };
    if !mixed(&breakpoints(r, false)) {
        return Ok(());
    }
    // Claude receives the breakpoints the encoder keeps: none on empty text, and the last four.
    let sent = super::request::app_hints_for_anthropic(r);
    let mut short_before = false;
    for (path, long) in breakpoints(&sent, true) {
        if long && short_before {
            let field = format!("{path}.cache_control");
            return Err(KppError::invalid_request(format!(
                "`{field}` keeps its cache for an hour after a breakpoint that keeps it for five minutes, and Claude takes one-hour breakpoints first; give the earlier breakpoints `ttl: \"1h\"` too, or leave this one's `ttl` out."
            ))
            .with_param(field));
        }
        short_before |= !long;
    }
    Ok(())
}

// Each cache breakpoint in the order Claude reads the prompt (a tool result's content before the
// tool result), and whether it keeps its cache for an hour. `sent` leaves out the ones the encoder
// doesn't send.
fn breakpoints(r: &GenerateRequest, sent: bool) -> Vec<(String, bool)> {
    let long_default = crate::cross::openai_cache_outlives_five_minutes(&r.extras);
    let lasts_an_hour = |ttl: Option<&kaeso_kpp::CacheTtl>| match ttl {
        Some(kaeso_kpp::CacheTtl::OneHour) => Some(true),
        Some(kaeso_kpp::CacheTtl::FiveMinutes) => Some(false),
        None => Some(long_default),
        Some(_) => None,
    };
    fn walk(
        list: &[Block],
        prefix: &str,
        sent: bool,
        lasts_an_hour: &dyn Fn(Option<&kaeso_kpp::CacheTtl>) -> Option<bool>,
        out: &mut Vec<(String, bool)>,
    ) {
        for (j, b) in list.iter().enumerate() {
            if let Block::ToolResult(t) = b {
                walk(
                    &t.content,
                    &format!("{prefix}[{j}].content"),
                    sent,
                    lasts_an_hour,
                    out,
                );
            }
            if let Some(long) = b
                .cache()
                .filter(|_| !sent || super::request::takes_cache_control(b))
                .and_then(|hint| lasts_an_hour(hint.ttl.as_ref()))
            {
                out.push((format!("{prefix}[{j}]"), long));
            }
        }
    }
    let mut out = Vec::new();
    for (i, t) in r.tools.iter().enumerate() {
        if let ToolDef::Function(f) = t
            && let Some(long) = f.cache.as_ref().and_then(|h| lasts_an_hour(h.ttl.as_ref()))
        {
            out.push((format!("tools[{i}]"), long));
        }
    }
    walk(&r.system, "system", sent, &lasts_an_hour, &mut out);
    for (i, m) in r.messages.iter().enumerate() {
        walk(
            &m.blocks,
            &format!("messages[{i}].blocks"),
            sent,
            &lasts_an_hour,
            &mut out,
        );
    }
    out
}
