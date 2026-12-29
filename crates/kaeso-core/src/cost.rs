use std::borrow::Cow;

use kaeso_kpp::{RequestKind, Usage};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;

use crate::catalogue::{Fields, UnitPrice};

mod named;
mod settings;
mod unpriced;

pub use named::{Attempt, Further, answers_as, fallback_attempts, further_models};
pub use settings::{VideoSettings, image_style, video_settings};
pub use unpriced::{
    LONG_CONTEXT_TOKENS, Lacks, ProviderRun, Unpriced, cap_searches, provider_run, unpriced,
};

const MILLION: Decimal = Decimal::from_parts(1_000_000, 0, 0, false, 0);
const BILLION: Decimal = Decimal::from_parts(1_000_000_000, 0, 0, false, 0);
const TRILLION: Decimal = Decimal::from_parts(3_567_587_328, 232, 0, false, 0);
const RAW_SCALE: u32 = 12;

pub const COST_RAW_MAX: i128 = 10_i128.pow(38) - 1;

// Anthropic bills a one-hour cache write at twice the input price, and so does Claude through
// other providers: https://platform.claude.com/docs/en/about-claude/pricing
const ONE_HOUR_WRITE_FACTOR: Decimal = Decimal::from_parts(2, 0, 0, false, 0);

// OpenAI bills a cache write kept for 12 hours at 2.5 times the input price:
// https://developers.openai.com/api/docs/guides/prompt-caching
const TWELVE_HOUR_WRITE_FACTOR: Decimal = Decimal::from_parts(25, 0, 0, false, 1);

// Only the prices `cost` reads, so a copy to change allocates nothing. Tiers stay behind too:
// pass prices `prices_for_prompt` already chose for the prompt.
pub fn token_prices(prices: &Fields) -> Fields {
    Fields {
        input_price: prices.input_price,
        output_price: prices.output_price,
        cache_read_price: prices.cache_read_price,
        cache_write_price: prices.cache_write_price,
        cache_write_1h_price: prices.cache_write_1h_price,
        input_image_price: prices.input_image_price,
        output_image_price: prices.output_image_price,
        cache_read_image_price: prices.cache_read_image_price,
        input_audio_price: prices.input_audio_price,
        output_audio_price: prices.output_audio_price,
        cache_read_audio_price: prices.cache_read_audio_price,
        reasoning_price: prices.reasoning_price,
        ..Fields::default()
    }
}

pub fn one_hour_cache_write_price(prices: &Fields) -> Option<Decimal> {
    prices.cache_write_1h_price.or_else(|| {
        prices
            .input_price
            .and_then(|p| p.checked_mul(ONE_HOUR_WRITE_FACTOR))
    })
}

/// The providers whose batch API runs OpenAI's batch format, with the share of the live price a
/// batch costs: OpenAI's Batch API costs half (https://developers.openai.com/api/docs/guides/batch).
pub const BATCH_PRICES: &[(&str, u8)] = &[("openai", 50)];

/// The share of the live price `provider` charges for a batch, in percent; `None` for a provider
/// whose batches Kaeso doesn't run.
pub fn batch_percent(provider: &str) -> Option<u8> {
    BATCH_PRICES
        .iter()
        .find(|(id, _)| *id == provider)
        .map(|(_, percent)| *percent)
}

/// The providers whose Message Batches API Kaeso sends Anthropic-format batches to, with the share
/// of the live price a batch costs: Anthropic's costs half
/// (https://platform.claude.com/docs/en/build-with-claude/batch-processing#pricing).
pub const MESSAGE_BATCH_PRICES: &[(&str, u8)] = &[("anthropic", 50)];

/// The share of the live price `provider` charges for a Message Batch, in percent; `None` for a
/// provider whose Message Batches Kaeso doesn't run.
pub fn message_batch_percent(provider: &str) -> Option<u8> {
    MESSAGE_BATCH_PRICES
        .iter()
        .find(|(id, _)| *id == provider)
        .map(|(_, percent)| *percent)
}

/// `prices` with every price but a web search's at `percent` of itself, as a batch is billed:
/// Anthropic bills a batch's searches like any other
/// (https://platform.claude.com/docs/en/agents-and-tools/tool-use/web-search-tool#batch-requests),
/// and OpenAI's batch prices are its token prices.
pub fn at_share(prices: &Fields, percent: u8) -> Fields {
    at_rate(prices, Decimal::from(percent) / Decimal::from(100))
}

fn at_rate(prices: &Fields, rate: Decimal) -> Fields {
    let mut out = prices.scaled(rate);
    for (scaled, listed) in out
        .unit_prices
        .iter_mut()
        .flatten()
        .zip(prices.unit_prices.iter().flatten())
        .filter(|(_, listed)| listed.per == SEARCH)
    {
        scaled.usd = listed.usd;
    }
    out
}

const SEARCH: &str = "search";

// What the providers bill a request at when their reply says it was served another way than their
// price list assumes, as a share of the list price. Anthropic doubles the price for fast mode
// (https://platform.claude.com/docs/en/about-claude/pricing#fast-mode-pricing) and adds a tenth
// for inference in the US only (#data-residency-pricing); OpenAI bills flex at its batch price
// (https://developers.openai.com/api/docs/guides/flex-processing); Google AI Studio bills flex at
// half and priority at 1.8 times the price of every model that has them
// (https://ai.google.dev/gemini-api/docs/pricing).
const RATES: &[(&str, &str, Decimal)] = &[
    ("anthropic", "fast", Decimal::from_parts(2, 0, 0, false, 0)),
    ("anthropic", "us", Decimal::from_parts(11, 0, 0, false, 1)),
    ("openai", "flex", Decimal::from_parts(5, 0, 0, false, 1)),
    ("google", "flex", Decimal::from_parts(5, 0, 0, false, 1)),
    (
        "google",
        "priority",
        Decimal::from_parts(18, 0, 0, false, 1),
    ),
];

// The providers whose replies name every reason to bill another rate than the list price.
const NAMES_RATES: &[&str] = &["anthropic", "google", "openai"];

fn rate_of(provider: &str, says: &str) -> Option<Decimal> {
    RATES
        .iter()
        .find(|(p, s, _)| *p == provider && *s == says)
        .map(|(_, _, rate)| *rate)
}

/// The prices of a request as its provider served it: `prices` at the rates its reply names.
pub fn as_served<'a>(
    prices: Cow<'a, Fields>,
    provider: Option<&str>,
    usage: &Usage,
) -> Cow<'a, Fields> {
    let rate = usage
        .billed_as
        .iter()
        .filter_map(|says| rate_of(provider?, says))
        .fold(Decimal::ONE, |all, rate| all * rate);
    if rate == Decimal::ONE {
        return prices;
    }
    Cow::Owned(at_rate(&prices, rate))
}

/// Whether the reply says it is billed at a rate, or for something, Kaeso has no price for, such
/// as OpenAI's `priority` tier or another model's work as an advisor.
pub fn served_unpriced(provider: Option<&str>, usage: &Usage) -> bool {
    provider.is_some_and(|p| {
        NAMES_RATES.contains(&p)
            && usage
                .billed_as
                .iter()
                .any(|says| rate_of(p, says).is_none())
    })
}

/// The prices a request that asks for a dearer rate must be held at: Claude's fast mode and its
/// inference in the US only, and Gemini's `priority` tier. OpenAI's dearer tiers have no price, so a spend budget refuses them.
pub fn as_asked<'a>(
    prices: &'a Fields,
    provider: &str,
    egress: kaeso_kpp::DialectId,
    request: &kaeso_kpp::Request,
) -> Cow<'a, Fields> {
    let kaeso_kpp::Request::Generate(g) = request else {
        return Cow::Borrowed(prices);
    };
    if !g.extras.is_from(egress) {
        return Cow::Borrowed(prices);
    }
    let asks = [
        ("speed", "fast"),
        ("inference_geo", "us"),
        ("serviceTier", "priority"),
    ];
    let rate = asks
        .into_iter()
        .filter(|(field, says)| {
            g.extras
                .fields
                .get(*field)
                .and_then(|raw| raw.parse::<String>().ok())
                .is_some_and(|asked| asked == *says)
        })
        .filter_map(|(_, says)| rate_of(provider, says))
        .fold(Decimal::ONE, |all, rate| all * rate);
    if rate == Decimal::ONE {
        return Cow::Borrowed(prices);
    }
    Cow::Owned(at_rate(prices, rate))
}

// Every request is priced several times over, so a model without a tier for its prompt keeps
// its own prices instead of a copy of everything it lists.
pub fn prices_for_prompt(prices: &Fields, prompt_tokens: u64) -> Cow<'_, Fields> {
    let tier = prices
        .price_tiers
        .iter()
        .flatten()
        .filter(|t| prompt_tokens > t.context_above)
        .max_by_key(|t| t.context_above);
    let Some(tier) = tier else {
        return Cow::Borrowed(prices);
    };
    // Tiers name no audio price. Audio that costs what text does follows it into the tier: OpenAI
    // bills the entire request at its long-context rates
    // (https://developers.openai.com/api/docs/models/gpt-6.3-astra).
    let along = |audio: Option<Decimal>, text: Option<Decimal>, tier: Option<Decimal>| {
        if audio == text { tier.or(audio) } else { audio }
    };
    Cow::Owned(Fields {
        input_audio_price: along(
            prices.input_audio_price,
            prices.input_price,
            tier.input_price,
        ),
        cache_read_audio_price: along(
            prices.cache_read_audio_price,
            prices.cache_read_price,
            tier.cache_read_price,
        ),
        input_price: tier.input_price.or(prices.input_price),
        output_price: tier.output_price.or(prices.output_price),
        cache_read_price: tier.cache_read_price.or(prices.cache_read_price),
        cache_write_price: tier.cache_write_price.or(prices.cache_write_price),
        cache_write_1h_price: tier.cache_write_1h_price.or(if tier.input_price.is_some() {
            None
        } else {
            prices.cache_write_1h_price
        }),
        price_tiers: None,
        ..prices.clone()
    })
}

pub fn unpriced_model(
    prices: &Fields,
    set_by_hand: &Fields,
    kind: RequestKind,
    model: &str,
) -> Option<Unpriced> {
    let priced =
        |price: Option<Decimal>, by_hand: Option<Decimal>| by_hand.is_some() || price.is_some();
    let input = priced(prices.input_price, set_by_hand.input_price);
    let output = priced(prices.output_price, set_by_hand.output_price);
    let by_unit = set_by_hand.unit_prices.is_some()
        || prices.unit_prices.as_ref().is_some_and(|u| !u.is_empty());
    let known = match kind {
        RequestKind::Generate => input && output,
        RequestKind::Embed => input,
        RequestKind::Image => by_unit || output || prices.output_image_price.is_some(),
        RequestKind::Speech => by_unit || output || prices.output_audio_price.is_some(),
        RequestKind::Transcription => by_unit || input || prices.input_audio_price.is_some(),
        RequestKind::Decide => input,
        RequestKind::Rerank => {
            input
                || [&prices.unit_prices, &set_by_hand.unit_prices]
                    .into_iter()
                    .flatten()
                    .flatten()
                    .any(|u| u.per == "query")
        }
        _ => true,
    };
    (!known).then(|| Unpriced::new("model", model.to_owned()))
}

/// The prices of a decision: input and cache tokens only. Decision providers bill no output,
/// though some report output tokens, and a model that also generates keeps its output price
/// for generation.
#[must_use]
pub fn decision_prices(prices: &Fields) -> Fields {
    let zero = Some(Decimal::ZERO);
    Fields {
        output_price: zero,
        output_image_price: zero,
        output_audio_price: zero,
        reasoning_price: zero,
        price_tiers: prices.price_tiers.as_ref().map(|tiers| {
            tiers
                .iter()
                .map(|t| crate::catalogue::PriceTier {
                    output_price: zero,
                    ..t.clone()
                })
                .collect()
        }),
        ..prices.clone()
    }
}

pub fn cost(usage: &Usage, prices: &Fields) -> Decimal {
    if usage.passes.is_empty() {
        return cost_of_one(usage, prices);
    }
    // Each pass is billed as a call of its own, so only its own prompt decides its tier.
    usage
        .passes
        .iter()
        .map(|p| cost_of_one(&Usage::from(*p), prices))
        .fold(cost_of_one(&usage.without_passes(), prices), |sum, c| {
            sum.checked_add(c).unwrap_or(Decimal::MAX)
        })
        .normalize()
}

fn cost_of_one(usage: &Usage, prices: &Fields) -> Decimal {
    let prices = &prices_for_prompt(prices, usage.total_input_tokens());
    let one_hour = usage
        .cache_write_breakdown
        .as_ref()
        .map_or(0, |b| b.ephemeral_1h.min(usage.cache_write_tokens));
    let twelve_hours = usage.cache_write_breakdown.as_ref().map_or(0, |b| {
        b.ephemeral_12h
            .min(usage.cache_write_tokens.saturating_sub(one_hour))
    });
    // Image tokens are a share of each count, billed at the image price when the model has one.
    let image_in = usage
        .input_image_tokens
        .unwrap_or(0)
        .min(usage.input_tokens);
    let image_out = usage
        .output_image_tokens
        .unwrap_or(0)
        .min(usage.output_tokens);
    let image_cached = usage
        .cache_read_image_tokens
        .unwrap_or(0)
        .min(usage.cache_read_tokens);
    // Audio tokens are a share of each count too, billed at the audio price when there is one.
    let audio_in = usage
        .input_audio_tokens
        .unwrap_or(0)
        .min(usage.input_tokens - image_in);
    let audio_cached = usage
        .cache_read_audio_tokens
        .unwrap_or(0)
        .min(usage.cache_read_tokens - image_cached);
    let audio_out = usage
        .output_audio_tokens
        .unwrap_or(0)
        .min(usage.output_tokens - image_out);
    // Reasoning tokens are a share of the output too, billed at the reasoning price when the
    // catalogue lists one, such as Qwen Plus's thinking output.
    let reasoning = match prices.reasoning_price {
        Some(_) => usage
            .reasoning_tokens
            .unwrap_or(0)
            .min(usage.output_tokens - image_out - audio_out),
        None => 0,
    };
    let total = [
        (usage.input_tokens - image_in - audio_in, prices.input_price),
        (image_in, prices.input_image_price.or(prices.input_price)),
        (audio_in, prices.input_audio_price.or(prices.input_price)),
        (
            usage.output_tokens - image_out - audio_out - reasoning,
            prices.output_price,
        ),
        (reasoning, prices.reasoning_price),
        (image_out, prices.output_image_price.or(prices.output_price)),
        (audio_out, prices.output_audio_price.or(prices.output_price)),
        // A model that lists no cache price bills its cache tokens at the input price, which is
        // what `tokens_priced` counts on.
        (
            usage.cache_read_tokens - image_cached - audio_cached,
            prices.cache_read_price.or(prices.input_price),
        ),
        (
            image_cached,
            prices
                .cache_read_image_price
                .or(prices.cache_read_price)
                .or(prices.input_image_price)
                .or(prices.input_price),
        ),
        (
            audio_cached,
            prices
                .cache_read_audio_price
                .or(prices.cache_read_price)
                .or(prices.input_audio_price)
                .or(prices.input_price),
        ),
        (
            usage
                .cache_write_tokens
                .saturating_sub(one_hour)
                .saturating_sub(twelve_hours),
            prices.cache_write_price.or(prices.input_price),
        ),
        (one_hour, one_hour_cache_write_price(prices)),
        (
            twelve_hours,
            prices
                .input_price
                .and_then(|p| p.checked_mul(TWELVE_HOUR_WRITE_FACTOR)),
        ),
    ]
    .into_iter()
    .try_fold(Decimal::ZERO, |sum, (tokens, price)| {
        Decimal::from(tokens)
            .checked_mul(price.unwrap_or(Decimal::ZERO))
            .and_then(|c| sum.checked_add(c))
    })
    .unwrap_or(Decimal::MAX);
    (total / MILLION).normalize()
}

