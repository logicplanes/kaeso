use kaeso_kpp::{
    DialectId, ErrorKind, KppError, ModelInfo, ModelList, ModelsQuery, RawItem, Reply, Request,
    RequestKind,
};

use crate::anthropic_messages::AnthropicMessages;
use crate::assemblyai::AssemblyAi;
use crate::bedrock_converse::BedrockConverse;
use crate::cartesia::Cartesia;
use crate::cohere_rerank::CohereRerank;
use crate::dashscope::DashScope;
use crate::deepgram::Deepgram;
use crate::elevenlabs::{ElevenLabs, ElevenLabsCall};
use crate::fal::Fal;
use crate::gemini::{Gemini, GeminiAction};
use crate::gemini_decisions::GeminiDecisions;
use crate::gemini_embeddings::GeminiEmbeddings;
use crate::gemini_interactions::GeminiInteractions;
use crate::jina_rerank::JinaRerank;
use crate::limits::{Checked, RequestBody, upload_of};
use crate::minimax_images::MinimaxImages;
use crate::minimax_speech::MinimaxSpeech;
use crate::minimax_videos::MinimaxVideos;
use crate::openai_chat::OpenAiChat;
use crate::openai_decisions::OpenAiDecisions;
use crate::openai_embeddings::OpenAiEmbeddings;
use crate::openai_images::OpenAiImages;
use crate::openai_responses::OpenAiResponses;
use crate::openai_speech::OpenAiSpeech;
use crate::openai_transcriptions::OpenAiTranscriptions;
use crate::openai_videos::OpenAiVideos;
use crate::openrouter_videos::OpenRouterVideos;
use crate::replicate::Replicate;
use crate::system_one::SystemOne;
use crate::veo::Veo;
use crate::voyage_rerank::VoyageRerank;
use crate::xai_videos::XaiVideos;
use crate::zai_videos::ZaiVideos;
use crate::{
    Codec, EgressCtx, EncodeCtx, EncodedError, EncodedRequest, HeaderList, StreamDecoder,
    StreamEncoder,
};

macro_rules! dispatch {
    ($dialect:expr, $f:ident ( $($arg:expr),* )) => {
        match $dialect {
            DialectId::AnthropicMessages => Ok(AnthropicMessages::$f($($arg),*)),
            DialectId::OpenAiChat => Ok(OpenAiChat::$f($($arg),*)),
            DialectId::OpenAiResponses => Ok(OpenAiResponses::$f($($arg),*)),
            DialectId::OpenAiEmbeddings => Ok(OpenAiEmbeddings::$f($($arg),*)),
            DialectId::Gemini => Ok(Gemini::$f($($arg),*)),
            DialectId::GeminiEmbeddings => Ok(GeminiEmbeddings::$f($($arg),*)),
            DialectId::OpenAiImages => Ok(OpenAiImages::$f($($arg),*)),
            DialectId::MinimaxImages => Ok(MinimaxImages::$f($($arg),*)),
            DialectId::OpenAiSpeech => Ok(OpenAiSpeech::$f($($arg),*)),
            DialectId::OpenAiTranscriptions => Ok(OpenAiTranscriptions::$f($($arg),*)),
            DialectId::MinimaxSpeech => Ok(MinimaxSpeech::$f($($arg),*)),
            DialectId::ElevenLabs => Ok(ElevenLabs::$f($($arg),*)),
            DialectId::OpenAiVideos => Ok(OpenAiVideos::$f($($arg),*)),
            DialectId::XaiVideos => Ok(XaiVideos::$f($($arg),*)),
            DialectId::GeminiInteractions => Ok(GeminiInteractions::$f($($arg),*)),
            DialectId::DashScope => Ok(DashScope::$f($($arg),*)),
            DialectId::Veo => Ok(Veo::$f($($arg),*)),
            DialectId::OpenRouterVideos => Ok(OpenRouterVideos::$f($($arg),*)),
            DialectId::MinimaxVideos => Ok(MinimaxVideos::$f($($arg),*)),
            DialectId::ZaiVideos => Ok(ZaiVideos::$f($($arg),*)),
            DialectId::SystemOne => Ok(SystemOne::$f($($arg),*)),
            DialectId::OpenAiDecisions => Ok(OpenAiDecisions::$f($($arg),*)),
            DialectId::GeminiDecisions => Ok(GeminiDecisions::$f($($arg),*)),
            DialectId::CohereRerank => Ok(CohereRerank::$f($($arg),*)),
            DialectId::VoyageRerank => Ok(VoyageRerank::$f($($arg),*)),
            DialectId::JinaRerank => Ok(JinaRerank::$f($($arg),*)),
            DialectId::BedrockConverse => Ok(BedrockConverse::$f($($arg),*)),
            DialectId::Fal => Ok(Fal::$f($($arg),*)),
            DialectId::Replicate => Ok(Replicate::$f($($arg),*)),
            DialectId::Deepgram => Ok(Deepgram::$f($($arg),*)),
            DialectId::Cartesia => Ok(Cartesia::$f($($arg),*)),
            DialectId::AssemblyAi => Ok(AssemblyAi::$f($($arg),*)),
            other => Err(no_codec(other)),
        }
    };
}

