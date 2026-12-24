//! OpenAI's Realtime API over WebSocket, read without I/O: the events an app and OpenAI send
//! each other on `GET /v1/realtime?model=…`, the Kaeso key a browser puts in a subprotocol, the
//! parts of the API Kaeso doesn't serve, and the `error` event a socket closes with. Sources,
//! read 2026-12-02: OpenAI's Realtime API reference, client events
//! (<https://platform.openai.com/docs/api-reference/realtime-client-events>) and server events
//! (<https://platform.openai.com/docs/api-reference/realtime-server-events>), and the official
//! `openai` Python SDK 3.57.0 (`types/realtime/` and `resources/realtime/realtime.py`).
//!
//! Four events are typed, with what the gateway needs from them: `session.update`,
//! `response.create`, `response.done` and `error`. Three more are measured for the request log:
//! the audio in `input_audio_buffer.append` and `response.output_audio.delta`, and the text of
//! `conversation.item.create`. Every other event is parsed as a JSON object with a `type` and
//! goes on as it was written.

use kaeso_kpp::{ErrorKind, KppError, Usage};
use serde::Deserialize;
use serde_json::{Map, Value, json, value::RawValue};
use std::borrow::Cow;

#[cfg(test)]
mod tests;

/// The longest event, in bytes, either side may send. OpenAI takes up to 15 MiB of audio in one
/// `input_audio_buffer.append`
/// (<https://platform.openai.com/docs/api-reference/realtime-client-events/input_audio_buffer/append>);
/// the limit leaves room for the event around it.
pub const MAX_EVENT_BYTES: usize = 16 << 20;

/// The subprotocol the Realtime API is spoken under.
pub const SUBPROTOCOL: &str = "realtime";

/// The subprotocol prefix a browser client puts its key behind, since a browser's WebSocket
/// can't set an `Authorization` header.
pub const KEY_SUBPROTOCOL_PREFIX: &str = "openai-insecure-api-key.";

/// The subprotocol prefix that asks for the beta interface.
pub const BETA_SUBPROTOCOL_PREFIX: &str = "openai-beta.";

/// The query parameters Kaeso reads on `/v1/realtime`.
pub const MODEL_PARAM: &str = "model";

/// A part of the Realtime API that Kaeso doesn't serve.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Unserved {
    /// WebRTC: `POST /v1/realtime/calls`.
    WebRtc,
    /// Ephemeral client secrets: `POST /v1/realtime/client_secrets`, the older
    /// `/v1/realtime/sessions` and `/v1/realtime/transcription_sessions`, and an `ek_…` secret
    /// presented as a key.
    ClientSecrets,
    /// SIP: `/v1/realtime/calls/{call_id}/…` and a socket opened with `call_id`.
    Sip,
    /// A session whose type is `transcription`.
    Transcription,
    /// The translation sessions under `/v1/realtime/translations`.
    Translation,
    /// The beta interface, asked for with `OpenAI-Beta: realtime=v1` or the
    /// `openai-beta.realtime-v1` subprotocol.
    Beta,
}

impl Unserved {
    /// The part of the API a path under `/v1/realtime/` belongs to; `None` for a path OpenAI
    /// doesn't have.
    pub fn from_path(path: &str) -> Option<Unserved> {
        let rest = path.trim_start_matches('/').strip_prefix("v1/realtime/")?;
        let parts: Vec<&str> = rest.trim_end_matches('/').split('/').collect();
        match parts.as_slice() {
            ["calls"] => Some(Unserved::WebRtc),
            ["calls", _, "accept" | "reject" | "refer" | "hangup"] => Some(Unserved::Sip),
            ["client_secrets" | "sessions" | "transcription_sessions"] => {
                Some(Unserved::ClientSecrets)
            }
            ["translations", ..] => Some(Unserved::Translation),
            _ => None,
        }
    }

