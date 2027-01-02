use kaeso_kpp::RawJson;
use serde::{Deserialize, Deserializer, Serialize};

use crate::read::Piece;
use crate::wire::{Ext, StringOr};
use crate::write::Written;

#[cfg(test)]
pub(crate) const PASSTHROUGH_REQUEST_FIELDS: &[&str] = &[
    "function_call",
    "functions",
    "logit_bias",
    "logprobs",
    "metadata",
    "moderation",
    "prediction",
    "prompt_cache_key",
    "prompt_cache_options",
    "prompt_cache_retention",
    "service_tier",
    "store",
    "top_logprobs",
    "verbosity",
    "web_search_options",
];

pub(crate) fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

// Fields only some providers send, read leniently: one that writes them in another form keeps the
// usage it could always be read with, as before these fields were read at all.
fn lenient_count<'de, D>(deserializer: D) -> Result<Option<u64>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(serde_json::Value::deserialize(deserializer)?.as_u64())
}

fn lenient_cache_creation<'de, D>(deserializer: D) -> Result<Option<CacheCreationWire>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(serde_json::from_value(serde_json::Value::deserialize(deserializer)?).ok())
}

pub(crate) fn role_tag<'a>(raw: impl Into<Piece<'a>>) -> Result<Option<String>, serde_json::Error> {
    let raw: Piece<'a> = raw.into();
    #[derive(Deserialize)]
    struct Tag {
        #[serde(default)]
        role: Option<String>,
    }
    if !raw.get().trim_start().starts_with('{') {
        return Ok(None);
    }
    Ok(raw.parse::<Tag>()?.role)
}

// The decoder reads `messages` as `&RawValue` borrowed from the body, the encoder writes
// [`Written`].
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct ChatRequest<M> {
    pub(crate) model: String,
    pub(crate) messages: M,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) temperature: Option<serde_json::Number>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) top_p: Option<serde_json::Number>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) max_completion_tokens: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) max_tokens: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) stop: Option<StringOr<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) seed: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) frequency_penalty: Option<serde_json::Number>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) presence_penalty: Option<serde_json::Number>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) n: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) reasoning_effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) reasoning: Option<Ext<ReasoningParam>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) response_format: Option<RawJson>,
    #[serde(
        default,
        deserialize_with = "null_as_default",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub(crate) tools: Vec<RawJson>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) tool_choice: Option<RawJson>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) parallel_tool_calls: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) user: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) safety_identifier: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) stream: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) stream_options: Option<Ext<StreamOptions>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) modalities: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) audio: Option<Ext<AudioParam>>,
}

