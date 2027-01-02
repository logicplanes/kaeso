use std::collections::BTreeMap;
use std::sync::LazyLock;

use kaeso_kpp::DialectId;
use rust_decimal::Decimal;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use serde_json::value::RawValue;
use time::macros::format_description;
use time::{Date, OffsetDateTime};

use crate::decimal;
use crate::provider::{ProviderId, known_ids};

// Not a constant: each crate that uses one gets its own copy, and this is megabytes.
pub static EMBEDDED: &str = include_str!("../data/kpmr.json");

pub const DEFAULT_URL: &str = "https://kpmr.kaeso.app/v1/catalogue";

pub const FORMAT: u32 = 1;

pub const MEDIA_TYPE: &str = "application/vnd.kaeso.kpmr+json; version=1";

pub const SIGNATURE_HEADER: &str = "kpmr-signature";

// Every signature in the `<algorithm>=<key id>:<base64>` form, ML-DSA-87 among them. KPMR keeps
// `kpmr-signature` exactly as older gateways and published verifiers match it.
pub const SIGNATURES_HEADER: &str = "kpmr-signatures";

pub const PRICE_UNIT: &str = "usd_per_million_tokens";

// The keys every gateway trusts, in the key list form: `<key id>:<base64 Ed25519 key>`, or
// `<key id>:ml-dsa-87:<base64 key>` beside it to require KPMR's ML-DSA-87 signature too.
pub const BUILT_IN_KEYS: &[&str] = &["kpmr-2026-10:EQI7HVO5opUSzyPkqSLOOkOPFoYH+QywDUYDHaQUnd8="];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Modalities {
    #[serde(default)]
    pub input: Vec<String>,
    #[serde(default)]
    pub output: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
    #[serde(default)]
    pub context: Option<u64>,
    #[serde(default)]
    pub input: Option<u64>,
    #[serde(default)]
    pub output: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pricing {
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default, deserialize_with = "price")]
    pub input: Option<Decimal>,
    #[serde(default, deserialize_with = "price")]
    pub output: Option<Decimal>,
    #[serde(default, deserialize_with = "price")]
    pub cache_read: Option<Decimal>,
    #[serde(default, deserialize_with = "price")]
    pub cache_write: Option<Decimal>,
    #[serde(default, deserialize_with = "price")]
    pub cache_write_1h: Option<Decimal>,
    #[serde(default, deserialize_with = "tiers")]
    pub tiers: Vec<Tier>,
    #[serde(default, deserialize_with = "price")]
    pub input_image: Option<Decimal>,
    #[serde(default, deserialize_with = "price")]
    pub output_image: Option<Decimal>,
    #[serde(default, deserialize_with = "price")]
    pub cache_read_image: Option<Decimal>,
    #[serde(default, deserialize_with = "price")]
    pub input_audio: Option<Decimal>,
    #[serde(default, deserialize_with = "price")]
    pub output_audio: Option<Decimal>,
    #[serde(default, deserialize_with = "price")]
    pub cache_read_audio: Option<Decimal>,
    #[serde(default, deserialize_with = "price")]
    pub reasoning: Option<Decimal>,
    #[serde(default, deserialize_with = "unit_prices")]
    pub per_unit: Vec<UnitPrice>,
    #[serde(default, deserialize_with = "strict_unit_prices")]
    pub per_unit_strict: Vec<UnitPrice>,
}

/// A price per image, megapixel, second, minute, hour, million characters, video or million
/// video tokens, for the requests whose conditions match; a condition that is `None` matches
/// any request.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitPrice {
    pub per: String,
    pub of: String,
    #[serde(deserialize_with = "required_price")]
    pub usd: Decimal,
    #[serde(default)]
    pub size: Option<String>,
    #[serde(default)]
    pub quality: Option<String>,
    #[serde(default)]
    pub resolution: Option<String>,
    #[serde(default)]
    pub audio: Option<bool>,
    #[serde(default)]
    pub minimum_seconds: Option<u64>,
    #[serde(default)]
    pub duration: Option<u32>,
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub style: Option<String>,
    #[serde(default)]
    pub voice_control: Option<bool>,
    #[serde(default)]
    pub input_video: Option<bool>,
    #[serde(default)]
    pub max_pixels: Option<u64>,
    #[serde(default)]
    pub duration_above: Option<u32>,
    #[serde(default)]
    pub estimate: bool,
}

/// The fields of a unit price this gateway applies: a strict unit price with any other field set
/// has a condition the gateway can't check.
const UNIT_PRICE_FIELDS: &[&str] = &[
    "per",
    "of",
    "usd",
    "size",
    "quality",
    "resolution",
    "audio",
    "minimum_seconds",
    "duration",
    "mode",
    "style",
    "voice_control",
    "input_video",
    "max_pixels",
    "duration_above",
    "estimate",
];

fn required_price<'de, D: Deserializer<'de>>(d: D) -> Result<Decimal, D::Error> {
    price(d)?.ok_or_else(|| serde::de::Error::custom("a unit price needs `usd`"))
}

// As with tiers, one unit price this gateway cannot read must not cost it the whole model.
fn unit_prices<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<UnitPrice>, D::Error> {
    Ok(Option::<Value>::deserialize(d)?
        .and_then(|v| match v {
            Value::Array(items) => Some(items),
            _ => None,
        })
        .unwrap_or_default()
        .into_iter()
        .filter_map(|item| serde_json::from_value(item).ok())
        .collect())
}

// One strict price this gateway can't apply, with a condition or unit it doesn't know, leaves out
// the whole list: the others alone would bill the cases that price covers at another price.
fn strict_unit_prices<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<UnitPrice>, D::Error> {
    let Some(Value::Array(items)) = Option::<Value>::deserialize(d)? else {
        return Ok(Vec::new());
    };
    Ok(items
        .into_iter()
        .map(strict_unit_price)
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default())
}