    /// The error an app gets for asking for this part.
    pub fn error(self) -> KppError {
        let (feature, message, param) = match self {
            Unserved::WebRtc => (
                "realtime_webrtc",
                "Kaeso doesn't serve the Realtime API over WebRTC; connect with a WebSocket to `/v1/realtime`.",
                None,
            ),
            Unserved::ClientSecrets => (
                "realtime_client_secrets",
                "Kaeso doesn't issue or take ephemeral client secrets; connect with a Kaeso API key.",
                None,
            ),
            Unserved::Sip => (
                "realtime_sip",
                "Kaeso doesn't serve SIP calls of the Realtime API.",
                Some("call_id"),
            ),
            Unserved::Transcription => (
                "realtime_transcription_session",
                "Kaeso doesn't serve transcription-only realtime sessions; send a session of type `realtime`.",
                Some("session.type"),
            ),
            Unserved::Translation => (
                "realtime_translation",
                "Kaeso doesn't serve realtime translation sessions.",
                None,
            ),
            Unserved::Beta => (
                "realtime_beta",
                "Kaeso serves the Realtime API's current interface only; leave out the `realtime=v1` beta header and subprotocol.",
                None,
            ),
        };
        let err = KppError::unsupported(feature, message);
        match param {
            Some(p) => err.with_param(p),
            None => err,
        }
    }
}

/// Whether a presented credential is one of OpenAI's ephemeral client secrets.
pub fn is_client_secret(credential: &str) -> bool {
    credential.starts_with("ek_")
}

/// What the `Sec-WebSocket-Protocol` values of an opening request ask for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Subprotocols {
    /// The key behind `openai-insecure-api-key.`.
    pub key: Option<String>,
    /// Whether `realtime` is offered, which the answer then selects.
    pub realtime: bool,
    /// Whether the beta interface is asked for.
    pub beta: bool,
}

/// Reads the `Sec-WebSocket-Protocol` header values of an opening request.
pub fn read_subprotocols<'a>(values: impl Iterator<Item = &'a str>) -> Subprotocols {
    let mut out = Subprotocols::default();
    for protocol in values.flat_map(|v| v.split(',')).map(str::trim) {
        if let Some(key) = protocol.strip_prefix(KEY_SUBPROTOCOL_PREFIX) {
            if !key.is_empty() && out.key.is_none() {
                out.key = Some(key.to_owned());
            }
        } else if protocol == SUBPROTOCOL {
            out.realtime = true;
        } else if protocol.starts_with(BETA_SUBPROTOCOL_PREFIX) {
            out.beta = true;
        }
    }
    out
}

/// The type a session has.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SessionType {
    /// `realtime`: a conversation with a realtime model.
    Realtime,
    /// `transcription`: audio in, transcripts out, no model responses.
    Transcription,
    /// A type this codec doesn't know.
    Other(String),
}

impl SessionType {
    fn read(s: &str) -> SessionType {
        match s {
            "realtime" => SessionType::Realtime,
            "transcription" => SessionType::Transcription,
            other => SessionType::Other(other.to_owned()),
        }
    }
}

/// The audio format of one direction of a session (the SDK's `RealtimeAudioFormats`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum AudioFormat {
    /// `audio/pcm`: 16-bit little-endian PCM, one channel, at this sample rate.
    Pcm {
        /// Samples per second; OpenAI takes 24000.
        rate: u32,
    },
    /// `audio/pcmu`: G.711 µ-law at 8 kHz.
    Pcmu,
    /// `audio/pcma`: G.711 A-law at 8 kHz.
    Pcma,
}

impl Default for AudioFormat {
    /// The format a session has until it names another.
    fn default() -> Self {
        AudioFormat::Pcm { rate: 24_000 }
    }
}

impl AudioFormat {
    fn read(format: &Value) -> Option<AudioFormat> {
        match format.get("type")?.as_str()? {
            "audio/pcm" => Some(AudioFormat::Pcm {
                rate: format
                    .get("rate")
                    .and_then(Value::as_u64)
                    .and_then(|r| u32::try_from(r).ok())
                    .filter(|r| *r > 0)
                    .unwrap_or(24_000),
            }),
            "audio/pcmu" => Some(AudioFormat::Pcmu),
            "audio/pcma" => Some(AudioFormat::Pcma),
            _ => None,
        }
    }

