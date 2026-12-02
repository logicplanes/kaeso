use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::audio::{SpeechResponse, TranscriptionResponse};
use crate::block::Block;
use crate::decision::DecideResponse;
use crate::dialect::Origin;
use crate::extras::Extras;
use crate::image::ImageResponse;
use crate::request::RequestKind;
use crate::rerank::RerankResponse;
use crate::video::VideoJob;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Reply {
    Generate(Response),
    CountTokens(CountTokensResponse),
    Embed(EmbedResponse),
    Image(ImageResponse),
    Speech(SpeechResponse),
    Transcription(TranscriptionResponse),
    Video(VideoJob),
    Decide(DecideResponse),
    Rerank(RerankResponse),
}

impl Reply {
    pub fn kind(&self) -> RequestKind {
        match self {
            Reply::Generate(_) => RequestKind::Generate,
            Reply::CountTokens(_) => RequestKind::CountTokens,
            Reply::Embed(_) => RequestKind::Embed,
            Reply::Image(_) => RequestKind::Image,
            Reply::Speech(_) => RequestKind::Speech,
            Reply::Transcription(_) => RequestKind::Transcription,
            Reply::Video(_) => RequestKind::Video,
            Reply::Decide(_) => RequestKind::Decide,
            Reply::Rerank(_) => RequestKind::Rerank,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Response {
    pub id: String,
    pub model: String,
    pub blocks: Vec<Block>,
    pub stop: StopReason,
    pub usage: Usage,
    #[serde(default, skip_serializing_if = "Extras::is_empty")]
    pub extras: Extras,
}

impl Response {
    pub fn new(id: impl Into<String>, model: impl Into<String>, blocks: Vec<Block>) -> Self {
        Response {
            id: id.into(),
            model: model.into(),
            blocks,
            ..Response::default()
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum StopReason {
    #[default]
    EndTurn,
    MaxTokens,
    StopSequence(String),
    ToolUse,
    ContentFilter,
    Refusal,
    PauseTurn,
    Other(String),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Usage {
    pub input_tokens: u64,
    #[serde(default)]
    pub cache_read_tokens: u64,
    #[serde(default)]
    pub cache_write_tokens: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write_breakdown: Option<CacheWriteBreakdown>,
    pub output_tokens: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_tokens: Option<u64>,
    /// The image tokens among `input_tokens`, for providers that count them apart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_image_tokens: Option<u64>,
    /// The image tokens among `cache_read_tokens`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_read_image_tokens: Option<u64>,
    /// The image tokens among `output_tokens`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_image_tokens: Option<u64>,
    /// The audio tokens among `input_tokens`, for providers that count them apart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_audio_tokens: Option<u64>,
    /// The audio tokens among `output_tokens`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_audio_tokens: Option<u64>,
    /// The web searches the provider ran and bills per search, such as Anthropic's server web
    /// search and OpenAI's `web_search` tool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web_searches: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw: Option<RawUsage>,
}

/// What a gateway charged for a request, which an encoder writes into the reply's usage object:
/// `cost` beside the token counts, as OpenRouter names it. A decoder never fills it, and it is not
/// part of [`Usage`]: a provider's reply does not say it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Cost {
    /// The amount in US dollars.
    pub usd: Amount,
    /// Whether a part of the request had no price, so the amount is less than the whole cost.
    #[serde(default)]
    pub partial: bool,
    /// The same amount in another currency, for readers who count in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local: Option<LocalCost>,
}

impl Cost {
    pub fn new(usd: Amount) -> Self {
        Cost {
            usd,
            partial: false,
            local: None,
        }
    }

    #[must_use]
    pub fn partial(mut self, partial: bool) -> Self {
        self.partial = partial;
        self
    }

    #[must_use]
    pub fn with_local(mut self, local: LocalCost) -> Self {
        self.local = Some(local);
        self
    }
}

/// A cost in a currency other than the US dollar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct LocalCost {
    /// The ISO 4217 code, such as `EUR`.
    pub currency: String,
    pub amount: Amount,
}

impl LocalCost {
    pub fn new(currency: impl Into<String>, amount: Amount) -> Self {
        LocalCost {
            currency: currency.into(),
            amount,
        }
    }
}

/// An amount of money as a plain decimal, such as `0.00042`: digits with an optional fraction,
/// never negative and never a float.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Amount(String);

impl Amount {
    /// `None` for anything but digits with an optional fraction of digits.
    pub fn parse(decimal: &str) -> Option<Self> {
        let (whole, fraction) = decimal.split_once('.').unwrap_or((decimal, "0"));
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        (digits(whole) && digits(fraction)).then(|| Amount(decimal.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Amount {
    type Error = String;

    fn try_from(decimal: String) -> Result<Self, Self::Error> {
        Amount::parse(&decimal).ok_or_else(|| format!("`{decimal}` is not a decimal amount"))
    }
}

impl From<Amount> for String {
    fn from(amount: Amount) -> Self {
        amount.0
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct RawUsage {
    pub origin: Origin,
    pub value: Value,
}

impl RawUsage {
    pub fn new(origin: impl Into<Origin>, value: Value) -> Self {
        RawUsage {
            origin: origin.into(),
            value,
        }
    }
}

impl Usage {
    pub fn new(input_tokens: u64, output_tokens: u64) -> Self {
        Usage {
            input_tokens,
            output_tokens,
            ..Usage::default()
        }
    }

    pub fn raw_for(&self, dialect: crate::DialectId) -> Option<&Value> {
        self.raw
            .as_ref()
            .filter(|r| r.origin.is(dialect))
            .map(|r| &r.value)
    }

    pub fn total_input_tokens(&self) -> u64 {
        self.input_tokens
            .saturating_add(self.cache_read_tokens)
            .saturating_add(self.cache_write_tokens)
    }

    pub fn total_tokens(&self) -> u64 {
        self.total_input_tokens().saturating_add(self.output_tokens)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub struct CacheWriteBreakdown {
    pub ephemeral_5m: u64,
    pub ephemeral_1h: u64,
    /// The writes OpenAI keeps for 12 hours (`prompt_cache_options.ttl: "12h"`), which it bills
    /// at 2.5 times the input price; the rest of `cache_write_tokens` is its 30-minute rate.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ephemeral_12h: u64,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

impl CacheWriteBreakdown {
    pub fn new(ephemeral_5m: u64, ephemeral_1h: u64) -> Self {
        CacheWriteBreakdown {
            ephemeral_5m,
            ephemeral_1h,
            ephemeral_12h: 0,
        }
    }

    /// OpenAI's writes kept for 12 hours, the rest of the cache writes being its 30-minute ones.
    pub fn twelve_hours(ephemeral_12h: u64) -> Self {
        CacheWriteBreakdown {
            ephemeral_5m: 0,
            ephemeral_1h: 0,
            ephemeral_12h,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct CountTokensResponse {
    pub input_tokens: u64,
    #[serde(default, skip_serializing_if = "Extras::is_empty")]
    pub extras: Extras,
}

impl CountTokensResponse {
    pub fn new(input_tokens: u64) -> Self {
        CountTokensResponse {
            input_tokens,
            extras: Extras::default(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct EmbedResponse {
    pub model: String,
    pub data: Vec<Embedding>,
    pub usage: Usage,
    #[serde(default, skip_serializing_if = "Extras::is_empty")]
    pub extras: Extras,
}

impl EmbedResponse {
    pub fn new(model: impl Into<String>, data: Vec<Embedding>) -> Self {
        EmbedResponse {
            model: model.into(),
            data,
            ..EmbedResponse::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Embedding {
    pub index: u32,
    pub vector: EmbeddingVector,
    #[serde(default, skip_serializing_if = "Extras::is_empty")]
    pub extras: Extras,
}

impl Embedding {
    pub fn new(index: u32, vector: EmbeddingVector) -> Self {
        Embedding {
            index,
            vector,
            extras: Extras::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum EmbeddingVector {
    Float(Vec<f64>),
    Base64(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_totals_add_cache_tokens_to_input() {
        let u = Usage {
            input_tokens: 10,
            cache_read_tokens: 100,
            cache_write_tokens: 5,
            output_tokens: 7,
            ..Usage::default()
        };
        assert_eq!(u.total_input_tokens(), 115);
        assert_eq!(u.total_tokens(), 122);
    }

    #[test]
    fn stop_reason_stable_form() {
        assert_eq!(
            serde_json::to_string(&StopReason::EndTurn).unwrap(),
            "\"end_turn\""
        );
        assert_eq!(
            serde_json::to_string(&StopReason::StopSequence("END".into())).unwrap(),
            r#"{"stop_sequence":"END"}"#
        );
    }
}
