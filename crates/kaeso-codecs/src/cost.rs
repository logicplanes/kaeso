use std::fmt;
use std::panic::RefUnwindSafe;
use std::sync::Arc;

use indexmap::IndexMap;
use kaeso_kpp::Usage;
use serde_json::value::RawValue;
use serde_json::{Map, Value};

/// What a gateway charged for a request, which an encoder writes into the reply's last usage
/// object as `cost`, the member OpenRouter's usage accounting names. It is not part of
/// [`Usage`]: a provider that says what it charged, as OpenRouter does, says it in the usage
/// object [`Usage::raw`] keeps, which [`charged`] reads.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Cost {
    /// The amount in US dollars.
    pub usd: Amount,
    /// Whether a part of the request had no price, so the amount is less than the whole cost.
    pub partial: bool,
    /// The same amount in another currency, for readers who count in it.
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
#[derive(Clone, Debug, PartialEq, Eq)]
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
#[derive(Clone, Debug, PartialEq, Eq)]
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

/// What the usage object a provider sent says it charged for the request, in US dollars, in
/// OpenRouter's usage accounting (<https://openrouter.ai/docs/guides/administration/usage-accounting.md>):
/// `cost`, "the total amount charged to your account", plus, when `is_byok` says the request ran
/// on the account's own provider key, `cost_details.upstream_inference_cost`, which that
/// provider bills on its own
/// (<https://openrouter.ai/docs/cookbook/evaluate-and-optimize/replay-production-prompts.md>).
///
/// It reads the usage of Chat Completions, Responses, Anthropic Messages and Embeddings replies,
/// which carry these members under the same names. `None` when the usage has no `cost`, a
/// `null` or negative one, or, with a bring-your-own key, no upstream cost. Whether a
/// provider's `cost` is what it charged is the caller's to know: only some providers document
/// it so.
pub fn charged(usage: &Usage) -> Option<Amount> {
    use kaeso_kpp::DialectId;
    let raw = usage.raw.as_ref()?;
    let read = [
        DialectId::OpenAiChat,
        DialectId::OpenAiResponses,
        DialectId::AnthropicMessages,
        DialectId::OpenAiEmbeddings,
    ]
    .into_iter()
    .any(|d| raw.origin.is(d));
    if !read {
        return None;
    }
    let usage = raw.value.as_object()?;
    let cost = decimal(usage.get("cost")?)?;
    if usage.get("is_byok") != Some(&Value::Bool(true)) {
        return Amount::parse(&cost);
    }
    let upstream = usage
        .get("cost_details")
        .and_then(|d| d.get("upstream_inference_cost"))
        .and_then(decimal)?;
    Amount::parse(&add(&cost, &upstream)?)
}

// Tiers a reply names whose price Kaeso knows without them: the list price, the batch price a
// batch's results are costed at, and `scale`, which was paid for in advance. `auto` only repeats
// what the request asked.
const LIST_PRICE_TIERS: &[&str] = &[
    "auto",
    "batch",
    "default",
    "on_demand",
    "scale",
    "standard",
    "unspecified",
];

/// Notes the tier, as JSON, that a reply says it was served and billed at (OpenAI's
/// `service_tier`, Gemini's `serviceTier`); anything but a string, such as the `null` some providers send, says nothing.
pub(crate) fn note_tier(usage: &mut Usage, tier: Option<&str>) {
    if let Some(tier) = tier
        .and_then(|json| serde_json::from_str::<String>(json).ok())
        .filter(|t| !t.is_empty() && !LIST_PRICE_TIERS.contains(&t.as_str()))
    {
        usage.billed_as.push(tier);
    }
}

// A JSON number as the plain decimal it stands for, without an exponent. `serde_json` holds a
// fraction as a double and writes the shortest decimal that reads back as it, which is the one
// the provider wrote when that had at most 17 significant digits.
pub(crate) fn decimal(value: &Value) -> Option<String> {
    let text = value.as_number()?.to_string();
    if text.starts_with('-') {
        return None;
    }
    let Some((mantissa, exponent)) = text.split_once(['e', 'E']) else {
        return trimmed(&text);
    };
    let exponent: i32 = exponent.parse().ok()?;
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{fraction}");
    let point = i32::try_from(whole.len()).ok()?.checked_add(exponent)?;
    let out = if point <= 0 {
        format!(
            "0.{}{digits}",
            "0".repeat(usize::try_from(point.checked_neg()?).ok()?)
        )
    } else {
        let point = usize::try_from(point).ok()?;
        if point >= digits.len() {
            format!("{digits}{}", "0".repeat(point - digits.len()))
        } else {
            format!("{}.{}", digits.get(..point)?, digits.get(point..)?)
        }
    };
    trimmed(&out)
}

