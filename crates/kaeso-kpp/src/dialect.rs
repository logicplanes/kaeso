use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[non_exhaustive]
pub enum DialectId {
    #[serde(rename = "anthropic_messages")]
    AnthropicMessages,
    #[serde(rename = "openai_chat")]
    OpenAiChat,
    #[serde(rename = "openai_responses")]
    OpenAiResponses,
    #[serde(rename = "openai_embeddings")]
    OpenAiEmbeddings,
    #[serde(rename = "gemini")]
    Gemini,
    #[serde(rename = "gemini_embeddings")]
    GeminiEmbeddings,
    #[serde(rename = "openai_images")]
    OpenAiImages,
    #[serde(rename = "minimax_images")]
    MinimaxImages,
    #[serde(rename = "openai_speech")]
    OpenAiSpeech,
    #[serde(rename = "openai_transcriptions")]
    OpenAiTranscriptions,
    #[serde(rename = "minimax_speech")]
    MinimaxSpeech,
    #[serde(rename = "elevenlabs")]
    ElevenLabs,
    #[serde(rename = "openai_videos")]
    OpenAiVideos,
    #[serde(rename = "xai_videos")]
    XaiVideos,
    #[serde(rename = "minimax_videos")]
    MinimaxVideos,
    #[serde(rename = "zai_videos")]
    ZaiVideos,
    #[serde(rename = "openrouter_videos")]
    OpenRouterVideos,
    #[serde(rename = "veo")]
    Veo,
    #[serde(rename = "gemini_interactions")]
    GeminiInteractions,
    #[serde(rename = "dashscope")]
    DashScope,
    #[serde(rename = "system_one")]
    SystemOne,
    #[serde(rename = "openai_decisions")]
    OpenAiDecisions,
    #[serde(rename = "gemini_decisions")]
    GeminiDecisions,
    #[serde(rename = "cohere_rerank")]
    CohereRerank,
    #[serde(rename = "voyage_rerank")]
    VoyageRerank,
    #[serde(rename = "jina_rerank")]
    JinaRerank,
    #[serde(rename = "bedrock_converse")]
    BedrockConverse,
    #[serde(rename = "fal")]
    Fal,
    #[serde(rename = "replicate")]
    Replicate,
    #[serde(rename = "deepgram")]
    Deepgram,
    #[serde(rename = "cartesia")]
    Cartesia,
    #[serde(rename = "assemblyai")]
    AssemblyAi,
}

impl DialectId {
    pub const ALL: [DialectId; 32] = [
        DialectId::AnthropicMessages,
        DialectId::OpenAiChat,
        DialectId::OpenAiResponses,
        DialectId::OpenAiEmbeddings,
        DialectId::Gemini,
        DialectId::GeminiEmbeddings,
        DialectId::OpenAiImages,
        DialectId::MinimaxImages,
        DialectId::OpenAiSpeech,
        DialectId::OpenAiTranscriptions,
        DialectId::MinimaxSpeech,
        DialectId::ElevenLabs,
        DialectId::OpenAiVideos,
        DialectId::XaiVideos,
        DialectId::MinimaxVideos,
        DialectId::ZaiVideos,
        DialectId::OpenRouterVideos,
        DialectId::Veo,
        DialectId::GeminiInteractions,
        DialectId::DashScope,
        DialectId::SystemOne,
        DialectId::OpenAiDecisions,
        DialectId::GeminiDecisions,
        DialectId::CohereRerank,
        DialectId::VoyageRerank,
        DialectId::JinaRerank,
        DialectId::BedrockConverse,
        DialectId::Fal,
        DialectId::Replicate,
        DialectId::Deepgram,
        DialectId::Cartesia,
        DialectId::AssemblyAi,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            DialectId::AnthropicMessages => "anthropic_messages",
            DialectId::OpenAiChat => "openai_chat",
            DialectId::OpenAiResponses => "openai_responses",
            DialectId::OpenAiEmbeddings => "openai_embeddings",
            DialectId::Gemini => "gemini",
            DialectId::GeminiEmbeddings => "gemini_embeddings",
            DialectId::OpenAiImages => "openai_images",
            DialectId::MinimaxImages => "minimax_images",
            DialectId::OpenAiSpeech => "openai_speech",
            DialectId::OpenAiTranscriptions => "openai_transcriptions",
            DialectId::MinimaxSpeech => "minimax_speech",
            DialectId::ElevenLabs => "elevenlabs",
            DialectId::OpenAiVideos => "openai_videos",
            DialectId::XaiVideos => "xai_videos",
            DialectId::MinimaxVideos => "minimax_videos",
            DialectId::ZaiVideos => "zai_videos",
            DialectId::OpenRouterVideos => "openrouter_videos",
            DialectId::Veo => "veo",
            DialectId::GeminiInteractions => "gemini_interactions",
            DialectId::DashScope => "dashscope",
            DialectId::SystemOne => "system_one",
            DialectId::OpenAiDecisions => "openai_decisions",
            DialectId::GeminiDecisions => "gemini_decisions",
            DialectId::CohereRerank => "cohere_rerank",
            DialectId::VoyageRerank => "voyage_rerank",
            DialectId::JinaRerank => "jina_rerank",
            DialectId::BedrockConverse => "bedrock_converse",
            DialectId::Fal => "fal",
            DialectId::Replicate => "replicate",
            DialectId::Deepgram => "deepgram",
            DialectId::Cartesia => "cartesia",
            DialectId::AssemblyAi => "assemblyai",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            DialectId::AnthropicMessages => "Anthropic Messages",
            DialectId::OpenAiChat => "OpenAI Chat Completions",
            DialectId::OpenAiResponses => "OpenAI Responses",
            DialectId::OpenAiEmbeddings => "OpenAI Embeddings",
            DialectId::Gemini => "Gemini API",
            DialectId::GeminiEmbeddings => "Gemini Embeddings",
            DialectId::OpenAiImages => "OpenAI Images",
            DialectId::MinimaxImages => "MiniMax Images",
            DialectId::OpenAiSpeech => "OpenAI Speech",
            DialectId::OpenAiTranscriptions => "OpenAI Transcriptions",
            DialectId::MinimaxSpeech => "MiniMax Speech",
            DialectId::ElevenLabs => "ElevenLabs",
            DialectId::OpenAiVideos => "OpenAI Videos",
            DialectId::XaiVideos => "SpaceX Videos",
            DialectId::MinimaxVideos => "MiniMax Videos",
            DialectId::ZaiVideos => "Z.ai Videos",
            DialectId::OpenRouterVideos => "OpenRouter Videos",
            DialectId::Veo => "Veo",
            DialectId::GeminiInteractions => "Gemini Interactions",
            DialectId::DashScope => "DashScope",
            DialectId::SystemOne => "System One",
            DialectId::OpenAiDecisions => "OpenAI Decisions",
            DialectId::GeminiDecisions => "Gemini Decisions",
            DialectId::CohereRerank => "Cohere Rerank",
            DialectId::VoyageRerank => "Voyage Rerank",
            DialectId::JinaRerank => "Jina Rerank",
            DialectId::BedrockConverse => "Amazon Bedrock Converse",
            DialectId::Fal => "fal",
            DialectId::Replicate => "Replicate",
            DialectId::Deepgram => "Deepgram",
            DialectId::Cartesia => "Cartesia",
            DialectId::AssemblyAi => "AssemblyAI",
        }
    }
}

