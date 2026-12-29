use indexmap::IndexMap;
use kaeso_kpp::{
    AudioBlock, Base64Source, Block, CacheHint, CacheTtl, DocumentBlock, Extras, ImageBlock,
    KppError, Origin, RawItem, RawJson, RefusalBlock, Source, TextBlock, ToolCallBlock, VideoBlock,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_json::value::RawValue;

use super::DIALECT;
use super::wire::{
    AudioPart, CacheBreakpoint, FilePart, FileRef, FunctionCall, ImagePart, ImageUrl, InputAudio,
    RefusalPart, TextPart, ToolCall, VideoPart,
};
use crate::inline_media::Media;
use crate::limits::Form;
use crate::media::from_base64;
use crate::read::Piece;
use crate::wire::{
    Ext, Text, add_nested_extra, extra_for, extras_from, nested_extra_for, parse_data_url,
    type_tag, verbatim_from_form, verbatim_into_form, without_position,
};
use crate::write::Written;

pub(crate) const FORM_BREAKPOINT_MODE: &str = "mode";
pub(crate) const FORM_ARGUMENTS: &str = "arguments";
pub(crate) const FORM_NO_TYPE: &str = "no_type";
pub(crate) const FORM_ID: &str = "id";
pub(crate) const FORM_INDEX: &str = "index";
pub(crate) const FORM_REFUSAL_PART: &str = "part";
pub(crate) const FORM_BARE_FILE_DATA: &str = "bare_file_data";

pub(crate) fn nulls_to_verbatim(
    extra: &mut IndexMap<String, RawJson>,
    verbatim: &mut IndexMap<String, RawJson>,
) {
    let nulls: Vec<String> = extra
        .iter()
        .filter(|(_, v)| v.get().trim() == "null")
        .map(|(k, _)| k.clone())
        .collect();
    for key in nulls {
        if let Some(v) = extra.shift_remove(&key) {
            verbatim.insert(key, v);
        }
    }
}

pub(crate) fn extras_of(
    origin: &Origin,
    mut extra: IndexMap<String, RawJson>,
    mut verbatim: IndexMap<String, RawJson>,
) -> Extras {
    nulls_to_verbatim(&mut extra, &mut verbatim);
    extras_from(origin, extra, verbatim)
}

pub(crate) fn add_nested(
    extras: &mut Extras,
    prefix: &str,
    mut extra: IndexMap<String, RawJson>,
    mut verbatim: IndexMap<String, RawJson>,
) {
    nulls_to_verbatim(&mut extra, &mut verbatim);
    add_nested_extra(extras, prefix, extra);
    verbatim_into_form(extras, prefix, verbatim);
}

pub(crate) fn own_keys(extras: &Extras) -> (IndexMap<String, RawJson>, IndexMap<String, RawJson>) {
    (
        extra_for(extras, DIALECT),
        verbatim_from_form(extras, DIALECT, ""),
    )
}

pub(crate) fn nested_keys(
    extras: &Extras,
    prefix: &str,
) -> (IndexMap<String, RawJson>, IndexMap<String, RawJson>) {
    (
        nested_extra_for(extras, DIALECT, prefix),
        verbatim_from_form(extras, DIALECT, prefix),
    )
}

pub(crate) fn ext_with<T>(known: T, extras: &Extras) -> Ext<T> {
    let (extra, verbatim) = own_keys(extras);
    Ext::with(known, extra, verbatim)
}

pub(crate) fn ext_nested<T>(known: T, extras: &Extras, prefix: &str) -> Ext<T> {
    let (extra, verbatim) = nested_keys(extras, prefix);
    Ext::with(known, extra, verbatim)
}

pub(crate) fn parse_ext<'a, T: Deserialize<'a> + Serialize>(
    raw: impl Into<Piece<'a>>,
    what: &str,
    from_provider: bool,
) -> Result<Ext<T>, KppError> {
    Ext::from_raw(raw).map_err(|e| {
        let e = without_position(&e);
        if from_provider {
            KppError::provider(format!(
                "The provider sent an OpenAI Chat Completions {what} that Kaeso cannot read: {e}."
            ))
        } else {
            KppError::invalid_request(format!(
                "The request contains an invalid OpenAI Chat Completions {what}: {e}."
            ))
        }
    })
}

pub(crate) fn to_raw<T: Serialize + ?Sized>(value: &T) -> Result<RawJson, KppError> {
    RawJson::from_serialize(value).map_err(unwritten)
}

pub(crate) fn to_written<T: Serialize + ?Sized>(value: &T) -> Result<Written, KppError> {
    Written::of(value).map_err(unwritten)
}

fn unwritten(e: serde_json::Error) -> KppError {
    KppError::provider(format!(
        "Kaeso could not serialize an OpenAI Chat Completions object ({e}). This is a bug in Kaeso; please report it."
    ))
}

pub(crate) fn form_str(value: &str) -> Value {
    Value::String(value.to_owned())
}

pub(crate) const FORM_DATA_URL: &str = "data_url";

pub(crate) fn data_url_for(extras: &Extras, source: &Base64Source, media: &mut Media) -> String {
    if let Some(header) = extras.form_str(DIALECT, FORM_DATA_URL) {
        let probe = format!("{header},");
        if parse_data_url(&probe).is_some_and(|d| d.media_type == source.media_type) {
            return media.data_url(source, header);
        }
    }
    media.data_url(source, &format!("data:{};base64", source.media_type))
}

fn mark_header(extras: &mut Extras, header: Option<&str>) {
    if let Some(header) = header {
        extras
            .form
            .insert(FORM_DATA_URL.to_owned(), form_str(header));
    }
}

pub(crate) fn decode_breakpoint(bp: Ext<CacheBreakpoint>, origin: &Origin) -> CacheHint {
    let Ext {
        known,
        extra,
        verbatim,
        ..
    } = bp;
    let mut hint = CacheHint::new(None);
    hint.extras = extras_of(origin, extra, verbatim);
    match known.mode.as_deref() {
        Some("explicit") => {}
        Some(other) => {
            hint.extras
                .form
                .insert(FORM_BREAKPOINT_MODE.to_owned(), form_str(other));
        }
        None => {
            hint.extras
                .form
                .insert(FORM_BREAKPOINT_MODE.to_owned(), Value::Null);
        }
    }
    hint
}

pub(crate) fn encode_breakpoint(cache: Option<&CacheHint>) -> Option<Ext<CacheBreakpoint>> {
    let cache = cache?;
    if !cache.extras.is_from(DIALECT) {
        return None;
    }
    let mode = match cache.extras.form_value(DIALECT, FORM_BREAKPOINT_MODE) {
        None => Some("explicit".to_owned()),
        Some(Value::String(s)) => Some(s.clone()),
        Some(_) => None,
    };
    Some(ext_with(CacheBreakpoint { mode }, &cache.extras))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PartContext {
    TextOnly,
    User,
    Assistant,
}

// Parts are read borrowed from the message: an image or a file is only decoded from its
// base64, never copied as text first.
pub(crate) trait AsPiece {
    fn piece(&self) -> Piece<'_>;
}

impl AsPiece for RawJson {
    fn piece(&self) -> Piece<'_> {
        self.into()
    }
}

impl AsPiece for Piece<'_> {
    fn piece(&self) -> Piece<'_> {
        *self
    }
}