fn trimmed(decimal: &str) -> Option<String> {
    let decimal = match decimal.split_once('.') {
        Some((whole, fraction)) => {
            let fraction = fraction.trim_end_matches('0');
            if fraction.is_empty() {
                whole.to_owned()
            } else {
                format!("{whole}.{fraction}")
            }
        }
        None => decimal.to_owned(),
    };
    let whole_end = decimal.find('.').unwrap_or(decimal.len());
    let leading = decimal
        .get(..whole_end)?
        .bytes()
        .take_while(|b| *b == b'0')
        .count()
        .min(whole_end.saturating_sub(1));
    decimal.get(leading..).map(str::to_owned)
}

// The sum of two plain decimals, digit by digit.
fn add(a: &str, b: &str) -> Option<String> {
    let split = |s: &str| -> (String, String) {
        let (w, f) = s.split_once('.').unwrap_or((s, ""));
        (w.to_owned(), f.to_owned())
    };
    let ((aw, af), (bw, bf)) = (split(a), split(b));
    let places = af.len().max(bf.len());
    let width = aw.len().max(bw.len()).saturating_add(1);
    let pad = |w: &str, f: &str| format!("{w:0>width$}{f:0<places$}");
    let (x, y) = (pad(&aw, &af), pad(&bw, &bf));
    let mut out = Vec::with_capacity(x.len());
    let mut carry = 0;
    for (p, q) in x.bytes().rev().zip(y.bytes().rev()) {
        if !p.is_ascii_digit() || !q.is_ascii_digit() {
            return None;
        }
        let d = (p - b'0') + (q - b'0') + carry;
        out.push(b'0' + d % 10);
        carry = d / 10;
    }
    out.reverse();
    let digits = String::from_utf8(out).ok()?;
    let point = digits.len().checked_sub(places)?;
    let (whole, fraction) = (digits.get(..point)?, digits.get(point..)?);
    trimmed(&if places == 0 {
        whole.to_owned()
    } else {
        format!("{whole}.{fraction}")
    })
}

/// Says what a reply cost once its final usage is known, for [`crate::EncodeCtx::with_pricer`].
/// Only the reply's last usage object gets the cost; `None` writes none.
#[derive(Clone)]
pub struct Pricer(Arc<Price>);

// `RefUnwindSafe` keeps `EncodeCtx` unwind safe, as it was before it held a pricer.
type Price = dyn Fn(&Usage) -> Option<Cost> + Send + Sync + RefUnwindSafe;

impl Pricer {
    pub fn new(
        price: impl Fn(&Usage) -> Option<Cost> + Send + Sync + RefUnwindSafe + 'static,
    ) -> Self {
        Pricer(Arc::new(price))
    }

    /// A cost that does not depend on the usage, or none: for a reply whose cost is known before
    /// it is encoded.
    pub fn fixed(cost: Option<Cost>) -> Self {
        Pricer::new(move |_| cost.clone())
    }

    pub fn price(&self, usage: &Usage) -> Option<Cost> {
        (self.0)(usage)
    }
}

impl fmt::Debug for Pricer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Pricer")
    }
}

impl PartialEq for Pricer {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// The names of the cost's members in a dialect's usage object.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CostKeys {
    cost: &'static str,
    partial: &'static str,
    currency: &'static str,
    in_currency: &'static str,
    // A provider's own account of its cost, which goes when its `cost` does, and its cost under
    // another name.
    details: &'static str,
    usd: &'static str,
}

pub(crate) const SNAKE: CostKeys = CostKeys {
    cost: "cost",
    partial: "cost_partial",
    currency: "cost_currency",
    in_currency: "cost_in_currency",
    details: "cost_details",
    usd: "cost_usd",
};

pub(crate) const CAMEL: CostKeys = CostKeys {
    cost: "cost",
    partial: "costPartial",
    currency: "costCurrency",
    in_currency: "costInCurrency",
    details: "costDetails",
    usd: "costUsd",
};

impl CostKeys {
    pub(crate) fn names(self) -> [&'static str; 6] {
        [
            self.cost,
            self.partial,
            self.currency,
            self.in_currency,
            self.details,
            self.usd,
        ]
    }

    pub(crate) fn fields(self, cost: &Cost) -> Vec<(&'static str, Value)> {
        let Some(usd) = number(&cost.usd) else {
            return Vec::new();
        };
        let mut fields = vec![(self.cost, usd)];
        if cost.partial {
            fields.push((self.partial, Value::Bool(true)));
        }
        if let Some(local) = &cost.local
            && let Some(amount) = number(&local.amount)
        {
            fields.push((self.currency, Value::String(local.currency.clone())));
            fields.push((self.in_currency, amount));
        }
        fields
    }

    pub(crate) fn strip(self, map: &mut Map<String, Value>) {
        for name in self.names() {
            map.remove(name);
        }
    }
}