/// What a media request took and produced, for the prices per unit.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MediaUnits {
    pub input_images: u64,
    pub output_images: u64,
    /// The pixels of one output image, when its size is known.
    pub output_pixels: Option<u64>,
    /// The pixels of every input image together, when each image's header states its size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_pixels: Option<u64>,
    pub size: Option<String>,
    pub quality: Option<String>,
    pub resolution: Option<String>,
    /// The characters of text a request asked to speak.
    #[serde(default)]
    pub characters: u64,
    /// The length of the audio a request sent, in milliseconds.
    #[serde(default)]
    pub input_ms: u64,
    /// The length of the audio or video a request made, in milliseconds.
    #[serde(default)]
    pub output_ms: u64,
    /// The videos a request made.
    #[serde(default)]
    pub output_videos: u64,
    /// Whether made video has sound, for prices that depend on it.
    #[serde(default)]
    pub audio: Option<bool>,
    /// The audio format or transcript form, as the request names it, for the request log.
    #[serde(default)]
    pub format: Option<String>,
    /// Whether the provider rewrote the prompt at a price that doubles the price per image, as
    /// QwenCloud's Z-Image does with `prompt_extend`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub extended_prompt: bool,
    /// Whether `input_ms` is the length Kaeso read from the audio itself, because the provider
    /// reported none.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub measured: bool,
    /// Whether the request sent audio whose length neither the provider nor the file stated,
    /// so a price per second, minute or hour of it can't be applied.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub input_length_unknown: bool,
    /// The longest uploaded audio of unknown length can last, in milliseconds: what limits are
    /// charged for it, since its cost is unknown but the provider bills all of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub longest_input_ms: Option<u64>,
    /// The generation mode the request names, such as Kling's `pro`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// The image style the request names, such as Recraft's `vector_illustration`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    /// Whether the request names voices for the video's speech.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub voice_control: bool,
    /// Whether the request sends a video, as a remix or a reference does.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub input_video: bool,
    /// The video tokens the provider reports for the videos it made.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub video_tokens: u64,
    /// How long a realtime session has lasted, in milliseconds.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub session_ms: u64,
    /// The rerank queries a request is billed for: the search units its provider reports, or
    /// as many as the provider's rule counts for its documents.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub queries: u64,
    /// What another model that worked beside this one cost in US dollars, such as the one that
    /// transcribes what a realtime session hears.
    #[serde(default, skip_serializing_if = "Decimal::is_zero")]
    pub beside: Decimal,
    /// Whether another model worked beside this one that Kaeso has no price for.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub beside_unpriced: bool,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

// 4 kbit/s, below the lowest bitrate of the codecs providers take (AMR-NB 4.75 kbit/s, Opus
// 6 kbit/s), so an upload's size bounds how long it can last whatever its headers state.
const LEAST_AUDIO_BYTES_PER_SECOND: u64 = 500;
// 512 kbit/s, above any compressed audio providers take; a compressed file that states a length
// too short for its size states a wrong one.
const MOST_AUDIO_BYTES_PER_SECOND: u64 = 64_000;

// Audio sent as a link or a file id is never read, so only the provider's reply can say its
// length.
fn uploaded(source: &kaeso_kpp::Source) -> Option<&[u8]> {
    match source {
        kaeso_kpp::Source::Base64(b) => Some(&b.data),
        _ => None,
    }
}

fn ms_at(bytes: usize, per_second: u64) -> u64 {
    u64::try_from(bytes)
        .unwrap_or(u64::MAX)
        .saturating_mul(1000)
        .div_ceil(per_second)
}

fn stated_ms(bytes: &[u8]) -> Option<u64> {
    let length = kaeso_codecs::audio_length::audio_duration(bytes)?;
    Some(u64::try_from(length.as_millis()).unwrap_or(u64::MAX).max(1))
}

// Uncompressed WAV lasts at most as long as the bytes after its `data` header, at its sample rate
// and frame size. The average bytes per second is not used, since a decoder ignores it, and the
// stated data size may be short; counting to the end never holds less than a decoder plays. A
// decoder reads the first `fmt ` chunk only, so a file with several has no length here.
fn pcm_wav_ms(b: &[u8]) -> Option<u64> {
    let pcm = pcm_wav(b)?;
    Some(ms_at(b.len().saturating_sub(pcm.body), pcm.per_second))
}

// A decoder plays the stated `data` size when whole chunks of metadata, such as `LIST`, fill the
// rest of the file exactly; anything else, more samples included, keeps the count to the end.
fn pcm_wav_played_ms(b: &[u8]) -> Option<u64> {
    let pcm = pcm_wav(b)?;
    let end = pcm.body.checked_add(pcm.stated)?;
    let after = end.checked_add(pcm.stated & 1)?;
    match b.get(after..) {
        Some(rest) if pcm.stated > 0 && end < b.len() && whole_chunks(rest) => {
            Some(ms_at(pcm.stated, pcm.per_second))
        }
        _ => pcm_wav_ms(b),
    }
}

fn whole_chunks(mut rest: &[u8]) -> bool {
    while !rest.is_empty() {
        let (Some(id), Some(size)) = (rest.get(..4), rest.get(4..8)) else {
            return false;
        };
        let Ok(size) = <[u8; 4]>::try_from(size).map(u32::from_le_bytes) else {
            return false;
        };
        let Ok(size) = usize::try_from(size) else {
            return false;
        };
        // FFmpeg plays a later `data` chunk too; `wavl` and `slnt` hold or stand for samples.
        let samples = [b"data", b"wavl", b"slnt"]
            .iter()
            .any(|s| id == s.as_slice());
        if samples || !id.iter().all(|c| (0x20..=0x7e).contains(c)) {
            return false;
        }
        let Some(next) = size.checked_add(8).map(|n| n.saturating_add(size & 1)) else {
            return false;
        };
        rest = match rest.get(next..) {
            Some(tail) => tail,
            // The last chunk may leave out its pad byte.
            None if size.checked_add(8) == Some(rest.len()) => &[],
            None => return false,
        };
    }
    true
}

struct Pcm {
    per_second: u64,
    body: usize,
    stated: usize,
}

fn pcm_wav(b: &[u8]) -> Option<Pcm> {
    if !b.starts_with(b"RIFF") || b.get(8..12) != Some(b"WAVE".as_slice()) {
        return None;
    }
    let u16_at = |at: usize| -> Option<u64> {
        let bytes: [u8; 2] = b.get(at..at.checked_add(2)?)?.try_into().ok()?;
        Some(u64::from(u16::from_le_bytes(bytes)))
    };
    let u32_at = |at: usize| -> Option<u64> {
        let bytes: [u8; 4] = b.get(at..at.checked_add(4)?)?.try_into().ok()?;
        Some(u64::from(u32::from_le_bytes(bytes)))
    };
    let mut at = 12usize;
    let mut per_second = None;
    while let Some(id) = b.get(at..at.checked_add(4)?) {
        let size = usize::try_from(u32_at(at.checked_add(4)?)?).ok()?;
        let body = at.checked_add(8)?;
        match id {
            b"fmt " if per_second.is_some() => return None,
            b"fmt " => {
                // WAVE_FORMAT_EXTENSIBLE names its format in the sub-format GUID's first bytes.
                let tag = match u16_at(body)? {
                    0xFFFE => u16_at(body.checked_add(24)?)?,
                    tag => tag,
                };
                if tag != 1 && tag != 3 {
                    return None;
                }
                let channels = u16_at(body.checked_add(2)?)?;
                let rate = u32_at(body.checked_add(4)?)?;
                let align = u16_at(body.checked_add(12)?)?;
                let bits = u16_at(body.checked_add(14)?)?;
                let frame = [align, channels.saturating_mul(bits.div_ceil(8))]
                    .into_iter()
                    .filter(|n| *n > 0)
                    .min()?;
                per_second = Some(rate.checked_mul(frame).filter(|n| *n > 0)?);
            }
            b"data" => {
                return Some(Pcm {
                    per_second: per_second?,
                    body,
                    stated: size,
                });
            }
            _ => {}
        }
        at = body.checked_add(size)?.checked_add(size & 1)?;
    }
    None
}

// The length to bill uploaded audio by when the provider reports none: an uncompressed WAV's
// exact length, else the length the file states, unless that is too short for the file's size.
pub fn billed_audio_ms(audio: &kaeso_kpp::AudioInput) -> Option<u64> {
    billed_ms(&audio.source)
}

fn billed_ms(source: &kaeso_kpp::Source) -> Option<u64> {
    let bytes = uploaded(source)?;
    if let Some(ms) = pcm_wav_played_ms(bytes) {
        return (ms > 0).then_some(ms);
    }
    stated_ms(bytes).filter(|ms| *ms >= ms_at(bytes.len(), MOST_AUDIO_BYTES_PER_SECOND))
}

// The longest uploaded audio can last: an uncompressed WAV's exact length, else the longer of the
// length the file states and the length its size allows at the lowest bitrate. `None` for audio
// sent as a link or a file id.
pub fn longest_audio_ms(audio: &kaeso_kpp::AudioInput) -> Option<u64> {
    longest_ms(&audio.source)
}

fn longest_ms(source: &kaeso_kpp::Source) -> Option<u64> {
    let bytes = uploaded(source)?;
    if let Some(ms) = pcm_wav_ms(bytes) {
        return Some(ms);
    }
    let by_size = ms_at(bytes.len(), LEAST_AUDIO_BYTES_PER_SECOND);
    Some(stated_ms(bytes).map_or(by_size, |ms| ms.max(by_size)))
}

pub fn per_input_length(price: &UnitPrice) -> bool {
    price.of == "input" && matches!(price.per.as_str(), "second" | "minute" | "hour")
}

pub fn priced_by_input_length(prices: &Fields) -> bool {
    prices.unit_prices.iter().flatten().any(per_input_length)
}

// The user turns' audio; a part Kaeso can't read, such as QwenCloud's `input_audio` without
// `format`, may be audio of a length no one knows.
fn heard_sources(
    g: &kaeso_kpp::GenerateRequest,
) -> impl Iterator<Item = Option<&kaeso_kpp::Source>> {
    g.messages
        .iter()
        .filter(|m| m.role == kaeso_kpp::Role::User)
        .flat_map(|m| &m.blocks)
        .filter_map(|b| match b {
            kaeso_kpp::Block::Audio(a) => Some(Some(&a.source)),
            kaeso_kpp::Block::Unknown(_) => Some(None),
            _ => None,
        })
}

// A linked or stored image has no header here, so its pixels, and those of the request, are unknown.
pub fn input_pixels(images: &[kaeso_kpp::ImageInput]) -> Option<u64> {
    images.iter().try_fold(0u64, |sum, image| {
        let kaeso_kpp::Source::Base64(b) = &image.source else {
            return None;
        };
        let info = kaeso_codecs::image_size::image_info(&b.data)?;
        sum.checked_add(u64::from(info.width).checked_mul(u64::from(info.height))?)
    })
}

// Measured as a transcription's upload is; one part of unknown length leaves the whole unknown,
// so a cost is never that of the measurable parts alone.

pub fn units_heard(g: &kaeso_kpp::GenerateRequest) -> MediaUnits {
    let mut units = MediaUnits::default();
    let mut billed = Some(0u64);
    let mut any = false;
    for source in heard_sources(g) {
        any = true;
        billed = billed
            .zip(source.and_then(billed_ms))
            .map(|(sum, ms)| sum.saturating_add(ms));
    }
    match billed {
        _ if !any => {}
        Some(ms) => {
            units.input_ms = ms;
            units.measured = true;
        }
        None => {
            units.input_length_unknown = true;
            units.longest_input_ms = longest_heard_ms(g);
        }
    }
    units
}

pub fn longest_heard_ms(g: &kaeso_kpp::GenerateRequest) -> Option<u64> {
    heard_sources(g).try_fold(0u64, |sum, source| {
        source.and_then(longest_ms).map(|ms| sum.saturating_add(ms))
    })
}

const MS_PER_SECOND: Decimal = Decimal::from_parts(1_000, 0, 0, false, 0);
const MS_PER_MINUTE: Decimal = Decimal::from_parts(60_000, 0, 0, false, 0);
const MS_PER_HOUR: Decimal = Decimal::from_parts(3_600_000, 0, 0, false, 0);

impl MediaUnits {
    fn measured(&self) -> bool {
        self.input_images > 0
            || self.output_images > 0
            || self.characters > 0
            || self.input_ms > 0
            || self.output_ms > 0
            || self.output_videos > 0
            || self.video_tokens > 0
            || self.queries > 0
    }

    pub fn unknown_input_pixels(&self, prices: &Fields) -> bool {
        self.input_images > 0
            && self.input_pixels.is_none()
            && prices
                .unit_prices
                .iter()
                .flatten()
                .any(|u| u.per == "megapixel" && u.of == "input")
    }