    /// How many bytes one second of audio takes.
    pub fn bytes_per_second(self) -> u64 {
        match self {
            AudioFormat::Pcm { rate } => u64::from(rate) * 2,
            AudioFormat::Pcmu | AudioFormat::Pcma => 8_000,
        }
    }

    /// How long `bytes` of audio last, in milliseconds, rounded up.
    pub fn milliseconds(self, bytes: u64) -> u64 {
        bytes
            .saturating_mul(1000)
            .div_ceil(self.bytes_per_second().max(1))
    }
}

/// What a `session` object says, in `session.update`, `session.created` and `session.updated`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Session {
    /// `session.type`.
    pub session_type: Option<SessionType>,
    /// `session.model`.
    pub model: Option<String>,
    /// `session.audio.input.format`.
    pub input_format: Option<AudioFormat>,
    /// `session.audio.output.format`.
    pub output_format: Option<AudioFormat>,
    /// `session.instructions`.
    pub instructions: Option<String>,
    /// `session.tools`, as JSON, when it names any.
    pub tools: Option<String>,
    /// `session.audio.input.transcription.model`: the model that transcribes what the app says,
    /// billed apart from the session's own.
    pub transcription_model: Option<String>,
}

impl Session {
    fn read(event: &Value) -> Session {
        let session = event.get("session");
        let field = |name: &str| session.and_then(|s| s.get(name)).and_then(Value::as_str);
        let audio = |side: &str, name: &str| {
            session
                .and_then(|s| s.get("audio"))
                .and_then(|a| a.get(side))
                .and_then(|s| s.get(name))
        };
        let format = |side: &str| audio(side, "format").and_then(AudioFormat::read);
        Session {
            session_type: field("type").map(SessionType::read),
            model: field("model").map(str::to_owned),
            input_format: format("input"),
            output_format: format("output"),
            instructions: field("instructions").map(str::to_owned),
            tools: session
                .and_then(|s| s.get("tools"))
                .filter(|t| t.as_array().is_some_and(|t| !t.is_empty()))
                .map(Value::to_string),
            transcription_model: audio("input", "transcription")
                .and_then(|t| text_of(t.get("model")))
                .map(str::to_owned),
        }
    }
}

/// An app's `session.update`.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SessionUpdate {
    /// What its `session` object says.
    pub session: Session,
    event: Value,
}

impl SessionUpdate {
    /// The event with `session.model` set to the name the provider knows the model by, for an
    /// event that names a model; any other `session.model`, such as `null`, stays as written.
    #[must_use]
    pub fn with_model(mut self, model: &str) -> SessionUpdate {
        if let Some(slot) = self
            .event
            .get_mut("session")
            .and_then(|s| s.get_mut("model"))
            .filter(|m| m.is_string())
        {
            *slot = Value::from(model);
            self.session.model = Some(model.to_owned());
        }
        self
    }

    /// The event as JSON text.
    pub fn encode(&self) -> String {
        self.event.to_string()
    }
}

/// An app's `response.create`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct ResponseCreate {
    /// `response.instructions`.
    pub instructions: Option<String>,
    /// `response.max_output_tokens`, when it is a number and not `inf`.
    pub max_output_tokens: Option<u64>,
    /// `response.output_modalities`.
    pub output_modalities: Vec<String>,
    /// `response.input` and `response.instructions`: what this response reads beside or instead of
    /// the conversation.
    pub input: Added,
}

/// What an app adds to the conversation, which a response takes as its input.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Added {
    /// All text the model reads: messages, the names and arguments of calls, and their results.
    pub texts: Vec<String>,
    /// The bytes of audio once decoded.
    pub audio_bytes: u64,
    /// The images.
    pub images: u64,
}