fn no_codec(dialect: DialectId) -> KppError {
    KppError::unsupported(
        dialect.as_str(),
        format!(
            "This version of Kaeso has no codec for {}.",
            dialect.display_name()
        ),
    )
}

pub fn decode_request(
    dialect: DialectId,
    kind: RequestKind,
    body: &[u8],
    headers: &HeaderList,
) -> Result<Request, KppError> {
    dispatch!(dialect, decode_request(kind, body, headers))?
}

/// Decodes a request body [`Checked::new`] already checked, without counting it again.
pub fn decode_checked_request<B: RequestBody>(
    kind: RequestKind,
    checked: &Checked<B>,
    headers: &HeaderList,
) -> Result<Request, KppError> {
    if !matches!(
        checked.dialect(),
        DialectId::SystemOne
            | DialectId::OpenAiDecisions
            | DialectId::GeminiDecisions
            | DialectId::CohereRerank
            | DialectId::VoyageRerank
            | DialectId::JinaRerank
    ) {
        crate::decisions::refuse_kind(kind, checked.dialect())?;
    }
    let upload = upload_of(checked.body());
    let body = checked.body().as_ref();
    match checked.dialect() {
        DialectId::AnthropicMessages => {
            AnthropicMessages::decode_checked(kind, checked.read(), headers)
        }
        DialectId::OpenAiChat => OpenAiChat::decode_checked(kind, checked.read(), headers),
        DialectId::OpenAiResponses => {
            OpenAiResponses::decode_checked(kind, checked.read(), headers)
        }
        DialectId::OpenAiEmbeddings => OpenAiEmbeddings::decode_checked(kind, body, headers),
        DialectId::OpenAiImages => OpenAiImages::decode_upload(
            OpenAiImages::guess_operation(body, headers),
            upload,
            headers,
        ),
        DialectId::MinimaxImages => MinimaxImages::decode_request(kind, body, headers),
        DialectId::OpenAiSpeech => OpenAiSpeech::decode_checked(kind, body, headers),
        DialectId::MinimaxSpeech => MinimaxSpeech::decode_request(kind, body, headers),
        DialectId::ElevenLabs => ElevenLabs::decode_checked(kind, body, headers),
        DialectId::OpenAiVideos => OpenAiVideos::decode_checked(kind, body, headers),
        DialectId::XaiVideos => XaiVideos::decode_request(kind, body, headers),
        DialectId::GeminiInteractions => GeminiInteractions::decode_request(kind, body, headers),
        DialectId::DashScope => DashScope::decode_request(kind, body, headers),
        DialectId::Veo => Veo::decode_request(kind, body, headers),
        DialectId::OpenRouterVideos => OpenRouterVideos::decode_request(kind, body, headers),
        DialectId::MinimaxVideos => MinimaxVideos::decode_request(kind, body, headers),
        DialectId::ZaiVideos => ZaiVideos::decode_request(kind, body, headers),
        DialectId::Fal => Fal::decode_request(kind, body, headers),
        DialectId::Deepgram => Deepgram::decode_request(kind, body, headers),
        DialectId::OpenAiTranscriptions => OpenAiTranscriptions::decode_upload(
            kaeso_kpp::TranscriptionOperation::Transcribe,
            upload,
            headers,
        ),
        DialectId::SystemOne => SystemOne::decode_checked(kind, upload, headers),
        DialectId::OpenAiDecisions => OpenAiDecisions::decode_checked(kind, body, headers),
        DialectId::GeminiDecisions => GeminiDecisions::decode_checked(kind, body, headers),
        DialectId::CohereRerank => CohereRerank::decode_checked(kind, body, headers),
        DialectId::VoyageRerank => VoyageRerank::decode_checked(kind, body, headers),
        DialectId::JinaRerank => JinaRerank::decode_checked(kind, body, headers),
        DialectId::BedrockConverse => BedrockConverse::decode_request(kind, body, headers),
        DialectId::Replicate => Replicate::decode_request(kind, body, headers),
        DialectId::Cartesia => Cartesia::decode_request(kind, body, headers),
        DialectId::AssemblyAi => AssemblyAi::decode_request(kind, body, headers),
        other @ (DialectId::Gemini | DialectId::GeminiEmbeddings) => Err(gemini_needs_path(other)),
        other => Err(no_codec(other)),
    }
}

fn gemini_needs_path(dialect: DialectId) -> KppError {
    KppError::invalid_request(format!(
        "A {} request names its model and method in the path; decode it with `decode_gemini_request`.",
        dialect.display_name()
    ))
}

