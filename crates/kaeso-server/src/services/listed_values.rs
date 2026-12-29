//! What a custom provider's own model listing says about its models beside their ids: the output
//! limit and the prices, for the editor to start from. Only one form of prices is read, the one
//! OpenRouter defines and gateways such as OrcaRouter write: a `pricing` object with prices as
//! decimal text in US dollars per token
//! (<https://openrouter.ai/docs/api-reference/models/get-models>,
//! <https://docs.orcarouter.ai/getting-started/models.md>, read 2026-12-28). A price in another
//! unit would be a wrong bill, so whatever leaves the unit in doubt gives no price at all.

use std::collections::BTreeSet;

use kaeso_core::catalogue::{Fields, PriceTier, UnitPrice};
use kaeso_core::kpmr;
use kaeso_kpp::ModelInfo;
use rust_decimal::Decimal;
use serde_json::{Map, Value};

const MILLION: Decimal = Decimal::from_parts(1_000_000, 0, 0, false, 0);

// US dollars per million tokens. The dearest model of OpenRouter's and OrcaRouter's listings
// costs 200 (2026-12-28). A price per thousand or per million tokens read as one per token comes
// out a thousand or a million times too high, so a listing in such a unit goes beyond this with
// any model that costs more than a dollar.
const HIGHEST: Decimal = Decimal::from_parts(1_000, 0, 0, false, 0);

// US dollars per web search. The dearest in OpenRouter's listing is 0.018 (2026-12-29); one above a
// dollar is a price per thousand searches.
const HIGHEST_SEARCH: Decimal = Decimal::ONE;

// How far a listed price may be from the same model's in KPMR. Resellers differ by a few times;
// another unit differs by a thousand.
const FACTOR: Decimal = Decimal::from_parts(50, 0, 0, false, 0);

// Prices the editor has a place for, by the listing's names.
const PROMPT: &str = "prompt";
const COMPLETION: &str = "completion";
const CACHE_READ: &str = "input_cache_read";
const CACHE_WRITE: &str = "input_cache_write";
const CACHE_WRITE_1H: &str = "input_cache_write_1h";
const REQUEST: &str = "request";
const WEB_SEARCH: &str = "web_search";
const TAKEN: [&str; 5] = [PROMPT, COMPLETION, CACHE_READ, CACHE_WRITE, CACHE_WRITE_1H];
// Prices that are another's while they equal it: Kaeso counts these tokens at that price.
const SAME_AS: [(&str, &str); 5] = [
    ("image", PROMPT),
    ("image_token", PROMPT),
    ("audio", PROMPT),
    ("input_audio_cache", CACHE_READ),
    ("internal_reasoning", COMPLETION),
];
// Members that say a price once more in another unit, or how to read one.
const NO_PRICE: [&str; 5] = [
    "prompt_per_million",
    "completion_per_million",
    "request_unit",
    "currency",
    "discount",
];

/// The prices one model's listing gives.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Listed {
    /// Only prices, in US dollars per million tokens or per web search; empty when the listing gives none that can
    /// be trusted.
    pub prices: Fields,
    /// Prices the listing has besides, by its own names, which the editor can't take over.
    pub left_out: Vec<String>,
}

/// Whether the listing as a whole names prices per token. One price beyond what any model costs
/// says that it counts in another unit, and so does a listing most of whose known models are far
/// from KPMR's prices; then none of its prices is taken.
pub fn names_prices_per_token(models: &[ModelInfo], catalogue: &kpmr::Catalogue) -> bool {
    let within = models.iter().filter_map(pricing).all(|p| {
        [PROMPT, COMPLETION]
            .iter()
            .filter_map(|name| per_million(p.get(*name)?))
            .all(|price| price <= HIGHEST)
    });
    let (mut near, mut far) = (0_usize, 0_usize);
    for m in models {
        let known = catalogue.same_model(&m.id);
        if let Some((p, k)) = pricing(m).and_then(|p| token_prices(&p)).zip(known) {
            match comparable(&p, k) {
                Some(true) => near += 1,
                Some(false) => far += 1,
                None => {}
            }
        }
    }
    within && far <= near
}

/// Whether `m`'s entry says anything about prices, read or not.
pub fn mentions_prices(m: &ModelInfo) -> bool {
    member(m, "pricing").is_some_and(|p| !p.is_null())
}