impl Added {
    fn read<'a>(items: impl IntoIterator<Item = &'a Value>) -> Added {
        let mut out = Added::default();
        for item in items {
            for name in ["name", "arguments", "output"] {
                out.texts.extend(text_of(item.get(name)).map(str::to_owned));
            }
            let parts = item.get("content").and_then(Value::as_array);
            for part in parts.into_iter().flatten() {
                if let Some(audio) = text_of(part.get("audio")) {
                    out.audio_bytes = out.audio_bytes.saturating_add(decoded_len(audio));
                } else if let Some(text) = text_of(part.get("text")) {
                    out.texts.push(text.to_owned());
                }
                if part.get("type").and_then(Value::as_str) == Some("input_image") {
                    out.images = out.images.saturating_add(1);
                }
            }
        }
        out
    }
}

/// One piece of text said in a session, for a request log that keeps content.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Said {
    /// `user`, `assistant` or `system`.
    pub role: String,
    /// The text, or the transcript of audio.
    pub text: String,
}

/// An event an app sends.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum ClientEvent {
    /// `session.update`.
    SessionUpdate(SessionUpdate),
    /// `response.create`.
    ResponseCreate(ResponseCreate),
    /// `input_audio_buffer.append`, with the bytes of audio it carries once decoded.
    AudioAppend(AudioBytes),
    /// `conversation.item.create`, with the text of a message item; [`added`] reads the rest of it.
    ItemCreate(Vec<Said>),
    /// Any other event, named by its `type`.
    Other(String),
}

/// The audio one event carries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct AudioBytes {
    /// The bytes of audio once its base64 is decoded.
    pub bytes: u64,
}

/// A piece of a response's text as it is made.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Delta {
    /// `response_id`.
    pub response_id: String,
    /// The text, transcript or call arguments.
    pub text: String,
}

/// What `conversation.item.input_audio_transcription.completed` says a transcript took.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Transcribed {
    /// The transcription model's tokens, for one billed by them.
    pub usage: Usage,
    /// The length of the audio in milliseconds, for a transcription model billed by it.
    pub audio_ms: u64,
}

impl Transcribed {
    // The SDK's `UsageTranscriptTextUsageTokens` and `UsageTranscriptTextUsageDuration`.
    fn read(event: &Value) -> Transcribed {
        let u = event.get("usage");
        let mut usage = Usage::new(count(u, "input_tokens"), count(u, "output_tokens"));
        usage.input_audio_tokens = Some(count(
            u.and_then(|u| u.get("input_token_details")),
            "audio_tokens",
        ));
        let seconds = u
            .and_then(|u| u.get("seconds"))
            .and_then(Value::as_f64)
            .filter(|s| s.is_finite() && *s > 0.0);
        Transcribed {
            usage,
            audio_ms: seconds.map_or(0, |s| {
                u64::try_from(std::time::Duration::from_secs_f64(s.min(86_400.0)).as_millis())
                    .unwrap_or(u64::MAX)
            }),
        }
    }
}

/// OpenAI's `response.done`.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct ResponseDone {
    /// `response.id`.
    pub id: Option<String>,
    /// `response.status`: `completed`, `cancelled`, `failed` or `incomplete`.
    pub status: Option<String>,
    /// `response.usage`, which OpenAI bills the response by. Cached tokens are taken out of
    /// `input_tokens` and counted in `cache_read_tokens`; the audio and image counts are the
    /// uncached ones.
    pub usage: Option<Usage>,
    /// The text and audio transcripts of the response's output items.
    pub said: Vec<Said>,
}

/// The `error` object of an `error` event (the SDK's `RealtimeError`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct ErrorEvent {
    /// `error.type`, such as `invalid_request_error` or `server_error`.
    pub error_type: Option<String>,
    /// `error.code`.
    pub code: Option<String>,
    /// `error.message`.
    pub message: Option<String>,
    /// `error.param`.
    pub param: Option<String>,
    /// `error.event_id`: the app's event that caused the error.
    pub event_id: Option<String>,
}