// The wire's `cost` is a JSON number, as OpenRouter writes it, and `serde_json::Value` holds a
// fraction only as a double. A decimal of at most 15 significant digits (DBL_DIG) comes back
// from the nearest double as the same decimal, so the text on the wire is exactly the amount;
// a longer amount is left out instead of rounded.
const EXACT_DIGITS: usize = 15;

pub(crate) fn number(amount: &Amount) -> Option<Value> {
    let text = amount.as_str();
    let significant = text
        .trim_start_matches(['0', '.'])
        .trim_end_matches(|c| c == '0' && text.contains('.'))
        .bytes()
        .filter(u8::is_ascii_digit)
        .count();
    if significant > EXACT_DIGITS {
        return None;
    }
    let whole = text.split('.').next().filter(|_| {
        text.split_once('.')
            .is_none_or(|(_, fraction)| fraction.bytes().all(|b| b == b'0'))
    });
    match whole {
        Some(whole) => whole.parse::<u64>().ok().map(Value::from),
        None => serde_json::from_str::<serde_json::Number>(text)
            .ok()
            .map(Value::Number),
    }
}

/// The reply's last usage object as the app gets it: without a pricer as it is, with one
/// without the provider's cost and with the pricer's.
pub(crate) fn priced(
    mut usage: Value,
    of: &Usage,
    pricer: Option<&Pricer>,
    keys: CostKeys,
) -> Value {
    if let (Some(pricer), Value::Object(map)) = (pricer, &mut usage) {
        keys.strip(map);
        for (name, value) in pricer.price(of).iter().flat_map(|c| keys.fields(c)) {
            map.insert(name.to_owned(), value);
        }
    }
    usage
}

/// A usage object that is not the reply's last, or whose counts Kaeso will still complete:
/// with a pricer it loses the provider's cost and gets none.
pub(crate) fn unpriced(mut usage: Value, pricer: Option<&Pricer>, keys: CostKeys) -> Value {
    if let (Some(_), Value::Object(map)) = (pricer, &mut usage) {
        keys.strip(map);
    }
    usage
}

/// [`priced`] or, with `of` `None`, [`unpriced`] for a usage object as the provider wrote it,
/// with its members in their order; `None` when nothing changes.
pub(crate) fn priced_raw(
    usage: &RawValue,
    of: Option<&Usage>,
    pricer: &Pricer,
    keys: CostKeys,
) -> Option<Box<RawValue>> {
    let cost = of.and_then(|u| pricer.price(u));
    if cost.is_none() && !keys.names().iter().any(|n| usage.get().contains(n)) {
        return None;
    }
    let mut map = serde_json::from_str::<IndexMap<String, Box<RawValue>>>(usage.get()).ok()?;
    let before = map.len();
    for name in keys.names() {
        map.shift_remove(name);
    }
    if cost.is_none() && map.len() == before {
        return None;
    }
    for (name, value) in cost.iter().flat_map(|c| keys.fields(c)) {
        map.insert(
            name.to_owned(),
            serde_json::value::to_raw_value(&value).ok()?,
        );
    }
    serde_json::value::to_raw_value(&map).ok()
}