/// The prices `m`'s entry gives, checked against the same model's in KPMR when it lists one.
pub fn prices(m: &ModelInfo, known: Option<&kpmr::Model>) -> Listed {
    let Some(p) = pricing(m) else {
        return Listed::default();
    };
    let Some(prices) = token_prices(&p).filter(|f| known.is_none_or(|k| plausible(f, k))) else {
        return Listed::default();
    };
    Listed {
        left_out: left_out(&p, &prices),
        prices,
    }
}

/// The output limit: `max_completion_tokens`, beside the id or under `top_provider`.
pub fn output_limit(m: &ModelInfo) -> Option<u64> {
    const NAME: &str = "max_completion_tokens";
    m.max_output_tokens
        .or_else(|| member(m, NAME)?.as_u64())
        .or_else(|| member(m, "top_provider")?.get(NAME)?.as_u64())
        .filter(|n| *n > 0)
}

fn member(m: &ModelInfo, name: &str) -> Option<Value> {
    serde_json::from_str(m.extras.fields.get(name)?.get()).ok()
}

fn pricing(m: &ModelInfo) -> Option<Map<String, Value>> {
    match member(m, "pricing")? {
        Value::Object(p) => Some(p),
        _ => None,
    }
}

// Text such as `0.0000020000` as a price per million, `2`. A number, an exponent or a sign (`-1`
// stands for a price that varies) gives nothing. Gateways that compute their prices list
// `0.000003999999984999999` for $4 a million (OrcaRouter, 2026-12-28), so a price is rounded to a
// millionth of a dollar, which no real one goes below.
fn per_million(v: &Value) -> Option<Decimal> {
    Some(rounded(as_text(v)?.checked_mul(MILLION)?))
}

fn as_text(v: &Value) -> Option<Decimal> {
    let text = v.as_str()?;
    let (int, frac) = text.split_once('.').unwrap_or((text, "0"));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(int) || !digits(frac) {
        return None;
    }
    Decimal::from_str_exact(text).ok()
}

// A 0 stands for a price the gateway doesn't know as often as for a free search.
fn per_search(v: &Value) -> Option<UnitPrice> {
    let usd = rounded(as_text(v)?);
    (!usd.is_zero() && usd <= HIGHEST_SEARCH).then(|| UnitPrice {
        per: "search".to_owned(),
        of: "input".to_owned(),
        usd,
        ..UnitPrice::default()
    })
}

fn rounded(price: Decimal) -> Decimal {
    price.round_dp(6).normalize()
}

fn token_prices(p: &Map<String, Value>) -> Option<Fields> {
    let named = |name: &str| p.get(name).filter(|v| !v.is_null());
    // A listing that names its unit or another currency doesn't mean US dollars per token.
    let dollars =
        named("currency").is_none_or(|c| c.as_str().is_some_and(|c| c.eq_ignore_ascii_case("usd")));
    if !dollars || named("unit").is_some() {
        return None;
    }
    let (Some(prompt), Some(completion)) = (named(PROMPT), named(COMPLETION)) else {
        // A free model of OrcaRouter's has a price per request alone, and that is 0
        // (https://docs.orcarouter.ai/routing/free-models.md).
        let free = named(PROMPT).is_none()
            && named(COMPLETION).is_none()
            && per_million(named(REQUEST)?)?.is_zero();
        return free.then(|| Fields {
            input_price: Some(Decimal::ZERO),
            output_price: Some(Decimal::ZERO),
            ..Fields::default()
        });
    };
    let (input, output) = (per_million(prompt)?, per_million(completion)?);
    // The same price in words that can't be mistaken has to agree.
    let agrees = |name: &str, price: Decimal| {
        named(name).is_none_or(|v| {
            v.as_str()
                .and_then(|s| Decimal::from_str_exact(s).ok())
                .map(rounded)
                == Some(price)
        })
    };
    if input > HIGHEST
        || output > HIGHEST
        || !agrees("prompt_per_million", input)
        || !agrees("completion_per_million", output)
    {
        return None;
    }
    // A price per request comes on top of the tokens', and the editor has no place for it: the
    // tokens' alone would be too low.
    if named(REQUEST).is_some_and(|v| per_million(v).is_none_or(|r| !r.is_zero())) {
        return None;
    }
    let price = |name: &str| named(name).and_then(per_million).filter(|v| *v <= HIGHEST);
    let mut fields = Fields {
        input_price: Some(input),
        output_price: Some(output),
        cache_read_price: price(CACHE_READ),
        cache_write_price: price(CACHE_WRITE),
        cache_write_1h_price: price(CACHE_WRITE_1H),
        unit_prices: named(WEB_SEARCH).and_then(per_search).map(|u| vec![u]),
        ..Fields::default()
    };
    fields.price_tiers = Some(long_prompt_prices(p, &fields)?).filter(|t| !t.is_empty());
    Some(fields)
}