/// Decodes a Gemini request for `action` on `model`, as the path
/// `/v1beta/models/{model}:{action}` names them ([`crate::gemini::split_model_action`]).
/// The action decides the dialect: embeddings methods go to the Gemini embeddings codec.
pub fn decode_gemini_request(
    model: &str,
    action: GeminiAction,
    body: &[u8],
    headers: &HeaderList,
) -> Result<Request, KppError> {
    crate::limits::request_shape(action.dialect(), body)?;
    decode_gemini_unchecked(model, action, body, headers)
}

/// Decodes a Gemini request body [`Checked::new`] already checked, without counting it again.
pub fn decode_checked_gemini_request<B: AsRef<[u8]>>(
    model: &str,
    action: GeminiAction,
    checked: &Checked<B>,
    headers: &HeaderList,
) -> Result<Request, KppError> {
    if checked.dialect() != action.dialect() {
        return Err(KppError::invalid_request(format!(
            "The body was checked as {}, but `{}` is a {} method.",
            checked.dialect().display_name(),
            action.as_str(),
            action.dialect().display_name()
        )));
    }
    decode_gemini_unchecked(model, action, checked.body().as_ref(), headers)
}

fn decode_gemini_unchecked(
    model: &str,
    action: GeminiAction,
    body: &[u8],
    headers: &HeaderList,
) -> Result<Request, KppError> {
    match action.dialect() {
        DialectId::GeminiEmbeddings => GeminiEmbeddings::decode_call(model, action, body, headers),
        _ => Gemini::decode_call(model, action, body, headers),
    }
}

/// Decodes an OpenAI Images API request for `operation`, as the path names it:
/// `/v1/images/generations`, `/v1/images/edits` or `/v1/images/variations`. `headers` must
/// carry the request's `content-type`, which tells an upload from a JSON body.
pub fn decode_image_request(
    operation: kaeso_kpp::ImageOperation,
    body: &[u8],
    headers: &HeaderList,
) -> Result<Request, KppError> {
    crate::limits::request_shape(DialectId::OpenAiImages, body)?;
    OpenAiImages::decode_call(operation, body, headers)
}

/// Decodes an Images API body [`Checked::new`] already checked, without counting it again.
pub fn decode_checked_image_request<B: RequestBody>(
    operation: kaeso_kpp::ImageOperation,
    checked: &Checked<B>,
    headers: &HeaderList,
) -> Result<Request, KppError> {
    OpenAiImages::decode_upload(operation, upload_of(checked.body()), headers)
}

/// Decodes an OpenAI transcription API upload for `operation`, as the path names it:
/// `/v1/audio/transcriptions` or `/v1/audio/translations`. `headers` must carry the request's
/// `content-type` with its boundary.
pub fn decode_transcription_request(
    operation: kaeso_kpp::TranscriptionOperation,
    body: &[u8],
    headers: &HeaderList,
) -> Result<Request, KppError> {
    crate::limits::request_shape(DialectId::OpenAiTranscriptions, body)?;
    OpenAiTranscriptions::decode_call(operation, body, headers)
}

/// Decodes a transcription upload [`Checked::new`] already checked, without counting it again.
pub fn decode_checked_transcription_request<B: RequestBody>(
    operation: kaeso_kpp::TranscriptionOperation,
    checked: &Checked<B>,
    headers: &HeaderList,
) -> Result<Request, KppError> {
    OpenAiTranscriptions::decode_upload(operation, upload_of(checked.body()), headers)
}

/// Decodes an ElevenLabs-format request for the call its path names
/// ([`ElevenLabsCall::from_path`]). `headers` must carry an upload's `content-type`.
pub fn decode_elevenlabs_request(
    call: &ElevenLabsCall,
    body: &[u8],
    headers: &HeaderList,
) -> Result<Request, KppError> {
    crate::limits::request_shape(DialectId::ElevenLabs, body)?;
    ElevenLabs::decode_call(call, body, headers)
}

/// Decodes an ElevenLabs body [`Checked::new`] already checked, without counting it again.
pub fn decode_checked_elevenlabs_request<B: RequestBody>(
    call: &ElevenLabsCall,
    checked: &Checked<B>,
    headers: &HeaderList,
) -> Result<Request, KppError> {
    ElevenLabs::decode_upload(call, upload_of(checked.body()), headers)
}

/// The `content-type` of a reply [`encode_response`] wrote for `dialect`.
pub fn response_media_type(dialect: DialectId, reply: &Reply, ctx: &EncodeCtx) -> String {
    dispatch!(dialect, response_media_type(reply, ctx))
        .unwrap_or_else(|_| crate::codec::JSON_MEDIA_TYPE.to_owned())
}

/// The `content-type` of a stream the [`stream_encoder`] of `dialect` writes.
pub fn stream_media_type(dialect: DialectId, ctx: &EncodeCtx) -> String {
    dispatch!(dialect, stream_media_type(ctx))
        .unwrap_or_else(|_| crate::codec::EVENT_STREAM_MEDIA_TYPE.to_owned())
}

