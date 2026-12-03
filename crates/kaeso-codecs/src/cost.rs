use std::fmt;
use std::panic::RefUnwindSafe;
use std::sync::Arc;

use indexmap::IndexMap;
use kaeso_kpp::Usage;
use serde_json::value::RawValue;
use serde_json::{Map, Value};

/// What a gateway charged for a request, which an encoder writes into the reply's last usage
/// object as `cost`, the member OpenRouter's usage accounting names. A provider's reply never
/// says it, so no decoder fills it and it is not part of [`Usage`].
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
    // A provider's own account of its cost, which goes when its `cost` does.
    details: &'static str,
}

pub(crate) const SNAKE: CostKeys = CostKeys {
    cost: "cost",
    partial: "cost_partial",
    currency: "cost_currency",
    in_currency: "cost_in_currency",
    details: "cost_details",
};

pub(crate) const CAMEL: CostKeys = CostKeys {
    cost: "cost",
    partial: "costPartial",
    currency: "costCurrency",
    in_currency: "costInCurrency",
    details: "costDetails",
};

impl CostKeys {
    pub(crate) fn names(self) -> [&'static str; 5] {
        [
            self.cost,
            self.partial,
            self.currency,
            self.in_currency,
            self.details,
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
