mod check;
mod convert;
pub(crate) mod error;
pub(crate) mod names;
mod plain;
pub(crate) mod profile;
mod request;
mod request_encode;
pub(crate) mod response;
mod stream;
mod stream_encode;
mod transcription;
pub(crate) mod usage_so_far;
mod wire;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_cache_counts;
#[cfg(test)]
mod tests_check;
#[cfg(test)]
mod tests_cross;
#[cfg(test)]
mod tests_deepseek;
#[cfg(test)]
mod tests_empty;
#[cfg(test)]
mod tests_error_detail;
#[cfg(test)]
mod tests_malformed;
#[cfg(test)]
mod tests_names;
#[cfg(test)]
mod tests_profile;
#[cfg(test)]
mod tests_reasoning_fields;
#[cfg(test)]
mod tests_regressions;
#[cfg(test)]
mod tests_replayed;
#[cfg(test)]
mod tests_stream;
#[cfg(test)]
mod tests_thinking;

use kaeso_kpp::{
    DialectId, GenerateRequest, KppError, ModelInfo, ModelList, ModelsQuery, Reply, Request,
    RequestKind,
};

use crate::inline_media::Media;

use crate::codec::{
    Codec, EgressCtx, EncodeCtx, EncodedError, EncodedRequest, HeaderList, StreamDecoder,
    StreamEncoder, is_forwarded_header,
};
use crate::read::Body;
use crate::wire::to_body;

pub use profile::{
    CacheCounts, ChatProfile, EndUserField, OptionDefault, OutputLimit, ReplyProfile,
    ReplyReasoning, RequestProfile, SeedField,
};

pub(crate) use convert::{PartContext, cache_control_hint, part_form};
pub(crate) use request::{
    decode_openrouter_reasoning_fields, has_empty_arrays, is_reasoning_object, message_form,
    spell_out_empty_arrays,
};

/// Whether this Chat Completions request configured reasoning through OpenRouter's `reasoning`
/// object rather than OpenAI's `reasoning_effort` field.
pub fn uses_reasoning_object(r: &GenerateRequest) -> bool {
    r.reasoning.as_ref().is_some_and(is_reasoning_object)
}

pub(crate) const DIALECT: DialectId = DialectId::OpenAiChat;

pub(crate) fn kind_feature(kind: RequestKind) -> &'static str {
    match kind {
        RequestKind::CountTokens => "token counting",
        RequestKind::Embed => "embeddings",
        _ => "this endpoint",
    }
}

pub(crate) fn output_limit_field(r: &GenerateRequest) -> &'static str {
    let sent_null = |key: &str| {
        r.extras
            .form_value(DIALECT, crate::wire::VERBATIM_FORM_KEY)
            .and_then(|fields| fields.get(key))
            .is_some()
    };
    match r.extras.form_str(DIALECT, request::FORM_MAX_TOKENS) {
        Some("max_tokens") => "max_tokens",
        Some(_) => "max_completion_tokens",
        None if r.sampling.max_output_tokens.is_none()
            && sent_null("max_tokens")
            && !sent_null("max_completion_tokens") =>
        {
            "max_tokens"
        }
        None => "max_completion_tokens",
    }
}

pub const CHAT_COMPLETIONS_PATH: &str = "/v1/chat/completions";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct OpenAiChat;

impl crate::codec::sealed::Sealed for OpenAiChat {}
impl crate::codec::sealed::Sealed for stream::ChatStreamDecoder {}
impl crate::codec::sealed::Sealed for stream_encode::ChatStreamEncoder {}

impl OpenAiChat {
    pub(crate) fn decode_checked(
        kind: RequestKind,
        body: Body<'_>,
        headers: &HeaderList,
    ) -> Result<Request, KppError> {
        request::decode_request(kind, body, headers)
    }
}

impl Codec for OpenAiChat {
    const DIALECT: DialectId = DIALECT;

    fn decode_request(
        kind: RequestKind,
        body: &[u8],
        headers: &HeaderList,
    ) -> Result<Request, KppError> {
        crate::decisions::refuse_kind(kind, Self::DIALECT)?;
        let (_, body) = crate::limits::checked(Self::DIALECT, body)?;
        Self::decode_checked(kind, body, headers)
    }

    fn encode_response(reply: &Reply, ctx: &EncodeCtx) -> Result<Vec<u8>, KppError> {
        crate::decisions::refuse_reply(reply, Self::DIALECT)?;
        response::encode_response(reply, ctx)
    }

    fn stream_encoder(ctx: &EncodeCtx) -> Box<dyn StreamEncoder> {
        Box::new(stream_encode::ChatStreamEncoder::new(ctx))
    }

    fn encode_error(err: &KppError) -> EncodedError {
        error::encode_error(err)
    }

    fn check(req: &Request, ctx: &EgressCtx) -> Result<(), KppError> {
        crate::decisions::refuse_request(req, Self::DIALECT)?;
        if let Request::Transcription(r) = req {
            return transcription::check(r);
        }
        let req = crate::adapt::for_target(req, DIALECT, ctx)?;
        check::check(&req, &ctx.origin(DIALECT), &ctx.chat_profile)
    }