/// Whether the provider's reply to a request encoded with `ctx` is read as it arrives, with
/// [`stream_decoder`], rather than whole with [`decode_response`].
pub fn reads_reply_as_stream(dialect: DialectId, ctx: &EgressCtx) -> bool {
    dispatch!(dialect, reads_reply_as_stream(ctx)).unwrap_or(false)
}

pub fn encode_response(
    dialect: DialectId,
    reply: &Reply,
    ctx: &EncodeCtx,
) -> Result<Vec<u8>, KppError> {
    dispatch!(dialect, encode_response(reply, ctx))?
}

pub fn stream_encoder(
    dialect: DialectId,
    ctx: &EncodeCtx,
) -> Result<Box<dyn StreamEncoder>, KppError> {
    dispatch!(dialect, stream_encoder(ctx))
}

/// An error in the app's format, with `x-should-retry` where a client should not retry it
/// ([`should_retry`](crate::should_retry)).
pub fn encode_error(dialect: DialectId, err: &KppError) -> EncodedError {
    let mut encoded = dispatch!(dialect, encode_error(err)).unwrap_or_else(|_| no_codec_error(err));
    crate::codec::finish_error(&mut encoded, err);
    encoded
}

/// [`encode_error`] for a reply that carries the request's id in its body where the format has
/// a field for it.
pub fn encode_error_for_request(
    dialect: DialectId,
    err: &KppError,
    request_id: &str,
) -> EncodedError {
    let mut encoded = dispatch!(dialect, encode_error_for_request(err, request_id))
        .unwrap_or_else(|_| no_codec_error(err));
    crate::codec::finish_error(&mut encoded, err);
    encoded
}

/// [`encode_error_for_request`], or [`encode_error`] without a request id, in the shape
/// `reader` shows best where it has one of its own.
pub fn encode_error_for_reader(
    dialect: DialectId,
    err: &KppError,
    request_id: Option<&str>,
    reader: crate::ErrorReader,
) -> EncodedError {
    match (reader, dialect, request_id) {
        (crate::ErrorReader::Codex, DialectId::OpenAiResponses, _)
            if crate::openai_responses::error::is_final_own_refusal(err) =>
        {
            let mut encoded = crate::openai_responses::error::encode_spend_limit(err);
            crate::codec::finish_error(&mut encoded, err);
            encoded
        }
        (crate::ErrorReader::Codex, DialectId::OpenAiResponses, _)
            if crate::openai_responses::error::is_final_own_failure(err) =>
        {
            let mut encoded = crate::openai_responses::error::encode_final_failure(err);
            crate::codec::finish_error(&mut encoded, err);
            encoded
        }
        (_, _, Some(id)) => encode_error_for_request(dialect, err, id),
        (_, _, None) => encode_error(dialect, err),
    }
}

fn no_codec_error(err: &KppError) -> EncodedError {
    let body = serde_json::json!({ "error": { "message": err.message } });
    EncodedError::new(
        err.status.unwrap_or(500),
        HeaderList::new().with("content-type", "application/json"),
        serde_json::to_vec(&body).unwrap_or_default(),
    )
}

pub fn check(dialect: DialectId, req: &Request, ctx: &EgressCtx) -> Result<(), KppError> {
    dispatch!(dialect, check(req, ctx))?
}

/// What `dialect` leaves out of a request that is checked but not sent, by the app's names, as
/// [`EgressCtx::left_out`] holds it for one that is encoded. What the Messages encoder decides only as
/// it writes the conversation's thinking isn't in it.
pub fn left_out(
    dialect: DialectId,
    req: &Request,
    ctx: &EgressCtx,
) -> Result<Vec<String>, KppError> {
    crate::adapt::for_target(req, dialect, ctx).map(|adapted| adapted.left_out)
}

pub fn encode_request(
    dialect: DialectId,
    req: &Request,
    ctx: &mut EgressCtx,
) -> Result<EncodedRequest, KppError> {
    if let Request::Video(v) = req {
        one_segment(&v.model, "model")?;
        if let Some(source) = &v.remix_of {
            one_segment(source, "video_id")?;
        }
    }
    dispatch!(dialect, encode_request(req, ctx))?
}

/// Decodes a reply, and puts the model's family ([`EgressCtx::target`]) on the reasoning in it.
pub fn decode_response(
    dialect: DialectId,
    status: u16,
    headers: &HeaderList,
    body: &[u8],
    ctx: &EgressCtx,
) -> Result<Reply, KppError> {
    let mut reply = dispatch!(dialect, decode_response(status, headers, body, ctx))??;
    if let (Some(family), Reply::Generate(r)) = (ctx.family_on(dialect), &mut reply) {
        stamp_reply(r, &ctx.origin(dialect), family);
    }
    Ok(reply)
}