// Prices of long prompts, in either of two forms: OpenRouter's `overrides`, each from
// `min_prompt_tokens` on, and OrcaRouter's `tiers`, each up to `max_input_tokens`, where 0 stands
// for no end and the first repeats the prices beside it. `None` when they can't be read: without
// them a long prompt would be counted too low.
fn long_prompt_prices(p: &Map<String, Value>, base: &Fields) -> Option<Vec<PriceTier>> {
    let list = |name: &str| match p.get(name) {
        None | Some(Value::Null) => Some(Vec::new()),
        Some(Value::Array(a)) => a.iter().map(|v| v.as_object()).collect::<Option<Vec<_>>>(),
        Some(_) => None,
    };
    // An entry names what changes: a cache price it leaves out stays the one beside it, as the
    // cache write price of OpenRouter's Gemini models does.
    let tier = |o: &Map<String, Value>, above: u64| {
        let price = |name: &str| match o.get(name) {
            None | Some(Value::Null) => Some(None),
            Some(v) => per_million(v).filter(|v| *v <= HIGHEST).map(Some),
        };
        Some(PriceTier {
            context_above: above,
            input_price: Some(price(PROMPT)??),
            output_price: Some(price(COMPLETION)??),
            cache_read_price: price(CACHE_READ)?,
            cache_write_price: price(CACHE_WRITE)?,
            cache_write_1h_price: price(CACHE_WRITE_1H)?,
        })
    };
    let mut out = Vec::new();
    for o in list("overrides")? {
        // Prices by the hour of the day have no place here; `left_out` names them.
        if let Some(from) = o.get("min_prompt_tokens") {
            out.push(tier(o, from.as_u64()?)?);
        }
    }
    let mut above = 0;
    for (n, o) in list("tiers")?.into_iter().enumerate() {
        if n > 0 && above == 0 {
            return None;
        }
        let t = tier(o, above)?;
        if n == 0 {
            if (t.input_price, t.output_price) != (base.input_price, base.output_price) {
                return None;
            }
        } else {
            out.push(t);
        }
        above = o.get("max_input_tokens")?.as_u64()?;
    }
    out.sort_by_key(|t| t.context_above);
    let rising = out
        .iter()
        .zip(out.iter().skip(1))
        .all(|(a, b)| a.context_above < b.context_above);
    (rising && out.first().is_none_or(|t| t.context_above > 0)).then_some(out)
}

// Whether the prices are in reach of the same model's in KPMR; `None` when there is nothing to
// compare.
fn comparable(listed: &Fields, known: &kpmr::Model) -> Option<bool> {
    let known = Fields::from_kpmr(known);
    let pairs = [
        (listed.input_price, known.input_price),
        (listed.output_price, known.output_price),
    ];
    let mut compared = pairs
        .into_iter()
        .filter_map(|(a, b)| a.zip(b))
        .filter(|(a, b)| !a.is_zero() && !b.is_zero())
        .map(|(a, b)| a <= b * FACTOR && b <= a * FACTOR)
        .peekable();
    compared.peek()?;
    Some(compared.all(|near| near))
}

// Some gateways write 0 for a price they don't know, so a 0 is only taken where KPMR has none
// for the model that is higher.
fn plausible(listed: &Fields, known: &kpmr::Model) -> bool {
    let costs = |f: &Fields| {
        [f.input_price, f.output_price]
            .into_iter()
            .flatten()
            .any(|p| !p.is_zero())
    };
    comparable(listed, known).unwrap_or(true)
        && (costs(listed) || !costs(&Fields::from_kpmr(known)))
}