/// An event OpenAI sends.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum ServerEvent {
    /// `session.created` and `session.updated`, with the session as it now is.
    Session(Session),
    /// `response.done`.
    ResponseDone(ResponseDone),
    /// `error`.
    Error(ErrorEvent),
    /// `response.created`, with the response's id.
    ResponseCreated(String),
    /// `response.output_audio.delta`, with the bytes of audio it carries once decoded;
    /// [`response_id`] names its response.
    AudioDelta(AudioBytes),
    /// A piece of a response's text, transcript or call arguments.
    TextDelta(Delta),
    /// `conversation.item.input_audio_transcription.completed`: what the app's audio said;
    /// [`transcribed`] reads what the transcript took.
    InputTranscript(Said),
    /// `input_audio_buffer.speech_started`, with `audio_start_ms`.
    SpeechStarted(u64),
    /// `input_audio_buffer.speech_stopped`, with `audio_end_ms`.
    SpeechStopped(u64),
    /// `input_audio_buffer.committed`: the audio sent so far is part of the conversation.
    InputCommitted,
    /// Any other event, named by its `type`.
    Other(String),
}

#[derive(Deserialize)]
struct Head<'a> {
    #[serde(borrow, rename = "type")]
    ty: Option<Cow<'a, str>>,
}

#[derive(Deserialize)]
struct Named<'a> {
    #[serde(borrow, default)]
    event_id: Option<Cow<'a, str>>,
}

/// The `event_id` an app gave its event, which an `error` event about it names.
pub fn event_id(text: &str) -> Option<String> {
    serde_json::from_str::<Named<'_>>(text)
        .ok()?
        .event_id
        .filter(|id| !id.is_empty())
        .map(Cow::into_owned)
}

fn bad(detail: &str) -> KppError {
    KppError::invalid_request(format!(
        "Send each event as a JSON object with a `type`; {detail}."
    ))
}

// Checks the whole event once without building it: only the typed events are built as values.
fn head(text: &str) -> Result<String, KppError> {
    if text.len() > MAX_EVENT_BYTES {
        return Err(KppError::new(
            ErrorKind::RequestTooLarge,
            format!(
                "An event may be at most {} MiB; send audio in smaller pieces.",
                MAX_EVENT_BYTES >> 20
            ),
        ));
    }
    let raw: &RawValue = serde_json::from_str(text).map_err(|_| bad("this one is not JSON"))?;
    if !raw.get().starts_with('{') {
        return Err(bad("this one is not an object"));
    }
    let head: Head<'_> =
        serde_json::from_str(raw.get()).map_err(|_| bad("this one's `type` is not a string"))?;
    match head.ty {
        Some(ty) if !ty.is_empty() => Ok(ty.into_owned()),
        _ => Err(bad("this one has none").with_param("type")),
    }
}

fn value(text: &str) -> Result<Value, KppError> {
    serde_json::from_str(text).map_err(|_| bad("this one is not JSON"))
}

/// The length of base64 data once decoded, without decoding it.
fn decoded_len(b64: &str) -> u64 {
    (b64.trim_end_matches('=').len() as u64) * 3 / 4
}

#[derive(Deserialize)]
struct Carried<'a> {
    #[serde(borrow, default)]
    audio: Option<Cow<'a, str>>,
    #[serde(borrow, default)]
    delta: Option<Cow<'a, str>>,
}

fn carried(text: &str, pick: fn(Carried<'_>) -> Option<Cow<'_, str>>) -> AudioBytes {
    let bytes = serde_json::from_str::<Carried<'_>>(text)
        .ok()
        .and_then(pick)
        .map_or(0, |b64| decoded_len(&b64));
    AudioBytes { bytes }
}

#[derive(Default, Deserialize)]
struct Piece<'a> {
    #[serde(borrow, default)]
    response_id: Option<Cow<'a, str>>,
    #[serde(borrow, default)]
    delta: Option<Cow<'a, str>>,
}

fn delta(text: &str) -> Delta {
    let piece = serde_json::from_str::<Piece<'_>>(text).unwrap_or_default();
    Delta {
        response_id: piece.response_id.unwrap_or_default().into_owned(),
        text: piece.delta.unwrap_or_default().into_owned(),
    }
}

/// The `response_id` of an event about a response, or an empty one.
pub fn response_id(text: &str) -> String {
    serde_json::from_str::<Piece<'_>>(text)
        .ok()
        .and_then(|p| p.response_id)
        .unwrap_or_default()
        .into_owned()
}

