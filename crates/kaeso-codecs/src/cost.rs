use std::fmt;
use std::sync::Arc;

use indexmap::IndexMap;
use kaeso_kpp::{Amount, Cost, Usage};
use serde_json::Value;
use serde_json::value::RawValue;

/// Says what a reply cost once its final usage is known, for [`crate::EncodeCtx::with_pricer`]
/// and [`crate::StreamPassthrough::price`]. `None` writes no cost.
#[derive(Clone)]
pub struct Pricer(Arc<Price>);

type Price = dyn Fn(&Usage) -> Option<Cost> + Send + Sync;

impl Pricer {
    pub fn new(price: impl Fn(&Usage) -> Option<Cost> + Send + Sync + 'static) -> Self {
        Pricer(Arc::new(price))
    }

    /// A cost that does not depend on the usage, or none.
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

/// The names of the cost's fields in a dialect's usage object.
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
}

// The wire's `cost` is a JSON number, as OpenRouter writes it, and `serde_json::Value` holds a
// fraction only as a double. A decimal of up to 15 significant digits is written from a double
// exactly as it was read (IEEE 754), so the amount is refused beyond that instead of rounded.
const EXACT_DIGITS: usize = 15;

fn number(amount: &Amount) -> Option<Value> {
    let text = amount.as_str();
    let significant = text
        .trim_start_matches(['0', '.'])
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

/// The usage object as the app gets it: without a pricer as it is, with one without the
/// provider's cost and with the pricer's.
pub(crate) fn priced(
    mut usage: Value,
    of: &Usage,
    pricer: Option<&Pricer>,
    keys: CostKeys,
) -> Value {
    if let (Some(pricer), Value::Object(map)) = (pricer, &mut usage) {
        for name in keys.names() {
            map.remove(name);
        }
        for (name, value) in pricer.price(of).iter().flat_map(|c| keys.fields(c)) {
            map.insert(name.to_owned(), value);
        }
    }
    usage
}

/// A usage object that is not the reply's last: with a pricer it loses the provider's cost.
pub(crate) fn unpriced(mut usage: Value, pricer: Option<&Pricer>, keys: CostKeys) -> Value {
    if let (Some(_), Value::Object(map)) = (pricer, &mut usage) {
        for name in keys.names() {
            map.remove(name);
        }
    }
    usage
}

/// [`priced`] for a usage object as the provider wrote it, with its members in their order.
pub(crate) fn priced_raw(
    usage: &RawValue,
    of: &Usage,
    pricer: &Pricer,
    keys: CostKeys,
) -> Option<Box<RawValue>> {
    let mut map = serde_json::from_str::<IndexMap<String, Box<RawValue>>>(usage.get()).ok()?;
    for name in keys.names() {
        map.shift_remove(name);
    }
    for (name, value) in pricer.price(of).iter().flat_map(|c| keys.fields(c)) {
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
