mod answer;
pub(crate) mod assembly;
pub(crate) mod carried;
pub(crate) mod error;
pub(crate) mod for_openai;
pub(crate) mod freeform;
pub(crate) mod history;
mod input;
pub(crate) mod namespaces;
mod node;
mod overrides;
mod parts;
mod plan;
mod profile;
mod prompt;
pub(crate) mod replay;
mod request;
pub(crate) mod response;
pub(crate) mod search;
pub(crate) mod server_items;
pub(crate) mod stored;
pub(crate) mod stream;
pub(crate) mod wire;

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

const DIALECT: DialectId = DialectId::OpenAiResponses;

pub const RESPONSES_PATH: &str = "/v1/responses";

pub const INPUT_TOKENS_PATH: &str = "/v1/responses/input_tokens";

pub use answer::AnswerFilter;
pub use carried::{offers_carried_tools, sent_tools};
pub use for_openai::{
    PERSISTENT_EFFORT, apply_effort_changes, changes_effort, changes_to_persistent_effort,
    settle_persistent_effort,
};
pub use plan::{for_chatgpt_plan, without_store};
pub use profile::{InputItems, ReasoningReplay, ResponsesProfile, WebSearchTool, XAI_INPUT_ITEMS};
pub use prompt::{PromptReference, prompt_reference, without_prompt};
pub use request::prompt_cache_key;
pub use stored::{
    StoredState, has_item_reference, has_kept_reference, has_message_reference,
    has_reasoning_reference, message_reference, reasoning_reference, reference, stored_state,
};

pub(crate) use response::forget_events;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct OpenAiResponses;

impl crate::codec::sealed::Sealed for OpenAiResponses {}
impl crate::codec::sealed::Sealed for stream::Decoder {}
impl crate::codec::sealed::Sealed for stream::Encoder {}

impl OpenAiResponses {
    pub(crate) fn decode_checked(
        kind: RequestKind,
        body: Body<'_>,
        headers: &HeaderList,
    ) -> Result<Request, KppError> {
        request::decode(kind, body, headers)
    }
}

impl Codec for OpenAiResponses {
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
        response::encode(reply, ctx)
    }

    fn stream_encoder(ctx: &EncodeCtx) -> Box<dyn StreamEncoder> {
        Box::new(stream::Encoder::new(ctx))
    }

    fn encode_error(err: &KppError) -> EncodedError {
        error::encode(err)
    }

    fn check(req: &Request, ctx: &EgressCtx) -> Result<(), KppError> {
        crate::decisions::refuse_request(req, Self::DIALECT)?;
        let req = crate::adapt::for_target(req, DIALECT, ctx)?;
        request::check(&req, &ctx.origin(DIALECT))
    }

    fn encode_request(req: &Request, ctx: &mut EgressCtx) -> Result<EncodedRequest, KppError> {
        crate::decisions::refuse_request(req, Self::DIALECT)?;
        let crate::adapt::Adapted {
            req,
            left_out,
            adapted,
            search_limit,
        } = crate::adapt::for_target(req, DIALECT, ctx)?;
        ctx.left_out = left_out;
        ctx.adapted = adapted;
        request::encode(&req, ctx, search_limit)
    }

    fn decode_response(
        status: u16,
        headers: &HeaderList,
        body: &[u8],
        ctx: &EgressCtx,
    ) -> Result<Reply, KppError> {
        response::decode(status, headers, body, ctx)
    }

    fn stream_decoder(ctx: &EgressCtx) -> Box<dyn StreamDecoder> {
        Box::new(stream::Decoder::new(ctx))
    }

    fn decode_error(status: u16, headers: &HeaderList, body: &[u8]) -> KppError {
        error::decode(DIALECT, status, headers, body)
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
