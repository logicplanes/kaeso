#![forbid(unsafe_code)]
#![doc = include_str!("../README.md")]

mod adapt;
pub mod audio_length;
mod cloudflare;
mod codec;
pub mod continuity;
mod cost;
pub mod cross;
mod decisions;
pub mod dispatch;
mod header_names;
mod hetzner;
pub mod image_size;
mod inline_media;
mod inline_tools;
mod ionos;
mod keepalive;
pub mod limits;
mod media;
mod models;
pub mod multipart;
mod neutral;
mod openai_models;
pub mod orcarouter;
mod output_schema;
pub mod passthrough;
pub mod raw_text;
mod read;
mod scan;
pub mod sse;
mod strict_tools;
mod struct_fields;
pub mod testing;
mod tool_patterns;
mod tool_roots;
mod tool_search;
mod tool_thinking;
mod verbosity;
mod video_jobs;
mod web_search;
mod wire;
mod write;

pub mod anthropic_messages;
pub mod assemblyai;
pub mod bedrock_converse;
pub mod cartesia;
pub mod cohere_rerank;
pub mod dashscope;
pub mod deepgram;
pub mod elevenlabs;
pub mod fal;
pub mod gemini;
pub mod gemini_decisions;
pub mod gemini_embeddings;
pub mod gemini_interactions;
pub mod jina_rerank;
pub mod minimax_images;
pub mod minimax_speech;
pub mod minimax_videos;
pub mod openai_chat;
pub mod openai_decisions;
pub mod openai_embeddings;
pub mod openai_images;
pub mod openai_realtime;
pub mod openai_responses;
pub mod openai_speech;
pub mod openai_transcriptions;
pub mod openai_videos;
pub mod openrouter_videos;
pub mod replicate;
pub mod system_one;
pub mod veo;
pub mod voyage_rerank;
pub mod xai_videos;
pub mod zai_videos;

#[cfg(test)]
mod models_tests;
#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests_audio_dialects;

pub use codec::{
    Codec, EVENT_STREAM_MEDIA_TYPE, EgressCtx, EncodeCtx, EncodedError, EncodedRequest,
    ErrorReader, FORWARDED_HEADERS, HeaderList, JSON_MEDIA_TYPE, SHOULD_RETRY_HEADER,
    StreamDecoder, StreamEncoder, is_forwarded_header, parse_retry_after, should_retry,
};
pub use cost::{Amount, Cost, LocalCost, Pricer, charged};
pub use header_names::names_in_header;
pub use keepalive::HIDDEN_TEXT_PER_KEEPALIVE;
pub use passthrough::{PassthroughStep, PassthroughSummary, PassthroughTally, StreamPassthrough};
pub use tool_patterns::ToolPatterns;
pub use tool_roots::ToolSchemaRoot;