fn stamp_reply(reply: &mut kaeso_kpp::Response, decoded: &kaeso_kpp::Origin, family: &str) {
    for b in &mut reply.blocks {
        if let kaeso_kpp::Block::Reasoning(rb) = b {
            stamp(rb.origin.as_mut(), &mut rb.opaque, decoded, family);
        }
    }
}

/// A stream decoder that puts the model's family ([`EgressCtx::target`]) on the reasoning in
/// its events.
pub fn stream_decoder(
    dialect: DialectId,
    ctx: &EgressCtx,
) -> Result<Box<dyn StreamDecoder>, KppError> {
    let inner = dispatch!(dialect, stream_decoder(ctx))?;
    Ok(match ctx.family_on(dialect) {
        Some(family) => Box::new(Stamped {
            inner,
            origin: ctx.origin(dialect),
            family: family.to_owned(),
        }),
        None => inner,
    })
}

// Only reasoning carries the family, so a logged reply grows by it only where it matters; data
// of another origin, such as a reasoning blob a provider echoed, keeps its own.
fn stamp(
    origin: Option<&mut kaeso_kpp::Origin>,
    opaque: &mut [kaeso_kpp::Opaque],
    decoded: &kaeso_kpp::Origin,
    family: &str,
) {
    if let Some(o) = origin
        && *o == *decoded
    {
        o.family = Some(family.to_owned());
    }
    for o in opaque.iter_mut().filter(|o| o.origin == *decoded) {
        o.origin.family = Some(family.to_owned());
    }
}

struct Stamped {
    inner: Box<dyn StreamDecoder>,
    origin: kaeso_kpp::Origin,
    family: String,
}

impl Stamped {
    fn stamped(&self, mut events: Vec<kaeso_kpp::StreamEvent>) -> Vec<kaeso_kpp::StreamEvent> {
        use kaeso_kpp::{BlockHeader, Delta, StreamEvent};
        for e in &mut events {
            match e {
                StreamEvent::BlockStart(s) => {
                    if let BlockHeader::Reasoning(h) = &mut s.block {
                        stamp(h.origin.as_mut(), &mut h.opaque, &self.origin, &self.family);
                    }
                }
                StreamEvent::BlockDelta(d) => {
                    if let Delta::Opaque(o) = &mut d.delta {
                        stamp(None, std::slice::from_mut(o), &self.origin, &self.family);
                    }
                }
                _ => {}
            }
        }
        events
    }
}

impl crate::codec::sealed::Sealed for Stamped {}

impl StreamDecoder for Stamped {
    fn feed(&mut self, bytes: &[u8]) -> Vec<kaeso_kpp::StreamEvent> {
        let events = self.inner.feed(bytes);
        self.stamped(events)
    }

    fn finish(&mut self) -> Vec<kaeso_kpp::StreamEvent> {
        let events = self.inner.finish();
        self.stamped(events)
    }

    fn flush(&mut self) -> Vec<kaeso_kpp::StreamEvent> {
        let events = self.inner.flush();
        self.stamped(events)
    }

    fn whole(&mut self) -> Option<kaeso_kpp::Response> {
        let mut reply = self.inner.whole()?;
        stamp_reply(&mut reply, &self.origin, &self.family);
        Some(reply)
    }
}

pub fn decode_error(
    dialect: DialectId,
    status: u16,
    headers: &HeaderList,
    body: &[u8],
) -> KppError {
    dispatch!(dialect, decode_error(status, headers, body))
        .unwrap_or_else(|e| KppError::new(ErrorKind::ProviderError, e.message).with_status(status))
}

pub fn decode_provider_error(
    dialect: DialectId,
    status: u16,
    headers: &HeaderList,
    body: &[u8],
    ctx: &EgressCtx,
) -> KppError {
    let mut err = dispatch!(dialect, decode_provider_error(status, headers, body, ctx))
        .unwrap_or_else(|e| KppError::new(ErrorKind::ProviderError, e.message).with_status(status));
    read_own_errors(&mut err, status, body, ctx);
    err
}

/// Puts the provider's words, and what they mean, into an error that its profile says reads
/// differently from the format's.
pub fn read_own_errors(err: &mut KppError, status: u16, body: &[u8], ctx: &EgressCtx) {
    if ctx.chat_profile.reply.hetzner_errors {
        crate::hetzner::read_error(err, status, body);
    }
    if ctx.chat_profile.reply.orcarouter_errors {
        crate::orcarouter::read_error(err, body);
    }
}

/// Takes the records of a stream's events out of a reply they were gathered into: they name places
/// in those events, which a whole reply doesn't have.
pub fn forget_events(dialect: DialectId, reply: &mut kaeso_kpp::Response) {
    if dialect == DialectId::OpenAiResponses {
        crate::openai_responses::forget_events(reply);
    }
}