    fn count(&self, per: &str, of: &str) -> Option<Decimal> {
        let ms = match of {
            "input" => self.input_ms,
            "session" => self.session_ms,
            _ => self.output_ms,
        };
        let duration = |per_unit: Decimal| (ms > 0).then(|| Decimal::from(ms) / per_unit);
        match (per, of) {
            ("image", "input") => Some(Decimal::from(self.input_images)),
            ("image", "output") => Some(Decimal::from(
                self.output_images
                    .saturating_mul(if self.extended_prompt { 2 } else { 1 }),
            )),
            ("megapixel", "input") => Some(Decimal::from(self.input_pixels?) / MILLION),
            ("megapixel", "output") => {
                let pixels = self.output_pixels?.checked_mul(self.output_images)?;
                Some(Decimal::from(pixels) / MILLION)
            }
            ("video", "output") if self.output_videos > 0 => {
                Some(Decimal::from(self.output_videos))
            }
            ("million_video_tokens", "output") if self.video_tokens > 0 => {
                Some(Decimal::from(self.video_tokens) / MILLION)
            }
            ("million_characters", "input") if self.characters > 0 => {
                Some(Decimal::from(self.characters) / MILLION)
            }
            ("query", "input") if self.queries > 0 => Some(Decimal::from(self.queries)),
            ("second", _) => duration(MS_PER_SECOND),
            ("minute", _) => duration(MS_PER_MINUTE),
            ("hour", _) => duration(MS_PER_HOUR),
            _ => None,
        }
    }

    fn condition(&self, name: &str) -> Option<&str> {
        match name {
            "size" => self.size.as_deref(),
            "quality" => self.quality.as_deref(),
            "resolution" => self.resolution.as_deref(),
            "mode" => self.mode.as_deref(),
            "style" => self.style.as_deref(),
            _ => None,
        }
    }

    // One video's length, which a price for longer clips compares with.
    fn clip_ms(&self) -> Option<u64> {
        (self.output_ms > 0).then(|| self.output_ms / self.output_videos.max(1))
    }

    /// Whether it holds nothing but what another model cost, so the request measured no media.
    pub fn only_beside(&self) -> bool {
        !self.beside.is_zero()
            && MediaUnits {
                beside: Decimal::ZERO,
                ..self.clone()
            } == MediaUnits::default()
    }

    /// The unit the request log names these units by, with what went in and what came out:
    /// images, characters of speech, milliseconds of audio, videos and their milliseconds, or
    /// rerank queries.
    pub fn logged(&self) -> (&'static str, u64, u64) {
        if self.queries > 0 {
            ("query", self.queries, 0)
        } else if self.output_videos > 0 {
            ("video", self.output_videos, self.output_ms)
        } else if self.input_images > 0 || self.output_images > 0 || self.size.is_some() {
            ("image", self.input_images, self.output_images)
        } else if self.characters > 0 {
            ("character", self.characters, self.output_ms)
        } else {
            ("millisecond", self.input_ms, self.output_ms)
        }
    }
}

enum Fit {
    Exact(usize),
    Unknown(usize),
    No,
}

fn fit(price: &UnitPrice, units: &MediaUnits) -> Fit {
    let mut named = 0;
    let mut unknown = false;
    for (name, wanted) in [
        ("size", &price.size),
        ("quality", &price.quality),
        ("resolution", &price.resolution),
        ("mode", &price.mode),
        ("style", &price.style),
    ] {
        let Some(wanted) = wanted else { continue };
        match units.condition(name) {
            Some(have) if have.eq_ignore_ascii_case(wanted) => named += 1,
            Some(_) => return Fit::No,
            None => unknown = true,
        }
    }
    if let Some(wanted) = price.audio {
        match units.audio {
            Some(have) if have == wanted => named += 1,
            _ => return Fit::No,
        }
    }
    // A request names voices and sends videos or doesn't, so these are never unknown.
    for (wanted, have) in [
        (price.voice_control, units.voice_control),
        (price.input_video, units.input_video),
    ] {
        match wanted {
            Some(wanted) if wanted == have => named += 1,
            Some(_) => return Fit::No,
            None => {}
        }
    }
    if let Some(wanted) = price.duration {
        match units.output_ms {
            0 => unknown = true,
            ms if ms.div_ceil(1000) == u64::from(wanted) => named += 1,
            _ => return Fit::No,
        }
    }
    if let Some(most) = price.max_pixels {
        match units.output_pixels {
            None => unknown = true,
            Some(pixels) if pixels <= most => named += 1,
            Some(_) => return Fit::No,
        }
    }
    if let Some(seconds) = price.duration_above {
        match units.clip_ms() {
            None => unknown = true,
            Some(ms) if ms > u64::from(seconds).saturating_mul(1000) => named += 1,
            Some(_) => return Fit::No,
        }
    }
    if unknown {
        Fit::Unknown(named)
    } else {
        Fit::Exact(named)
    }
}

// Of two prices whose conditions match as closely, the one with the narrower range: the lower
// pixel limit, or the longer clips.
fn narrower(a: &UnitPrice, b: &UnitPrice) -> bool {
    match (a.max_pixels, b.max_pixels) {
        (Some(x), Some(y)) if x != y => return x < y,
        (Some(_), None) => return true,
        _ => {}
    }
    match (a.duration_above, b.duration_above) {
        (Some(x), Some(y)) => x > y,
        (Some(_), None) => true,
        _ => false,
    }
}

/// The price per unit KPMR or an override lists for one kind of unit: the one whose
/// conditions match the request most closely, and of those the narrowest range. When the
/// request names no value for a condition, the lowest of the prices that match the rest most
/// closely applies, since a provider's default is its lowest tier.
pub fn unit_price<'a>(
    prices: &'a [UnitPrice],
    units: &MediaUnits,
    per: &str,
    of: &str,
) -> Option<&'a UnitPrice> {
    let candidates = prices.iter().filter(|p| p.per == per && p.of == of);
    let mut exact: Option<(usize, &UnitPrice)> = None;
    let mut unknown: Option<(usize, &UnitPrice)> = None;
    for p in candidates {
        match fit(p, units) {
            Fit::Exact(n)
                if exact.is_none_or(|(m, best)| n > m || (n == m && narrower(p, best))) =>
            {
                exact = Some((n, p));
            }
            // A price that matches more of what the request names, such as voices, can't be
            // undercut by one that ignores it.
            Fit::Unknown(n)
                if unknown.is_none_or(|(m, best)| n > m || (n == m && p.usd < best.usd)) =>
            {
                unknown = Some((n, p));
            }
            _ => {}
        }
    }
    exact.or(unknown).map(|(_, p)| p)
}

/// The cost of a media request's units at the model's prices per unit.
pub fn media_cost(units: &MediaUnits, prices: &Fields) -> Decimal {
    let Some(list) = prices.unit_prices.as_deref() else {
        return Decimal::ZERO;
    };
    let mut total = Decimal::ZERO;
    for per in crate::catalogue::UNITS {
        for of in crate::catalogue::SIDES {
            let (Some(count), Some(price)) =
                (units.count(per, of), unit_price(list, units, per, of))
            else {
                continue;
            };
            // Groq bills at least 10 seconds of audio a request, whatever its length.
            let count = match (price.minimum_seconds, *per) {
                (Some(min), "second" | "minute" | "hour") => {
                    let per_unit = match *per {
                        "second" => MS_PER_SECOND,
                        "minute" => MS_PER_MINUTE,
                        _ => MS_PER_HOUR,
                    };
                    let least = Decimal::from(min) * MS_PER_SECOND / per_unit;
                    count.max(least)
                }
                _ => count,
            };
            total = count
                .checked_mul(price.usd)
                .and_then(|c| total.checked_add(c))
                .unwrap_or(Decimal::MAX);
        }
    }
    total.normalize()
}

// Providers that bill a rerank per search unit of up to 100 documents, one more for each 100
// after: Cohere (https://cohere.com/pricing, "How is a search defined for Rerank pricing?"),
// Amazon Bedrock (https://docs.aws.amazon.com/bedrock/latest/userguide/rerank-pricing.html),
// OpenRouter, which counts each provider's search units
// (https://openrouter.ai/docs/api_reference/models), and Vercel's Cohere Rerank API
// (https://vercel.com/docs/ai-gateway/sdks-and-apis/cohere-rerank).
const DOCUMENTS_PER_QUERY: &[(&str, u64)] = &[
    ("amazon-bedrock", 100),
    ("cohere", 100),
    ("openrouter", 100),
    ("vercel", 100),
];

/// The rerank queries a provider bills for a request of `documents` documents, by its
/// published rule: one for every 100 documents where it says so, else one a request.
pub fn rerank_queries(provider: &str, documents: usize) -> u64 {
    let documents = u64::try_from(documents).unwrap_or(u64::MAX);
    DOCUMENTS_PER_QUERY
        .iter()
        .find(|(id, _)| *id == provider)
        .map_or(1, |(_, per)| documents.div_ceil(*per).max(1))
}

/// Whether a request's cost is known: its model has a price for everything it measured. A
/// request that measured nothing costs a known 0, and so does one whose prices are set to 0,
/// as a free model's are. One that measured tokens or units its model has no price for, such
/// as a Veo clip or the minutes a voice changer heard, has an unknown cost, which is not 0.
pub fn is_priced(usage: &Usage, prices: Option<&Fields>, media: Option<&MediaUnits>) -> bool {
    if media.is_some_and(|m| m.beside_unpriced) {
        return false;
    }
    let measured_tokens = usage.input_tokens > 0
        || usage.output_tokens > 0
        || usage.cache_read_tokens > 0
        || usage.cache_write_tokens > 0
        || usage.web_searches.is_some_and(|n| n > 0);
    // A session's length is billed only by a model priced per second of session; for any other
    // model, a session that measured nothing else costs a known 0.
    let by_session =
        prices.is_some_and(|p| p.unit_prices.iter().flatten().any(|u| u.of == "session"));
    let measured = |m: &&MediaUnits| m.measured() || (by_session && m.session_ms > 0);
    let measured_media = media.is_some_and(|m| measured(&m));
    if !measured_tokens && !measured_media {
        return true;
    }
    let Some(prices) = prices else {
        return false;
    };
    let pixels = media.is_none_or(|m| !m.unknown_input_pixels(prices));
    let units_billed = media
        .filter(measured)
        .is_some_and(|units| units_priced(units, prices));
    // A model priced by its units alone bills none of the tokens its provider reports beside
    // them, as QwenCloud's ASR models report tokens and bill seconds of audio.
    let tokens = !measured_tokens
        || tokens_priced(&tokens_left_to_price(usage, prices, media), prices)
        || (units_billed && !prices_tokens(prices));
    let media = match media.filter(measured) {
        // A provider bills a media request by one kind of unit, such as the minutes of a sound
        // effect, not also by the characters of its prompt; a token-billed model reports tokens.
        Some(units) => units_priced(units, prices) || (measured_tokens && tokens),
        None => true,
    };
    // Searches without a price leave part of what the provider bills unknown.
    let searches = usage.web_searches.is_none_or(|n| n == 0) || search_price(prices).is_some();
    tokens && media && searches && pixels
}

fn prices_tokens(prices: &Fields) -> bool {
    [
        prices.input_price,
        prices.output_price,
        prices.cache_read_price,
        prices.cache_write_price,
        prices.input_image_price,
        prices.output_image_price,
        prices.cache_read_image_price,
        prices.input_audio_price,
        prices.output_audio_price,
        prices.cache_read_audio_price,
        prices.reasoning_price,
    ]
    .iter()
    .any(Option::is_some)
        || prices.price_tiers.as_ref().is_some_and(|t| !t.is_empty())
}

// Every kind of token the request used has the price `cost` bills it at, with the same
// fallbacks: image and audio tokens at the input or output price, cache tokens at the input
// price when the model lists no cache price.
fn tokens_priced(usage: &Usage, prices: &Fields) -> bool {
    let p = prices_for_prompt(prices, usage.total_input_tokens());
    let input = p.input_price.is_some()
        || (usage
            .input_image_tokens
            .is_some_and(|t| t >= usage.input_tokens)
            && p.input_image_price.is_some())
        || (usage
            .input_audio_tokens
            .is_some_and(|t| t >= usage.input_tokens)
            && p.input_audio_price.is_some());
    let output = p.output_price.is_some()
        || (usage
            .output_image_tokens
            .is_some_and(|t| t >= usage.output_tokens)
            && p.output_image_price.is_some())
        || (usage
            .output_audio_tokens
            .is_some_and(|t| t >= usage.output_tokens)
            && p.output_audio_price.is_some());
    // A provider that prices audio apart mostly prices it apart in the cache too, so without that
    // price the cache-read price is only a guess. The base prices tell: a tier for long prompts
    // moves the text price alone.
    let cached_audio = usage.cache_read_audio_tokens.unwrap_or(0) == 0
        || p.cache_read_audio_price.is_some()
        || prices.input_audio_price.is_none()
        || prices.input_audio_price == prices.input_price;
    cached_audio
        && (usage.input_tokens == 0 || input)
        && (usage.output_tokens == 0 || output)
        && (usage.cache_read_tokens == 0 || p.cache_read_price.is_some() || p.input_price.is_some())
        && (usage.cache_write_tokens == 0
            || p.cache_write_price.is_some()
            || p.input_price.is_some())
}

// One of the units the request measured has a price, its conditions matching.
fn units_priced(units: &MediaUnits, prices: &Fields) -> bool {
    let Some(list) = prices.unit_prices.as_deref() else {
        return false;
    };
    crate::catalogue::UNITS.iter().any(|per| {
        crate::catalogue::SIDES.iter().any(|of| {
            units.count(per, of).is_some_and(|n| n > Decimal::ZERO)
                && unit_price(list, units, per, of).is_some()
        })
    })
}

// Web searches a provider bills per call, such as Anthropic's and OpenAI's, at the catalogue's
// price per search.
pub fn search_price(prices: &Fields) -> Option<Decimal> {
    prices
        .unit_prices
        .iter()
        .flatten()
        .find(|p| p.per == SEARCH)
        .map(|p| p.usd)
}