pub(crate) type SentRequest = ChatRequest<Vec<Written>>;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct AudioParam {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) voice: Option<RawJson>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) format: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct ReasoningParam {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) max_tokens: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) exclude: Option<bool>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct StreamOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) include_usage: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct InstructionMessage {
    pub(crate) role: String,
    pub(crate) content: StringOr<RawJson>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct UserMessage<C = RawJson> {
    pub(crate) role: String,
    pub(crate) content: StringOr<C>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct AssistantMessage {
    pub(crate) role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) content: Option<StringOr<RawJson>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) refusal: Option<String>,
    #[serde(
        default,
        deserialize_with = "null_as_default",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub(crate) tool_calls: Vec<RawJson>,
    #[serde(
        default,
        deserialize_with = "null_as_default",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub(crate) annotations: Vec<RawJson>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ToolMessage {
    pub(crate) role: String,
    pub(crate) content: StringOr<RawJson>,
    pub(crate) tool_call_id: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct TextPart {
    #[serde(rename = "type")]
    pub(crate) ty: String,
    pub(crate) text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) prompt_cache_breakpoint: Option<Ext<CacheBreakpoint>>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct RefusalPart {
    #[serde(rename = "type")]
    pub(crate) ty: String,
    pub(crate) refusal: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct ImagePart<U = Ext<ImageUrl>> {
    #[serde(rename = "type")]
    pub(crate) ty: String,
    pub(crate) image_url: U,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) prompt_cache_breakpoint: Option<Ext<CacheBreakpoint>>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct ImageUrl<S = String> {
    pub(crate) url: S,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct VideoPart<U = Ext<ImageUrl>> {
    #[serde(rename = "type")]
    pub(crate) ty: String,
    pub(crate) video_url: U,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct AudioPart<A = Ext<InputAudio>> {
    #[serde(rename = "type")]
    pub(crate) ty: String,
    pub(crate) input_audio: A,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) prompt_cache_breakpoint: Option<Ext<CacheBreakpoint>>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct InputAudio<S = String> {
    pub(crate) data: S,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) format: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct FilePart<F = Ext<FileRef>> {
    #[serde(rename = "type")]
    pub(crate) ty: String,
    pub(crate) file: F,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) prompt_cache_breakpoint: Option<Ext<CacheBreakpoint>>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct FileRef<S = String> {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) file_data: Option<S>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) file_id: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct CacheBreakpoint {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) mode: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct ToolCall {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) id: Option<String>,
    #[serde(rename = "type", default, skip_serializing_if = "String::is_empty")]
    pub(crate) ty: String,
    pub(crate) function: Ext<FunctionCall>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct FunctionCall {
    pub(crate) name: String,
    pub(crate) arguments: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct FunctionToolWire {
    #[serde(rename = "type")]
    pub(crate) ty: String,
    pub(crate) function: Ext<FunctionObject>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct FunctionObject {
    pub(crate) name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) parameters: Option<RawJson>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) strict: Option<bool>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct NamedToolChoice {
    #[serde(rename = "type")]
    pub(crate) ty: String,
    pub(crate) function: Ext<NamedFunction>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct NamedFunction {
    pub(crate) name: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct ResponseFormat {
    #[serde(rename = "type")]
    pub(crate) ty: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) json_schema: Option<Ext<JsonSchemaWire>>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct JsonSchemaWire {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) schema: Option<RawJson>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) strict: Option<bool>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(bound(deserialize = "C: Deserialize<'de>, U: Deserialize<'de>"))]
pub(crate) struct ChatResponse<C, U> {
    pub(crate) id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) object: Option<String>,
    pub(crate) model: String,
    pub(crate) choices: Vec<C>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) usage: Option<U>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Choice {
    pub(crate) index: u64,
    pub(crate) message: Ext<ResponseMessage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) finish_reason: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct ResponseMessage {
    pub(crate) role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) content: Option<StringOr<RawJson>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) refusal: Option<String>,
    #[serde(
        default,
        deserialize_with = "null_as_default",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub(crate) tool_calls: Vec<RawJson>,
    #[serde(
        default,
        deserialize_with = "null_as_default",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub(crate) annotations: Vec<RawJson>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct UsageWire {
    #[serde(default, deserialize_with = "null_as_default")]
    pub(crate) prompt_tokens: u64,
    #[serde(default, deserialize_with = "null_as_default")]
    pub(crate) completion_tokens: u64,
    #[serde(default, deserialize_with = "null_as_default")]
    pub(crate) total_tokens: u64,
    // StepFun reports cache hits beside the counts, not in `prompt_tokens_details`
    // (https://platform.stepfun.ai/docs/en/guides/developer/prompt-cache).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) cached_tokens: Option<u64>,
    #[serde(
        default,
        deserialize_with = "lenient_count",
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) cache_read_input_tokens: Option<u64>,
    #[serde(
        default,
        deserialize_with = "lenient_count",
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) cache_created_input_tokens: Option<u64>,
    #[serde(
        default,
        deserialize_with = "lenient_cache_creation",
        skip_serializing_if = "Option::is_none"
    )]
    pub(crate) cache_creation: Option<CacheCreationWire>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) prompt_tokens_details: Option<PromptTokensDetails>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) completion_tokens_details: Option<CompletionTokensDetails>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct CacheCreationWire {
    #[serde(default, deserialize_with = "null_as_default")]
    pub(crate) ephemeral_5m_input_tokens: u64,
    #[serde(default, deserialize_with = "null_as_default")]
    pub(crate) ephemeral_1h_input_tokens: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct PromptTokensDetails {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) cached_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) cache_write_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) audio_tokens: Option<u64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct CompletionTokensDetails {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) reasoning_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) audio_tokens: Option<u64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct ChunkWire {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) choices: Option<Vec<RawJson>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) usage: Option<RawJson>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct ChunkChoice {
    pub(crate) index: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) delta: Option<Ext<DeltaWire>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) finish_reason: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct DeltaWire {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) content: Option<StringOr<RawJson>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) refusal: Option<String>,
    #[serde(
        default,
        deserialize_with = "null_as_default",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub(crate) tool_calls: Vec<RawJson>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct ToolCallChunk {
    pub(crate) index: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) id: Option<String>,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub(crate) ty: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) function: Option<Ext<FunctionChunk>>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct FunctionChunk {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) arguments: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct ErrorResponse {
    pub(crate) error: Ext<ErrorBody>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct ErrorBody {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) message: Option<String>,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub(crate) ty: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) param: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) code: Option<serde_json::Value>,
}