fn strict_unit_price(item: Value) -> Option<UnitPrice> {
    let Value::Object(fields) = &item else {
        return None;
    };
    let known = fields
        .iter()
        .all(|(k, v)| v.is_null() || UNIT_PRICE_FIELDS.contains(&k.as_str()));
    let price: UnitPrice = serde_json::from_value(item).ok()?;
    (known && crate::catalogue::UnitPrice::applies(&price.per, &price.of)).then_some(price)
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tier {
    pub context_above: u64,
    #[serde(default, deserialize_with = "price")]
    pub input: Option<Decimal>,
    #[serde(default, deserialize_with = "price")]
    pub output: Option<Decimal>,
    #[serde(default, deserialize_with = "price")]
    pub cache_read: Option<Decimal>,
    #[serde(default, deserialize_with = "price")]
    pub cache_write: Option<Decimal>,
}

// One tier this gateway cannot read must not make it skip the model and its base prices.
fn tiers<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Tier>, D::Error> {
    let mut tiers: Vec<Tier> = Option::<Value>::deserialize(d)?
        .and_then(|v| match v {
            Value::Array(items) => Some(items),
            _ => None,
        })
        .unwrap_or_default()
        .into_iter()
        .filter_map(|item| serde_json::from_value(item).ok())
        .collect();
    tiers.sort_by_key(|t| t.context_above);
    tiers.dedup_by_key(|t| t.context_above);
    Ok(tiers)
}

impl Pricing {
    fn prices(&self) -> [Option<Decimal>; 5] {
        [
            self.input,
            self.output,
            self.cache_read,
            self.cache_write,
            self.cache_write_1h,
        ]
    }
}

pub fn price<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Decimal>, D::Error> {
    decimal::deserialize_with(d, parse_decimal)
}

const MAX_PRICE: u32 = 1_000_000;

fn parse_decimal(s: &str) -> Result<Decimal, String> {
    let d = decimal::parse_non_negative(s)?;
    if d > Decimal::from(MAX_PRICE) {
        Err(format!("`{s}` is above {MAX_PRICE} USD per million tokens"))
    } else {
        Ok(d)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capabilities {
    #[serde(default)]
    pub tool_call: Option<bool>,
    #[serde(default)]
    pub forced_tool_choice: Option<bool>,
    #[serde(default)]
    pub structured_output: Option<bool>,
    #[serde(default)]
    pub temperature: Option<bool>,
    #[serde(default)]
    pub attachments: Option<bool>,
    #[serde(default)]
    pub reasoning: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reasoning {
    #[serde(default)]
    pub efforts: Option<Vec<String>>,
    #[serde(default)]
    pub adaptive_thinking: Option<bool>,
    #[serde(default)]
    pub thinking_binding: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gateway {
    #[serde(default, deserialize_with = "known_dialect")]
    pub egress_dialect: Option<DialectId>,
    #[serde(default)]
    pub router: bool,
}

// A dialect only a newer gateway knows must not make this one skip the whole model.
fn known_dialect<'de, D: Deserializer<'de>>(d: D) -> Result<Option<DialectId>, D::Error> {
    Ok(Option::<Value>::deserialize(d)?.and_then(|v| serde_json::from_value(v).ok()))
}

/// The question types KPP names, in the order Kaeso lists them.
pub const QUESTION_TYPES: [&str; 4] = ["predicate", "choice", "score", "box"];

/// What a decision model answers: its question types and its limits. A type or limit only a
/// newer gateway knows is left out instead of making this one skip the model.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Decisions {
    #[serde(default, deserialize_with = "known_question_types")]
    pub question_types: Vec<String>,
    #[serde(default, deserialize_with = "count")]
    pub max_questions: Option<u32>,
    #[serde(default, deserialize_with = "count")]
    pub max_options: Option<u32>,
    #[serde(default, deserialize_with = "count")]
    pub max_levels: Option<u32>,
    #[serde(default, deserialize_with = "count")]
    pub max_images: Option<u32>,
}

fn known_question_types<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let Some(Value::Array(items)) = Option::<Value>::deserialize(d)? else {
        return Ok(Vec::new());
    };
    Ok(items
        .into_iter()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .filter(|t| QUESTION_TYPES.contains(&t.as_str()))
        .collect())
}

fn count<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u32>, D::Error> {
    Ok(Option::<Value>::deserialize(d)?
        .and_then(|v| v.as_u64())
        .and_then(|n| u32::try_from(n).ok())
        .filter(|n| *n > 0))
}

fn tolerant_decisions<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Decisions>, D::Error> {
    Ok(Option::<Value>::deserialize(d)?
        .filter(Value::is_object)
        .and_then(|v| serde_json::from_value(v).ok()))
}

/// When a provider retires a model and what it recommends instead, as KPMR publishes it from
/// the provider's announcement. A day this gateway cannot read is left out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lifecycle {
    #[serde(default, with = "day")]
    pub announced_on: Option<Date>,
    #[serde(default, with = "day")]
    pub deprecated_on: Option<Date>,
    #[serde(default, with = "day")]
    pub shutdown_on: Option<Date>,
    #[serde(default, deserialize_with = "text")]
    pub replacement: Option<String>,
    #[serde(default, deserialize_with = "text")]
    pub source: Option<String>,
}

impl Lifecycle {
    /// Whether KPMR names any date or a replacement.
    pub fn is_announced(&self) -> bool {
        self.announced_on.is_some()
            || self.deprecated_on.is_some()
            || self.shutdown_on.is_some()
            || self.replacement.is_some()
    }

    /// The day the deprecation was made known: the announcement, else the deprecation.
    pub fn announced(&self) -> Option<Date> {
        self.announced_on.or(self.deprecated_on)
    }

    /// Whether the model has stopped working by `today`.
    pub fn is_shut_down(&self, today: Date) -> bool {
        self.shutdown_on.is_some_and(|d| d <= today)
    }

    /// Whole days from `today` until the shutdown; negative once it has passed.
    pub fn days_left(&self, today: Date) -> Option<i64> {
        self.shutdown_on.map(|d| (d - today).whole_days())
    }
}

/// A `YYYY-MM-DD` day, written back the same way.
pub mod day {
    use super::*;

    const FORMAT: &[time::format_description::BorrowedFormatItem<'static>] =
        format_description!("[year]-[month]-[day]");

    pub fn parse(s: &str) -> Option<Date> {
        Date::parse(s, FORMAT).ok()
    }

    pub fn format(d: Date) -> String {
        d.format(FORMAT).unwrap_or_default()
    }

    pub fn serialize<S: serde::Serializer>(d: &Option<Date>, s: S) -> Result<S::Ok, S::Error> {
        match d {
            Some(d) => s.serialize_str(&format(*d)),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Date>, D::Error> {
        Ok(Option::<Value>::deserialize(d)?
            .as_ref()
            .and_then(Value::as_str)
            .and_then(parse))
    }
}

fn text<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Ok(Option::<Value>::deserialize(d)?
        .and_then(|v| v.as_str().map(str::to_owned))
        .filter(|s| !s.trim().is_empty()))
}

fn tolerant_lifecycle<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Lifecycle>, D::Error> {
    Ok(Option::<Value>::deserialize(d)?
        .filter(Value::is_object)
        .and_then(|v| serde_json::from_value::<Lifecycle>(v).ok())
        .filter(Lifecycle::is_announced))
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Model {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub family: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub release_date: Option<String>,
    #[serde(default)]
    pub modalities: Option<Modalities>,
    #[serde(default)]
    pub limits: Option<Limits>,
    #[serde(default)]
    pub pricing: Option<Pricing>,
    #[serde(default)]
    pub capabilities: Option<Capabilities>,
    #[serde(default)]
    pub reasoning: Option<Reasoning>,
    #[serde(default)]
    pub gateway: Option<Gateway>,
    #[serde(default, deserialize_with = "tolerant_decisions")]
    pub decisions: Option<Decisions>,
    #[serde(default, deserialize_with = "tolerant_lifecycle")]
    pub lifecycle: Option<Lifecycle>,
}

impl Model {
    /// Deprecated or already retired: either way the provider wants apps to move.
    pub fn is_deprecated(&self) -> bool {
        matches!(self.status.as_deref(), Some("deprecated" | "retired"))
    }

    /// Past its shutdown day: KPMR says `retired`, or the day has come since it said otherwise.
    pub fn is_retired(&self, today: Date) -> bool {
        self.status.as_deref() == Some("retired")
            || self
                .lifecycle
                .as_ref()
                .is_some_and(|l| l.is_shut_down(today))
    }

    pub fn egress_dialect(&self) -> Option<DialectId> {
        self.gateway.as_ref().and_then(|g| g.egress_dialect)
    }

    /// Whether the model answers decision questions only and generates nothing.
    pub fn is_decision_only(&self) -> bool {
        self.kind.as_deref() == Some("decision")
    }

    pub fn is_router(&self) -> bool {
        self.gateway.as_ref().is_some_and(|g| g.router)
    }

    // KPMR writes a list it doesn't know as `[]`; only a decision model really makes nothing.
    pub fn inputs(&self) -> Option<&[String]> {
        self.modalities
            .as_ref()
            .map(|m| m.input.as_slice())
            .filter(|l| !l.is_empty())
    }

    pub fn outputs(&self) -> Option<&[String]> {
        self.modalities
            .as_ref()
            .map(|m| m.output.as_slice())
            .filter(|l| !l.is_empty() || self.is_decision_only())
    }
}

/// A name such as `claude-opus-latest` that KPMR keeps pointed at the newest stable model of
/// a family: the model it points at now, since when, and the one before.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub model: String,
    #[serde(default)]
    pub since: Option<String>,
    #[serde(default)]
    pub previous: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provider {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    pub models: BTreeMap<String, Model>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lines: BTreeMap<String, Line>,
}

impl Provider {
    /// The line's current target, when KPMR lists both the line and the model.
    pub fn line(&self, name: &str) -> Option<&Line> {
        self.lines
            .get(name)
            .filter(|l| self.models.contains_key(&l.model))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalogue {
    #[serde(default)]
    pub revision: Option<String>,
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub generated_at: Option<OffsetDateTime>,
    #[serde(default)]
    pub refresh_seconds: Option<u64>,
    #[serde(default)]
    pub provider_ids: Vec<String>,
    pub providers: BTreeMap<String, Provider>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parsed {
    pub catalogue: Catalogue,
    pub skipped: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    #[error("not a KPMR catalogue: {0}")]
    Shape(String),
    #[error("the KPMR catalogue is in format {0}; this gateway reads format 1")]
    Format(u64),
    #[error("the KPMR catalogue has none of the providers {0}")]
    NoProviders(String),
}

#[derive(Deserialize)]
struct Head<'a> {
    format: Option<u64>,
    #[serde(default)]
    revision: Option<String>,
    #[serde(default, with = "time::serde::rfc3339::option")]
    generated_at: Option<OffsetDateTime>,
    #[serde(default)]
    refresh_seconds: Option<u64>,
    #[serde(default)]
    provider_ids: Vec<String>,
    #[serde(borrow)]
    providers: BTreeMap<String, &'a RawValue>,
}

#[derive(Deserialize)]
struct ProviderDoc<'a> {
    #[serde(default)]
    name: Option<Value>,
    #[serde(default, borrow)]
    models: Option<&'a RawValue>,
    #[serde(default)]
    lines: Option<Value>,
}

// A line this gateway cannot read is left out, never the provider.
fn lines_of(raw: Option<Value>) -> BTreeMap<String, Line> {
    let Some(Value::Object(lines)) = raw else {
        return BTreeMap::new();
    };
    lines
        .into_iter()
        .filter_map(|(name, v)| Some((name, serde_json::from_value::<Line>(v).ok()?)))
        .collect()
}

fn readable(model: &Model) -> bool {
    model.pricing.as_ref().is_none_or(|p| {
        p.unit.as_deref() == Some(PRICE_UNIT)
            || (p.prices().iter().all(Option::is_none) && p.tiers.is_empty())
    })
}

// Models a provider lists that the route Kaeso calls refuses. Cloudflare's OpenAI-compatible
// `/ai/v1/embeddings` answers EmbeddingGemma 2 with 400 (code 5006, recorded in
// `kaeso-codecs/fixtures/openai_embeddings/providers/cloudflare-ai-gateway/errors/`); Cloudflare
// documents the model only through `/ai/run`
// (https://developers.cloudflare.com/workers-ai/models/embeddinggemma-2/).
const WITHHELD: &[(&str, &str)] = &[("cloudflare-ai-gateway", "@cf/google/embeddinggemma-2")];

fn withheld(provider: &str, model: &str) -> bool {
    WITHHELD.contains(&(provider, model))
}

impl Catalogue {
    /// Leaves out the models Kaeso doesn't offer, also from a catalogue stored before they were
    /// held back.
    pub fn without_withheld(mut self) -> Self {
        for (id, provider) in &mut self.providers {
            provider.models.retain(|model, _| !withheld(id, model));
        }
        self
    }
}

pub fn parse(json: &[u8], providers: &[ProviderId]) -> Result<Parsed, ParseError> {
    let head: Head<'_> =
        serde_json::from_slice(json).map_err(|e| ParseError::Shape(e.to_string()))?;
    match head.format {
        Some(f) if f == u64::from(FORMAT) => {}
        Some(f) => return Err(ParseError::Format(f)),
        None => return Err(ParseError::Shape("it names no format".into())),
    }
    let mut catalogue = Catalogue {
        revision: head.revision,
        generated_at: head.generated_at,
        refresh_seconds: head.refresh_seconds,
        provider_ids: head.provider_ids,
        providers: BTreeMap::new(),
    };
    let mut skipped = Vec::new();
    for id in providers {
        let Some(raw) = head.providers.get(id.as_str()) else {
            continue;
        };
        let no_models = || ParseError::Shape(format!("provider `{id}` has no models"));
        let provider: ProviderDoc<'_> = serde_json::from_str(raw.get()).map_err(|_| no_models())?;
        let name = provider
            .name
            .as_ref()
            .and_then(Value::as_str)
            .map(str::to_owned);
        let models: BTreeMap<String, &RawValue> = provider
            .models
            .and_then(|m| serde_json::from_str(m.get()).ok())
            .ok_or_else(no_models)?;
        let mut parsed = BTreeMap::new();
        for (model_id, m) in &models {
            if withheld(id.as_str(), model_id) {
                continue;
            }
            match serde_json::from_str::<Model>(m.get()) {
                Ok(model) if model.id == *model_id && readable(&model) => {
                    parsed.insert(model_id.clone(), model);
                }
                _ => skipped.push(format!("{id}/{model_id}")),
            }
        }
        let lines = lines_of(provider.lines);
        catalogue.providers.insert(
            id.to_string(),
            Provider {
                id: id.to_string(),
                name,
                models: parsed,
                lines,
            },
        );
    }
    if catalogue.providers.is_empty() {
        let ids: Vec<&str> = providers.iter().map(ProviderId::as_str).collect();
        return Err(ParseError::NoProviders(ids.join(", ")));
    }
    Ok(Parsed { catalogue, skipped })
}

pub fn embedded() -> Result<Catalogue, ParseError> {
    Ok(parse(EMBEDDED.as_bytes(), &known_ids())?.catalogue)
}

static EMBEDDED_PROVIDER_IDS: LazyLock<Vec<String>> = LazyLock::new(|| {
    #[derive(Deserialize)]
    struct Ids {
        #[serde(default)]
        provider_ids: Vec<String>,
    }
    serde_json::from_str::<Ids>(EMBEDDED)
        .map(|i| i.provider_ids)
        .unwrap_or_default()
});

pub fn embedded_provider_ids() -> &'static [String] {
    &EMBEDDED_PROVIDER_IDS
}

/// Where a retired or retiring model's replacement leads, within its provider.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Successor {
    /// The provider names no replacement.
    None,
    /// The first model along the provider's recommendations that isn't retired: its own
    /// replacement, or where that is retired too, the one that recommends in turn.
    Served(String),
    /// Every model the recommendations lead to is retired, or they go round in a circle.
    Retired,
}

impl Successor {
    pub fn served(&self) -> Option<&str> {
        match self {
            Successor::Served(m) => Some(m),
            _ => None,
        }
    }
}

// More replacements than any provider's chain has; past them, Kaeso stops looking.
const REPLACEMENT_HOPS: usize = 8;

impl Catalogue {
    pub fn model(&self, provider: &str, model: &str) -> Option<&Model> {
        self.providers.get(provider)?.models.get(model)
    }

    /// Where `model`'s replacement `named`, as its lifecycle says, leads on `today`. KPMR keeps
    /// each provider's own recommendation, so a replacement can be retired itself and name
    /// another; a model KPMR doesn't list counts as served, as nothing says it is retired.
    pub fn successor(
        &self,
        provider: &str,
        model: &str,
        named: Option<&str>,
        today: Date,
    ) -> Successor {
        let Some(named) = named else {
            return Successor::None;
        };
        let mut passed = vec![model.to_owned()];
        let mut next = named.to_owned();
        for _ in 0..REPLACEMENT_HOPS {
            if passed.contains(&next) {
                return Successor::Retired;
            }
            let Some(m) = self.model(provider, &next).filter(|m| m.is_retired(today)) else {
                return Successor::Served(next);
            };
            let Some(after) = m.lifecycle.as_ref().and_then(|l| l.replacement.clone()) else {
                return Successor::Retired;
            };
            passed.push(std::mem::replace(&mut next, after));
        }
        Successor::Retired
    }

    /// `lifecycle` with its replacement where the provider's recommendations lead on `today`:
    /// none when every model they name is retired.
    pub fn followed(
        &self,
        provider: &str,
        model: &str,
        lifecycle: &Lifecycle,
        today: Date,
    ) -> Lifecycle {
        let successor = self.successor(provider, model, lifecycle.replacement.as_deref(), today);
        Lifecycle {
            replacement: successor.served().map(str::to_owned),
            ..lifecycle.clone()
        }
    }

    pub fn model_count(&self) -> usize {
        self.providers.values().map(|p| p.models.len()).sum()
    }

    pub fn same_model(&self, id: &str) -> Option<&Model> {
        let wanted = id.to_lowercase();
        let tail = |id: &str| id.rsplit('/').next().unwrap_or(id).to_owned();
        let models = || self.providers.values().flat_map(|p| p.models.iter());
        models()
            .find(|(m, _)| m.to_lowercase() == wanted)
            .or_else(|| models().find(|(m, _)| tail(&m.to_lowercase()) == tail(&wanted)))
            // Gateways write versions with a dot, `claude-sonnet-5.6`, where makers write
            // `claude-sonnet-5-6`. Only that sign differs: `4.5` never stands for `45`.
            .or_else(|| {
                let dashed = |id: &str| tail(id).replace('.', "-");
                models().find(|(m, _)| dashed(&m.to_lowercase()) == dashed(&wanted))
            })
            .map(|(_, model)| model)
    }

    /// Whether any provider lists a model by exactly this id: such an id names a model of its
    /// own even when it ends like a setting, as `gpt-5.1-codex-max` does.
    pub fn lists(&self, id: &str) -> bool {
        self.providers.values().any(|p| p.models.contains_key(id))
    }

    /// Every model listed under this id, the provider's own first, then other providers' in
    /// order: a client set up for one provider often names a model another one sells.
    fn listed(&self, provider: &str, id: &str) -> Vec<&Model> {
        let mut models: Vec<&Model> = self.model(provider, id).into_iter().collect();
        models.extend(
            self.providers
                .iter()
                .filter(|(p, _)| p.as_str() != provider)
                .filter_map(|(_, p)| p.models.get(id)),
        );
        models
    }

    /// The models an id stands for and the setting it names: the models listed under the id,
    /// or, for an id no provider lists, the models it names at a setting they take. Providers
    /// list the same model with different settings, so the provider's own listing decides.
    fn stands_for(&self, provider: &str, id: &str) -> (Vec<&Model>, Option<IdSetting>) {
        if self.lists(id) {
            return (self.listed(provider, id), None);
        }
        match IdSetting::split(id) {
            Some((base, setting)) => {
                let mut models = match self.model(provider, base) {
                    Some(own) => vec![own],
                    None => self.listed(provider, base),
                };
                models.retain(|m| setting.fits_model(m));
                (models, Some(setting))
            }
            None => (Vec::new(), None),
        }
    }

    /// The model an id names at a setting: the provider's model, else the same model at another
    /// provider; `None` for an id a provider lists, which is a model of its own.
    pub fn at_setting(&self, provider: &str, id: &str) -> Option<(&Model, IdSetting)> {
        let (models, setting) = self.stands_for(provider, id);
        Some((*models.first()?, setting?))
    }

    /// The name people know a model id by: KPMR's name of the model, the provider's first and
    /// a real name before one that only repeats the id, followed by the setting an id such as
    /// `gemini-4-carbon-high` names (`Gemini 4 Carbon (high)`).
    pub fn display_name(&self, provider: &str, id: &str) -> Option<String> {
        let (models, setting) = self.stands_for(provider, id);
        let model = models.first()?;
        // The provider's listing decides the setting; any listing of the same model may name it.
        // An id without a setting already has every listing.
        let others = match setting {
            Some(_) => self.listed(provider, &model.id),
            None => Vec::new(),
        };
        let names: Vec<(&str, &str)> = models
            .iter()
            .chain(&others)
            .filter_map(|m| {
                let name = m.name.as_deref().map(str::trim)?;
                (!name.is_empty()).then_some((name, m.id.as_str()))
            })
            .collect();
        let (name, _) = names
            .iter()
            .find(|(name, id)| name != id)
            .or(names.first())?;
        Some(match setting {
            Some(s) => format!("{name} ({})", s.word()),
            None => (*name).to_owned(),
        })
    }
}

/// What a client puts at the end of a model's id to name the model at a setting rather than
/// another model, as Antigravity names Gemini 3.8 Flash at low effort `gemini-3.8-flash-low` and
/// Claude Opus 4.6 with thinking on `claude-opus-4-6-thinking`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdSetting {
    Effort(&'static str),
    Thinking,
}

impl IdSetting {
    const EFFORTS: [&'static str; 6] = ["minimal", "low", "medium", "high", "xhigh", "max"];

    /// The id without the setting at its end, and the setting; `None` when it ends in none.
    pub fn split(id: &str) -> Option<(&str, IdSetting)> {
        let (base, word) = id.rsplit_once('-')?;
        if base.is_empty() {
            return None;
        }
        let setting = match word {
            "thinking" => IdSetting::Thinking,
            _ => IdSetting::Effort(Self::EFFORTS.iter().find(|e| **e == word)?),
        };
        Some((base, setting))
    }

    /// The effort level the request log keeps for it; thinking names none.
    pub fn effort(self) -> Option<&'static str> {
        match self {
            IdSetting::Effort(level) => Some(level),
            IdSetting::Thinking => None,
        }
    }

    pub fn word(self) -> &'static str {
        self.effort().unwrap_or("thinking")
    }

    /// Whether a model with these effort levels and this reasoning flag takes the setting: an
    /// effort level only when the model lists it, thinking only when the model reasons. A model
    /// whose levels are unknown takes no level, so an id such as `qwen3.9-max` stays a model.
    pub fn fits(self, efforts: Option<&[String]>, reasons: Option<bool>) -> bool {
        match self {
            IdSetting::Effort(level) => efforts.is_some_and(|e| e.iter().any(|l| l == level)),
            IdSetting::Thinking => reasons == Some(true),
        }
    }

    fn fits_model(self, m: &Model) -> bool {
        self.fits(
            m.reasoning.as_ref().and_then(|r| r.efforts.as_deref()),
            m.capabilities.as_ref().and_then(|c| c.reasoning),
        )
    }
}

pub use kaeso_crypto::signature::{
    Algorithm, KeyError, PublicKey as TrustedKey, SignatureError, Verified,
};

pub fn built_in_keys() -> Vec<TrustedKey> {
    BUILT_IN_KEYS
        .iter()
        .filter_map(|k| TrustedKey::parse(k).ok())
        .collect()
}

// The two signature headers as one signature line, for `verify`.
pub fn signature_line(signature: Option<&str>, signatures: Option<&str>) -> Option<String> {
    let parts: Vec<&str> = [signature, signatures]
        .into_iter()
        .flatten()
        .map(str::trim)
        .filter(|h| !h.is_empty())
        .collect();
    (!parts.is_empty()).then(|| parts.join(", "))
}

pub fn verify(
    body: &[u8],
    header: Option<&str>,
    keys: &[TrustedKey],
) -> Result<Verified, SignatureError> {
    let header = header.ok_or(SignatureError::Missing)?;
    kaeso_crypto::signature::verify(body, &kaeso_crypto::signature::parse_line(header)?, keys)
}

#[cfg(test)]
mod tests {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use ed25519_dalek::{Signer, SigningKey};
    use rust_decimal_macros::dec;

    use super::*;

    fn catalogue(providers: &str) -> Vec<u8> {
        format!(
            r#"{{"format": 1, "revision": "r1", "generated_at": "2026-10-31T21:00:00Z", "refresh_seconds": 600,
            "sources": {{"models_dev": null}}, "provider_ids": ["anthropic", "openai", "zeta"], "providers": {providers}}}"#
        )
        .into_bytes()
    }

    #[test]
    fn decision_models_carry_their_question_types_and_limits_and_odd_values_are_left_out() {
        let c = parse(EMBEDDED.as_bytes(), &known_ids()).unwrap().catalogue;
        let luna = c.model("openai", "gpt-6-luna").unwrap();
        assert!(!luna.is_decision_only());
        let d = luna.decisions.as_ref().unwrap();
        assert_eq!(d.question_types, ["predicate", "choice", "score"]);
        assert_eq!((d.max_questions, d.max_levels), (Some(400), Some(10)));
        let gemini = c.model("google", "gemini-decision-1").unwrap();
        assert!(gemini.is_decision_only());
        assert_eq!(gemini.decisions.as_ref().unwrap().max_questions, Some(1000));
        assert!(c.model("openai", "gpt-5.5").unwrap().decisions.is_none());

        let m: Model = serde_json::from_str(
            r#"{"id": "m", "kind": "decision", "decisions": {"question_types": ["choice", "extract", 3, "box"],
            "max_questions": "many", "max_options": 0, "max_levels": 10, "max_images": -1, "later": true}}"#,
        )
        .unwrap();
        let d = m.decisions.unwrap();
        assert_eq!(d.question_types, ["choice", "box"]);
        assert_eq!(
            (d.max_questions, d.max_options, d.max_levels, d.max_images),
            (None, None, Some(10), None)
        );
        for odd in [r#""yes""#, "[]", "null", r#"{"question_types": "choice"}"#] {
            let m: Model =
                serde_json::from_str(&format!(r#"{{"id": "m", "decisions": {odd}}}"#)).unwrap();
            assert!(
                m.decisions
                    .as_ref()
                    .is_none_or(|d| d.question_types.is_empty()),
                "{odd}"
            );
        }
    }

    #[test]
    fn a_replacement_chain_is_followed_past_retired_models_to_the_first_one_served() {
        let retired = |r: Option<&str>| {
            serde_json::json!({ "id": "m", "status": "retired",
                "lifecycle": { "shutdown_on": "2026-06-30", "replacement": r } })
        };
        let deprecated = |r: &str| {
            serde_json::json!({ "id": "m", "status": "deprecated",
                "lifecycle": { "shutdown_on": "2027-06-30", "replacement": r } })
        };
        let active = serde_json::json!({ "id": "m", "status": "active" });
        let mut mistral = serde_json::Map::new();
        for old in [
            "devstral-2512",
            "devstral-latest",
            "devstral-medium-latest",
            "labs-devstral-small-2512",
            "magistral-medium-latest",
            "mistral-medium-2505",
            "mistral-medium-2508",
        ] {
            mistral.insert(old.into(), retired(Some("mistral-medium-3-5")));
        }
        mistral.insert("mistral-medium-3-5".into(), deprecated("mistral-large-4"));
        mistral.insert("mistral-large-4".into(), active.clone());
        let doc = serde_json::json!({
            "providers": {
                "azure": { "id": "azure", "models": {
                    "deepseek-v3": retired(Some("deepseek-v3-0324")),
                    "deepseek-v3-0324": retired(Some("deepseek-v4-flash")),
                    "deepseek-v4-flash": active,
                    "mai-image-2": retired(Some("mai-image-2.5")),
                    "mai-image-2.5": retired(None),
                    "mai-image-2e": retired(Some("mai-image-2.5-flash")),
                    "mai-image-2.5-flash": retired(None),
                    "loop-a": retired(Some("loop-b")),
                    "loop-b": retired(Some("loop-a")),
                } },
                "google": { "id": "google", "models": {
                    "gemini-3.1-flash-lite-preview": retired(Some("gemini-3.1-flash-lite")),
                    "gemini-3.1-flash-lite": deprecated("gemini-3.5-flash-lite"),
                    "gemini-3.5-flash-lite": { "id": "m", "status": "active" },
                } },
                "mistral": { "id": "mistral", "models": mistral },
            }
        });
        let c: Catalogue = serde_json::from_value(doc).unwrap();
        let today = day::parse("2026-12-11").unwrap();
        let after_middle_retires = day::parse("2027-07-01").unwrap();
        let next = |p: &str, m: &str, at: Date| {
            let named = c
                .model(p, m)
                .unwrap()
                .lifecycle
                .as_ref()
                .unwrap()
                .replacement
                .clone();
            c.successor(p, m, named.as_deref(), at)
        };
        let served = |s: &str| Successor::Served(s.to_owned());
        assert_eq!(
            next("azure", "deepseek-v3", today),
            served("deepseek-v4-flash")
        );
        assert_eq!(
            next("google", "gemini-3.1-flash-lite-preview", today),
            served("gemini-3.1-flash-lite"),
            "a deprecated replacement still serves"
        );
        assert_eq!(
            next(
                "google",
                "gemini-3.1-flash-lite-preview",
                after_middle_retires
            ),
            served("gemini-3.5-flash-lite"),
            "once the middle model retires, its own replacement"
        );
        for old in [
            "devstral-2512",
            "devstral-latest",
            "devstral-medium-latest",
            "labs-devstral-small-2512",
            "magistral-medium-latest",
            "mistral-medium-2505",
            "mistral-medium-2508",
        ] {
            assert_eq!(
                next("mistral", old, today),
                served("mistral-medium-3-5"),
                "{old}"
            );
            assert_eq!(
                next("mistral", old, after_middle_retires),
                served("mistral-large-4"),
                "{old}"
            );
        }
        assert_eq!(next("azure", "mai-image-2", today), Successor::Retired);
        assert_eq!(next("azure", "mai-image-2e", today), Successor::Retired);
        assert_eq!(
            next("azure", "loop-a", today),
            Successor::Retired,
            "a circle ends"
        );
        assert_eq!(c.successor("azure", "x", None, today), Successor::None);
        assert_eq!(
            c.successor("azure", "x", Some("not-listed"), today),
            served("not-listed"),
            "nothing says a model KPMR doesn't list is retired"
        );
        let long: Catalogue =
            serde_json::from_value(serde_json::json!({ "providers": { "p": { "id": "p",
            "models": (0..20).map(|i| (format!("m{i}"), retired(Some(&format!("m{}", i + 1)))))
                .collect::<serde_json::Map<_, _>>() } } }))
            .unwrap();
        assert_eq!(
            long.successor("p", "m0", Some("m1"), today),
            Successor::Retired,
            "a chain longer than any provider's stops"
        );
        let followed = c.followed(
            "azure",
            "deepseek-v3",
            c.model("azure", "deepseek-v3")
                .unwrap()
                .lifecycle
                .as_ref()
                .unwrap(),
            today,
        );
        assert_eq!(followed.replacement.as_deref(), Some("deepseek-v4-flash"));
        let none = c.followed(
            "azure",
            "mai-image-2",
            c.model("azure", "mai-image-2")
                .unwrap()
                .lifecycle
                .as_ref()
                .unwrap(),
            today,
        );
        assert_eq!(none.replacement, None);
    }

    #[test]
    fn a_lifecycle_carries_its_days_and_replacement_and_odd_values_are_left_out() {
        let m: Model = serde_json::from_str(
            r#"{"id": "m", "status": "deprecated", "lifecycle": {"announced_on": null,
            "deprecated_on": "2026-11-04", "shutdown_on": "2027-02-04", "replacement": "m2",
            "source": "https://example.com/deprecations", "later": 1}}"#,
        )
        .unwrap();
        let l = m.lifecycle.as_ref().unwrap();
        let d = |s: &str| day::parse(s).unwrap();
        assert_eq!(l.announced(), Some(d("2026-11-04")));
        assert_eq!(l.replacement.as_deref(), Some("m2"));
        assert_eq!(l.days_left(d("2027-02-01")), Some(3));
        assert!(!l.is_shut_down(d("2027-02-03")) && l.is_shut_down(d("2027-02-04")));
        assert!(m.is_deprecated() && !m.is_retired(d("2027-02-03")));
        assert!(m.is_retired(d("2027-02-04")));
        assert_eq!(
            serde_json::to_value(l).unwrap()["shutdown_on"],
            serde_json::json!("2027-02-04")
        );
        let retired: Model = serde_json::from_str(r#"{"id": "m", "status": "retired"}"#).unwrap();
        assert!(retired.is_deprecated() && retired.is_retired(d("2000-01-01")));
        for odd in [
            r#""soon""#,
            "[]",
            "null",
            r#"{"announced_on": null, "deprecated_on": null, "shutdown_on": null, "replacement": null, "source": null}"#,
            r#"{"shutdown_on": "next year", "replacement": " ", "source": 3}"#,
        ] {
            let m: Model =
                serde_json::from_str(&format!(r#"{{"id": "m", "lifecycle": {odd}}}"#)).unwrap();
            assert!(m.lifecycle.is_none(), "{odd}");
        }
        assert_eq!(day::format(d("2027-02-04")), "2027-02-04");
    }

    #[test]
    fn the_shipped_catalogue_parses_completely() {
        let parsed = parse(EMBEDDED.as_bytes(), &known_ids()).unwrap();
        assert!(parsed.skipped.is_empty(), "{:?}", parsed.skipped);
        let c = &parsed.catalogue;
        assert_eq!(c.providers.len(), crate::provider::PROVIDERS.len());
        assert!(c.generated_at.is_some() && c.revision.is_some());
        let sonnet = c.model("anthropic", "claude-sonnet-4-5").unwrap();
        let pricing = sonnet.pricing.as_ref().unwrap();
        assert_eq!(pricing.input, Some(dec!(3)));
        assert_eq!(pricing.cache_read, Some(dec!(0.3)));
        assert_eq!(pricing.cache_write_1h, Some(dec!(6)));
        assert_eq!(sonnet.limits.as_ref().unwrap().output, Some(64_000));
        assert!(
            sonnet
                .modalities
                .as_ref()
                .unwrap()
                .input
                .contains(&"pdf".to_owned())
        );
        let gpt = c.model("openai", "gpt-5").unwrap();
        assert_eq!(
            gpt.reasoning.as_ref().unwrap().efforts.as_deref().unwrap(),
            ["minimal", "low", "medium", "high"]
        );
        assert_eq!(gpt.pricing.as_ref().unwrap().cache_write_1h, None);
        let together = &c.providers["togetherai"].models;
        assert!(together.iter().any(|(id, model)| {
            id.contains('/')
                && model.pricing.as_ref().and_then(|p| p.input).is_some()
                && model.limits.as_ref().and_then(|l| l.context).is_some()
        }));
    }

    #[test]
    fn the_shipped_catalogue_lists_every_provider_id_and_only_providers_kaeso_calls() {
        let doc: Value = serde_json::from_str(EMBEDDED).unwrap();
        let providers = doc["providers"].as_object().unwrap();
        for (key, provider) in providers {
            let id = ProviderId::parse(key).unwrap();
            assert!(
                id.provider().is_some(),
                "{key} is not a provider Kaeso calls"
            );
            assert_eq!(provider["id"].as_str(), Some(key.as_str()));
        }
        assert_eq!(providers.len(), known_ids().len());
        let ids = embedded_provider_ids();
        assert!(ids.is_sorted() && ids.len() > 100, "{ids:?}");
        for p in crate::provider::PROVIDERS {
            assert!(ids.iter().any(|i| i == p.id), "{}", p.id);
        }
    }

    #[test]
    fn a_model_another_server_names_is_found_by_its_id_or_the_part_after_its_owner() {
        let c = embedded().unwrap();
        let sonnet = c.same_model("claude-sonnet-4-5").unwrap();
        assert_eq!(sonnet.limits.as_ref().unwrap().output, Some(64_000));
        let llama = c.same_model("meta-llama/Llama-3.3-70B-Instruct").unwrap();
        assert_eq!(llama.capabilities.as_ref().unwrap().tool_call, Some(true));
        assert!(c.same_model("Llama-3.3-70B-Instruct").is_some());
        assert!(c.same_model("research/llama-3.3-70b-instruct").is_some());
        assert!(c.same_model("my-finetune-v7").is_none());
        let dated = "claude-sonnet-4.5-20250929";
        assert!(!c.lists(dated), "only the second try finds it");
        assert_eq!(
            c.same_model(&format!("some-gateway/{dated}")).unwrap().id,
            "claude-sonnet-4-5-20250929"
        );
        for other in [
            "claude-sonnet-45",
            "claude-sonnet-4.50",
            "claude-sonnet-4.5-20990101",
            "claude-sonnet-4.5-mini",
            "claude-sonnet",
        ] {
            assert!(c.same_model(other).is_none(), "{other}");
        }
    }

    #[test]
    fn an_id_ending_in_a_setting_splits_into_the_model_and_the_setting() {
        assert_eq!(
            IdSetting::split("gemini-4-carbon-high"),
            Some(("gemini-4-carbon", IdSetting::Effort("high")))
        );
        assert_eq!(
            IdSetting::split("gemini-4-hydrogen-xhigh"),
            Some(("gemini-4-hydrogen", IdSetting::Effort("xhigh")))
        );
        assert_eq!(
            IdSetting::split("claude-opus-4-6-thinking"),
            Some(("claude-opus-4-6", IdSetting::Thinking))
        );
        assert_eq!(
            IdSetting::split("gemini-4-max"),
            Some(("gemini-4", IdSetting::Effort("max")))
        );
        for none in [
            "gpt-5.4-mini",
            "gemini-shallow",
            "-low",
            "low",
            "gemini-4-High",
            "x-none",
            "",
        ] {
            assert_eq!(IdSetting::split(none), None, "{none}");
        }
        assert_eq!(IdSetting::Effort("low").effort(), Some("low"));
        assert_eq!(IdSetting::Thinking.effort(), None);
        assert_eq!(IdSetting::Thinking.word(), "thinking");

        let levels = ["low".to_owned(), "high".to_owned()];
        assert!(IdSetting::Effort("high").fits(Some(&levels), Some(true)));
        assert!(!IdSetting::Effort("max").fits(Some(&levels), Some(true)));
        assert!(!IdSetting::Effort("high").fits(None, Some(true)));
        assert!(!IdSetting::Effort("high").fits(Some(&[]), Some(true)));
        assert!(IdSetting::Thinking.fits(None, Some(true)));
        assert!(!IdSetting::Thinking.fits(Some(&levels), Some(false)));
        assert!(!IdSetting::Thinking.fits(Some(&levels), None));
    }

    #[test]
    fn a_model_named_at_a_setting_it_takes_is_that_model_and_a_listed_id_stays_its_own() {
        let doc = catalogue(
            r#"{
            "openai": {"id": "openai", "models": {
                "luna": {"id": "luna", "name": "Luna", "reasoning": {"efforts": ["low", "high"]}, "capabilities": {"reasoning": true}},
                "luna-max": {"id": "luna-max", "name": "Luna Max"},
                "plain": {"id": "plain", "name": "Plain", "capabilities": {"reasoning": false}},
                "unnamed": {"id": "unnamed", "reasoning": {"efforts": ["low"]}},
                "oss": {"id": "oss", "name": "oss", "reasoning": {"efforts": ["low"]}}
            }},
            "anthropic": {"id": "anthropic", "models": {
                "opus": {"id": "opus", "name": " Opus ", "capabilities": {"reasoning": true}},
                "luna-high": {"id": "luna-high", "name": "Someone else's model"},
                "oss": {"id": "oss", "name": "Open Model"},
                "luna": {"id": "luna", "name": "Luna", "reasoning": {"efforts": ["medium"]}}
            }}
        }"#,
        );
        let c = parse(&doc, &known_ids()).unwrap().catalogue;
        let at = |p: &str, id: &str| c.at_setting(p, id).map(|(m, s)| (m.id.as_str(), s));
        let low = Some(("luna", IdSetting::Effort("low")));
        let medium = Some(("luna", IdSetting::Effort("medium")));
        assert_eq!(at("openai", "luna-low"), low);
        assert_eq!(
            at("anthropic", "opus-thinking"),
            Some(("opus", IdSetting::Thinking))
        );
        assert_eq!(at("anthropic", "luna-medium"), medium);
        assert_eq!(
            at("openai", "luna-medium"),
            None,
            "the provider's own listing decides"
        );
        assert_eq!(
            at("anthropic", "luna-low"),
            None,
            "the provider's own listing decides"
        );
        assert_eq!(
            at("zeta", "luna-low"),
            low,
            "another provider's model of that id"
        );
        assert_eq!(at("zeta", "luna-medium"), medium);
        assert_eq!(
            at("zeta", "opus-thinking"),
            Some(("opus", IdSetting::Thinking))
        );
        for none in [
            "luna",
            "luna-max",
            "luna-high",
            "plain-thinking",
            "plain-low",
            "made-up-low",
        ] {
            assert_eq!(at("openai", none), None, "{none}");
        }
        assert!(c.lists("luna-high") && !c.lists("luna-low"));

        let name = |p: &str, id: &str| c.display_name(p, id);
        assert_eq!(name("openai", "luna").as_deref(), Some("Luna"));
        assert_eq!(name("zeta", "luna").as_deref(), Some("Luna"));
        assert_eq!(name("openai", "luna-low").as_deref(), Some("Luna (low)"));
        assert_eq!(
            name("anthropic", "opus-thinking").as_deref(),
            Some("Opus (thinking)")
        );
        assert_eq!(
            name("openai", "luna-high").as_deref(),
            Some("Someone else's model")
        );
        assert_eq!(
            name("openai", "oss").as_deref(),
            Some("Open Model"),
            "a real name first"
        );
        assert_eq!(
            name("openai", "oss-low").as_deref(),
            Some("Open Model (low)"),
            "the provider decides the setting, any listing of the model may name it"
        );
        assert_eq!(at("anthropic", "oss-low"), None);
        assert_eq!(name("anthropic", "oss-low"), None);
        assert_eq!(name("openai", "unnamed"), None);
        assert_eq!(name("openai", "unnamed-low"), None);
        assert_eq!(name("openai", "luna-medium"), None);
        assert_eq!(
            name("anthropic", "luna-medium").as_deref(),
            Some("Luna (medium)")
        );
        assert_eq!(name("openai", "made-up"), None);
    }

    #[test]
    fn antigravity_models_are_named_after_the_shipped_catalogue_models() {
        let c = embedded().unwrap();
        for (id, name) in [
            ("gemini-4-carbon-high", "Gemini 4 Carbon (high)"),
            ("gemini-4-hydrogen-xhigh", "Gemini 4 Hydrogen (xhigh)"),
            ("gemini-3.8-flash-low", "Gemini 3.8 Flash (low)"),
            ("gemini-4-carbon", "Gemini 4 Carbon"),
            ("claude-opus-4-6-thinking", "Claude Opus 4.6 (thinking)"),
            ("gpt-oss-120b-medium", "GPT OSS 120B (medium)"),
        ] {
            assert_eq!(c.display_name("google", id).as_deref(), Some(name), "{id}");
        }
        assert_eq!(
            c.display_name("openai", "gpt-5.1-codex-max").as_deref(),
            Some("GPT-5.1 Codex Max")
        );
        assert_eq!(
            c.display_name("ovhcloud", "gpt-oss-120b-medium").as_deref(),
            Some("GPT OSS 120B (medium)")
        );
        assert!(c.at_setting("openai", "gpt-5.1-codex-max").is_none());
    }

    #[test]
    fn the_readme_names_the_shipped_revision() {
        let readme = include_str!("../data/README.md");
        let revision = embedded().unwrap().revision.unwrap();
        assert!(
            readme.contains(&format!("| Revision | `{revision}` |")),
            "{revision}"
        );
    }

    #[test]
    fn a_model_the_route_kaeso_calls_refuses_is_left_out() {
        let doc = catalogue(
            r#"{
            "cloudflare-ai-gateway": {"id": "cloudflare-ai-gateway", "models": {
                "@cf/google/embeddinggemma-2": {"id": "@cf/google/embeddinggemma-2", "kind": "embedding"},
                "@cf/baai/bge-m3": {"id": "@cf/baai/bge-m3", "kind": "embedding"}
            }}
        }"#,
        );
        let parsed = parse(&doc, &known_ids()).unwrap();
        let models = &parsed.catalogue.providers["cloudflare-ai-gateway"].models;
        assert!(models.contains_key("@cf/baai/bge-m3"));
        assert!(
            !models.contains_key("@cf/google/embeddinggemma-2"),
            "Cloudflare's /ai/v1/embeddings answers it 400"
        );
        assert!(parsed.skipped.is_empty(), "{:?}", parsed.skipped);

        let mut stored = parsed.catalogue.clone();
        let mut gemma = models["@cf/baai/bge-m3"].clone();
        gemma.id = "@cf/google/embeddinggemma-2".into();
        stored
            .providers
            .get_mut("cloudflare-ai-gateway")
            .unwrap()
            .models
            .insert(gemma.id.clone(), gemma);
        let read_back = stored.without_withheld();
        assert!(
            !read_back.providers["cloudflare-ai-gateway"]
                .models
                .contains_key("@cf/google/embeddinggemma-2"),
            "a catalogue stored before the model was held back loses it when read"
        );
    }

    #[test]
    fn unknown_fields_are_ignored_and_bad_models_skipped() {
        let doc = catalogue(
            r#"{
            "openai": {"id": "openai", "name": "OpenAI", "brand_new": 1, "models": {
                "good": {"id": "good", "future_field": {"x": 1}, "pricing": {"unit": "usd_per_million_tokens", "input": "1.25", "output": "10", "future": "1"},
                    "gateway": {"egress_dialect": "openai_holograms"}, "reasoning": {"efforts": ["low"], "next": true}},
                "float": {"id": "float", "pricing": {"unit": "usd_per_million_tokens", "input": 1.25}},
                "bad": {"id": "bad", "pricing": {"unit": "usd_per_million_tokens", "input": "cheap"}},
                "euro": {"id": "euro", "pricing": {"unit": "eur_per_million_tokens", "input": "1"}},
                "mismatch": {"id": "other"}
            }},
            "elsewhere": {"id": "elsewhere", "models": {}}
        }"#,
        );
        let parsed = parse(&doc, &known_ids()).unwrap();
        assert_eq!(parsed.catalogue.providers.len(), 1);
        assert_eq!(parsed.catalogue.refresh_seconds, Some(600));
        assert_eq!(
            parsed.catalogue.provider_ids,
            ["anthropic", "openai", "zeta"]
        );
        let good = parsed.catalogue.model("openai", "good").unwrap();
        assert_eq!(good.pricing.as_ref().unwrap().input, Some(dec!(1.25)));
        assert_eq!(good.pricing.as_ref().unwrap().output, Some(dec!(10)));
        assert_eq!(good.egress_dialect(), None);
        assert_eq!(
            parsed.skipped,
            [
                "openai/bad",
                "openai/euro",
                "openai/float",
                "openai/mismatch"
            ]
        );
        let stored = serde_json::to_value(&parsed.catalogue).unwrap();
        let back: Catalogue = serde_json::from_value(stored).unwrap();
        assert_eq!(back, parsed.catalogue);
        assert!(parse(b"[]", &known_ids()).is_err());
        let none = parse(&catalogue(r#"{"x": {"models": {}}}"#), &known_ids()).unwrap_err();
        assert_eq!(
            none.to_string(),
            format!(
                "the KPMR catalogue has none of the providers {}",
                crate::provider::ids()
            )
        );
        let newer = parse(br#"{"format": 2, "providers": {}}"#, &known_ids()).unwrap_err();
        assert_eq!(
            newer.to_string(),
            "the KPMR catalogue is in format 2; this gateway reads format 1"
        );
        assert!(parse(br#"{"providers": {}}"#, &known_ids()).is_err());
    }

    #[test]
    fn prices_keep_every_digit_kpmr_sends() {
        let doc = catalogue(
            r#"{"openai": {"models": {"m": {"id": "m", "pricing": {"unit": "usd_per_million_tokens",
            "input": "0.30000000000000004441", "output": "12.3456789012345678901",
            "cache_read": "0.00000015", "cache_write": "200", "cache_write_1h": null}}}}}"#,
        );
        let parsed = parse(&doc, &known_ids()).unwrap();
        let p = parsed
            .catalogue
            .model("openai", "m")
            .unwrap()
            .pricing
            .clone()
            .unwrap();
        assert_eq!(p.input, Some(dec!(0.30000000000000004441)));
        assert_eq!(p.output, Some(dec!(12.3456789012345678901)));
        assert_eq!(p.cache_read, Some(dec!(0.00000015)));
        assert_eq!(p.cache_write, Some(dec!(200)));
        assert_eq!(p.cache_write_1h, None);
        assert!(serde_json::from_str::<Pricing>(r#"{"input": true}"#).is_err());
        assert!(serde_json::from_str::<Pricing>(r#"{"input": 0.1}"#).is_err());
        assert!(serde_json::from_str::<Pricing>(r#"{"input": "-1"}"#).is_err());
        assert!(serde_json::from_str::<Pricing>(r#"{"input": "1e25"}"#).is_err());
        assert!(serde_json::from_str::<Pricing>(r#"{"input": "1000000"}"#).is_ok());
    }

    #[test]
    fn long_context_tiers_are_read_and_a_bad_tier_is_skipped_alone() {
        let doc = catalogue(
            r#"{"openai": {"models": {
            "tiered": {"id": "tiered", "pricing": {"unit": "usd_per_million_tokens", "input": "10", "output": "50",
                "tiers": [
                    {"context_above": 512000, "input": "30", "output": null, "future": 1},
                    {"context_above": "lots", "input": "1"},
                    {"context_above": 272000, "input": "20", "output": "75", "cache_read": "2", "cache_write": "25"},
                    {"context_above": 400000, "input": 0.5},
                    {"input": "40"}
                ]}},
            "older": {"id": "older", "pricing": {"unit": "usd_per_million_tokens", "input": "1", "output": "2"}},
            "empty": {"id": "empty", "pricing": {"unit": "usd_per_million_tokens", "input": "1", "tiers": []}},
            "odd": {"id": "odd", "pricing": {"unit": "usd_per_million_tokens", "input": "1", "tiers": {"context_above": 1}}},
            "unitless": {"id": "unitless", "pricing": {"tiers": [{"context_above": 1, "input": "1"}]}}
            }}}"#,
        );
        let parsed = parse(&doc, &known_ids()).unwrap();
        assert_eq!(parsed.skipped, ["openai/unitless"]);
        let tiers = |id: &str| {
            parsed
                .catalogue
                .model("openai", id)
                .unwrap()
                .pricing
                .clone()
                .unwrap()
                .tiers
        };
        assert_eq!(
            tiers("tiered"),
            [
                Tier {
                    context_above: 272_000,
                    input: Some(dec!(20)),
                    output: Some(dec!(75)),
                    cache_read: Some(dec!(2)),
                    cache_write: Some(dec!(25)),
                },
                Tier {
                    context_above: 512_000,
                    input: Some(dec!(30)),
                    ..Tier::default()
                },
            ]
        );
        assert!(tiers("older").is_empty());
        assert!(tiers("empty").is_empty());
        assert!(tiers("odd").is_empty());
        let stored = serde_json::to_value(&parsed.catalogue).unwrap();
        assert_eq!(
            stored["providers"]["openai"]["models"]["tiered"]["pricing"]["tiers"][0]["input"],
            "20"
        );
        let back: Catalogue = serde_json::from_value(stored).unwrap();
        assert_eq!(back, parsed.catalogue);
    }

    fn strict_feed(strict: &str) -> Vec<u8> {
        catalogue(&format!(
            r#"{{"openai": {{"models": {{"clip": {{"id": "clip", "kind": "video", "pricing": {{
                "unit": "usd_per_million_tokens", "input": null, "output": null,
                "per_unit": [{{"per": "second", "of": "output", "usd": "0.5", "resolution": "1080p"}}],
                "per_unit_strict": {strict}}}}}}}}}}}"#
        ))
    }

    fn strict_prices(strict: &str) -> Vec<UnitPrice> {
        parse(&strict_feed(strict), &known_ids())
            .unwrap()
            .catalogue
            .model("openai", "clip")
            .unwrap()
            .pricing
            .clone()
            .unwrap()
            .per_unit_strict
    }

    const KLING: &str = r#"[
        {"per": "second", "of": "output", "usd": "0.042", "mode": "std", "style": null, "voice_control": null,
         "input_video": null, "max_pixels": null, "duration_above": null, "size": null, "quality": null,
         "resolution": null, "audio": null, "duration": null, "minimum_seconds": null, "estimate": false},
        {"per": "second", "of": "output", "usd": "0.14", "mode": "pro", "audio": true, "voice_control": false,
         "duration_above": 15, "max_pixels": 2610000, "input_video": true, "style": "vector_illustration"},
        {"per": "million_video_tokens", "of": "output", "usd": "7"},
        {"per": "second", "of": "session", "usd": "0.0008334", "a_later_condition": null}
    ]"#;

    #[test]
    fn strict_unit_prices_are_read_with_every_condition_this_gateway_knows() {
        let prices = strict_prices(KLING);
        assert_eq!(prices.len(), 4);
        assert_eq!(prices[0].mode.as_deref(), Some("std"));
        assert_eq!(
            prices[1],
            UnitPrice {
                per: "second".into(),
                of: "output".into(),
                usd: dec!(0.14),
                mode: Some("pro".into()),
                audio: Some(true),
                voice_control: Some(false),
                duration_above: Some(15),
                max_pixels: Some(2_610_000),
                input_video: Some(true),
                style: Some("vector_illustration".into()),
                ..UnitPrice::default()
            }
        );
        assert_eq!(prices[2].per, "million_video_tokens");
        assert_eq!(
            prices[3].of, "session",
            "a field that is null names no condition"
        );
        let model = parse(&strict_feed(KLING), &known_ids()).unwrap().catalogue;
        let pricing = model
            .model("openai", "clip")
            .unwrap()
            .pricing
            .clone()
            .unwrap();
        assert_eq!(
            pricing.per_unit.len(),
            1,
            "`per_unit`, what earlier gateways read, keeps only its own prices"
        );
    }

    #[test]
    fn one_strict_price_this_gateway_cant_apply_leaves_out_all_of_them() {
        let later = |entry: &str| {
            strict_prices(&format!(
                r#"[{{"per": "second", "of": "output", "usd": "0.042", "mode": "std"}}, {entry}]"#
            ))
        };
        for entry in [
            r#"{"per": "second", "of": "output", "usd": "0.07", "mode": "pro", "a_later_condition": "on"}"#,
            r#"{"per": "second", "of": "output", "usd": "0.07", "mode": 2}"#,
            r#"{"per": "furlong", "of": "output", "usd": "0.07"}"#,
            r#"{"per": "image", "of": "session", "usd": "0.07"}"#,
            r#"{"per": "second", "of": "backwards", "usd": "0.07"}"#,
            r#"{"per": "second", "of": "output"}"#,
            r#""pro""#,
        ] {
            assert_eq!(later(entry), [], "{entry}");
        }
        assert_eq!(strict_prices(r#"{"per": "second"}"#), []);
        assert_eq!(strict_prices("null"), []);
        let doc = strict_feed(
            r#"[{"per": "second", "of": "output", "usd": "1", "mode": "pro", "a_later_condition": "on"}]"#,
        );
        let parsed = parse(&doc, &known_ids()).unwrap();
        assert!(
            parsed.skipped.is_empty(),
            "the model and its other prices stay"
        );
        let clip = parsed.catalogue.model("openai", "clip").unwrap();
        assert_eq!(clip.pricing.as_ref().unwrap().per_unit[0].usd, dec!(0.5));
    }

    #[test]
    fn a_strict_price_per_rerank_query_is_kept_and_one_of_the_output_drops_the_list() {
        let prices = strict_prices(r#"[{"per": "query", "of": "input", "usd": "0.002"}]"#);
        assert_eq!(
            prices,
            [UnitPrice {
                per: "query".into(),
                of: "input".into(),
                usd: dec!(0.002),
                ..UnitPrice::default()
            }]
        );
        let parsed = parse(
            &strict_feed(r#"[{"per": "query", "of": "input", "usd": "0.002"}]"#),
            &known_ids(),
        )
        .unwrap();
        let fields =
            crate::catalogue::Fields::from_kpmr(parsed.catalogue.model("openai", "clip").unwrap());
        assert!(
            fields
                .unit_prices
                .iter()
                .flatten()
                .any(|u| u.per == "query" && u.usd == dec!(0.002)),
            "{fields:?}"
        );
        for of in ["output", "session"] {
            assert_eq!(
                strict_prices(&format!(
                    r#"[{{"per": "query", "of": "input", "usd": "0.002"}},
                        {{"per": "query", "of": "{of}", "usd": "0.002"}}]"#
                )),
                [],
                "{of}"
            );
        }
    }

    #[test]
    fn a_gateway_that_reads_only_per_unit_finds_no_strict_price() {
        #[derive(Deserialize)]
        struct EarlierPricing {
            #[serde(default, deserialize_with = "unit_prices")]
            per_unit: Vec<UnitPrice>,
        }
        #[derive(Deserialize)]
        struct EarlierModel {
            pricing: EarlierPricing,
        }
        let doc: Value = serde_json::from_slice(&strict_feed(KLING)).unwrap();
        let earlier: EarlierModel =
            serde_json::from_value(doc["providers"]["openai"]["models"]["clip"].clone()).unwrap();
        assert_eq!(
            earlier
                .pricing
                .per_unit
                .iter()
                .map(|u| (u.per.as_str(), u.usd))
                .collect::<Vec<_>>(),
            [("second", dec!(0.5))],
            "earlier gateways read only `per_unit`, so no strict price reaches them"
        );
    }

    #[derive(Debug, Deserialize)]
    struct Amount {
        #[serde(default, deserialize_with = "price")]
        amount: Option<Decimal>,
    }

    #[derive(Debug, Deserialize)]
    struct Wrapped {
        #[serde(flatten)]
        inner: Amount,
    }

    #[test]
    fn requests_send_prices_as_decimal_strings_or_whole_numbers() {
        let read = |json: &str| serde_json::from_str::<Amount>(json).map(|a| a.amount);
        assert_eq!(
            read(r#"{"amount": "0.000000123"}"#).unwrap(),
            Some(dec!(0.000000123))
        );
        assert_eq!(read(r#"{"amount": 50}"#).unwrap(), Some(dec!(50)));
        assert_eq!(read(r#"{"amount": null}"#).unwrap(), None);
        assert_eq!(read("{}").unwrap(), None);
        assert!(read(r#"{"amount": 0.5}"#).is_err());
        assert!(read(r#"{"amount": -1}"#).is_err());
        assert!(read(r#"{"amount": true}"#).is_err());
        for refused in ["+5", "5.", "1_000", " 5", "5 ", "-1", ""] {
            assert!(
                read(&format!(r#"{{"amount": "{refused}"}}"#)).is_err(),
                "{refused:?}"
            );
        }
        assert_eq!(read(r#"{"amount": ".5"}"#).unwrap(), Some(dec!(0.5)));
        let flat: Wrapped = serde_json::from_str(r#"{"amount": "1.5"}"#).unwrap();
        assert_eq!(flat.inner.amount, Some(dec!(1.5)));
        let from_value: Amount = serde_json::from_value(serde_json::json!({"amount": 7})).unwrap();
        assert_eq!(from_value.amount, Some(dec!(7)));
    }

    fn signing_key(seed: u8) -> (SigningKey, String) {
        let key = SigningKey::from_bytes(&[seed; 32]);
        let public = STANDARD.encode(key.verifying_key().to_bytes());
        (key, public)
    }

    #[test]
    fn only_a_catalogue_signed_by_a_trusted_key_verifies() {
        let (key, public) = signing_key(7);
        let trusted = [TrustedKey::parse(&format!("test-1:{public}")).unwrap()];
        let body = catalogue("{}");
        let sig = STANDARD.encode(key.sign(&body).to_bytes());
        let header = format!("keyid=test-1, ed25519={sig}");
        assert_eq!(
            verify(&body, Some(&header), &trusted).unwrap().key_id,
            "test-1"
        );
        let mut changed = body.clone();
        changed.push(b' ');
        assert_eq!(
            verify(&changed, Some(&header), &trusted),
            Err(SignatureError::Mismatch(
                "test-1".into(),
                Algorithm::Ed25519
            ))
        );
        assert_eq!(verify(&body, None, &trusted), Err(SignatureError::Missing));
        assert_eq!(
            verify(
                &body,
                Some(&format!("keyid=other, ed25519={sig}")),
                &trusted
            ),
            Err(SignatureError::UnknownKey("other".into()))
        );
        for bad in [
            "keyid=test-1",
            "ed25519=abc",
            "keyid=test-1, ed25519=not-base64!",
        ] {
            assert_eq!(
                verify(&body, Some(bad), &trusted),
                Err(SignatureError::Malformed),
                "{bad}"
            );
        }
        let (other, _) = signing_key(8);
        let forged = STANDARD.encode(other.sign(&body).to_bytes());
        assert_eq!(
            verify(
                &body,
                Some(&format!("keyid=test-1, ed25519={forged}")),
                &trusted
            ),
            Err(SignatureError::Mismatch(
                "test-1".into(),
                Algorithm::Ed25519
            ))
        );
    }

    #[test]
    fn both_signature_headers_make_one_line() {
        assert_eq!(signature_line(None, None), None);
        assert_eq!(signature_line(Some(" "), None), None);
        assert_eq!(
            signature_line(Some("keyid=k, ed25519=A"), Some("ml-dsa-87=k:B")).as_deref(),
            Some("keyid=k, ed25519=A, ml-dsa-87=k:B")
        );
        assert_eq!(
            signature_line(None, Some("ed25519=k:A")).as_deref(),
            Some("ed25519=k:A")
        );
    }

    #[test]
    fn every_built_in_key_parses_and_kpmrs_ed25519_key_is_one_of_them() {
        let keys = built_in_keys();
        assert_eq!(keys.len(), BUILT_IN_KEYS.len());
        assert!(
            keys.iter()
                .any(|k| k.id() == "kpmr-2026-10" && k.algorithm() == Algorithm::Ed25519)
        );
        let (_, public) = signing_key(3);
        assert_eq!(
            TrustedKey::parse(&format!(" mirror :{public}"))
                .unwrap()
                .id(),
            "mirror"
        );
        assert!(matches!(
            TrustedKey::parse("no-colon"),
            Err(KeyError::Form(_))
        ));
        assert!(matches!(
            TrustedKey::parse(&format!(":{public}")),
            Err(KeyError::Form(_))
        ));
        assert!(matches!(
            TrustedKey::parse("short:AAAA"),
            Err(KeyError::Key(..))
        ));
    }
}
