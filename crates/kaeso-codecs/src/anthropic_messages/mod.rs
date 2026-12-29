pub mod batches;
mod blocks;
mod check;
pub(crate) mod common;
pub(crate) mod error;
mod models;
mod profile;
mod request;
pub(crate) mod response;
mod stream;
mod stream_encoder;
mod wire;

#[cfg(test)]
mod tests;

use kaeso_kpp::{
    DialectId, KppError, ModelInfo, ModelList, ModelsQuery, Reply, Request, RequestKind,
};

use crate::codec::{
    Codec, EgressCtx, EncodeCtx, EncodedError, EncodedRequest, HeaderList, StreamDecoder,
    StreamEncoder,
};
use crate::read::Body;

pub(crate) use blocks::{
    ToolChange, ToolHandle, ToolReferent, block_form, block_form_of, tool_change, tool_reference,
};
pub(crate) use profile::apply as apply_profile;
pub use profile::{FixedValue, MINIMAX_VIDEO_MEDIA_TYPES, MessagesProfile};
pub(crate) use request::decode_tool;
pub use request::{refuses_unbound_thinking, unbound_thinking_id};
pub use response::{declined_attempts, fallback_that_answered};
pub(crate) use stream::left_open;

pub const ANTHROPIC_VERSION: &str = "2023-06-01";

pub const MESSAGES_PATH: &str = "/v1/messages";

/// The `anthropic_version` that a [`MessagesProfile::raw_predict`] request carries in its
/// body, the value the platform documents for the Messages API Kaeso speaks
/// (`anthropic-version` `2023-06-01`).
pub const RAW_PREDICT_VERSION: &str = "vertex-2023-10-16";

pub const COUNT_TOKENS_PATH: &str = "/v1/messages/count_tokens";

/// The request field of Anthropic's message threads (`thread: {"type": "create"}` or
/// `{"type": "continue", "previous_message_id"}`), kept as an extras field. An `Unsupported` error
/// naming it is written as Anthropic's `thread_unsupported_request` refusal.
pub const THREAD: &str = "thread";

/// Whether a Messages request asks for a message thread: one the server keeps the conversation
/// of, or continues from an earlier reply without sending it again.
pub fn asks_for_thread(req: &kaeso_kpp::GenerateRequest) -> bool {
    req.extras
        .fields_for(common::D)
        .and_then(|fields| fields.get(THREAD))
        .is_some_and(|thread| thread.get() != "null")
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct AnthropicMessages;

impl crate::codec::sealed::Sealed for AnthropicMessages {}
impl crate::codec::sealed::Sealed for stream::Decoder {}
impl crate::codec::sealed::Sealed for stream_encoder::Encoder {}

impl AnthropicMessages {
    pub(crate) fn decode_checked(
        kind: RequestKind,
        body: Body<'_>,
        headers: &HeaderList,
    ) -> Result<Request, KppError> {
        request::decode_request(kind, body, headers)
    }
}

impl Codec for AnthropicMessages {
    const DIALECT: DialectId = DialectId::AnthropicMessages;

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
        Box::new(stream_encoder::Encoder::new(ctx))
    }

    fn encode_error(err: &KppError) -> EncodedError {
        error::encode_error(err, None)
    }

    fn encode_error_for_request(err: &KppError, request_id: &str) -> EncodedError {
        error::encode_error(err, Some(request_id))
    }

    fn check(req: &Request, ctx: &EgressCtx) -> Result<(), KppError> {
        crate::decisions::refuse_request(req, Self::DIALECT)?;
        let req = crate::adapt::for_target(req, Self::DIALECT, ctx)?;
        check::check(&req, &ctx.origin(Self::DIALECT), &ctx.messages_profile)
    }

    fn encode_request(req: &Request, ctx: &mut EgressCtx) -> Result<EncodedRequest, KppError> {
        crate::decisions::refuse_request(req, Self::DIALECT)?;
        let crate::adapt::Adapted {
            req,
            left_out,
            adapted,
            ..
        } = crate::adapt::for_target(req, Self::DIALECT, ctx)?;
        ctx.left_out = left_out;
        ctx.adapted = adapted;
        check::check(&req, &ctx.origin(Self::DIALECT), &ctx.messages_profile)?;
        request::encode_request(&req, ctx)
    }

    fn decode_response(
        status: u16,
        headers: &HeaderList,
        body: &[u8],
        ctx: &EgressCtx,
    ) -> Result<Reply, KppError> {
        response::decode_response(status, headers, body, ctx)
    }

    fn stream_decoder(ctx: &EgressCtx) -> Box<dyn StreamDecoder> {
        Box::new(stream::Decoder::new(ctx))
    }

    fn decode_error(status: u16, headers: &HeaderList, body: &[u8]) -> KppError {
        error::decode_error(status, headers, body)
    }

    fn decode_models_query(query: &str) -> Result<ModelsQuery, KppError> {
        models::decode_query(query)
    }

    fn encode_models(list: &ModelList) -> Result<Vec<u8>, KppError> {
        models::encode_models(list)
    }

    fn encode_model(model: &ModelInfo) -> Result<Vec<u8>, KppError> {
        models::encode_model(model)
    }

    fn decode_models(
        status: u16,
        headers: &HeaderList,
        body: &[u8],
    ) -> Result<ModelList, KppError> {
        if !(200..300).contains(&status) || error::is_failure_envelope(body) {
            return Err(Self::decode_error(status, headers, body));
        }
        models::decode_models(body)
    }

    fn decode_model(status: u16, headers: &HeaderList, body: &[u8]) -> Result<ModelInfo, KppError> {
        if !(200..300).contains(&status) || error::is_failure_envelope(body) {
            return Err(Self::decode_error(status, headers, body));
        }
        models::decode_model(body)
    }

    fn encode_model_request(model: &str) -> EncodedRequest {
        models::retrieve_request(model)
    }

    fn encode_models_request(query: &ModelsQuery) -> Result<EncodedRequest, KppError> {
        models::list_request(query)
    }
}