pub fn searches_cost(searches: u64, prices: &Fields) -> Decimal {
    match search_price(prices) {
        Some(usd) if searches > 0 => Decimal::from(searches)
            .checked_mul(usd)
            .unwrap_or(Decimal::MAX),
        _ => Decimal::ZERO,
    }
}

fn search_cost(usage: &Usage, prices: &Fields) -> Decimal {
    searches_cost(usage.web_searches.unwrap_or(0), prices)
}

// Providers report the video tokens they bill per million as output tokens, as Gemini Omni
// does; a model with an output price too bills them once, at the price per million video tokens.
fn tokens_left_to_price<'a>(
    usage: &'a Usage,
    prices: &Fields,
    media: Option<&MediaUnits>,
) -> Cow<'a, Usage> {
    let by_unit = media
        .filter(|m| m.video_tokens > 0)
        .filter(|m| {
            prices
                .unit_prices
                .as_deref()
                .is_some_and(|list| unit_price(list, m, "million_video_tokens", "output").is_some())
        })
        .map_or(0, |m| m.video_tokens.min(usage.output_tokens));
    if by_unit == 0 {
        return Cow::Borrowed(usage);
    }
    let mut left = usage.clone();
    left.output_tokens = left.output_tokens.saturating_sub(by_unit);
    Cow::Owned(left)
}

/// The cost of a request: its tokens, and its media units when it has any.
pub fn cost_with_media(usage: &Usage, prices: &Fields, media: Option<&MediaUnits>) -> Decimal {
    let tokens = cost(&tokens_left_to_price(usage, prices, media), prices)
        .checked_add(search_cost(usage, prices))
        .unwrap_or(Decimal::MAX);
    match media {
        Some(units) => tokens
            .checked_add(media_cost(units, prices))
            .and_then(|c| c.checked_add(units.beside))
            .unwrap_or(Decimal::MAX)
            .normalize(),
        None => tokens.normalize(),
    }
}

pub fn nano_usd(cost: Decimal) -> i64 {
    cost.checked_mul(BILLION)
        .and_then(|n| n.ceil().to_i64())
        .unwrap_or(i64::MAX)
}

pub fn from_nano(nano: i64) -> Decimal {
    (Decimal::from(nano) / BILLION).normalize()
}

pub fn cost_raw(cost: Decimal) -> Option<i128> {
    cost.checked_mul(TRILLION)
        .and_then(|n| n.round().to_i128())
        .filter(|raw| (-COST_RAW_MAX..=COST_RAW_MAX).contains(raw))
}

pub fn saturated_cost_raw(cost: Decimal) -> i128 {
    cost_raw(cost).unwrap_or(if cost.is_sign_negative() {
        -COST_RAW_MAX
    } else {
        COST_RAW_MAX
    })
}

pub fn cost_from_raw(raw: i128) -> Decimal {
    Decimal::try_from_i128_with_scale(raw, RAW_SCALE)
        .map(|d| d.normalize())
        .unwrap_or(if raw < 0 { Decimal::MIN } else { Decimal::MAX })
}