/// The JSON object `data` with the member at `path` set to `value`; `None` when it has none.
pub(crate) fn with_member(data: &str, path: &[&str], value: &RawValue) -> Option<String> {
    let (first, rest) = path.split_first()?;
    let mut map = serde_json::from_str::<IndexMap<String, &RawValue>>(data).ok()?;
    let slot = map.get_mut(*first)?;
    if rest.is_empty() {
        *slot = value;
        return serde_json::to_string(&map).ok();
    }
    let inner = RawValue::from_string(with_member(slot.get(), rest, value)?).ok()?;
    *slot = &inner;
    serde_json::to_string(&map).ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_usage_says_what_its_provider_charged_in_openrouters_accounting() {
        use kaeso_kpp::{DialectId, Origin, RawUsage};
        let usage = |dialect: DialectId, raw: Value| {
            let mut u = Usage::new(194, 2);
            u.raw = Some(RawUsage::new(Origin::new(dialect), raw));
            u
        };
        let charged = |u: &Usage| super::charged(u).map(|a| a.as_str().to_owned());
        let chat = |raw: Value| charged(&usage(DialectId::OpenAiChat, raw));
        assert_eq!(
            chat(serde_json::json!({ "cost": 0.000484 })).as_deref(),
            Some("0.000484")
        );
        assert_eq!(
            chat(serde_json::json!({ "cost": 0.0000012 })).as_deref(),
            Some("0.0000012"),
            "a double written with an exponent reads as its plain decimal"
        );
        assert_eq!(chat(serde_json::json!({ "cost": 0 })).as_deref(), Some("0"));
        assert_eq!(chat(serde_json::json!({ "cost": 2 })).as_deref(), Some("2"));
        assert_eq!(
            chat(serde_json::json!({
                "cost": 0.0001, "is_byok": true,
                "cost_details": { "upstream_inference_cost": 0.0019 }
            }))
            .as_deref(),
            Some("0.002"),
            "with a bring-your-own key, the fee and what the provider billed the key"
        );
        assert_eq!(
            chat(
                serde_json::json!({ "cost": 0.0001, "is_byok": true, "cost_details": { "upstream_inference_cost": null } })
            ),
            None,
            "a bring-your-own key without the upstream cost leaves the charge unknown"
        );
        assert_eq!(chat(serde_json::json!({ "cost": null })), None);
        assert_eq!(chat(serde_json::json!({ "cost": -1 })), None);
        assert_eq!(chat(serde_json::json!({ "prompt_tokens": 194 })), None);
        for dialect in [
            DialectId::OpenAiResponses,
            DialectId::AnthropicMessages,
            DialectId::OpenAiEmbeddings,
        ] {
            assert_eq!(
                charged(&usage(dialect, serde_json::json!({ "cost": 0.95 }))).as_deref(),
                Some("0.95"),
                "{dialect:?}"
            );
        }
        assert_eq!(
            charged(&usage(
                DialectId::OpenAiImages,
                serde_json::json!({ "cost": 0.04 })
            )),
            None,
            "only text and embedding replies"
        );
        assert_eq!(charged(&Usage::new(1, 1)), None, "no usage object kept");
    }

    #[test]
    fn decimals_add_and_read_without_a_float() {
        assert_eq!(super::add("0.0001", "0.0019").as_deref(), Some("0.002"));
        assert_eq!(super::add("9.99", "0.01").as_deref(), Some("10"));
        assert_eq!(super::add("12", "0.345").as_deref(), Some("12.345"));
        assert_eq!(super::add("0", "0").as_deref(), Some("0"));
        for (json, plain) in [
            ("1e-10", "0.0000000001"),
            ("1.25e3", "1250"),
            ("12.5e-1", "1.25"),
            ("0.00042", "0.00042"),
            ("3", "3"),
        ] {
            let v: Value = serde_json::from_str(json).unwrap();
            assert_eq!(super::decimal(&v).as_deref(), Some(plain), "{json}");
        }
    }

    use super::*;
    use proptest::prelude::*;

    fn digits(a: &str) -> String {
        let (whole, fraction) = a.split_once('.').unwrap_or((a, ""));
        let whole = whole.trim_start_matches('0');
        let fraction = fraction.trim_end_matches('0');
        format!("{}.{fraction}", if whole.is_empty() { "0" } else { whole })
    }

    // The number's text as a plain decimal: `3.15e-7` → `0.000000315`.
    fn plain(n: &Value) -> String {
        let text = n.to_string();
        let Some((mantissa, exp)) = text.split_once(['e', 'E']) else {
            return digits(&text);
        };
        let exp: i32 = exp.parse().unwrap();
        let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        let all = format!("{whole}{fraction}");
        let point = i32::try_from(whole.len()).unwrap() + exp;
        let text = if point <= 0 {
            format!("0.{}{all}", "0".repeat(usize::try_from(-point).unwrap()))
        } else if usize::try_from(point).unwrap() >= all.len() {
            format!(
                "{all}{}",
                "0".repeat(usize::try_from(point).unwrap() - all.len())
            )
        } else {
            let (a, b) = all.split_at(usize::try_from(point).unwrap());
            format!("{a}.{b}")
        };
        digits(&text)
    }

    proptest! {
        #[test]
        fn an_amount_of_up_to_fifteen_digits_is_written_as_itself(
            whole in 0u64..1_000_000,
            fraction in 0u64..1_000_000_000,
            shift in 0usize..9,
        ) {
            let amount = format!("{whole}.{}{fraction:09}", "0".repeat(shift));
            let amount = Amount::parse(&amount).unwrap();
            match number(&amount) {
                Some(n) => prop_assert_eq!(plain(&n), digits(amount.as_str())),
                None => {
                    let significant = digits(amount.as_str())
                        .trim_start_matches(['0', '.'])
                        .bytes()
                        .filter(u8::is_ascii_digit)
                        .count();
                    prop_assert!(significant > EXACT_DIGITS, "{}", amount.as_str());
                }
            }
        }
    }

    #[test]
    fn trailing_zeros_of_a_fraction_are_no_digits_of_the_amount() {
        let n = number(&Amount::parse("0.123456789012345000").unwrap()).unwrap();
        assert_eq!(n.to_string(), "0.123456789012345");
        assert!(number(&Amount::parse("0.1234567890123456").unwrap()).is_none());
        assert_eq!(number(&Amount::parse("100").unwrap()).unwrap(), 100);
    }
}