/// What a `conversation.item.create` adds to the conversation.
pub fn added(text: &str) -> Added {
    value(text).map_or_else(|_| Added::default(), |event| Added::read(event.get("item")))
}

/// What the transcript took that a `conversation.item.input_audio_transcription.completed`
/// brings, for the transcription model's own price.
pub fn transcribed(text: &str) -> Transcribed {
    Transcribed::read(&value(text).unwrap_or(Value::Null))
}

fn text_of(v: Option<&Value>) -> Option<&str> {
    v.and_then(Value::as_str).filter(|s| !s.is_empty())
}

// The text an item says: a message's text parts and the transcripts of its audio parts.
fn said_by(item: Option<&Value>, out: &mut Vec<Said>) {
    let Some(item) = item else { return };
    let Some(role) = item.get("role").and_then(Value::as_str) else {
        return;
    };
    let parts = item.get("content").and_then(Value::as_array);
    for part in parts.into_iter().flatten() {
        if let Some(text) = text_of(part.get("text")).or_else(|| text_of(part.get("transcript"))) {
            out.push(Said {
                role: role.to_owned(),
                text: text.to_owned(),
            });
        }
    }
}

/// Reads one event an app sends.
pub fn read_client_event(text: &str) -> Result<ClientEvent, KppError> {
    let ty = head(text)?;
    Ok(match ty.as_str() {
        "session.update" => {
            let event = value(text)?;
            ClientEvent::SessionUpdate(SessionUpdate {
                session: Session::read(&event),
                event,
            })
        }
        "response.create" => {
            let event = value(text)?;
            let response = event.get("response");
            let field = |name: &str| response.and_then(|r| r.get(name));
            let mut input = Added::read(
                field("input")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten(),
            );
            input
                .texts
                .extend(text_of(field("instructions")).map(str::to_owned));
            ClientEvent::ResponseCreate(ResponseCreate {
                instructions: field("instructions")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                max_output_tokens: field("max_output_tokens").and_then(Value::as_u64),
                output_modalities: field("output_modalities")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|m| m.as_str().map(str::to_owned))
                    .collect(),
                input,
            })
        }
        "input_audio_buffer.append" => ClientEvent::AudioAppend(carried(text, |c| c.audio)),
        "conversation.item.create" => {
            let event = value(text)?;
            let mut said = Vec::new();
            said_by(event.get("item"), &mut said);
            ClientEvent::ItemCreate(said)
        }
        _ => ClientEvent::Other(ty),
    })
}

fn count(v: Option<&Value>, name: &str) -> u64 {
    v.and_then(|v| v.get(name))
        .and_then(Value::as_u64)
        .unwrap_or(0)
}

// The SDK's `RealtimeResponseUsage`: `input_tokens` holds every input token, cached ones too,
// and each of text, audio and image holds its cached share, which `cached_tokens_details`
// counts.
fn usage(u: &Value) -> Usage {
    let input = u.get("input_token_details");
    let output = u.get("output_token_details");
    let cached_by = input.and_then(|d| d.get("cached_tokens_details"));
    let total_in = count(Some(u), "input_tokens");
    let cached = count(input, "cached_tokens").min(total_in);
    let uncached = |name: &str| count(input, name).saturating_sub(count(cached_by, name));
    let mut usage = Usage::new(total_in - cached, count(Some(u), "output_tokens"));
    usage.cache_read_tokens = cached;
    usage.input_audio_tokens = Some(uncached("audio_tokens"));
    usage.input_image_tokens = Some(uncached("image_tokens"));
    usage.cache_read_image_tokens = Some(count(cached_by, "image_tokens").min(cached));
    usage.cache_read_audio_tokens = Some(count(cached_by, "audio_tokens").min(cached));
    usage.output_audio_tokens = Some(count(output, "audio_tokens"));
    usage
}

/// The `response.cancel` that ends the response `id`, or the one the conversation is at.
pub fn cancel_event(id: &str) -> String {
    let event = if id.is_empty() {
        serde_json::json!({ "type": "response.cancel" })
    } else {
        serde_json::json!({ "type": "response.cancel", "response_id": id })
    };
    event.to_string()
}