    fn encode_request(req: &Request, ctx: &mut EgressCtx) -> Result<EncodedRequest, KppError> {
        crate::decisions::refuse_request(req, Self::DIALECT)?;
        if let Request::Transcription(r) = req {
            return transcription::encode(r, ctx);
        }
        let crate::adapt::Adapted {
            req,
            left_out,
            adapted,
            ..
        } = crate::adapt::for_target(req, DIALECT, ctx)?;
        ctx.left_out = left_out;
        ctx.adapted = adapted;
        check::check(&req, &ctx.origin(DIALECT), &ctx.chat_profile)?;
        let Request::Generate(generate) = req.as_ref() else {
            return Err(KppError::unsupported_by(
                kind_feature(req.kind()),
                DIALECT,
                "Chat Completions only generates responses; send token counting and embeddings requests to an API that offers them (Anthropic Messages, OpenAI Responses or OpenAI Embeddings).",
            ));
        };
        let mut media = Media::deferred();
        let wire = request_encode::encode_generate(generate, ctx, &mut media)?;
        ctx.chat_profile.refuse(generate, &wire)?;
        let body = media.finish(to_body(&wire)?)?;
        let mut headers = HeaderList::new().with("content-type", "application/json");
        if generate.extras.is_from(DIALECT) {
            for (name, value) in generate.extras.headers() {
                if is_forwarded_header(DIALECT, name) {
                    headers.push(name, value);
                }
            }
        }
        let path = match &ctx.base_path {
            Some(base) => format!("{base}/chat/completions"),
            None => crate::codec::under_api_root(ctx, ctx.chat_profile.request.path),
        };
        Ok(EncodedRequest::post_json(path, headers, body))
    }

    fn decode_response(
        status: u16,
        headers: &HeaderList,
        body: &[u8],
        ctx: &EgressCtx,
    ) -> Result<Reply, KppError> {
        let detail = ctx.chat_profile.reply.error_detail;
        if !(200..300).contains(&status) {
            return Err(error::with_detail(
                error::decode_error(status, headers, body),
                detail,
            ));
        }
        let probe = std::str::from_utf8(body).map(error::probe);
        if probe.is_ok_and(|p| p.error && !p.choices) {
            return Err(error::with_detail(error::decode_body(None, body), detail));
        }
        if ctx.kind == kaeso_kpp::RequestKind::Transcription {
            return transcription::decode(body, &ctx.origin(DIALECT));
        }
        response::decode_response(body, ctx)
    }

    fn stream_decoder(ctx: &EgressCtx) -> Box<dyn StreamDecoder> {
        Box::new(stream::ChatStreamDecoder::new(ctx))
    }

    fn decode_error(status: u16, headers: &HeaderList, body: &[u8]) -> KppError {
        error::decode_error(status, headers, body)
    }

    fn decode_provider_error(
        status: u16,
        headers: &HeaderList,
        body: &[u8],
        ctx: &EgressCtx,
    ) -> KppError {
        error::with_detail(
            error::decode_error(status, headers, body),
            ctx.chat_profile.reply.error_detail,
        )
    }

    fn decode_models_query(query: &str) -> Result<ModelsQuery, KppError> {
        crate::openai_models::decode_query(DIALECT, query)
    }

    fn encode_models(list: &ModelList) -> Result<Vec<u8>, KppError> {
        crate::openai_models::encode_models(list)
    }

    fn encode_model(model: &ModelInfo) -> Result<Vec<u8>, KppError> {
        crate::openai_models::encode_model(model)
    }

    fn decode_models(
        status: u16,
        headers: &HeaderList,
        body: &[u8],
    ) -> Result<ModelList, KppError> {
        if !(200..300).contains(&status) {
            return Err(Self::decode_error(status, headers, body));
        }
        crate::openai_models::decode_models(DIALECT, body)
    }

    fn decode_model(status: u16, headers: &HeaderList, body: &[u8]) -> Result<ModelInfo, KppError> {
        if !(200..300).contains(&status) {
            return Err(Self::decode_error(status, headers, body));
        }
        crate::openai_models::decode_model(DIALECT, body)
    }

    fn encode_model_request(model: &str) -> EncodedRequest {
        crate::openai_models::retrieve_request(model)
    }

    fn encode_models_request(query: &ModelsQuery) -> Result<EncodedRequest, KppError> {
        crate::openai_models::list_request(DIALECT, query)
    }
    fn encode_model_request_with(model: &str, ctx: &EgressCtx) -> Result<EncodedRequest, KppError> {
        Ok(crate::openai_models::retrieve_request_in(model, ctx))
    }

    fn encode_models_request_with(
        query: &ModelsQuery,
        ctx: &EgressCtx,
    ) -> Result<EncodedRequest, KppError> {
        crate::openai_models::list_request_in(DIALECT, query, ctx)
    }
}

/// Whether a Chat app asked for the running usage on every chunk, as vLLM's
/// `stream_options.continuous_usage_stats` does; without it only the last chunk carries usage.
pub(crate) fn asks_running_usage(req: Option<&kaeso_kpp::Request>) -> bool {
    matches!(
        req,
        Some(kaeso_kpp::Request::Generate(g)) if g.extras.is_from(DIALECT)
            && g.extras
                .fields
                .get("stream_options.continuous_usage_stats")
                .is_some_and(|v| v.get() == "true")
    )
}