fn left_out(p: &Map<String, Value>, taken: &Fields) -> Vec<String> {
    let mut out = BTreeSet::new();
    for (name, value) in p {
        let read = match name.as_str() {
            CACHE_READ => taken.cache_read_price.is_some(),
            CACHE_WRITE => taken.cache_write_price.is_some(),
            CACHE_WRITE_1H => taken.cache_write_1h_price.is_some(),
            WEB_SEARCH => taken.unit_prices.is_some(),
            "tiers" => true,
            "overrides" => value
                .as_array()
                .is_none_or(|a| a.iter().all(|o| o.get("min_prompt_tokens").is_some())),
            n if TAKEN.contains(&n) || NO_PRICE.contains(&n) => true,
            _ => SAME_AS
                .iter()
                .any(|(n, other)| n == name && p.get(*other) == Some(value)),
        };
        let nothing = value.is_null() || per_million(value).is_some_and(|v| v.is_zero());
        if !read && !nothing {
            out.insert(name.chars().take(40).collect());
        }
    }
    out.into_iter().take(12).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(entry: Value) -> ModelInfo {
        let body = serde_json::json!({ "object": "list", "data": [entry] }).to_string();
        let headers = kaeso_codecs::HeaderList::new();
        kaeso_codecs::dispatch::decode_models(
            kaeso_kpp::DialectId::OpenAiChat,
            200,
            &headers,
            body.as_bytes(),
        )
        .unwrap()
        .models
        .remove(0)
    }

    fn priced(pricing: Value) -> Listed {
        prices(
            &model(serde_json::json!({ "id": "lab/one", "pricing": pricing })),
            None,
        )
    }

    fn usd(s: &str) -> Option<Decimal> {
        Some(s.parse().unwrap())
    }

    #[test]
    fn prices_per_token_as_text_become_prices_per_million() {
        // OrcaRouter's entry for Claude Sonnet 5.6, 2026-12-28.
        let orca = priced(serde_json::json!({
            "prompt": "0.0000020000", "completion": "0.0000100000",
            "prompt_per_million": "2.000000", "completion_per_million": "10.000000",
            "input_cache_read": "0.0000001000",
        }));
        assert_eq!(orca.prices.input_price, usd("2"));
        assert_eq!(orca.prices.output_price, usd("10"));
        assert_eq!(orca.prices.cache_read_price, usd("0.1"));
        assert_eq!(orca.prices.cache_write_price, None);
        assert!(orca.left_out.is_empty(), "{:?}", orca.left_out);
        // Its entry for Kimi K2.6, whose prices it computes.
        let dust = priced(serde_json::json!({
            "prompt": "0.0000009500", "completion": "0.000003999999984999999",
            "prompt_per_million": "0.950000", "completion_per_million": "4.000000",
            "input_cache_read": "0.00000016000000034999997",
        }));
        assert_eq!(dust.prices.output_price, usd("4"));
        assert_eq!(dust.prices.cache_read_price, usd("0.16"));
        // OpenRouter's for Claude Sonnet 5.6.
        let open = priced(serde_json::json!({
            "prompt": "0.000002", "completion": "0.00001", "web_search": "0.01",
            "input_cache_read": "0.0000001", "input_cache_write": "0.0000025",
            "input_cache_write_1h": "0.000004", "image": "0.000002",
            "internal_reasoning": "0.00001", "request": "0",
        }));
        assert_eq!(open.prices.cache_write_price, usd("2.5"));
        assert_eq!(open.prices.cache_write_1h_price, usd("4"));
        assert_eq!(per_search(&open), usd("0.01"));
        assert!(open.left_out.is_empty(), "{:?}", open.left_out);
    }

    fn per_search(listed: &Listed) -> Option<Decimal> {
        kaeso_core::cost::search_price(&listed.prices)
    }

    #[test]
    fn a_price_per_web_search_is_taken_only_as_dollars_per_search() {
        let search = |price: Value| {
            priced(serde_json::json!({
                "prompt": "0.000002", "completion": "0.00001", "web_search": price,
            }))
        };
        for (price, expected) in [
            ("0.0025", "0.0025"),
            ("0.010000000000000002", "0.01"),
            ("1", "1"),
        ] {
            let listed = search(price.into());
            assert_eq!(per_search(&listed), usd(expected), "{price}");
            assert!(listed.left_out.is_empty(), "{price}");
        }
        for (why, price) in [
            ("a number", serde_json::json!(0.01)),
            ("a price that varies", serde_json::json!("-1")),
            ("a currency sign", serde_json::json!("$0.01")),
            ("per thousand searches", serde_json::json!("10")),
        ] {
            let listed = search(price);
            assert_eq!(listed.prices.unit_prices, None, "{why}");
            assert_eq!(listed.prices.input_price, usd("2"), "{why}");
            assert_eq!(listed.left_out, ["web_search"], "{why}");
        }
        let zero = search("0".into());
        assert_eq!(zero.prices.unit_prices, None);
        assert!(zero.left_out.is_empty());
    }

    #[test]
    fn a_doubt_about_the_unit_gives_no_price() {
        for (why, pricing) in [
            (
                "numbers",
                serde_json::json!({ "prompt": 0.000002, "completion": 0.00001 }),
            ),
            (
                "an exponent",
                serde_json::json!({ "prompt": "2e-6", "completion": "1e-5" }),
            ),
            (
                "a price that varies",
                serde_json::json!({ "prompt": "-1", "completion": "-1" }),
            ),
            (
                "a currency sign",
                serde_json::json!({ "prompt": "$0.000002", "completion": "$0.00001" }),
            ),
            (
                "prices per million",
                serde_json::json!({ "prompt": "2", "completion": "10" }),
            ),
            (
                "prices per thousand",
                serde_json::json!({ "prompt": "0.002", "completion": "0.01" }),
            ),
            (
                "one price alone",
                serde_json::json!({ "prompt": "0.000002" }),
            ),
            (
                "two units that disagree",
                serde_json::json!({
                    "prompt": "0.000002", "completion": "0.00001",
                    "prompt_per_million": "0.002", "completion_per_million": "0.01",
                }),
            ),
            (
                "a price per request on top",
                serde_json::json!({
                    "prompt": "0.000002", "completion": "0.00001", "request": "0.01",
                }),
            ),
            (
                "a price per request alone",
                serde_json::json!({ "request": "0.084000" }),
            ),
            (
                "long prompts in an unknown form",
                serde_json::json!({
                    "prompt": "0.000002", "completion": "0.00001", "tiers": [{ "from": 1000 }],
                }),
            ),
            (
                "another currency",
                serde_json::json!({
                    "prompt": "0.000014", "completion": "0.000056", "currency": "CNY",
                }),
            ),
            (
                "points",
                serde_json::json!({
                    "prompt": "0.000014", "completion": "0.000056", "unit": "points_per_token",
                }),
            ),
            ("text", serde_json::json!("cheap")),
        ] {
            assert_eq!(priced(pricing), Listed::default(), "{why}");
        }
    }

    #[test]
    fn a_free_model_is_free_only_when_the_listing_says_0() {
        let zero = priced(serde_json::json!({ "request": "0.000000" }));
        assert_eq!(zero.prices.input_price, usd("0"));
        assert_eq!(zero.prices.output_price, usd("0"));
        let tokens = priced(serde_json::json!({ "prompt": "0", "completion": "0" }));
        assert_eq!(tokens.prices.output_price, usd("0"));
        assert_eq!(priced(serde_json::json!({})), Listed::default());
    }

    #[test]
    fn long_prompts_are_read_in_both_forms_and_hours_are_named() {
        let tier = |f: &Listed| {
            f.prices
                .price_tiers
                .iter()
                .flatten()
                .map(|t| (t.context_above, t.input_price, t.output_price))
                .collect::<Vec<_>>()
        };
        let expected = [(272_000, usd("0.2"), usd("0.75"))];
        let orca = priced(serde_json::json!({
            "prompt": "0.0000001000", "completion": "0.0000005000",
            "tiers": [
                { "max_input_tokens": 272_000, "prompt": "0.0000001000", "completion": "0.0000005000" },
                { "max_input_tokens": 0, "prompt": "0.0000002000", "completion": "0.0000007500" },
            ],
        }));
        assert_eq!(tier(&orca), expected);
        let open = priced(serde_json::json!({
            "prompt": "0.0000001", "completion": "0.0000005",
            "overrides": [
                { "min_prompt_tokens": 272_000, "prompt": "0.0000002", "completion": "0.00000075" },
                { "utc_start": "01:00", "utc_end": "04:00", "prompt": "0.0000002", "completion": "0.000001" },
            ],
        }));
        assert_eq!(tier(&open), expected);
        assert_eq!(open.left_out, ["overrides"], "prices by the hour");
        // OpenRouter's entry for Claude Haiku 5.5: every cache price rises too.
        let haiku = |one_hour: Value| {
            priced(serde_json::json!({
                "prompt": "0.0000001", "completion": "0.0000005",
                "input_cache_read": "0.00000001", "input_cache_write_1h": "0.0000002",
                "overrides": [{
                    "min_prompt_tokens": 100_000, "prompt": "0.0000005", "completion": "0.0000025",
                    "input_cache_read": "0.00000005", "input_cache_write_1h": one_hour,
                }],
            }))
        };
        let full = haiku(serde_json::json!("0.000001"));
        let long = full.prices.price_tiers.unwrap().remove(0);
        assert_eq!(long.cache_write_1h_price, usd("1"));
        assert!(full.left_out.is_empty());
        let same = haiku(Value::Null);
        let long = same.prices.price_tiers.unwrap().remove(0);
        assert_eq!(long.cache_write_1h_price, None, "the one below holds");
        assert!(same.left_out.is_empty());
    }

    #[test]
    fn one_price_no_model_has_makes_the_whole_listing_suspect() {
        let entry = |id: &str, prompt: &str| {
            model(
                serde_json::json!({ "id": id, "pricing": { "prompt": prompt, "completion": prompt } }),
            )
        };
        // Per thousand tokens: the cheap model alone would pass for $100 a million.
        let catalogue = kpmr::embedded().unwrap();
        let trusted = |models: &[ModelInfo]| names_prices_per_token(models, &catalogue);
        let cheap = entry("lab-own", "0.0001");
        assert!(
            trusted(std::slice::from_ref(&cheap)),
            "nothing to tell it by"
        );
        assert!(!trusted(&[cheap.clone(), entry("dear", "0.015")]));
        assert!(trusted(&[
            entry("varies", "-1"),
            entry("dearest", "0.0002")
        ]));
        // Only cheap ones, but KPMR knows one of them: $0.15 a million, not $150.
        assert!(!trusted(&[cheap, entry("gpt-4o-mini", "0.00015")]));
        assert!(trusted(&[
            entry("gpt-4o-mini", "0.00000015"),
            entry("claude-haiku-4-5", "0.000001"),
            entry("claude-sonnet-4-5", "0.0009")
        ]));
    }

    #[test]
    fn a_price_far_from_the_same_models_in_kpmr_isnt_taken() {
        let catalogue = kpmr::embedded().unwrap();
        let known = catalogue.same_model("gpt-4o-mini");
        assert!(known.is_some());
        let at = |prompt: &str, completion: &str| {
            let entry = serde_json::json!({
                "id": "gpt-4o-mini", "pricing": { "prompt": prompt, "completion": completion },
            });
            prices(&model(entry), known).prices.input_price
        };
        assert_eq!(at("0.00000015", "0.0000006"), usd("0.15"));
        assert_eq!(at("0.0000003", "0.0000012"), usd("0.3"), "a reseller's");
        assert_eq!(at("0.00015", "0.0006"), None, "per thousand tokens");
        assert_eq!(at("0", "0"), None, "0 for a price the gateway doesn't know");
    }

    #[test]
    fn the_output_limit_is_read_from_either_place() {
        let limit = |entry: Value| output_limit(&model(entry));
        assert_eq!(
            limit(serde_json::json!({ "id": "a", "max_completion_tokens": 128_000 })),
            Some(128_000)
        );
        assert_eq!(
            limit(
                serde_json::json!({ "id": "a", "top_provider": { "max_completion_tokens": 64_000 } })
            ),
            Some(64_000)
        );
        assert_eq!(
            limit(serde_json::json!({ "id": "a", "max_completion_tokens": 0 })),
            None
        );
        assert_eq!(limit(serde_json::json!({ "id": "a" })), None);
    }
}