pub(crate) fn decode_part(
    raw: Piece<'_>,
    ctx: PartContext,
    origin: &Origin,
) -> Result<Block, KppError> {
    let ty = type_tag(raw).map_err(|e| {
        KppError::invalid_request(format!(
            "The request contains an invalid OpenAI Chat Completions content part: {}.",
            without_position(&e)
        ))
    })?;
    match part_kind(ty.as_deref(), ctx) {
        PartKind::Text => decode_text_part(raw, origin),
        PartKind::Refusal => {
            let part: Ext<RefusalPart> = parse_ext(raw, "refusal part", false)?;
            let mut block = RefusalBlock::new(part.known.refusal);
            block.extras = extras_of(origin, part.extra, part.verbatim);
            block
                .extras
                .form
                .insert(FORM_REFUSAL_PART.to_owned(), Value::Bool(true));
            Ok(Block::Refusal(block))
        }
        PartKind::Image => decode_image_part(raw, origin),
        PartKind::File => decode_file_part(raw, origin),
        PartKind::Audio => decode_audio_part(raw, origin),
        PartKind::Video => decode_video_part(raw, origin),
        PartKind::Unknown => Ok(Block::Unknown(RawItem::new(origin.clone(), raw.into()))),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PartKind {
    Text,
    Refusal,
    Image,
    File,
    Audio,
    Video,
    Unknown,
}

pub(crate) fn part_kind(ty: Option<&str>, ctx: PartContext) -> PartKind {
    match (ty, ctx) {
        (Some("text"), _) => PartKind::Text,
        (Some("refusal"), PartContext::Assistant) => PartKind::Refusal,
        (Some("image_url"), PartContext::User) => PartKind::Image,
        (Some("file"), PartContext::User) => PartKind::File,
        (Some("input_audio"), PartContext::User) => PartKind::Audio,
        (Some("video_url"), PartContext::User) => PartKind::Video,
        _ => PartKind::Unknown,
    }
}

pub(crate) fn part_form(raw: &RawValue, ctx: PartContext) -> Form {
    match type_tag(raw) {
        Ok(ty) if part_kind(ty.as_deref(), ctx) != PartKind::Unknown => Form::Typed,
        _ => Form::Raw,
    }
}

fn decode_text_part(raw: Piece<'_>, origin: &Origin) -> Result<Block, KppError> {
    let part: Ext<TextPart> = parse_ext(raw, "text part", false)?;
    let Ext {
        known,
        extra,
        verbatim,
        ..
    } = part;
    let mut block = TextBlock::new(known.text);
    block.cache = known
        .prompt_cache_breakpoint
        .map(|bp| decode_breakpoint(bp, origin))
        .or_else(|| extra.get("cache_control").and_then(cache_control_hint));
    block.extras = extras_of(origin, extra, verbatim);
    Ok(Block::Text(block))
}

// OpenRouter's Chat Completions, and Grok Build (formerly Cursor) for Claude models, mark a cache
// breakpoint with Anthropic's `cache_control` on a text part. The part keeps it as written for
// Chat providers; the hint carries it to the others.
pub(crate) fn cache_control_hint(value: &RawJson) -> Option<CacheHint> {
    let Ok(Value::Object(fields)) = value.to_value() else {
        return None;
    };
    if fields.get("type").and_then(Value::as_str) != Some("ephemeral")
        || fields.keys().any(|k| k != "type" && k != "ttl")
    {
        return None;
    }
    let ttl = match fields.get("ttl") {
        None => None,
        Some(Value::String(t)) if t == "5m" => Some(CacheTtl::FiveMinutes),
        Some(Value::String(t)) if t == "1h" => Some(CacheTtl::OneHour),
        Some(_) => return None,
    };
    Some(CacheHint::new(ttl))
}

// Nested objects are read as `&RawValue` and then as their own `Ext`, which reports what is
// wrong with them in the words the one parse of the part used.
fn nested<'a, T: Deserialize<'a> + Serialize>(
    raw: Piece<'a>,
    what: &str,
) -> Result<Ext<T>, KppError> {
    Ext::from_raw(raw).map_err(|e| {
        KppError::invalid_request(format!(
            "The request contains an invalid OpenAI Chat Completions {what}: {e}."
        ))
    })
}

fn decode_image_part(raw: Piece<'_>, origin: &Origin) -> Result<Block, KppError> {
    let part: Ext<ImagePart<Piece<'_>>> = parse_ext(raw, "image_url part", false)?;
    let Ext {
        known,
        extra,
        verbatim,
        ..
    } = part;
    let Ext {
        known: image_url,
        extra: url_extra,
        verbatim: url_verbatim,
        ..
    } = nested::<ImageUrl<Text>>(known.image_url, "image_url part")?;
    let url = image_url.url.as_str();
    let parsed = parse_data_url(url);
    let header = parsed.as_ref().and_then(|d| d.header.map(str::to_owned));
    let source = match parsed {
        Some(d) => from_base64(d.media_type, d.data, "image_url.url")?,
        None => Source::Url(url.to_owned()),
    };
    let mut block = ImageBlock::new(source);
    block.cache = known
        .prompt_cache_breakpoint
        .map(|bp| decode_breakpoint(bp, origin));
    block.extras = extras_of(origin, extra, verbatim);
    add_nested(&mut block.extras, "image_url", url_extra, url_verbatim);
    mark_header(&mut block.extras, header.as_deref());
    Ok(Block::Image(block))
}

// Mistral also takes the base64 string itself as `input_audio`, and OpenRouter any format
// its providers take; a part whose format names no media type round-trips as written.
fn decode_audio_part(raw: Piece<'_>, origin: &Origin) -> Result<Block, KppError> {
    let unknown = || Ok(Block::Unknown(RawItem::new(origin.clone(), raw.into())));
    let Ok(part) = parse_ext::<AudioPart<Piece<'_>>>(raw, "input_audio part", false) else {
        return unknown();
    };
    let Ext {
        known,
        extra,
        verbatim,
        ..
    } = part;
    let Ok(Ext {
        known: audio,
        extra: audio_extra,
        verbatim: audio_verbatim,
        ..
    }) = Ext::<InputAudio<Text>>::from_raw(known.input_audio)
    else {
        return unknown();
    };
    let data = audio.data.as_str();
    let url = parse_data_url(data).filter(|d| crate::media::is_audio(d.media_type));
    let source = match (&url, audio.format.as_deref()) {
        (Some(url), _) => from_base64(url.media_type, url.data, "input_audio.data")?,
        (None, Some(format)) => match crate::media::audio_media_type(format) {
            Some(media_type) => from_base64(media_type, data, "input_audio.data")?,
            None => return unknown(),
        },
        (None, None) => return unknown(),
    };
    let mut block = AudioBlock::new(source);
    block.cache = known
        .prompt_cache_breakpoint
        .map(|bp| decode_breakpoint(bp, origin));
    block.extras = extras_of(origin, extra, verbatim);
    add_nested(
        &mut block.extras,
        "input_audio",
        audio_extra,
        audio_verbatim,
    );
    if let Some(url) = url {
        mark_header(&mut block.extras, url.header);
        block.extras.form.insert(
            FORM_AUDIO_DATA_URL.to_owned(),
            audio.format.map_or(Value::Null, Value::String),
        );
    }
    Ok(Block::Audio(block))
}

// QwenCloud's ASR models take inline audio as a data URL in `input_audio.data`, without
// `format`; such a part goes back as a data URL with the `format` it came with, or none.
pub(crate) const FORM_AUDIO_DATA_URL: &str = "audio_url";

pub(crate) fn written_audio_format(block: &AudioBlock) -> Option<&str> {
    match block.extras.form_value(DIALECT, FORM_AUDIO_DATA_URL) {
        Some(sent) => sent.as_str(),
        None => block
            .source
            .media_type()
            .and_then(crate::media::chat_audio_format),
    }
}

// OpenRouter's and Moonshot's `video_url` part, which OpenAI's API doesn't have.
fn decode_video_part(raw: Piece<'_>, origin: &Origin) -> Result<Block, KppError> {
    let part: Ext<VideoPart<Piece<'_>>> = parse_ext(raw, "video_url part", false)?;
    let Ext {
        known,
        extra,
        verbatim,
        ..
    } = part;
    let Ext {
        known: video_url,
        extra: url_extra,
        verbatim: url_verbatim,
        ..
    } = nested::<ImageUrl<Text>>(known.video_url, "video_url part")?;
    let url = video_url.url.as_str();
    let parsed = parse_data_url(url);
    let header = parsed.as_ref().and_then(|d| d.header.map(str::to_owned));
    let source = match parsed {
        Some(d) => from_base64(d.media_type, d.data, "video_url.url")?,
        None => Source::Url(url.to_owned()),
    };
    let mut block = VideoBlock::new(source);
    block.extras = extras_of(origin, extra, verbatim);
    add_nested(&mut block.extras, "video_url", url_extra, url_verbatim);
    mark_header(&mut block.extras, header.as_deref());
    Ok(Block::Video(block))
}

fn decode_file_part(raw: Piece<'_>, origin: &Origin) -> Result<Block, KppError> {
    let part: Ext<FilePart<Piece<'_>>> = parse_ext(raw, "file part", false)?;
    let Ext {
        known,
        extra,
        verbatim,
        ..
    } = part;
    let Ext {
        known: file,
        extra: mut file_extra,
        verbatim: file_verbatim,
        ..
    } = nested::<FileRef<Text>>(known.file, "file part")?;
    let mut bare = false;
    let mut header = None;
    let source = match (file.file_data, file.file_id) {
        (Some(file_data), file_id) => {
            if let Some(id) = file_id {
                file_extra.insert("file_id".to_owned(), to_raw(&id)?);
            }
            match parse_data_url(file_data.as_str()) {
                Some(d) => {
                    header = d.header.map(str::to_owned);
                    from_base64(d.media_type, d.data, "file.file_data")?
                }
                None => {
                    bare = true;
                    from_base64("application/pdf", file_data.as_str(), "file.file_data")?
                }
            }
        }
        (None, Some(id)) => Source::file_id(origin.clone(), id),
        (None, None) => {
            return Err(KppError::invalid_request(
                "A `file` content part needs `file.file_data` or `file.file_id`.",
            ));
        }
    };
    let mut block = DocumentBlock::new(source);
    block.cache = known
        .prompt_cache_breakpoint
        .map(|bp| decode_breakpoint(bp, origin));
    block.extras = extras_of(origin, extra, verbatim);
    add_nested(&mut block.extras, "file", file_extra, file_verbatim);
    mark_header(&mut block.extras, header.as_deref());
    if bare {
        block
            .extras
            .form
            .insert(FORM_BARE_FILE_DATA.to_owned(), Value::Bool(true));
    }
    Ok(Block::Document(block))
}

pub(crate) fn encode_text_part(block: &TextBlock) -> Result<RawJson, KppError> {
    let part = TextPart {
        ty: "text".to_owned(),
        text: block.text.clone(),
        prompt_cache_breakpoint: encode_breakpoint(block.cache.as_ref()),
    };
    to_raw(&ext_with(part, &block.extras))
}

pub(crate) fn encode_refusal_part(block: &RefusalBlock) -> Result<RawJson, KppError> {
    let part = RefusalPart {
        ty: "refusal".to_owned(),
        refusal: block.text.clone(),
    };
    to_raw(&ext_with(part, &block.extras))
}

pub(crate) fn encode_image_part(
    block: &ImageBlock,
    media: &mut Media,
) -> Result<RawJson, KppError> {
    let url = match &block.source {
        Source::Url(url) => url.clone(),
        Source::Base64(b) => data_url_for(&block.extras, b, media),
        other => {
            return Err(source_unsupported("image", other));
        }
    };
    let mut image_url = ext_nested(ImageUrl { url }, &block.extras, "image_url");
    if let Some(detail) = crate::cross::openai_image_detail(&block.extras, DIALECT) {
        image_url.extra.entry("detail".to_owned()).or_insert(detail);
    }
    let part = ImagePart {
        ty: "image_url".to_owned(),
        image_url,
        prompt_cache_breakpoint: encode_breakpoint(block.cache.as_ref()),
    };
    to_raw(&ext_with(part, &block.extras))
}

pub(crate) fn encode_audio_part(
    block: &AudioBlock,
    media: &mut Media,
) -> Result<RawJson, KppError> {
    let Source::Base64(b) = &block.source else {
        return Err(source_unsupported("audio", &block.source));
    };
    let as_url = block
        .extras
        .form_value(DIALECT, FORM_AUDIO_DATA_URL)
        .is_some();
    let format = written_audio_format(block);
    if format.is_none() && !as_url {
        return Err(KppError::unsupported_by(
            format!("audio media type `{}`", b.media_type),
            DIALECT,
            "Its `input_audio.format` has no value for this media type; send WAV or MP3 audio.",
        ));
    }
    let data = if as_url {
        data_url_for(&block.extras, b, media)
    } else {
        media.base64_string(b)
    };
    let part = AudioPart {
        ty: "input_audio".to_owned(),
        input_audio: ext_nested(
            InputAudio {
                data,
                format: format.map(str::to_owned),
            },
            &block.extras,
            "input_audio",
        ),
        prompt_cache_breakpoint: encode_breakpoint(block.cache.as_ref()),
    };
    to_raw(&ext_with(part, &block.extras))
}

pub(crate) fn encode_video_part(
    block: &VideoBlock,
    media: &mut Media,
) -> Result<RawJson, KppError> {
    let url = match &block.source {
        Source::Url(url) => url.clone(),
        Source::Base64(b) => data_url_for(&block.extras, b, media),
        other => return Err(source_unsupported("video", other)),
    };
    let part = VideoPart {
        ty: "video_url".to_owned(),
        video_url: ext_nested(ImageUrl { url }, &block.extras, "video_url"),
    };
    to_raw(&ext_with(part, &block.extras))
}

pub(crate) fn encode_file_part(
    block: &DocumentBlock,
    media: &mut Media,
) -> Result<RawJson, KppError> {
    let mut file = FileRef::default();
    let mut filename = None;
    match &block.source {
        Source::Base64(b) => {
            if !block.extras.is_from(DIALECT) {
                filename = Some(default_filename(&b.media_type));
            }
            let bare = block.extras.form_flag(DIALECT, FORM_BARE_FILE_DATA);
            file.file_data = Some(if bare {
                media.base64_string(b)
            } else {
                data_url_for(&block.extras, b, media)
            });
        }
        Source::FileId(f) => file.file_id = Some(f.id.clone()),
        other => return Err(source_unsupported("document", other)),
    }
    let mut file = ext_nested(file, &block.extras, "file");
    if let Some(name) = filename {
        file.extra.insert("filename".to_owned(), to_raw(&name)?);
    }
    let part = FilePart {
        ty: "file".to_owned(),
        file,
        prompt_cache_breakpoint: encode_breakpoint(block.cache.as_ref()),
    };
    to_raw(&ext_with(part, &block.extras))
}

fn default_filename(media_type: &str) -> String {
    let extension = media_type
        .split_once('/')
        .map(|(_, sub)| sub.split(['+', ';']).next().unwrap_or(sub).trim())
        .filter(|e| !e.is_empty() && e.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or("pdf");
    format!("document.{extension}")
}

fn source_unsupported(kind: &str, source: &Source) -> KppError {
    let what = match source {
        Source::Url(_) => "a URL",
        Source::Text(_) => "inline text",
        Source::FileId(_) => "a file id",
        _ => "this source",
    };
    KppError::unsupported(
        format!("{kind} source"),
        format!(
            "OpenAI Chat Completions cannot take {kind} content given as {what}. Send it as base64 data instead."
        ),
    )
}

pub(crate) fn arguments_to_raw(text: &str) -> (RawJson, Option<Value>) {
    match RawJson::from_string(text.to_owned()) {
        Ok(raw) if raw.get() == text => (raw, None),
        Ok(raw) => (raw, Some(form_str(text))),
        Err(_) => {
            let raw = if text.trim().is_empty() {
                RawJson::empty_object()
            } else {
                RawJson::from_serialize(text).unwrap_or_else(|_| RawJson::empty_object())
            };
            (raw, Some(form_str(text)))
        }
    }
}

pub(crate) fn arguments_text(call: &ToolCallBlock) -> String {
    if call.extras.is_from(DIALECT) {
        // The literal the app wrote stands for the arguments it was read as, not for ones a
        // guardrail has rewritten since.
        return match call.extras.form_str(DIALECT, FORM_ARGUMENTS) {
            Some(literal) if arguments_to_raw(literal).0 == call.arguments => literal.to_owned(),
            Some(_) => call
                .arguments
                .parse::<String>()
                .unwrap_or_else(|_| call.arguments.get().to_owned()),
            None => call.arguments.get().to_owned(),
        };
    }
    match call.arguments.parse::<String>() {
        Ok(text) => text,
        Err(_) => call.arguments.get().to_owned(),
    }
}

pub(crate) fn decode_tool_call(
    raw: &RawJson,
    origin: &Origin,
    from_provider: bool,
    name_back: &dyn Fn(&str) -> String,
    generated_id: Option<String>,
) -> Result<Block, KppError> {
    let ty = type_tag(raw.as_raw()).ok().flatten();
    let untyped = ty.is_none() && has_function(raw);
    if ty.as_deref() != Some("function") && !untyped {
        return Ok(Block::Unknown(RawItem::new(origin.clone(), raw.clone())));
    }
    let call: Ext<ToolCall> = parse_ext(raw.as_raw(), "tool call", from_provider)?;
    let Ext {
        known,
        mut extra,
        verbatim,
        ..
    } = call;
    // Grok Build (formerly Cursor) replays a call with its stream delta's `index` (`ChatCompletionMessageToolCallChunk`);
    // history pairs calls and results by `id`, so in a request the index is form, not data.
    let index = extra
        .get(FORM_INDEX)
        .filter(|_| !from_provider)
        .and_then(|v| v.parse::<u64>().ok())
        .inspect(|_| {
            extra.shift_remove(FORM_INDEX);
        });
    let Ext {
        known: function,
        extra: fn_extra,
        verbatim: fn_verbatim,
        ..
    } = known.function;
    let (arguments, literal) = arguments_to_raw(&function.arguments);
    let id_form = match known.id.as_deref() {
        Some(id) if !id.is_empty() => None,
        Some(empty) => Some(Value::String(empty.to_owned())),
        None => Some(Value::Null),
    };
    let id = known
        .id
        .filter(|id| !id.is_empty())
        .or(generated_id)
        .unwrap_or_default();
    let mut block = ToolCallBlock::new(id, name_back(&function.name), arguments);
    if !from_provider {
        block.cache = extra.get("cache_control").and_then(cache_control_hint);
    }
    block.extras = extras_of(origin, extra, verbatim);
    add_nested(&mut block.extras, "function", fn_extra, fn_verbatim);
    if let Some(literal) = literal {
        block.extras.form.insert(FORM_ARGUMENTS.to_owned(), literal);
    }
    if untyped {
        block
            .extras
            .form
            .insert(FORM_NO_TYPE.to_owned(), true.into());
    }
    if let Some(form) = id_form {
        block.extras.form.insert(FORM_ID.to_owned(), form);
    }
    if let Some(index) = index {
        block
            .extras
            .form
            .insert(FORM_INDEX.to_owned(), index.into());
    }
    Ok(Block::ToolCall(block))
}

fn has_function(raw: &RawJson) -> bool {
    #[derive(serde::Deserialize)]
    struct Probe {
        #[serde(default)]
        function: Option<serde::de::IgnoredAny>,
    }
    serde_json::from_str::<Probe>(raw.get()).is_ok_and(|p| p.function.is_some())
}

pub(crate) fn encode_tool_call(call: &ToolCallBlock, name: &str) -> Result<RawJson, KppError> {
    let function = FunctionCall {
        name: name.to_owned(),
        arguments: arguments_text(call),
    };
    let untyped = call.extras.is_from(DIALECT) && call.extras.form_flag(DIALECT, FORM_NO_TYPE);
    let id = match call.extras.form_value(DIALECT, FORM_ID) {
        Some(Value::Null) if call.extras.is_from(DIALECT) => None,
        Some(Value::String(spelled)) if call.extras.is_from(DIALECT) => Some(spelled.clone()),
        _ => Some(call.id.clone()),
    };
    let wire = ToolCall {
        id,
        ty: if untyped {
            String::new()
        } else {
            "function".to_owned()
        },
        function: ext_nested(function, &call.extras, "function"),
    };
    let mut ext = ext_with(wire, &call.extras);
    if call.extras.is_from(DIALECT)
        && let Some(index) = call.extras.form_value(DIALECT, FORM_INDEX)
    {
        ext.extra.insert(FORM_INDEX.to_owned(), to_raw(index)?);
    }
    to_raw(&ext)
}

pub(crate) const FORM_KEPT_CALLS: &str = "kept_calls";

// A `tool_calls` entry kept whole looks like a content part kept whole once both are blocks of
// one message, so the message remembers the `type` of each entry it kept.
pub(crate) fn note_kept_call(extras: &mut Extras, block: &Block) {
    let Block::Unknown(item) = block else {
        return;
    };
    let ty = type_tag(item.raw.as_raw()).ok().flatten();
    if ty.as_deref() == Some("custom") {
        return;
    }
    let ty = ty.map_or(Value::Null, Value::String);
    let kept = extras
        .form
        .entry(FORM_KEPT_CALLS.to_owned())
        .or_insert_with(|| Value::Array(Vec::new()));
    if let Value::Array(types) = kept
        && !types.contains(&ty)
    {
        types.push(ty);
    }
}

pub(crate) fn is_tool_call_item(item: &RawItem, extras: &Extras) -> bool {
    let ty = type_tag(item.raw.as_raw()).ok().flatten();
    matches!(ty.as_deref(), Some("function" | "custom"))
        || matches!(
            extras.form_value(DIALECT, FORM_KEPT_CALLS),
            Some(Value::Array(types)) if types.iter().any(|t| t.as_str() == ty.as_deref())
        )
}

pub(crate) const MAX_TOOL_NAME: usize = 64;

pub(crate) fn valid_tool_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_TOOL_NAME
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub(crate) fn safe_tool_name(
    name: &str,
    sent_to_original: &mut IndexMap<String, String>,
) -> String {
    crate::wire::rewrite_name(name, valid_tool_name, MAX_TOOL_NAME, sent_to_original)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_urls_split_with_params_and_any_case() {
        let plain = parse_data_url("data:image/png;base64,AAAA").unwrap();
        assert_eq!(
            (plain.media_type, plain.data, plain.header),
            ("image/png", "AAAA", None)
        );
        let named = parse_data_url("data:image/png;name=a.png;base64,AAAA").unwrap();
        assert_eq!(named.media_type, "image/png");
        assert_eq!(named.header, Some("data:image/png;name=a.png;base64"));
        let upper = parse_data_url("DATA:image/png;BASE64,AAAA").unwrap();
        assert_eq!(upper.header, Some("DATA:image/png;BASE64"));
        assert_eq!(parse_data_url("https://example.com/a.png"), None);
        assert_eq!(parse_data_url("data:;base64,AAAA"), None);
        assert_eq!(parse_data_url("data:text/plain,hello"), None);
    }

    #[test]
    fn tool_names_are_rewritten_deterministically() {
        let mut names = IndexMap::new();
        let mut send = |name: &str| safe_tool_name(name, &mut names);
        assert_eq!(send("get_weather"), "get_weather");
        let long = "x".repeat(100);
        let a = send(&long);
        assert!(valid_tool_name(&a), "{a}");
        assert_eq!(a, send(&long));
        let b = send("mcp.server/tool name");
        assert!(valid_tool_name(&b), "{b}");
        assert!(b.starts_with("mcp_server_tool_name_"));
        assert_ne!(send("a.b"), send("a/b"));
        assert!(valid_tool_name(&send("")));
        assert_eq!(
            names.get(&b).map(String::as_str),
            Some("mcp.server/tool name")
        );
        assert!(!names.contains_key("get_weather"));
    }

    #[test]
    fn rewritten_tool_names_never_collide() {
        let mut names = IndexMap::new();
        let first = safe_tool_name("a.b", &mut names);
        names.insert(first.clone(), "someone else".to_owned());
        let second = safe_tool_name("a.b", &mut names);
        assert_ne!(first, second);
        assert!(valid_tool_name(&second), "{second}");
        assert_eq!(names.get(&second).map(String::as_str), Some("a.b"));
    }

    #[test]
    fn invalid_arguments_are_kept_as_literal() {
        let (raw, form) = arguments_to_raw("{\"a\": 1}");
        assert_eq!(raw.get(), "{\"a\": 1}");
        assert!(form.is_none());
        let (raw, form) = arguments_to_raw("");
        assert_eq!(raw.get(), "{}");
        assert_eq!(form, Some(Value::String(String::new())));
        let (raw, form) = arguments_to_raw("{\"a\":");
        assert_eq!(raw.get(), "\"{\\\"a\\\":\"");
        assert_eq!(form, Some(Value::String("{\"a\":".into())));
    }
}