/// Reads one event OpenAI sends.
pub fn read_server_event(text: &str) -> Result<ServerEvent, KppError> {
    let ty = head(text)?;
    Ok(match ty.as_str() {
        "session.created" | "session.updated" => ServerEvent::Session(Session::read(&value(text)?)),
        "response.done" => {
            let event = value(text)?;
            let response = event.get("response");
            let field = |name: &str| {
                response
                    .and_then(|r| r.get(name))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            };
            let mut said = Vec::new();
            let output = response
                .and_then(|r| r.get("output"))
                .and_then(Value::as_array);
            for item in output.into_iter().flatten() {
                said_by(Some(item), &mut said);
            }
            ServerEvent::ResponseDone(ResponseDone {
                id: field("id"),
                status: field("status"),
                usage: response
                    .and_then(|r| r.get("usage"))
                    .filter(|u| u.is_object())
                    .map(usage),
                said,
            })
        }
        "error" => {
            let event = value(text)?;
            let field = |name: &str| {
                event
                    .get("error")
                    .and_then(|e| e.get(name))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            };
            ServerEvent::Error(ErrorEvent {
                error_type: field("type"),
                code: field("code"),
                message: field("message"),
                param: field("param"),
                event_id: field("event_id"),
            })
        }
        "response.created" => ServerEvent::ResponseCreated(
            value(text)?
                .get("response")
                .and_then(|r| text_of(r.get("id")))
                .unwrap_or_default()
                .to_owned(),
        ),
        "response.output_audio.delta" => ServerEvent::AudioDelta(carried(text, |c| c.delta)),
        "response.output_text.delta"
        | "response.output_audio_transcript.delta"
        | "response.function_call_arguments.delta"
        | "response.mcp_call_arguments.delta" => ServerEvent::TextDelta(delta(text)),
        "input_audio_buffer.speech_started" => {
            ServerEvent::SpeechStarted(count(Some(&value(text)?), "audio_start_ms"))
        }
        "input_audio_buffer.speech_stopped" => {
            ServerEvent::SpeechStopped(count(Some(&value(text)?), "audio_end_ms"))
        }
        "input_audio_buffer.committed" => ServerEvent::InputCommitted,
        "conversation.item.input_audio_transcription.completed" => {
            let event = value(text)?;
            ServerEvent::InputTranscript(Said {
                role: "user".to_owned(),
                text: text_of(event.get("transcript"))
                    .unwrap_or_default()
                    .to_owned(),
            })
        }
        _ => ServerEvent::Other(ty),
    })
}

/// The `error` event about `err`, and the close code that follows it when the socket closes:
/// 1008 for what the app can fix, 1011 for Kaeso's or the provider's own failures (RFC 6455,
/// section 7.4.1). `event_id` is the id the event carries, which every server event has, and
/// `caused_by` the `event_id` of the app's event it answers, when that event had one.
pub fn error_event(err: &KppError, event_id: &str, caused_by: Option<&str>) -> (String, u16) {
    let close = match err.kind {
        ErrorKind::InvalidRequest
        | ErrorKind::Unsupported { .. }
        | ErrorKind::Authentication
        | ErrorKind::PermissionDenied
        | ErrorKind::Billing
        | ErrorKind::NotFound
        | ErrorKind::RateLimited
        | ErrorKind::RequestTooLarge
        | ErrorKind::ContextTooLong => 1008,
        _ => 1011,
    };
    let (_, ty, code) = crate::openai_responses::error::wire_for_kind(err);
    let mut error = Map::new();
    error.insert("type".into(), ty.into());
    error.insert("code".into(), code.map_or(Value::Null, Value::from));
    error.insert("message".into(), err.message.clone().into());
    error.insert(
        "param".into(),
        err.param.clone().map_or(Value::Null, Value::from),
    );
    error.insert(
        "event_id".into(),
        caused_by.map_or(Value::Null, Value::from),
    );
    let event = json!({"type": "error", "event_id": event_id, "error": error});
    (event.to_string(), close)
}