pub fn finished_item(dialect: DialectId, start: &RawItem, deltas: &[RawItem]) -> Option<RawItem> {
    match dialect {
        DialectId::OpenAiResponses => Some(crate::openai_responses::assembly::finished_item(
            start, deltas,
        )),
        _ => None,
    }
}

pub fn reports_item_progress(dialect: DialectId, frame: &RawItem) -> bool {
    match dialect {
        DialectId::OpenAiResponses => {
            crate::openai_responses::assembly::reports_item_progress(frame)
        }
        _ => false,
    }
}

/// The format an app speaks on a path several APIs share, such as `GET /v1/models`, chosen by
/// its headers: `anthropic-version` is Anthropic, `xi-api-key` ElevenLabs, `x-goog-api-key`
/// without `authorization` Gemini (google-genai's key header), and anything else OpenAI.
pub fn models_dialect(headers: &HeaderList) -> DialectId {
    if headers.get("anthropic-version").is_some() {
        DialectId::AnthropicMessages
    } else if headers.get("xi-api-key").is_some() {
        DialectId::ElevenLabs
    } else if headers.get("x-goog-api-key").is_some() && headers.get("authorization").is_none() {
        DialectId::Gemini
    } else {
        DialectId::OpenAiChat
    }
}

pub fn decode_models_query(dialect: DialectId, query: &str) -> Result<ModelsQuery, KppError> {
    dispatch!(dialect, decode_models_query(query))?
}

pub fn encode_models(dialect: DialectId, list: &ModelList) -> Result<Vec<u8>, KppError> {
    dispatch!(dialect, encode_models(list))?
}

pub fn encode_model(dialect: DialectId, model: &ModelInfo) -> Result<Vec<u8>, KppError> {
    dispatch!(dialect, encode_model(model))?
}

pub fn decode_models(
    dialect: DialectId,
    status: u16,
    headers: &HeaderList,
    body: &[u8],
) -> Result<ModelList, KppError> {
    dispatch!(dialect, decode_models(status, headers, body))?
}

pub fn decode_model(
    dialect: DialectId,
    status: u16,
    headers: &HeaderList,
    body: &[u8],
) -> Result<ModelInfo, KppError> {
    dispatch!(dialect, decode_model(status, headers, body))?
}

/// The query for the page after `page` of a listing asked with `query`, or `None` when `page`
/// was the last or names no page after it. A Gemini listing names its next page with an opaque
/// `nextPageToken`; the other dialects continue after the last id of the page.
pub fn next_models_query(
    dialect: DialectId,
    query: &ModelsQuery,
    page: &ModelList,
) -> Option<ModelsQuery> {
    if !page.has_more {
        return None;
    }
    let cursor = match dialect {
        DialectId::Gemini | DialectId::GeminiEmbeddings => {
            crate::gemini::models::next_page_token(page)
        }
        _ => page.models.last().map(|m| m.id.clone()),
    }?;
    if query.after_id.as_deref() == Some(cursor.as_str()) {
        return None;
    }
    let mut next = query.clone();
    next.after_id = Some(cursor);
    Some(next)
}

/// Refuses an id that some dialect puts into a URL path and that no encoding keeps there.
fn one_segment(id: &str, param: &'static str) -> Result<(), KppError> {
    // A URL parser removes a `.` or `..` path segment even when it is percent-encoded
    // (WHATWG URL, "single-dot" and "double-dot" segments).
    if matches!(id, "" | "." | "..") {
        return Err(KppError::invalid_request(format!(
            "The id `{id}` can't be part of a URL; use the real id."
        ))
        .with_param(param)
        .with_status(400));
    }
    Ok(())
}

fn path_segment(model: &str) -> Result<(), KppError> {
    // A URL parser removes a `.` or `..` path segment even when it is percent-encoded
    // (WHATWG URL, "single-dot" and "double-dot" segments), so no encoding keeps them.
    if matches!(model, "." | "..") {
        return Err(KppError::invalid_request(format!(
            "The model id `{model}` can't be part of a URL; use the model's real id."
        ))
        .with_param("model")
        .with_status(400));
    }
    Ok(())
}

pub fn encode_model_request(dialect: DialectId, model: &str) -> Result<EncodedRequest, KppError> {
    path_segment(model)?;
    dispatch!(dialect, encode_model_request(model))
}

pub fn encode_models_request(
    dialect: DialectId,
    query: &ModelsQuery,
) -> Result<EncodedRequest, KppError> {
    dispatch!(dialect, encode_models_request(query))?
}

/// [`encode_model_request`] for the provider `ctx` describes, such as a Gemini provider with
/// its own models path ([`EgressCtx::with_gemini_profile`]).
pub fn encode_model_request_with(
    dialect: DialectId,
    model: &str,
    ctx: &EgressCtx,
) -> Result<EncodedRequest, KppError> {
    path_segment(model)?;
    dispatch!(dialect, encode_model_request_with(model, ctx))?
}