pub fn total_tokens(usage: &Usage) -> u64 {
    usage
        .input_tokens
        .saturating_add(usage.output_tokens)
        .saturating_add(usage.cache_read_tokens)
        .saturating_add(usage.cache_write_tokens)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    // Claude Haiku 5.5: https://platform.claude.com/docs/en/about-claude/pricing
    fn by_prompt_length() -> Fields {
        serde_json::from_value(serde_json::json!({
            "input_price": "0.1", "output_price": "0.5", "cache_read_price": "0.01",
            "cache_write_price": "0.125", "cache_write_1h_price": "0.2",
            "price_tiers": [{ "context_above": 100000, "input_price": "0.5", "output_price": "2.5",
                "cache_read_price": "0.05", "cache_write_price": "0.625" }],
            "unit_prices": [{ "per": "search", "of": "input", "usd": "0.01" }]
        }))
        .unwrap()
    }

    #[test]
    fn a_compaction_is_priced_by_its_own_prompt_not_with_the_reply() {
        let prices = by_prompt_length();
        let mut usage = Usage::new(23_000, 1_000);
        let reply = cost(&usage, &prices);
        assert_eq!(reply, dec!(0.0028));
        let mut pass = kaeso_kpp::Pass::default();
        pass.input_tokens = 180_000;
        pass.output_tokens = 3_500;
        usage.add_pass(pass);
        assert_eq!(cost(&usage, &prices), reply + dec!(0.09875));
        assert!(is_priced(&usage, Some(&prices), None));

        let mut on_demand = Usage::default();
        on_demand.add_pass(pass);
        assert_eq!(cost(&on_demand, &prices), dec!(0.09875));
    }

    fn says(billed_as: &[&str]) -> Usage {
        let mut usage = Usage::new(1_000, 500);
        usage.web_searches = Some(1);
        usage.billed_as = billed_as.iter().map(|s| (*s).to_owned()).collect();
        usage
    }

    #[test]
    fn a_reply_is_billed_at_the_rate_its_provider_names() {
        let prices = by_prompt_length();
        let billed = |provider: &str, billed_as: &[&str]| {
            let usage = says(billed_as);
            let prices = as_served(Cow::Borrowed(&prices), Some(provider), &usage);
            cost_with_media(&usage, &prices, None) - dec!(0.01)
        };
        let listed = dec!(0.00035);
        assert_eq!(billed("anthropic", &[]), listed);
        assert_eq!(billed("anthropic", &["fast"]), listed * dec!(2));
        assert_eq!(billed("anthropic", &["us"]), listed * dec!(1.1));
        assert_eq!(billed("anthropic", &["fast", "us"]), listed * dec!(2.2));
        assert_eq!(billed("openai", &["flex"]), listed / dec!(2));
        assert_eq!(billed("google", &["flex"]), listed / dec!(2));
        assert_eq!(billed("google", &["priority"]), listed * dec!(1.8));
        assert_eq!(
            billed("groq", &["flex"]),
            listed,
            "another provider's tiers have prices of their own"
        );
        let unpriced =
            |provider, billed_as: &[&str]| served_unpriced(Some(provider), &says(billed_as));
        assert!(unpriced("openai", &["priority"]) && unpriced("openai", &["ultrafast"]));
        assert!(unpriced("anthropic", &["fast", "advisor_message"]));
        assert!(!unpriced("openai", &["flex"]) && !unpriced("anthropic", &["fast", "us"]));
        assert!(!unpriced("groq", &["performance"]) && !unpriced("openai", &[]));
        assert!(!unpriced("google", &["flex"]) && !unpriced("google", &["priority"]));
        assert!(unpriced("google", &["a tier of tomorrow"]));
    }

    #[test]
    fn a_request_for_a_dearer_rate_is_held_at_it() {
        use kaeso_kpp::DialectId::{AnthropicMessages, OpenAiChat};
        let prices = by_prompt_length();
        let input = |body: serde_json::Value, provider: &str, egress| {
            let mut ask = serde_json::json!({
                "model": "claude-haiku-5-5", "max_tokens": 64,
                "messages": [{ "role": "user", "content": "Hi" }],
            });
            ask.as_object_mut()
                .unwrap()
                .extend(body.as_object().unwrap().clone());
            let request = kaeso_codecs::dispatch::decode_request(
                AnthropicMessages,
                RequestKind::Generate,
                &serde_json::to_vec(&ask).unwrap(),
                &kaeso_codecs::HeaderList::new(),
            )
            .unwrap();
            as_asked(&prices, provider, egress, &request)
                .input_price
                .unwrap()
        };
        let fast = serde_json::json!({ "speed": "fast" });
        let both = serde_json::json!({ "speed": "fast", "inference_geo": "us" });
        let a = AnthropicMessages;
        assert_eq!(input(serde_json::json!({}), "anthropic", a), dec!(0.1));
        assert_eq!(input(fast.clone(), "anthropic", a), dec!(0.2));
        assert_eq!(input(both, "anthropic", a), dec!(0.22));
        assert_eq!(input(fast.clone(), "zai", a), dec!(0.1));
        assert_eq!(input(fast, "anthropic", OpenAiChat), dec!(0.1));
    }

    #[test]
    fn a_gemini_reply_costs_what_the_tier_it_was_served_at_costs() {
        use kaeso_codecs::{EgressCtx, HeaderList, dispatch};
        use kaeso_kpp::{DialectId::Gemini, Reply, StreamMode};
        // Gemini Helium: https://ai.google.dev/gemini-api/docs/pricing#gemini-helium
        let helium = Fields {
            input_price: Some(dec!(1.5)),
            output_price: Some(dec!(7.5)),
            ..Fields::default()
        };
        let served = |tier: &str| {
            let body = serde_json::json!({
                "candidates": [{ "content": { "role": "model", "parts": [{ "text": "Hi" }] }, "finishReason": "STOP" }],
                "usageMetadata": { "promptTokenCount": 1_000_000, "candidatesTokenCount": 100_000, "serviceTier": tier },
                "modelVersion": "gemini-helium", "responseId": "r",
            });
            let ctx =
                EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off).with_provider("google");
            let reply = dispatch::decode_response(
                Gemini,
                200,
                &HeaderList::new(),
                &serde_json::to_vec(&body).unwrap(),
                &ctx,
            )
            .unwrap();
            let Reply::Generate(r) = reply else {
                panic!("{reply:?}")
            };
            assert!(!served_unpriced(Some("google"), &r.usage), "{tier}");
            cost(
                &r.usage,
                &as_served(Cow::Borrowed(&helium), Some("google"), &r.usage),
            )
        };
        assert_eq!(served("standard"), dec!(2.25));
        assert_eq!(served("unspecified"), dec!(2.25));
        assert_eq!(served("flex"), dec!(1.125));
        assert_eq!(served("priority"), dec!(4.05));

        let held = |tier: serde_json::Value| {
            let body = serde_json::json!({ "contents": [{ "role": "user", "parts": [{ "text": "Hi" }] }], "serviceTier": tier });
            let request = dispatch::decode_request(
                Gemini,
                RequestKind::Generate,
                &serde_json::to_vec(&body).unwrap(),
                &HeaderList::new(),
            )
            .unwrap();
            as_asked(&helium, "google", Gemini, &request)
                .input_price
                .unwrap()
        };
        assert_eq!(held("priority".into()), dec!(2.7));
        assert_eq!(
            held("flex".into()),
            dec!(1.5),
            "it may be served at the standard price"
        );
        assert_eq!(held(serde_json::Value::Null), dec!(1.5));
    }

    #[test]
    fn a_model_is_unpriced_without_a_price_and_a_price_of_zero_is_free() {
        let prices = |input_price: Option<Decimal>, output_price: Option<Decimal>| Fields {
            input_price,
            output_price,
            ..Fields::default()
        };
        let none = Fields::default();
        let generate = RequestKind::Generate;
        let priced = prices(Some(dec!(1)), Some(dec!(2)));
        assert_eq!(unpriced_model(&priced, &none, generate, "m"), None);
        for unpriced in [prices(None, Some(dec!(2))), prices(Some(dec!(1)), None)] {
            let u = unpriced_model(&unpriced, &none, generate, "gpt-x").unwrap();
            assert_eq!((u.param, u.feature.as_str()), ("model", "gpt-x"));
        }
        let free = prices(Some(dec!(0)), Some(dec!(0)));
        for free in [
            free.clone(),
            prices(Some(dec!(0)), Some(dec!(2))),
            prices(Some(dec!(1)), Some(dec!(0))),
        ] {
            assert_eq!(unpriced_model(&free, &none, generate, "m"), None);
        }
        assert_eq!(
            unpriced_model(&none, &free, generate, "m"),
            None,
            "an admin made it free"
        );
        let media = |f: Fields, kind: RequestKind| unpriced_model(&f, &none, kind, "m");
        let zero = Some(dec!(0));
        for (f, kind) in [
            (
                Fields {
                    output_image_price: zero,
                    ..Fields::default()
                },
                RequestKind::Image,
            ),
            (
                Fields {
                    output_audio_price: zero,
                    ..Fields::default()
                },
                RequestKind::Speech,
            ),
            (
                Fields {
                    input_audio_price: zero,
                    ..Fields::default()
                },
                RequestKind::Transcription,
            ),
        ] {
            assert_eq!(media(f, kind), None, "{kind:?}");
            assert!(media(Fields::default(), kind).is_some(), "{kind:?}");
        }
        let embed = prices(Some(dec!(1)), None);
        assert_eq!(unpriced_model(&embed, &none, RequestKind::Embed, "m"), None);
        assert!(unpriced_model(&none, &none, RequestKind::Embed, "m").is_some());
        assert_eq!(
            unpriced_model(&none, &none, RequestKind::CountTokens, "m"),
            None
        );
        let decide = prices(Some(dec!(0.042)), Some(dec!(0)));
        assert_eq!(
            unpriced_model(&decide, &none, RequestKind::Decide, "m"),
            None
        );
        assert!(unpriced_model(&none, &none, RequestKind::Decide, "m").is_some());
        // Rerank models bill the tokens they read, like embeddings.
        assert_eq!(
            unpriced_model(&decide, &none, RequestKind::Rerank, "m"),
            None
        );
        assert!(unpriced_model(&none, &none, RequestKind::Rerank, "m").is_some());
        let per_query = Fields {
            unit_prices: Some(vec![query_price(dec!(0.002))]),
            ..Fields::default()
        };
        assert_eq!(
            unpriced_model(&per_query, &none, RequestKind::Rerank, "m"),
            None,
            "a reranker priced per query has a price"
        );
        assert_eq!(
            unpriced_model(&none, &per_query, RequestKind::Rerank, "m"),
            None
        );
        let per_search = Fields {
            unit_prices: Some(vec![UnitPrice {
                per: "search".into(),
                ..query_price(dec!(0.002))
            }]),
            ..Fields::default()
        };
        assert!(
            unpriced_model(&per_search, &none, RequestKind::Rerank, "m").is_some(),
            "a web search is no rerank query"
        );
    }

    fn query_price(usd: Decimal) -> UnitPrice {
        UnitPrice {
            per: "query".into(),
            of: "input".into(),
            usd,
            ..UnitPrice::default()
        }
    }

    #[test]
    fn rerank_queries_follow_each_providers_published_rule() {
        // Cohere: "one query with up to 100 documents"; Amazon Bedrock: "if a request contains
        // 350 documents, it will be treated as 4 queries".
        for provider in ["cohere", "amazon-bedrock", "openrouter", "vercel"] {
            assert_eq!(rerank_queries(provider, 1), 1, "{provider}");
            assert_eq!(rerank_queries(provider, 100), 1, "{provider}");
            assert_eq!(rerank_queries(provider, 101), 2, "{provider}");
            assert_eq!(rerank_queries(provider, 350), 4, "{provider}");
        }
        // Voyage AI and Jina AI bill tokens and publish no rule for queries.
        for provider in ["voyage", "jina", "deepinfra"] {
            assert_eq!(rerank_queries(provider, 350), 1, "{provider}");
        }
        assert_eq!(rerank_queries("cohere", 0), 1);
        assert_eq!(rerank_queries("cohere", usize::MAX), u64::MAX.div_ceil(100));
    }

    #[test]
    fn a_rerank_costs_its_queries_at_the_price_per_query_and_its_tokens_at_theirs() {
        let per_query = Fields {
            unit_prices: Some(vec![query_price(dec!(0.002))]),
            ..Fields::default()
        };
        let searches = MediaUnits {
            queries: 2,
            ..MediaUnits::default()
        };
        let none = Usage::default();
        assert_eq!(
            cost_with_media(&none, &per_query, Some(&searches)),
            dec!(0.004)
        );
        assert!(is_priced(&none, Some(&per_query), Some(&searches)));
        assert_eq!(searches.logged(), ("query", 2, 0));
        assert!(
            !is_priced(&none, Some(&Fields::default()), Some(&searches)),
            "queries without a price leave the cost unknown, not 0"
        );
        let tokens = Usage::new(1_000_000, 0);
        let both = Fields {
            input_price: Some(dec!(0.05)),
            ..per_query.clone()
        };
        assert_eq!(
            cost_with_media(&tokens, &both, Some(&searches)),
            dec!(0.054),
            "a model priced both ways bills both"
        );
        assert!(is_priced(&tokens, Some(&both), Some(&searches)));
        let by_tokens = Fields {
            input_price: Some(dec!(0.05)),
            ..Fields::default()
        };
        assert_eq!(
            cost_with_media(&tokens, &by_tokens, Some(&searches)),
            dec!(0.05)
        );
        assert!(
            is_priced(&tokens, Some(&by_tokens), Some(&searches)),
            "a reranker priced by tokens bills its tokens alone"
        );
        let stored: MediaUnits = serde_json::from_str(r#"{"input_images": 0, "output_images": 0, "output_pixels": null, "size": null, "quality": null, "resolution": null}"#).unwrap();
        assert_eq!(
            stored.queries, 0,
            "units stored before queries were counted"
        );
    }

    #[test]
    fn web_searches_cost_the_price_per_search_and_leave_the_cost_partial_without_one() {
        let mut prices = Fields {
            input_price: Some(dec!(3)),
            output_price: Some(dec!(15)),
            ..Fields::default()
        };
        let mut usage = Usage::new(1_000_000, 0);
        usage.web_searches = Some(3);
        assert_eq!(cost_with_media(&usage, &prices, None), dec!(3));
        assert!(
            !is_priced(&usage, Some(&prices), None),
            "the searches are unpriced"
        );
        prices.unit_prices = Some(vec![crate::catalogue::UnitPrice {
            per: "search".into(),
            of: "input".into(),
            usd: dec!(0.01),
            ..crate::catalogue::UnitPrice::default()
        }]);
        assert_eq!(cost_with_media(&usage, &prices, None), dec!(3.03));
        assert!(is_priced(&usage, Some(&prices), None));
        usage.web_searches = None;
        assert_eq!(cost_with_media(&usage, &prices, None), dec!(3));
        let anthropic: crate::providers::ProviderRef =
            crate::provider::provider("anthropic").unwrap().into();
        assert_eq!(
            prices.validate(&anthropic),
            Ok(()),
            "`search` is a unit an override may set"
        );
    }

    #[test]
    fn a_number_of_searches_costs_the_price_per_search_and_nothing_without_one() {
        let mut prices = Fields {
            input_price: Some(dec!(3)),
            ..Fields::default()
        };
        assert_eq!(search_price(&prices), None);
        assert_eq!(searches_cost(5, &prices), Decimal::ZERO);
        prices.unit_prices = Some(vec![crate::catalogue::UnitPrice {
            per: "search".into(),
            of: "input".into(),
            usd: dec!(0.01),
            ..crate::catalogue::UnitPrice::default()
        }]);
        assert_eq!(search_price(&prices), Some(dec!(0.01)));
        assert_eq!(searches_cost(0, &prices), Decimal::ZERO);
        assert_eq!(searches_cost(5, &prices), dec!(0.05));
        let mut usage = Usage::new(0, 0);
        usage.web_searches = Some(5);
        assert_eq!(
            cost_with_media(&usage, &prices, None),
            searches_cost(5, &prices),
            "a request settles at what its reservation held for as many searches"
        );
        assert_eq!(
            searches_cost(u64::MAX, &prices),
            dec!(184467440737095516.15)
        );
    }

    #[test]
    fn cache_tokens_of_a_model_without_cache_prices_cost_its_input_price() {
        let prices = Fields {
            input_price: Some(dec!(1)),
            output_price: Some(dec!(2)),
            ..Fields::default()
        };
        let mut usage = Usage::new(100_000, 0);
        usage.cache_read_tokens = 900_000;
        usage.cache_write_tokens = 500_000;
        assert!(is_priced(&usage, Some(&prices), None));
        assert_eq!(cost(&usage, &prices), dec!(1.5));
        let listed = Fields {
            cache_read_price: Some(dec!(0.1)),
            cache_write_price: Some(dec!(1.25)),
            ..prices.clone()
        };
        assert_eq!(cost(&usage, &listed), dec!(0.815));
        let images = Fields {
            input_image_price: Some(dec!(3)),
            ..prices
        };
        let mut cached_images = Usage::new(0, 0);
        cached_images.cache_read_tokens = 1_000_000;
        cached_images.cache_read_image_tokens = Some(1_000_000);
        assert_eq!(cost(&cached_images, &images), dec!(3));
    }

    #[test]
    fn reasoning_tokens_cost_the_reasoning_price_when_the_catalogue_lists_one() {
        let prices = Fields {
            input_price: Some(dec!(0.4)),
            output_price: Some(dec!(1.2)),
            ..Fields::default()
        };
        let mut usage = Usage::new(0, 3_000_000);
        usage.reasoning_tokens = Some(1_000_000);
        assert_eq!(
            cost(&usage, &prices),
            dec!(3.6),
            "the output price without one"
        );
        let qwen_plus = Fields {
            reasoning_price: Some(dec!(4)),
            ..prices.clone()
        };
        assert_eq!(cost(&usage, &qwen_plus), dec!(6.4), "2M at 1.2, 1M at 4");
        usage.reasoning_tokens = Some(9_000_000);
        assert_eq!(
            cost(&usage, &qwen_plus),
            dec!(12),
            "never more than the output"
        );
        usage.output_audio_tokens = Some(1_000_000);
        assert_eq!(
            cost(&usage, &qwen_plus),
            dec!(9.2),
            "audio first, at the output price, then reasoning"
        );
        let decision = decision_prices(&qwen_plus);
        assert_eq!(cost(&usage, &decision), Decimal::ZERO);
    }

    #[test]
    fn a_decision_costs_its_input_and_cache_tokens_and_never_its_output() {
        let mut prices = Fields {
            input_price: Some(dec!(0.1)),
            output_price: Some(dec!(0.5)),
            cache_read_price: Some(dec!(0.01)),
            cache_write_price: Some(dec!(0.125)),
            ..Fields::default()
        };
        prices.price_tiers = Some(vec![crate::catalogue::PriceTier {
            context_above: 272_000,
            input_price: Some(dec!(0.2)),
            output_price: Some(dec!(0.75)),
            ..crate::catalogue::PriceTier::default()
        }]);
        let mut u = Usage::default();
        u.input_tokens = 100_000;
        u.output_tokens = 3;
        u.cache_read_tokens = 100_000;
        let decided = decision_prices(&prices);
        assert_eq!(cost(&u, &decided), dec!(0.011));
        assert!(cost(&u, &prices) > dec!(0.011));
        assert_eq!(decided.price_tiers.unwrap()[0].output_price, Some(dec!(0)));
    }

    #[test]
    fn costs_are_per_million_tokens_and_round_up_to_nano_dollars() {
        let mut u = Usage::default();
        u.input_tokens = 1_000;
        u.output_tokens = 500;
        u.cache_read_tokens = 10_000;
        u.cache_write_tokens = 2_000;
        u.reasoning_tokens = Some(300);
        let prices = Fields {
            input_price: Some(dec!(3)),
            output_price: Some(dec!(15)),
            cache_read_price: Some(dec!(0.3)),
            cache_write_price: Some(dec!(3.75)),
            ..Fields::default()
        };
        assert_eq!(cost(&u, &prices), dec!(0.021));
        assert_eq!(nano_usd(dec!(0.021)), 21_000_000);
        assert_eq!(nano_usd(dec!(0.0000000001)), 1, "rounded up");
        assert_eq!(from_nano(21_000_000), dec!(0.021));
        assert_eq!(total_tokens(&u), 13_500);
        assert_eq!(cost(&u, &Fields::default()), Decimal::ZERO);
        let huge = Fields {
            input_price: Some(Decimal::MAX),
            output_price: Some(Decimal::MAX),
            ..Fields::default()
        };
        assert_eq!(cost(&u, &huge), (Decimal::MAX / MILLION).normalize());
        assert_eq!(nano_usd(Decimal::MAX), i64::MAX);
    }

    #[test]
    fn raw_costs_have_twelve_decimals_and_stay_within_the_column() {
        assert_eq!(TRILLION, Decimal::from(1_000_000_000_000_i64));
        assert_eq!(cost_raw(dec!(0.021)), Some(21_000_000_000));
        assert_eq!(cost_raw(dec!(0.0000000000005)), Some(0));
        assert_eq!(cost_from_raw(21_000_000_000), dec!(0.021));
        assert_eq!(
            cost_from_raw(cost_raw(dec!(123.456789012345)).unwrap()),
            dec!(123.456789012345)
        );
        assert_eq!(cost_raw(Decimal::MAX), None);
        assert_eq!(saturated_cost_raw(Decimal::MAX), COST_RAW_MAX);
        assert_eq!(saturated_cost_raw(Decimal::MIN), -COST_RAW_MAX);
        let largest = Decimal::MAX / TRILLION;
        assert!(cost_raw(largest).is_some_and(|r| r > 0 && r <= COST_RAW_MAX));
        assert_eq!(cost_from_raw(COST_RAW_MAX), Decimal::MAX);
        assert_eq!(cost_from_raw(-COST_RAW_MAX), Decimal::MIN);
        assert_eq!(cost_from_raw(i128::MAX), Decimal::MAX);
    }

    #[test]
    fn one_hour_cache_writes_cost_their_own_price() {
        let prices = Fields {
            input_price: Some(dec!(3)),
            output_price: Some(dec!(15)),
            cache_read_price: Some(dec!(0.3)),
            cache_write_price: Some(dec!(3.75)),
            cache_write_1h_price: Some(dec!(7)),
            ..Fields::default()
        };
        let mut u = Usage::default();
        u.cache_write_tokens = 3_000_000;
        assert_eq!(cost(&u, &prices), dec!(11.25));
        u.cache_write_breakdown = Some(kaeso_kpp::CacheWriteBreakdown::new(1_000_000, 2_000_000));
        assert_eq!(cost(&u, &prices), dec!(17.75));
        u.cache_write_breakdown = Some(kaeso_kpp::CacheWriteBreakdown::new(0, 9_000_000));
        assert_eq!(cost(&u, &prices), dec!(21));
    }

    #[test]
    fn twelve_hour_cache_writes_cost_two_and_a_half_times_the_input_price() {
        let prices = Fields {
            input_price: Some(dec!(2)),
            output_price: Some(dec!(10)),
            cache_read_price: Some(dec!(0.2)),
            cache_write_price: Some(dec!(2.5)),
            ..Fields::default()
        };
        let mut u = Usage::default();
        u.cache_write_tokens = 7_000_000;
        u.cache_write_breakdown = Some(kaeso_kpp::CacheWriteBreakdown::twelve_hours(4_000_000));
        assert_eq!(cost(&u, &prices), dec!(27.5), "3M at 2.5, 4M at 5");
        u.cache_write_breakdown = Some(kaeso_kpp::CacheWriteBreakdown::twelve_hours(9_000_000));
        assert_eq!(cost(&u, &prices), dec!(35), "never more than the writes");
    }

    #[test]
    fn the_one_hour_write_price_is_kpmrs_or_an_overrides_else_twice_the_input_price() {
        let kpmr = Fields {
            input_price: Some(dec!(3)),
            cache_write_price: Some(dec!(3.75)),
            cache_write_1h_price: Some(dec!(6.5)),
            ..Fields::default()
        };
        assert_eq!(one_hour_cache_write_price(&kpmr), Some(dec!(6.5)));
        let overridden = Fields {
            cache_write_1h_price: Some(dec!(9)),
            ..Fields::default()
        }
        .over(&kpmr);
        assert_eq!(one_hour_cache_write_price(&overridden), Some(dec!(9)));
        let unlisted = Fields {
            cache_write_1h_price: None,
            ..kpmr.clone()
        };
        assert_eq!(one_hour_cache_write_price(&unlisted), Some(dec!(6)));
        let mut u = Usage::default();
        u.cache_write_tokens = 1_000_000;
        u.cache_write_breakdown = Some(kaeso_kpp::CacheWriteBreakdown::new(0, 1_000_000));
        assert_eq!(cost(&u, &unlisted), dec!(6));
        let unpriced_input = Fields {
            cache_write_price: Some(dec!(3.75)),
            ..Fields::default()
        };
        assert_eq!(one_hour_cache_write_price(&unpriced_input), None);
    }

    #[test]
    fn a_batch_costs_its_share_of_every_price() {
        assert_eq!(batch_percent("openai"), Some(50));
        assert_eq!(batch_percent("anthropic"), None);
        let mut prices = tiered();
        prices.unit_prices = Some(vec![UnitPrice {
            usd: dec!(0.01),
            ..UnitPrice::default()
        }]);
        let half = at_share(&prices, 50);
        assert_eq!(
            (
                half.input_price,
                half.output_price,
                half.cache_read_price,
                half.cache_write_1h_price
            ),
            (
                Some(dec!(5)),
                Some(dec!(25)),
                Some(dec!(0.5)),
                Some(dec!(10))
            )
        );
        let tier = &half.price_tiers.as_ref().unwrap()[0];
        assert_eq!(
            (tier.input_price, tier.cache_read_price),
            (Some(dec!(10)), None)
        );
        assert_eq!(half.unit_prices.as_ref().unwrap()[0].usd, dec!(0.005));
        let usage = Usage::new(1_000_000, 1_000_000);
        assert_eq!(cost(&usage, &half), cost(&usage, &prices) / dec!(2));
        prices.reasoning_price = Some(dec!(80));
        let half = at_share(&prices, 50);
        assert_eq!(half.reasoning_price, Some(dec!(40)));
        let mut thinking = Usage::new(1_000_000, 1_000_000);
        thinking.reasoning_tokens = Some(400_000);
        assert_eq!(cost(&thinking, &half), cost(&thinking, &prices) / dec!(2));
    }

    fn tiered() -> Fields {
        Fields {
            input_price: Some(dec!(10)),
            output_price: Some(dec!(50)),
            cache_read_price: Some(dec!(1)),
            cache_write_price: Some(dec!(12.5)),
            cache_write_1h_price: Some(dec!(20)),
            price_tiers: Some(vec![
                crate::catalogue::PriceTier {
                    context_above: 272_000,
                    input_price: Some(dec!(20)),
                    output_price: Some(dec!(75)),
                    cache_read_price: None,
                    cache_write_price: Some(dec!(25)),
                    cache_write_1h_price: None,
                },
                crate::catalogue::PriceTier {
                    context_above: 512_000,
                    output_price: Some(dec!(90)),
                    ..crate::catalogue::PriceTier::default()
                },
            ]),
            ..Fields::default()
        }
    }

    #[test]
    fn a_prompt_longer_than_a_tier_pays_that_tiers_prices() {
        let prices = tiered();
        let at = prices_for_prompt(&prices, 272_000);
        assert_eq!(
            *at, prices,
            "a prompt of exactly 272,000 tokens is not above it"
        );
        assert!(
            matches!(at, Cow::Borrowed(_)),
            "a prompt below every tier keeps the model's own prices, not a copy"
        );
        let below = prices_for_prompt(&prices, 1_000);
        assert_eq!(
            (below.input_price, below.output_price),
            (Some(dec!(10)), Some(dec!(50)))
        );
        let above = prices_for_prompt(&prices, 272_001);
        assert_eq!(above.input_price, Some(dec!(20)));
        assert_eq!(above.output_price, Some(dec!(75)));
        assert_eq!(
            above.cache_read_price,
            Some(dec!(1)),
            "a null price is the base price"
        );
        assert_eq!(above.cache_write_price, Some(dec!(25)));
        assert_eq!(
            one_hour_cache_write_price(&above),
            Some(dec!(40)),
            "twice the tier's input price, not the base list price"
        );
        let highest = prices_for_prompt(&prices, 600_000);
        assert_eq!(
            highest.output_price,
            Some(dec!(90)),
            "the highest tier exceeded"
        );
        assert_eq!(
            highest.input_price,
            Some(dec!(10)),
            "its null input is the base price"
        );
        assert_eq!(
            one_hour_cache_write_price(&highest),
            Some(dec!(20)),
            "without a tier input price the base one-hour price holds"
        );
        let mut by_hand = prices.clone();
        if let Some(tiers) = by_hand.price_tiers.as_mut() {
            tiers[0].cache_write_1h_price = Some(dec!(30));
        }
        assert_eq!(
            one_hour_cache_write_price(&prices_for_prompt(&by_hand, 300_000)),
            Some(dec!(30))
        );
        let untiered = Fields {
            price_tiers: None,
            ..prices.clone()
        };
        assert!(matches!(
            prices_for_prompt(&untiered, 10_000_000),
            Cow::Borrowed(p) if *p == untiered
        ));
    }

    #[test]
    fn every_token_of_a_long_request_pays_the_tier_not_only_those_past_the_threshold() {
        let prices = Fields {
            input_price: Some(dec!(1)),
            output_price: Some(dec!(2)),
            cache_read_price: Some(dec!(0.1)),
            cache_write_price: Some(dec!(1.25)),
            price_tiers: Some(vec![crate::catalogue::PriceTier {
                context_above: 2_000_000,
                input_price: Some(dec!(10)),
                output_price: Some(dec!(20)),
                cache_read_price: Some(dec!(1)),
                cache_write_price: Some(dec!(12.5)),
                cache_write_1h_price: None,
            }]),
            ..Fields::default()
        };
        let mut u = Usage::default();
        u.input_tokens = 1_000_000;
        u.cache_read_tokens = 1_000_000;
        u.cache_write_tokens = 1;
        u.output_tokens = 1_000_000;
        assert_eq!(
            cost(&u, &prices),
            dec!(10) + dec!(1) + dec!(0.0000125) + dec!(20),
            "2,000,001 prompt tokens: all of them and the output at the tier"
        );
        u.cache_write_tokens = 0;
        assert_eq!(cost(&u, &prices), dec!(1) + dec!(0.1) + dec!(2));
    }

    #[test]
    fn the_prompt_length_counts_cached_and_written_tokens_as_well() {
        let prices = tiered();
        let mut u = Usage::default();
        u.input_tokens = 100_000;
        u.cache_read_tokens = 100_000;
        u.cache_write_tokens = 72_000;
        u.output_tokens = 1_000_000;
        assert_eq!(cost(&u, &prices), dec!(52), "272,000 tokens: base prices");
        u.cache_write_tokens = 72_001;
        assert_eq!(
            cost(&u, &prices),
            dec!(78.900025),
            "272,001 tokens: the tier"
        );
        u.cache_write_breakdown = Some(kaeso_kpp::CacheWriteBreakdown::new(1, 72_000));
        assert_eq!(
            cost(&u, &prices),
            dec!(79.980025),
            "one-hour writes at twice 20"
        );
    }

    fn unit(per: &str, of: &str, usd: Decimal) -> UnitPrice {
        UnitPrice {
            per: per.into(),
            of: of.into(),
            usd,
            ..UnitPrice::default()
        }
    }

    #[test]
    fn token_prices_price_every_count_as_the_whole_price_list_does() {
        let full = Fields {
            input_price: Some(dec!(3)),
            output_price: Some(dec!(15)),
            cache_read_price: Some(dec!(0.3)),
            cache_write_price: Some(dec!(3.75)),
            cache_write_1h_price: Some(dec!(6)),
            input_image_price: Some(dec!(4)),
            output_image_price: Some(dec!(30)),
            cache_read_image_price: Some(dec!(0.4)),
            input_audio_price: Some(dec!(10)),
            output_audio_price: Some(dec!(20)),
            reasoning_price: Some(dec!(18)),
            unit_prices: Some(vec![unit("image", "output", dec!(0.04))]),
            context_limit: Some(200_000),
            ..Fields::default()
        };
        let mut usage = Usage::new(3_000_000, 2_000_000);
        usage.cache_read_tokens = 1_000_000;
        usage.cache_write_tokens = 3_000_000;
        let mut writes = kaeso_kpp::CacheWriteBreakdown::new(1_000_000, 1_000_000);
        writes.ephemeral_12h = 1_000_000;
        usage.cache_write_breakdown = Some(writes);
        usage.input_image_tokens = Some(500_000);
        usage.input_audio_tokens = Some(250_000);
        usage.output_image_tokens = Some(500_000);
        usage.output_audio_tokens = Some(250_000);
        usage.reasoning_tokens = Some(500_000);
        usage.cache_read_image_tokens = Some(200_000);

        let tokens = token_prices(&full);
        assert!(tokens.unit_prices.is_none() && tokens.context_limit.is_none());
        assert!(cost(&usage, &full) > Decimal::ZERO);
        assert_eq!(cost(&usage, &tokens), cost(&usage, &full));
    }

    #[test]
    fn image_tokens_are_billed_at_image_prices_and_fall_back_to_token_prices() {
        let prices = Fields {
            input_price: Some(dec!(5)),
            output_price: Some(dec!(10)),
            cache_read_price: Some(dec!(1.25)),
            input_image_price: Some(dec!(8)),
            output_image_price: Some(dec!(30)),
            cache_read_image_price: Some(dec!(2)),
            ..Fields::default()
        };
        let mut usage = Usage::new(1_000_000, 1_000_000);
        usage.cache_read_tokens = 1_000_000;
        usage.input_image_tokens = Some(400_000);
        usage.output_image_tokens = Some(1_000_000);
        usage.cache_read_image_tokens = Some(500_000);
        // 0.6 * 5 + 0.4 * 8 + 1 * 30 + 0.5 * 1.25 + 0.5 * 2
        assert_eq!(cost(&usage, &prices), dec!(37.825));
        let plain = Fields {
            input_image_price: None,
            output_image_price: None,
            cache_read_image_price: None,
            ..prices
        };
        assert_eq!(cost(&usage, &plain), dec!(16.25));
        usage.output_image_tokens = Some(5_000_000);
        assert_eq!(cost(&usage, &plain), dec!(16.25));
    }

    #[test]
    fn unit_prices_match_the_closest_conditions_and_add_to_tokens() {
        let mut low = unit("image", "output", dec!(0.04));
        low.resolution = Some("1K".into());
        low.quality = Some("low".into());
        let mut medium = unit("image", "output", dec!(0.05));
        medium.resolution = Some("1K".into());
        medium.quality = Some("medium".into());
        let mut two_k = unit("image", "output", dec!(0.08));
        two_k.resolution = Some("2K".into());
        let input = unit("image", "input", dec!(0.01));
        let prices = Fields {
            unit_prices: Some(vec![low, medium, two_k, input]),
            ..Fields::default()
        };
        let mut units = MediaUnits {
            input_images: 2,
            output_images: 3,
            quality: Some("Medium".into()),
            resolution: Some("1k".into()),
            ..MediaUnits::default()
        };
        assert_eq!(media_cost(&units, &prices), dec!(0.17));
        units.resolution = Some("2K".into());
        units.quality = None;
        assert_eq!(media_cost(&units, &prices), dec!(0.26));
        units.resolution = None;
        assert_eq!(media_cost(&units, &prices), dec!(0.14));
        units.resolution = Some("4K".into());
        assert_eq!(media_cost(&units, &prices), dec!(0.02));
        let usage = Usage::new(10, 0);
        let both = Fields {
            input_price: Some(dec!(1)),
            ..prices.clone()
        };
        assert_eq!(cost_with_media(&usage, &both, Some(&units)), dec!(0.02001));
        assert_eq!(cost_with_media(&usage, &both, None), dec!(0.00001));
    }

    #[test]
    fn megapixel_prices_use_the_output_size() {
        let prices = Fields {
            unit_prices: Some(vec![unit("megapixel", "output", dec!(0.04))]),
            ..Fields::default()
        };
        let units = MediaUnits {
            output_images: 2,
            output_pixels: Some(1024 * 1024),
            ..MediaUnits::default()
        };
        assert_eq!(media_cost(&units, &prices), dec!(0.08388608));
        let unsized_units = MediaUnits {
            output_images: 2,
            ..MediaUnits::default()
        };
        assert_eq!(media_cost(&unsized_units, &prices), Decimal::ZERO);
        let mut audio = unit("image", "output", dec!(1));
        audio.audio = Some(true);
        let audio_only = Fields {
            unit_prices: Some(vec![audio]),
            ..Fields::default()
        };
        assert_eq!(media_cost(&units, &audio_only), Decimal::ZERO);
        assert_eq!(media_cost(&units, &Fields::default()), Decimal::ZERO);
    }

    #[test]
    fn input_megapixels_are_billed_from_each_images_header() {
        let png = |width: u32, height: u32| {
            let mut b = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR".to_vec();
            b.extend(width.to_be_bytes());
            b.extend(height.to_be_bytes());
            b.extend([8, 2, 0, 0, 0, 0, 0, 0, 0]);
            kaeso_kpp::ImageInput::new(kaeso_kpp::Source::bytes("image/png", b))
        };
        let linked = kaeso_kpp::ImageInput::new(kaeso_kpp::Source::Url(
            "https://example.com/cat.png".into(),
        ));
        assert_eq!(
            input_pixels(&[png(1000, 1000), png(2000, 500)]),
            Some(2_000_000)
        );
        assert_eq!(input_pixels(&[png(1000, 1000), linked]), None);
        assert_eq!(input_pixels(&[]), Some(0));
        let prices = Fields {
            unit_prices: Some(vec![
                unit("megapixel", "input", dec!(0.06)),
                unit("megapixel", "output", dec!(0.04)),
            ]),
            ..Fields::default()
        };
        let units = MediaUnits {
            input_images: 2,
            input_pixels: Some(2_000_000),
            output_images: 1,
            output_pixels: Some(1_000_000),
            ..MediaUnits::default()
        };
        assert_eq!(media_cost(&units, &prices), dec!(0.16));
        let unknown = MediaUnits {
            input_pixels: None,
            ..units.clone()
        };
        assert_eq!(media_cost(&unknown, &prices), dec!(0.04));
        let usage = Usage::new(0, 0);
        assert!(is_priced(&usage, Some(&prices), Some(&units)));
        assert!(
            !is_priced(&usage, Some(&prices), Some(&unknown)),
            "a linked image's megapixels leave part of the cost unknown"
        );
    }

    #[test]
    fn audio_tokens_are_billed_at_audio_prices_and_fall_back_to_token_prices() {
        let prices = Fields {
            input_price: Some(dec!(0.6)),
            output_price: Some(dec!(2)),
            output_audio_price: Some(dec!(12)),
            input_audio_price: Some(dec!(1)),
            ..Fields::default()
        };
        let mut usage = Usage::new(1_000_000, 2_000_000);
        usage.output_audio_tokens = Some(1_000_000);
        usage.input_audio_tokens = Some(500_000);
        assert_eq!(cost(&usage, &prices), dec!(14.8));
        let plain = Fields {
            input_audio_price: None,
            output_audio_price: None,
            ..prices
        };
        assert_eq!(cost(&usage, &plain), dec!(4.6));
    }

    #[test]
    fn cached_audio_costs_its_own_price_and_the_cache_price_without_one() {
        let mut usage = Usage::new(0, 0);
        usage.cache_read_tokens = 1_000_000;
        usage.cache_read_audio_tokens = Some(400_000);
        let mini = Fields {
            input_price: Some(dec!(0.6)),
            cache_read_price: Some(dec!(0.06)),
            input_audio_price: Some(dec!(10)),
            cache_read_audio_price: Some(dec!(0.3)),
            ..Fields::default()
        };
        assert_eq!(cost(&usage, &mini), dec!(0.156));
        assert!(is_priced(&usage, Some(&mini), None));
        let unnamed = Fields {
            cache_read_audio_price: None,
            ..mini
        };
        assert_eq!(cost(&usage, &unnamed), dec!(0.06));
        assert!(!is_priced(&usage, Some(&unnamed), None));
        for audio in [None, unnamed.input_price] {
            let one_price = Fields {
                input_audio_price: audio,
                ..unnamed.clone()
            };
            assert!(is_priced(&usage, Some(&one_price), None), "{audio:?}");
            let tiered = Fields {
                price_tiers: Some(vec![crate::catalogue::PriceTier {
                    context_above: 200_000,
                    input_price: Some(dec!(1.2)),
                    cache_read_price: Some(dec!(0.12)),
                    ..crate::catalogue::PriceTier::default()
                }]),
                ..one_price
            };
            assert_eq!(cost(&usage, &tiered), dec!(0.12));
            assert!(is_priced(&usage, Some(&tiered), None), "{audio:?}");
        }
        usage.cache_read_audio_tokens = Some(0);
        assert!(is_priced(&usage, Some(&unnamed), None));
    }

    #[test]
    fn audio_that_costs_what_text_does_pays_the_long_prompts_price_too() {
        let astra = Fields {
            input_price: Some(dec!(8)),
            cache_read_price: Some(dec!(0.4)),
            input_audio_price: Some(dec!(8)),
            cache_read_audio_price: Some(dec!(0.4)),
            price_tiers: Some(vec![crate::catalogue::PriceTier {
                context_above: 272_000,
                input_price: Some(dec!(16)),
                cache_read_price: Some(dec!(0.8)),
                ..crate::catalogue::PriceTier::default()
            }]),
            ..Fields::default()
        };
        let mut usage = Usage::new(500_000, 0);
        usage.input_audio_tokens = Some(500_000);
        usage.cache_read_tokens = 500_000;
        usage.cache_read_audio_tokens = Some(500_000);
        assert_eq!(cost(&usage, &astra), dec!(8.4));
        let apart = Fields {
            input_audio_price: Some(dec!(10)),
            cache_read_audio_price: Some(dec!(1)),
            ..astra
        };
        assert_eq!(
            cost(&usage, &apart),
            dec!(5.5),
            "an audio price of its own stays"
        );
    }

    #[test]
    fn what_another_model_cost_beside_this_one_adds_to_the_cost() {
        let units = MediaUnits {
            beside: dec!(0.25),
            ..MediaUnits::default()
        };
        let prices = Fields {
            input_price: Some(dec!(1)),
            ..Fields::default()
        };
        let usage = Usage::new(1_000_000, 0);
        assert_eq!(cost_with_media(&usage, &prices, Some(&units)), dec!(1.25));
        assert!(is_priced(&usage, Some(&prices), Some(&units)));
        let unpriced = MediaUnits {
            beside_unpriced: true,
            ..units
        };
        assert!(!is_priced(&usage, Some(&prices), Some(&unpriced)));
    }

    #[test]
    fn characters_and_audio_lengths_are_billed_per_unit_with_a_minimum() {
        let speech = Fields {
            unit_prices: Some(vec![unit("million_characters", "input", dec!(15))]),
            ..Fields::default()
        };
        let units = MediaUnits {
            characters: 12,
            ..MediaUnits::default()
        };
        assert_eq!(media_cost(&units, &speech), dec!(0.00018));
        assert_eq!(units.logged(), ("character", 12, 0));
        let mut hourly = unit("hour", "input", dec!(0.111));
        hourly.minimum_seconds = Some(10);
        let groq = Fields {
            unit_prices: Some(vec![hourly]),
            ..Fields::default()
        };
        let short = MediaUnits {
            input_ms: 3_000,
            ..MediaUnits::default()
        };
        assert_eq!(
            media_cost(&short, &groq),
            dec!(0.111) * dec!(10) / dec!(3600)
        );
        let long = MediaUnits {
            input_ms: 7_200_000,
            ..MediaUnits::default()
        };
        assert_eq!(media_cost(&long, &groq), dec!(0.222));
        assert_eq!(long.logged(), ("millisecond", 7_200_000, 0));
        let per_minute = Fields {
            unit_prices: Some(vec![unit("minute", "output", dec!(0.12))]),
            ..Fields::default()
        };
        let sound = MediaUnits {
            output_ms: 30_000,
            ..MediaUnits::default()
        };
        assert_eq!(media_cost(&sound, &per_minute), dec!(0.06));
        assert_eq!(media_cost(&MediaUnits::default(), &groq), Decimal::ZERO);
        let mut with_sound = unit("second", "output", dec!(0.05));
        with_sound.audio = Some(true);
        let mut silent = unit("second", "output", dec!(0.025));
        silent.audio = Some(false);
        let video = Fields {
            unit_prices: Some(vec![with_sound, silent]),
            ..Fields::default()
        };
        let clip = |audio| MediaUnits {
            output_ms: 4_000,
            audio,
            ..MediaUnits::default()
        };
        assert_eq!(media_cost(&clip(Some(false)), &video), dec!(0.1));
        assert_eq!(media_cost(&clip(Some(true)), &video), dec!(0.2));
    }

    #[test]
    fn speech_and_transcription_models_are_priced_by_unit_or_audio_tokens() {
        let none = Fields::default();
        let audio_out = Fields {
            output_audio_price: Some(dec!(12)),
            ..Fields::default()
        };
        assert!(unpriced_model(&none, &none, RequestKind::Speech, "m").is_some());
        assert_eq!(
            unpriced_model(&audio_out, &none, RequestKind::Speech, "m"),
            None
        );
        let audio_in = Fields {
            input_audio_price: Some(dec!(2.5)),
            ..Fields::default()
        };
        assert!(unpriced_model(&none, &none, RequestKind::Transcription, "m").is_some());
        assert_eq!(
            unpriced_model(&audio_in, &none, RequestKind::Transcription, "m"),
            None
        );
    }

    #[test]
    fn image_models_are_priced_by_unit_or_by_output_tokens() {
        let none = Fields::default();
        let units = Fields {
            unit_prices: Some(vec![unit("image", "output", dec!(0.02))]),
            ..Fields::default()
        };
        let tokens = Fields {
            output_image_price: Some(dec!(30)),
            ..Fields::default()
        };
        assert!(unpriced_model(&none, &none, RequestKind::Image, "m").is_some());
        assert_eq!(unpriced_model(&units, &none, RequestKind::Image, "m"), None);
        assert_eq!(
            unpriced_model(&tokens, &none, RequestKind::Image, "m"),
            None
        );
    }

    #[test]
    fn a_cost_is_unknown_when_the_model_has_no_price_for_what_was_measured() {
        let units = |per: &str, of: &str| Fields {
            unit_prices: Some(vec![unit(per, of, dec!(0.12))]),
            ..Fields::default()
        };
        let none = Usage::default();
        assert!(
            is_priced(&none, None, None),
            "nothing measured costs a known 0"
        );
        let clip = MediaUnits {
            output_videos: 1,
            output_ms: 8000,
            ..MediaUnits::default()
        };
        assert!(!is_priced(&none, Some(&Fields::default()), Some(&clip)));
        assert!(!is_priced(&none, None, Some(&clip)));
        let heard_characters = MediaUnits {
            characters: 12,
            ..MediaUnits::default()
        };
        assert!(
            !is_priced(
                &none,
                Some(&units("minute", "input")),
                Some(&heard_characters)
            ),
            "a voice changer priced per input minute, with only characters measured"
        );
        let speech = units("million_characters", "input");
        assert!(is_priced(&none, Some(&speech), Some(&heard_characters)));
        assert!(!is_priced(
            &Usage::new(10, 5),
            Some(&Fields::default()),
            None
        ));
    }

    #[test]
    fn a_price_of_zero_is_a_known_cost_of_zero() {
        let free = Fields {
            input_price: Some(dec!(0)),
            output_price: Some(dec!(0)),
            ..Fields::default()
        };
        let mut usage = Usage::new(1200, 300);
        usage.cache_read_tokens = 400;
        assert!(
            is_priced(&usage, Some(&free), None),
            "a free model's cost is known"
        );
        assert_eq!(cost_with_media(&usage, &free, None), Decimal::ZERO);

        let no_output = Fields {
            input_price: Some(dec!(3)),
            ..Fields::default()
        };
        assert!(
            !is_priced(&usage, Some(&no_output), None),
            "output with no output price"
        );
        assert!(is_priced(&Usage::new(10, 0), Some(&no_output), None));

        let mut images_only = Usage::new(500, 0);
        images_only.input_image_tokens = Some(500);
        let image_price = Fields {
            input_image_price: Some(dec!(0)),
            ..Fields::default()
        };
        assert!(is_priced(&images_only, Some(&image_price), None));
        assert!(!is_priced(&Usage::new(500, 0), Some(&image_price), None));
    }

    fn pcm(ms: u32) -> Vec<u8> {
        let data = ms * 32;
        let mut b = b"RIFF".to_vec();
        b.extend_from_slice(&(36 + data).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        b.extend_from_slice(&16_000u32.to_le_bytes());
        b.extend_from_slice(&32_000u32.to_le_bytes());
        b.extend_from_slice(b"\x02\0\x10\0data");
        b.extend_from_slice(&data.to_le_bytes());
        b.resize(b.len() + data as usize, 0);
        b
    }

    #[test]
    fn a_chat_request_to_a_transcription_model_is_billed_by_the_audio_it_sends() {
        use kaeso_kpp::{Block, GenerateRequest, Message, Role, Source};
        let asked = |blocks: Vec<Block>| {
            let mut g = GenerateRequest::new("qwen3-asr-flash");
            g.messages.push(Message::new(Role::User, blocks));
            g.messages.push(Message::new(
                Role::Assistant,
                vec![Block::audio(Source::bytes("audio/wav", pcm(9_000)))],
            ));
            g
        };
        let wav = |ms| Block::audio(Source::bytes("audio/wav", pcm(ms)));
        let units = units_heard(&asked(vec![
            Block::text("Transcribe."),
            wav(3_000),
            wav(1_500),
        ]));
        assert_eq!(
            (units.input_ms, units.measured, units.input_length_unknown),
            (4_500, true, false),
            "the user's audio, not the assistant's"
        );
        let link = Block::audio(Source::Url("https://example.com/a.wav".into()));
        let units = units_heard(&asked(vec![wav(3_000), link]));
        assert_eq!(
            (
                units.input_ms,
                units.input_length_unknown,
                units.longest_input_ms
            ),
            (0, true, None),
            "a link leaves the whole length unknown"
        );
        let uncompressed_and_unknown = units_heard(&asked(vec![
            wav(3_000),
            Block::audio(Source::bytes("audio/mpeg", vec![0u8; 1_000])),
        ]));
        assert_eq!(
            (
                uncompressed_and_unknown.input_length_unknown,
                uncompressed_and_unknown.longest_input_ms
            ),
            (true, Some(3_000 + 2_000)),
            "limits are charged the longest it can last"
        );
        assert_eq!(
            units_heard(&asked(vec![Block::text("Hi")])),
            MediaUnits::default()
        );

        let chunked = |id: &[u8; 4], size: u32| {
            let mut wav = pcm(1_000);
            wav.extend_from_slice(id);
            wav.extend_from_slice(&size.to_le_bytes());
            wav.resize(wav.len() + size as usize, b'x');
            wav.push(0);
            let riff = u32::try_from(wav.len() - 8).unwrap();
            wav[4..8].copy_from_slice(&riff.to_le_bytes());
            kaeso_kpp::AudioInput::new(Source::bytes("audio/wav", wav))
        };
        let tagged = chunked(b"LIST", 31_999);
        assert_eq!(
            (billed_audio_ms(&tagged), longest_audio_ms(&tagged)),
            (Some(1_000), Some(2_001)),
            "metadata after the samples isn't audio, though a hold counts it"
        );
        assert_eq!(
            billed_audio_ms(&chunked(b"data", 31_999)),
            Some(2_001),
            "a second chunk of samples is played too"
        );
        let mut more = pcm(1_000);
        more.resize(more.len() + 32_000, 0);
        let more = kaeso_kpp::AudioInput::new(Source::bytes("audio/wav", more));
        assert_eq!(
            billed_audio_ms(&more),
            Some(2_000),
            "a stated size short of samples that aren't chunks counts to the end"
        );

        let qwen = Fields {
            unit_prices: Some(vec![unit("second", "input", dec!(0.000035))]),
            ..Fields::default()
        };
        assert!(priced_by_input_length(&qwen));
        let heard = MediaUnits {
            input_ms: 4_000,
            measured: true,
            ..MediaUnits::default()
        };
        let reported = Usage::new(42, 12);
        assert!(
            is_priced(&reported, Some(&qwen), Some(&heard)),
            "QwenCloud reports tokens and bills the seconds"
        );
        assert_eq!(
            cost_with_media(&reported, &qwen, Some(&heard)),
            dec!(0.00014)
        );
        let both = Fields {
            output_price: Some(dec!(1)),
            ..qwen.clone()
        };
        assert!(
            !is_priced(&Usage::new(42, 12), Some(&both), Some(&heard)),
            "input tokens of a model that prices tokens too have no price"
        );
        assert!(!is_priced(&reported, Some(&qwen), None));
        assert!(!priced_by_input_length(&Fields {
            unit_prices: Some(vec![unit("minute", "output", dec!(0.1))]),
            ..Fields::default()
        }));
    }

    #[test]
    fn media_is_priced_by_a_unit_price_that_matches_it() {
        let none = Usage::default();
        let per_image = |quality: &str, usd| Fields {
            unit_prices: Some(vec![UnitPrice {
                quality: Some(quality.into()),
                ..unit("image", "output", usd)
            }]),
            ..Fields::default()
        };
        let image = MediaUnits {
            output_images: 1,
            quality: Some("high".into()),
            ..MediaUnits::default()
        };
        assert!(is_priced(
            &none,
            Some(&per_image("high", dec!(0))),
            Some(&image)
        ));
        assert!(!is_priced(
            &none,
            Some(&per_image("low", dec!(0.01))),
            Some(&image)
        ));
        let sound = MediaUnits {
            characters: 20,
            output_ms: 5000,
            ..MediaUnits::default()
        };
        let per_minute = Fields {
            unit_prices: Some(vec![unit("minute", "output", dec!(0.12))]),
            ..Fields::default()
        };
        assert!(
            is_priced(&none, Some(&per_minute), Some(&sound)),
            "a sound effect is billed by its length, not its prompt's characters"
        );
        let tokens = Fields {
            input_price: Some(dec!(2.5)),
            output_price: Some(dec!(10)),
            ..Fields::default()
        };
        let heard = MediaUnits {
            input_ms: 3000,
            ..MediaUnits::default()
        };
        assert!(
            is_priced(&Usage::new(40, 8), Some(&tokens), Some(&heard)),
            "billed in tokens"
        );
        assert!(!is_priced(&none, Some(&tokens), Some(&heard)));
    }

    fn priced(list: Vec<UnitPrice>) -> Fields {
        Fields {
            unit_prices: Some(list),
            ..Fields::default()
        }
    }

    fn clip(seconds: u64) -> MediaUnits {
        MediaUnits {
            output_videos: 1,
            output_ms: seconds * 1000,
            ..MediaUnits::default()
        }
    }

    #[test]
    fn a_video_mode_picks_its_price_and_the_cheapest_applies_when_none_is_named() {
        let mode = |m: &str, usd: Decimal| UnitPrice {
            mode: Some(m.into()),
            ..unit("second", "output", usd)
        };
        let kling = priced(vec![mode("std", dec!(0.042)), mode("pro", dec!(0.07))]);
        let mut units = clip(5);
        units.mode = Some("pro".into());
        assert_eq!(media_cost(&units, &kling), dec!(0.35));
        units.mode = Some("PRO".into());
        assert_eq!(media_cost(&units, &kling), dec!(0.35));
        units.mode = Some("std".into());
        assert_eq!(media_cost(&units, &kling), dec!(0.21));
        units.mode = None;
        assert_eq!(
            media_cost(&units, &kling),
            dec!(0.21),
            "Kling's default is std"
        );
        units.mode = Some("turbo".into());
        assert_eq!(media_cost(&units, &kling), Decimal::ZERO);
        assert!(!is_priced(&Usage::default(), Some(&kling), Some(&units)));
    }

    #[test]
    fn an_image_style_picks_its_price_over_the_models_own() {
        let mut vector = unit("image", "output", dec!(0.08));
        vector.style = Some("vector_illustration".into());
        let recraft = priced(vec![unit("image", "output", dec!(0.04)), vector]);
        let mut units = MediaUnits {
            output_images: 2,
            style: Some("vector_illustration".into()),
            ..MediaUnits::default()
        };
        assert_eq!(media_cost(&units, &recraft), dec!(0.16));
        units.style = Some("realistic_image".into());
        assert_eq!(media_cost(&units, &recraft), dec!(0.08));
        units.style = None;
        assert_eq!(media_cost(&units, &recraft), dec!(0.08));
    }

    #[test]
    fn voice_control_and_an_input_video_choose_between_prices_and_are_never_unknown() {
        let kling = |audio: bool, mode: &str, voices: Option<bool>, usd: Decimal| UnitPrice {
            audio: Some(audio),
            mode: Some(mode.into()),
            voice_control: voices,
            ..unit("second", "output", usd)
        };
        let v3 = priced(vec![
            kling(false, "std", None, dec!(0.168)),
            kling(true, "std", None, dec!(0.252)),
            kling(true, "std", Some(true), dec!(0.308)),
            kling(false, "pro", None, dec!(0.224)),
            kling(true, "pro", None, dec!(0.336)),
            kling(true, "pro", Some(true), dec!(0.392)),
        ]);
        let mut units = clip(10);
        units.mode = Some("pro".into());
        units.audio = Some(true);
        assert_eq!(media_cost(&units, &v3), dec!(3.36));
        units.voice_control = true;
        assert_eq!(media_cost(&units, &v3), dec!(3.92));
        units.mode = None;
        assert_eq!(
            media_cost(&units, &v3),
            dec!(3.08),
            "without a mode, the std price of voices with sound"
        );
        units.audio = None;
        assert_eq!(
            media_cost(&units, &v3),
            Decimal::ZERO,
            "sound that isn't known prices nothing"
        );
        let tokens = |res: Option<&str>, video: Option<bool>, usd: Decimal| UnitPrice {
            resolution: res.map(str::to_owned),
            input_video: video,
            ..unit("million_video_tokens", "output", usd)
        };
        let seedance = priced(vec![
            tokens(None, Some(false), dec!(7)),
            tokens(None, Some(true), dec!(4.3)),
            tokens(Some("1080p"), Some(false), dec!(7.7)),
            tokens(Some("1080p"), Some(true), dec!(4.7)),
        ]);
        let mut made = MediaUnits {
            output_videos: 1,
            video_tokens: 1_000_000,
            resolution: Some("1080p".into()),
            ..MediaUnits::default()
        };
        assert_eq!(media_cost(&made, &seedance), dec!(7.7));
        made.input_video = true;
        assert_eq!(media_cost(&made, &seedance), dec!(4.7));
        made.resolution = None;
        assert_eq!(media_cost(&made, &seedance), dec!(4.3));
        made.input_video = false;
        assert_eq!(media_cost(&made, &seedance), dec!(7));
    }

    #[test]
    fn a_pixel_limit_prices_images_up_to_it_and_the_narrowest_limit_wins() {
        let up_to = |pixels: u64, usd: Decimal| UnitPrice {
            max_pixels: Some(pixels),
            ..unit("image", "output", usd)
        };
        let seedream = priced(vec![
            unit("image", "output", dec!(0.09)),
            up_to(2_610_000, dec!(0.045)),
        ]);
        let image = |pixels: Option<u64>| MediaUnits {
            output_images: 1,
            output_pixels: pixels,
            ..MediaUnits::default()
        };
        assert_eq!(
            media_cost(&image(Some(1024 * 1024)), &seedream),
            dec!(0.045)
        );
        assert_eq!(media_cost(&image(Some(2_610_000)), &seedream), dec!(0.045));
        assert_eq!(media_cost(&image(Some(2048 * 2048)), &seedream), dec!(0.09));
        assert_eq!(
            media_cost(&image(None), &seedream),
            dec!(0.09),
            "an image of unknown size costs the price without a limit"
        );
        for list in [
            vec![up_to(4_000_000, dec!(0.03)), up_to(1_000_000, dec!(0.02))],
            vec![up_to(1_000_000, dec!(0.02)), up_to(4_000_000, dec!(0.03))],
        ] {
            let tiers = priced(list);
            assert_eq!(media_cost(&image(Some(500_000)), &tiers), dec!(0.02));
            assert_eq!(media_cost(&image(Some(2_000_000)), &tiers), dec!(0.03));
            assert_eq!(media_cost(&image(Some(5_000_000)), &tiers), Decimal::ZERO);
        }
    }

    #[test]
    fn clips_longer_than_a_limit_cost_their_own_price() {
        let heygen = |above: Option<u32>, usd: Decimal| UnitPrice {
            mode: Some("text_to_video".into()),
            resolution: Some("480p".into()),
            duration_above: above,
            ..unit("second", "output", usd)
        };
        let prices = priced(vec![
            heygen(Some(15), dec!(0.045)),
            heygen(None, dec!(0.01)),
        ]);
        let mut units = clip(10);
        units.mode = Some("text_to_video".into());
        units.resolution = Some("480p".into());
        assert_eq!(media_cost(&units, &prices), dec!(0.1));
        units.output_ms = 15_000;
        assert_eq!(
            media_cost(&units, &prices),
            dec!(0.15),
            "15 s is not longer than 15 s"
        );
        units.output_ms = 20_000;
        assert_eq!(media_cost(&units, &prices), dec!(0.9));
        units.output_videos = 2;
        units.output_ms = 40_000;
        assert_eq!(media_cost(&units, &prices), dec!(1.8), "each clip is 20 s");
        units.output_ms = 20_000;
        assert_eq!(media_cost(&units, &prices), dec!(0.2), "each clip is 10 s");
    }

    #[test]
    fn video_tokens_cost_their_price_per_million_and_are_the_whole_cost() {
        let seedance = priced(vec![unit("million_video_tokens", "output", dec!(7))]);
        let mut usage = Usage::new(0, 108_900);
        let units = MediaUnits {
            output_videos: 1,
            output_ms: 5000,
            video_tokens: 108_900,
            ..MediaUnits::default()
        };
        assert_eq!(
            cost_with_media(&usage, &seedance, Some(&units)),
            dec!(0.7623)
        );
        assert!(is_priced(&usage, Some(&seedance), Some(&units)));
        let per_second = priced(vec![unit("second", "output", dec!(0.1))]);
        assert_eq!(
            cost_with_media(&usage, &per_second, Some(&units)),
            dec!(0.5),
            "a model priced by the second ignores the tokens"
        );
        usage.output_tokens = 0;
        let unmeasured = MediaUnits {
            video_tokens: 0,
            ..units
        };
        assert!(!units_priced(&unmeasured, &seedance), "no tokens reported");
    }

    fn omni() -> Fields {
        Fields {
            input_price: Some(dec!(1.5)),
            output_price: Some(dec!(9)),
            ..priced(vec![UnitPrice {
                input_video: Some(false),
                ..unit("million_video_tokens", "output", dec!(12))
            }])
        }
    }

    #[test]
    fn video_tokens_priced_per_million_are_not_billed_again_at_the_output_price() {
        // gemini_interactions/polls/completed.json: 26 input, 28,832 video and 453 thinking tokens.
        let mut usage = Usage::new(26, 29_285);
        usage.reasoning_tokens = Some(453);
        let mut units = MediaUnits {
            output_videos: 1,
            output_ms: 8000,
            video_tokens: 28_832,
            ..MediaUnits::default()
        };
        assert_eq!(
            cost_with_media(&usage, &omni(), Some(&units)),
            dec!(0.3501),
            "(28,832 video tokens × $12 + 453 thinking tokens × $9 + 26 input tokens × $1.50) \
             / 1M = (345,984 + 4,077 + 39) / 1M"
        );
        assert!(is_priced(&usage, Some(&omni()), Some(&units)));
        units.input_video = true;
        assert_eq!(
            cost_with_media(&usage, &omni(), Some(&units)),
            dec!(0.263604),
            "without a matching price per million video tokens, the output price bills them"
        );
        assert!(is_priced(&usage, Some(&omni()), Some(&units)));
        let unpriced_output = Fields {
            output_price: None,
            ..omni()
        };
        units.input_video = false;
        assert!(
            !is_priced(&usage, Some(&unpriced_output), Some(&units)),
            "thinking needs the output price"
        );
        let video_only = Usage::new(26, 28_832);
        assert!(
            is_priced(&video_only, Some(&unpriced_output), Some(&units)),
            "video tokens are priced by the million video tokens"
        );
    }

    #[test]
    fn a_text_answer_of_a_model_priced_per_million_video_tokens_too_costs_its_output_price() {
        let usage = Usage::new(1000, 2000);
        for media in [None, Some(MediaUnits::default())] {
            assert_eq!(
                cost_with_media(&usage, &omni(), media.as_ref()),
                dec!(0.0195),
                "{media:?}"
            );
        }
    }

    #[test]
    fn a_realtime_session_costs_its_length_and_its_tokens_need_no_price() {
        let live = priced(vec![unit("second", "session", dec!(0.0008334))]);
        let session = MediaUnits {
            input_ms: 20_000,
            output_ms: 15_000,
            session_ms: 60_000,
            ..MediaUnits::default()
        };
        let usage = Usage::new(3_000, 1_200);
        assert_eq!(
            cost_with_media(&usage, &live, Some(&session)),
            dec!(0.050004)
        );
        assert!(is_priced(&usage, Some(&live), Some(&session)));
        let tokens_too = Fields {
            input_price: Some(dec!(4)),
            output_price: Some(dec!(16)),
            ..live.clone()
        };
        assert_eq!(
            cost_with_media(&usage, &tokens_too, Some(&session)),
            dec!(0.050004) + dec!(0.0312)
        );
        assert_eq!(
            media_cost(
                &MediaUnits {
                    session_ms: 0,
                    ..session.clone()
                },
                &live
            ),
            Decimal::ZERO
        );
        let per_input = priced(vec![unit("second", "input", dec!(0.0008334))]);
        assert_eq!(
            media_cost(&session, &per_input),
            dec!(0.016668),
            "a price per second of input counts the audio heard, not the session"
        );
        let quiet = MediaUnits {
            session_ms: 5_000,
            ..MediaUnits::default()
        };
        let by_token = Fields {
            input_price: Some(dec!(4)),
            output_price: Some(dec!(16)),
            ..Fields::default()
        };
        assert!(
            is_priced(&Usage::default(), Some(&by_token), Some(&quiet)),
            "a session that said nothing costs a known 0 at token prices"
        );
        assert!(is_priced(&Usage::default(), Some(&live), Some(&quiet)));
        assert_eq!(media_cost(&quiet, &live), dec!(0.004167));
    }

    #[test]
    fn new_units_stay_out_of_what_older_logs_and_jobs_stored() {
        let units = MediaUnits {
            output_videos: 1,
            ..MediaUnits::default()
        };
        let earlier = serde_json::json!({
            "input_images": 0, "output_images": 0, "output_pixels": null, "size": null,
            "quality": null, "resolution": null, "characters": 0, "input_ms": 0, "output_ms": 0,
            "output_videos": 1, "audio": null, "format": null
        });
        assert_eq!(serde_json::to_value(&units).unwrap(), earlier);
        let stored: MediaUnits = serde_json::from_value(earlier).unwrap();
        assert_eq!(stored, units);
        let full = MediaUnits {
            mode: Some("pro".into()),
            style: Some("vector_illustration".into()),
            voice_control: true,
            input_video: true,
            video_tokens: 5,
            session_ms: 6,
            ..units
        };
        let back: MediaUnits =
            serde_json::from_value(serde_json::to_value(&full).unwrap()).unwrap();
        assert_eq!(back, full);
    }
}