impl fmt::Display for DialectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("unknown dialect id `{0}`")]
pub struct UnknownDialect(String);

impl UnknownDialect {
    pub fn id(&self) -> &str {
        &self.0
    }
}

impl FromStr for DialectId {
    type Err = UnknownDialect;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        DialectId::ALL
            .into_iter()
            .find(|d| d.as_str() == s)
            .ok_or_else(|| UnknownDialect(s.to_owned()))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Origin {
    pub dialect: DialectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    /// The family of the model that wrote the data, such as `claude-opus` or `deepseek-flash`,
    /// as the model catalogue names it. It decides who can verify the model's signed reasoning:
    /// any platform that serves Claude reads a Claude model's thinking signatures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
}

impl Origin {
    pub const fn new(dialect: DialectId) -> Self {
        Origin {
            dialect,
            provider: None,
            family: None,
        }
    }

    #[must_use]
    pub fn with_provider(mut self, provider: impl Into<String>) -> Self {
        self.provider = Some(provider.into());
        self
    }

    #[must_use]
    pub fn with_family(mut self, family: impl Into<String>) -> Self {
        self.family = Some(family.into());
        self
    }

    pub fn is(&self, dialect: DialectId) -> bool {
        self.dialect == dialect
    }
}

impl From<DialectId> for Origin {
    fn from(dialect: DialectId) -> Self {
        Origin::new(dialect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip_through_strings_and_serde() {
        for d in DialectId::ALL {
            assert_eq!(d.as_str().parse::<DialectId>().unwrap(), d);
            let json = serde_json::to_string(&d).unwrap();
            assert_eq!(json, format!("\"{}\"", d.as_str()));
            assert_eq!(serde_json::from_str::<DialectId>(&json).unwrap(), d);
        }
        let err = "openai".parse::<DialectId>().unwrap_err();
        assert_eq!(err.id(), "openai");
        assert_eq!(err.to_string(), "unknown dialect id `openai`");
    }

    #[test]
    fn origin_omits_missing_provider() {
        let o = Origin::new(DialectId::OpenAiChat);
        assert_eq!(
            serde_json::to_string(&o).unwrap(),
            r#"{"dialect":"openai_chat"}"#
        );
        let o = o.with_provider("openai");
        assert_eq!(
            serde_json::to_string(&o).unwrap(),
            r#"{"dialect":"openai_chat","provider":"openai"}"#
        );
    }

    #[test]
    fn origin_names_the_model_family_only_when_known() {
        let o = Origin::new(DialectId::AnthropicMessages)
            .with_provider("deepseek")
            .with_family("deepseek-flash");
        let json = serde_json::to_string(&o).unwrap();
        assert_eq!(
            json,
            r#"{"dialect":"anthropic_messages","provider":"deepseek","family":"deepseek-flash"}"#
        );
        assert_eq!(serde_json::from_str::<Origin>(&json).unwrap(), o);
        let old: Origin = serde_json::from_str(r#"{"dialect":"anthropic_messages"}"#).unwrap();
        assert_eq!(old.family, None);
    }
}