/// [`encode_models_request`] for the provider `ctx` describes.
pub fn encode_models_request_with(
    dialect: DialectId,
    query: &ModelsQuery,
    ctx: &EgressCtx,
) -> Result<EncodedRequest, KppError> {
    dispatch!(dialect, encode_models_request_with(query, ctx))?
}

/// The request that asks the provider how its video job `job`, made by `model`, stands.
pub fn encode_video_poll(
    dialect: DialectId,
    job: &str,
    model: &str,
    ctx: &EgressCtx,
) -> Result<EncodedRequest, KppError> {
    one_segment(job, "video_id")?;
    one_segment(model, "model")?;
    dispatch!(dialect, encode_video_poll(job, model, ctx))?
}

/// The task an image reply names while its images are still being made, for providers that
/// make images as tasks, such as QwenCloud's older Wan text-to-image models, fal's queue, whose
/// task is the path of the status or result URL to ask next, and Replicate's predictions that
/// outlast their wait. The caller asks
/// [`encode_task_poll`] until the task's answer names none, then decodes that answer.
pub fn pending_task(dialect: DialectId, kind: RequestKind, body: &[u8]) -> Option<String> {
    match (dialect, kind) {
        (DialectId::DashScope, RequestKind::Image) => crate::dashscope::images::pending_task(body),
        (DialectId::ElevenLabs, RequestKind::Image) => crate::elevenlabs::images_pending_task(body),
        (DialectId::Fal, RequestKind::Image) => crate::fal::pending_task(body),
        (DialectId::Replicate, RequestKind::Image) => crate::replicate::pending_task(body),
        _ => None,
    }
}

/// How long a caller waits at least between two calls of [`encode_task_poll`]: ElevenLabs asks
/// for two seconds between status calls of an image generation.
pub fn task_poll_gap(dialect: DialectId) -> std::time::Duration {
    match dialect {
        DialectId::ElevenLabs => crate::elevenlabs::POLL_GAP,
        _ => std::time::Duration::ZERO,
    }
}

/// The request that asks how the task [`pending_task`] named stands.
pub fn encode_task_poll(
    dialect: DialectId,
    task: &str,
    ctx: &EgressCtx,
) -> Result<EncodedRequest, KppError> {
    one_segment(task, "task_id")?;
    match dialect {
        DialectId::DashScope => dispatch!(dialect, encode_video_poll(task, "", ctx))?,
        DialectId::ElevenLabs => Ok(crate::elevenlabs::images_poll_request(task)),
        DialectId::Fal => crate::fal::poll_request(task),
        DialectId::Replicate => crate::replicate::poll_request(task),
        other => Err(KppError::unsupported_by(
            "tasks",
            other,
            "this provider answers in the same request.",
        )),
    }
}

/// Reads the provider's answer to [`encode_video_poll`].
pub fn decode_video_poll(
    dialect: DialectId,
    status: u16,
    headers: &HeaderList,
    body: &[u8],
    ctx: &EgressCtx,
) -> Result<kaeso_kpp::VideoJob, KppError> {
    dispatch!(dialect, decode_video_poll(status, headers, body, ctx))?
}

/// Whether the provider bills a video job that ended: a completed one, and at SpaceX also one it
/// made and withheld.
pub fn video_billed(dialect: DialectId, job: &kaeso_kpp::VideoJob) -> bool {
    dispatch!(dialect, video_billed(job)).unwrap_or(job.status == kaeso_kpp::VideoStatus::Completed)
}

/// What the provider says a finished video job cost, in US dollars, when its answer says.
pub fn video_cost(dialect: DialectId, job: &kaeso_kpp::VideoJob) -> Option<crate::Amount> {
    dispatch!(dialect, video_cost(job)).ok().flatten()
}

/// The request that deletes the provider's video job, or `None` when it documents no delete.
pub fn encode_video_delete(
    dialect: DialectId,
    job: &str,
    model: &str,
    ctx: &EgressCtx,
) -> Result<Option<EncodedRequest>, KppError> {
    one_segment(job, "video_id")?;
    one_segment(model, "model")?;
    dispatch!(dialect, encode_video_delete(job, model, ctx))?
}

/// The request that turns the file id a finished video job named into a link.
pub fn encode_video_file(
    dialect: DialectId,
    file: &str,
    ctx: &EgressCtx,
) -> Result<EncodedRequest, KppError> {
    one_segment(file, "video_id")?;
    dispatch!(dialect, encode_video_file(file, ctx))?
}

/// Reads the provider's answer to [`encode_video_file`]: the file's link.
pub fn decode_video_file(
    dialect: DialectId,
    status: u16,
    headers: &HeaderList,
    body: &[u8],
) -> Result<kaeso_kpp::Source, KppError> {
    dispatch!(dialect, decode_video_file(status, headers, body))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_or_model_id_no_url_keeps_is_refused_for_every_video_dialect() {
        let ctx = EgressCtx::for_kind(RequestKind::Video, kaeso_kpp::StreamMode::Off);
        for d in DialectId::ALL {
            for (job, model) in [("..", "m"), (".", "m"), ("", "m"), ("job", "..")] {
                for err in [
                    encode_video_poll(d, job, model, &ctx).err(),
                    encode_video_delete(d, job, model, &ctx).err(),
                ] {
                    let err = err.unwrap_or_else(|| panic!("{d} sent {job:?} {model:?}"));
                    assert_eq!(err.status, Some(400), "{d}");
                }
            }
            let err = encode_video_file(d, "..", &ctx).unwrap_err();
            assert_eq!(err.param.as_deref(), Some("video_id"), "{d}");
        }
        let mut remix = kaeso_kpp::VideoRequest::new("sora-2", kaeso_kpp::VideoOperation::Remix);
        remix.remix_of = Some("..".into());
        let req = Request::Video(remix);
        let err =
            encode_request(DialectId::OpenAiVideos, &req, &mut EgressCtx::new(&req)).unwrap_err();
        assert_eq!(err.param.as_deref(), Some("video_id"));
    }

    #[test]
    fn every_known_dialect_has_a_codec() {
        for d in DialectId::ALL {
            let err = decode_request(d, RequestKind::Generate, b"not json", &HeaderList::new())
                .unwrap_err();
            assert!(
                err.unsupported_feature() != Some(d.as_str()),
                "{d} has no codec"
            );
            for err in [
                decode_models_query(d, "%").unwrap_err(),
                encode_models(d, &ModelList::default())
                    .map_or_else(|e| e, |_| KppError::invalid_request("ok")),
                encode_model(d, &ModelInfo::new("m"))
                    .map_or_else(|e| e, |_| KppError::invalid_request("ok")),
                decode_models(d, 200, &HeaderList::new(), b"x").unwrap_err(),
                decode_model(d, 200, &HeaderList::new(), b"x").unwrap_err(),
            ] {
                assert!(
                    err.unsupported_feature() != Some(d.as_str()),
                    "{d} has no models codec"
                );
            }
        }
    }

    #[test]
    fn models_dialect_follows_the_apps_version_and_key_headers() {
        let anthropic = HeaderList::new().with("Anthropic-Version", "2023-06-01");
        assert_eq!(models_dialect(&anthropic), DialectId::AnthropicMessages);
        let openai = HeaderList::new().with("authorization", "Bearer x");
        assert_eq!(models_dialect(&openai), DialectId::OpenAiChat);
        assert_eq!(models_dialect(&HeaderList::new()), DialectId::OpenAiChat);
        let beta_only = HeaderList::new().with("anthropic-beta", "x");
        assert_eq!(models_dialect(&beta_only), DialectId::OpenAiChat);
        let gemini = HeaderList::new().with("X-Goog-Api-Key", "k");
        assert_eq!(models_dialect(&gemini), DialectId::Gemini);
        let both = HeaderList::new()
            .with("x-goog-api-key", "k")
            .with("authorization", "Bearer x");
        assert_eq!(models_dialect(&both), DialectId::OpenAiChat);
        let eleven = HeaderList::new().with("xi-api-key", "k");
        assert_eq!(models_dialect(&eleven), DialectId::ElevenLabs);
    }

    #[test]
    fn the_next_page_follows_the_gemini_token_or_else_the_last_id() {
        let fixture = |name: &str| {
            std::fs::read(format!(
                "{}/fixtures/gemini/models/{name}.json",
                env!("CARGO_MANIFEST_DIR")
            ))
            .unwrap()
        };
        let mut query = ModelsQuery::default();
        query.limit = Some(5);
        for d in [DialectId::Gemini, DialectId::GeminiEmbeddings] {
            let page = decode_models(
                d,
                200,
                &HeaderList::new(),
                &fixture("recorded-list-page-size-5"),
            )
            .unwrap();
            let next = next_models_query(d, &query, &page).unwrap();
            assert_eq!(
                next.after_id.as_deref(),
                Some("Chltb2RlbHMvZ2VtbWEtNC0yNmItYTRiLWl0")
            );
            assert_eq!(next.limit, Some(5));
            assert_eq!(next_models_query(d, &next, &page), None);
            let path = encode_models_request(d, &next).unwrap().path;
            assert_eq!(
                path,
                "/v1beta/models?pageSize=5&pageToken=Chltb2RlbHMvZ2VtbWEtNC0yNmItYTRiLWl0"
            );
        }
        let mut page = ModelList::new(vec![ModelInfo::new("a"), ModelInfo::new("b")]);
        assert_eq!(
            next_models_query(DialectId::OpenAiChat, &query, &page),
            None
        );
        page.has_more = true;
        let next = next_models_query(DialectId::AnthropicMessages, &query, &page).unwrap();
        assert_eq!(next.after_id.as_deref(), Some("b"));
        assert_eq!(next_models_query(DialectId::Gemini, &query, &page), None);
    }
}
