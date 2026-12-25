//! JSON Kaeso stored itself, which a newer release may have written: after going back to an
//! earlier release, and while two run side by side in a rolling update.
//!
//! The types stay strict, so the API refuses a field it doesn't know; [`read`] leaves such a
//! field out of what it reads, and [`keeping`] keeps it in what is written back. What narrows
//! where something applies is never left out alone, since it would then apply more widely: a unit
//! price with a condition this release doesn't know is left out whole, and a route with such a
//! rule can't be read: its alias keeps its name and answers no request.

use std::cell::Cell;
use std::collections::BTreeSet;

use serde::de::value::StringDeserializer;
use serde::de::{DeserializeOwned, DeserializeSeed, Error as _, IntoDeserializer, Visitor};
use serde::{Deserialize, Deserializer, Serialize, de};
use serde_json::{Error, Map, Value};

use crate::id::CatalogueModelId;

thread_local! {
    static READING: Cell<bool> = const { Cell::new(false) };
}

struct Reading(bool);

impl Reading {
    fn start() -> Reading {
        Reading(READING.replace(true))
    }
}

impl Drop for Reading {
    fn drop(&mut self) {
        READING.set(self.0);
    }
}

/// Reads stored JSON, leaving out the fields this release doesn't know.
pub fn read<T: DeserializeOwned>(value: Value) -> Result<T, Error> {
    let _reading = Reading::start();
    T::deserialize(Stored {
        value,
        whole: false,
    })
}

/// Whether [`read`] is reading on this thread, for a type that refuses unknown fields itself.
pub fn reading() -> bool {
    READING.get()
}

/// Every model stored JSON names, also where this release can't read it.
pub fn models_named(value: &Value) -> BTreeSet<CatalogueModelId> {
    match value {
        Value::String(s) => s.parse().into_iter().collect(),
        Value::Array(items) => items.iter().flat_map(models_named).collect(),
        Value::Object(fields) => fields.values().flat_map(models_named).collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) => BTreeSet::new(),
    }
}

/// For a variant of a tagged enum, whose content serde reads past [`read`].
pub(crate) fn variant<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    inner(d, false)
}

/// As [`variant`], for one that decides where a request goes: a field of its own that this
/// release doesn't know is an error, one of the steps in it isn't.
pub(crate) fn condition<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    inner(d, true)
}

fn inner<'de, D, T>(d: D, whole: bool) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    if !reading() {
        return T::deserialize(d);
    }
    let value = Value::deserialize(d)?;
    T::deserialize(Stored { value, whole }).map_err(D::Error::custom)
}

/// For a list whose items hold conditions: [`read`] leaves out an item it doesn't know whole.
pub(crate) fn known_items<'de, D, T>(d: D) -> Result<Option<Vec<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    if !reading() {
        return Option::<Vec<T>>::deserialize(d);
    }
    let items = Option::<Vec<Value>>::deserialize(d)?;
    Ok(items.map(|items| {
        items
            .into_iter()
            .filter_map(|item| T::deserialize(item).ok())
            .collect()
    }))
}

/// `new` as JSON to store over `stored`, with what `stored` holds and this release doesn't know.
/// What didn't change stays as it is stored.
pub fn keeping<T: Serialize + DeserializeOwned>(stored: &Value, new: &T) -> Result<Value, Error> {
    let new = serde_json::to_value(new)?;
    let Ok(known) = read::<T>(stored.clone()) else {
        return Ok(new);
    };
    Ok(merged(stored, &serde_json::to_value(known)?, new))
}

// Whether two objects are the same thing changed, not one thing in the place of another: a step
// and a rule of a route name their kind.
fn same_kind(a: &Map<String, Value>, b: &Map<String, Value>) -> bool {
    ["type", "field"].iter().all(|k| a.get(*k) == b.get(*k))
}

fn merged(stored: &Value, known: &Value, new: Value) -> Value {
    if *known == new {
        return stored.clone();
    }
    match (stored, known, new) {
        (Value::Object(stored), Value::Object(known), Value::Object(mut new))
            if same_kind(known, &new) =>
        {
            for (key, stored) in stored {
                match (known.get(key), new.remove(key)) {
                    (Some(known), Some(value)) => {
                        new.insert(key.clone(), merged(stored, known, value));
                    }
                    (None, Some(value)) => {
                        new.insert(key.clone(), value);
                    }
                    (Some(_), None) => {}
                    (None, None) => {
                        new.insert(key.clone(), stored.clone());
                    }
                }
            }
            Value::Object(new)
        }
        // An item that stays, wherever it moved, stays as stored; the others are new.
        (Value::Array(stored), Value::Array(known), Value::Array(new))
            if stored.len() == known.len() =>
        {
            let alone = stored.len() == 1 && new.len() == 1;
            Value::Array(
                new.into_iter()
                    .map(|item| {
                        let at = known.iter().position(|k| *k == item);
                        match (
                            at.and_then(|i| stored.get(i)),
                            stored.first(),
                            known.first(),
                        ) {
                            (Some(stored), ..) => stored.clone(),
                            (None, Some(stored), Some(known)) if alone => {
                                merged(stored, known, item)
                            }
                            _ => item,
                        }
                    })
                    .collect(),
            )
        }
        (_, _, new) => new,
    }
}

struct Stored {
    value: Value,
    // Whether a field of this object that its type doesn't know is an error.
    whole: bool,
}

impl From<Value> for Stored {
    fn from(value: Value) -> Stored {
        Stored {
            value,
            whole: false,
        }
    }
}

impl<'de> Deserializer<'de> for Stored {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self.value {
            Value::Array(items) => visitor.visit_seq(Items(items.into_iter())),
            Value::Object(fields) => visitor.visit_map(Entries {
                fields: fields.into_iter(),
                value: None,
            }),
            other => other.deserialize_any(visitor),
        }
    }

    fn deserialize_struct<V: Visitor<'de>>(
        mut self,
        _name: &'static str,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        if let Value::Object(object) = &mut self.value
            && !self.whole
        {
            object.retain(|name, _| fields.contains(&name.as_str()));
        }
        self.deserialize_any(visitor)
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self.value {
            Value::Null => visitor.visit_none(),
            _ => visitor.visit_some(self),
        }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value, Error> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        name: &'static str,
        variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        self.value.deserialize_enum(name, variants, visitor)
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf unit
        unit_struct seq tuple tuple_struct map identifier ignored_any
    }
}

struct Items(std::vec::IntoIter<Value>);

impl<'de> de::SeqAccess<'de> for Items {
    type Error = Error;

    fn next_element_seed<S: DeserializeSeed<'de>>(
        &mut self,
        seed: S,
    ) -> Result<Option<S::Value>, Error> {
        self.0
            .next()
            .map(|item| seed.deserialize(Stored::from(item)))
            .transpose()
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.0.len())
    }
}

struct Entries {
    fields: serde_json::map::IntoIter,
    value: Option<Value>,
}

impl<'de> de::MapAccess<'de> for Entries {
    type Error = Error;

    fn next_key_seed<S: DeserializeSeed<'de>>(
        &mut self,
        seed: S,
    ) -> Result<Option<S::Value>, Error> {
        let Some((name, value)) = self.fields.next() else {
            return Ok(None);
        };
        self.value = Some(value);
        let name: StringDeserializer<Error> = name.into_deserializer();
        seed.deserialize(name).map(Some)
    }

    fn next_value_seed<S: DeserializeSeed<'de>>(&mut self, seed: S) -> Result<S::Value, Error> {
        let value = self
            .value
            .take()
            .ok_or_else(|| Error::custom("a value without its key"))?;
        seed.deserialize(Stored::from(value))
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.fields.len())
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;
    use serde_json::json;

    use super::*;
    use crate::catalogue::Fields;
    use crate::catalogue::route::Step;
    use crate::providers::DecisionsApi;

    fn refused<T: DeserializeOwned + std::fmt::Debug>(value: &Value) {
        let e = serde_json::from_value::<T>(value.clone()).unwrap_err();
        assert!(e.to_string().contains("unknown field"), "{e}");
    }

    #[test]
    fn prices_and_overrides_are_read_without_the_fields_a_newer_release_stored() {
        let stored = json!({
            "input_price": "2.5",
            "price_of_tomorrow": "9",
            "price_tiers": [{ "context_above": 200000, "input_price": "5", "tomorrow": "1" }],
            "decisions": { "question_types": ["choice"], "tomorrow": true },
        });
        refused::<Fields>(&stored);
        let read: Fields = read(stored).unwrap();
        assert_eq!(read.input_price, Some(dec!(2.5)));
        let tiers = read.price_tiers.unwrap();
        assert_eq!(tiers.len(), 1);
        assert_eq!(tiers[0].input_price, Some(dec!(5)));
        assert!(read.decisions.is_some());
    }

    #[test]
    fn a_unit_price_with_an_unknown_condition_is_left_out_not_applied_to_everything() {
        let stored = json!({ "unit_prices": [
            { "per": "image", "of": "output", "usd": "0.04" },
            { "per": "image", "of": "output", "usd": "0.40", "moon": "full" },
        ] });
        refused::<Fields>(&stored);
        let units = read::<Fields>(stored).unwrap().unit_prices.unwrap();
        assert_eq!(units.len(), 1);
        assert_eq!(units[0].usd, dec!(0.04));
        let none = json!({ "unit_prices": [{ "per": "image", "of": "output", "usd": "1", "moon": "full" }] });
        assert_eq!(
            read::<Fields>(none).unwrap().unit_prices,
            Some(Vec::new()),
            "the project still has prices of its own, so the catalogue's don't take over"
        );
    }

    fn model(extra: Value) -> Value {
        let mut step = json!({ "type": "model", "model": crate::id::CatalogueModelId::from_uuid(uuid::Uuid::nil()) });
        for (k, v) in extra.as_object().unwrap() {
            step[k] = v.clone();
        }
        step
    }

    fn condition(rule: Value, then: Value) -> Value {
        json!({ "type": "condition", "match": "all", "rules": [rule], "then": then, "else": model(json!({})) })
    }

    #[test]
    fn a_route_is_read_without_unknown_settings_of_its_steps_but_never_past_an_unknown_rule() {
        let tokens = json!({ "field": "input_tokens", "op": "at_least", "value": 10 });
        let known = condition(
            tokens.clone(),
            model(json!({ "fallback": model(json!({})) })),
        );
        let plain: Step = serde_json::from_value(known.clone()).unwrap();
        assert_eq!(read::<Step>(known).unwrap(), plain);

        let newer = condition(
            tokens.clone(),
            model(json!({ "fallback": model(json!({ "tomorrow": 1 })), "tomorrow": 2 })),
        );
        refused::<Step>(&newer);
        assert_eq!(read::<Step>(newer).unwrap(), plain);

        let mut narrower = tokens;
        narrower["tomorrow"] = json!(true);
        assert!(read::<Step>(condition(narrower, model(json!({})))).is_err());
        let mut whole = condition(
            json!({ "field": "input_tokens", "op": "at_least", "value": 10 }),
            model(json!({})),
        );
        whole["unless"] = json!([]);
        assert!(read::<Step>(whole).is_err());
        assert!(read::<Step>(json!({ "type": "tomorrow" })).is_err());
    }

    #[test]
    fn the_models_of_an_unreadable_route_are_found_wherever_it_names_them() {
        let id = |n: u128| CatalogueModelId::from_uuid(uuid::Uuid::from_u128(n));
        let route = json!({
            "type": "tomorrow", "name": "model", "after": 3,
            "steps": [{ "type": "model", "model": id(1) }, { "unless": { "models": [id(2), id(1)] } }],
        });
        assert_eq!(models_named(&route), BTreeSet::from([id(1), id(2)]));
        assert!(models_named(&json!({ "type": "tomorrow" })).is_empty());
    }

    #[test]
    fn a_custom_providers_decisions_api_is_read_without_unknown_fields() {
        let stored = json!({ "format": "system_one", "path": "/v1/systemone", "media": "none", "tomorrow": 1 });
        refused::<DecisionsApi>(&stored);
        let mut known = stored.clone();
        known.as_object_mut().unwrap().remove("tomorrow");
        assert_eq!(
            read::<DecisionsApi>(stored).unwrap(),
            serde_json::from_value(known).unwrap()
        );
    }

    #[test]
    fn what_an_update_doesnt_know_stays_and_what_it_changes_changes() {
        let stored = json!({
            "input_price": "2", "output_price": "8", "price_of_tomorrow": "9",
            "price_tiers": [{ "context_above": 200000, "input_price": "5", "tomorrow": "1" }],
        });
        let mut new: Fields = read(stored.clone()).unwrap();
        assert_eq!(keeping(&stored, &new).unwrap(), stored, "nothing changed");
        new.input_price = Some(dec!(3));
        new.output_price = None;
        assert_eq!(
            keeping(&stored, &new).unwrap(),
            json!({
                "input_price": "3", "price_of_tomorrow": "9",
                "price_tiers": [{ "context_above": 200000, "input_price": "5", "tomorrow": "1" }],
            })
        );
    }

    #[test]
    fn a_step_that_stays_keeps_its_unknown_settings_and_one_in_its_place_takes_none() {
        let stored = json!({ "type": "split", "by": "request", "branches": [
            { "weight": 40, "step": model(json!({ "tomorrow": 1 })) },
            { "weight": 60, "step": model(json!({})) },
        ] });
        let mut new: Step = read(stored.clone()).unwrap();
        let Step::Split(split) = &mut new else {
            panic!("a split")
        };
        split.branches.swap(0, 1);
        let kept = keeping(&stored, &new).unwrap();
        assert_eq!(kept["branches"][1]["step"]["tomorrow"], 1);
        assert_eq!(kept["branches"][0]["step"].get("tomorrow"), None);

        let other: Step = serde_json::from_value(condition(
            json!({ "field": "input_tokens", "op": "at_least", "value": 1 }),
            model(json!({})),
        ))
        .unwrap();
        let stored = model(json!({ "tomorrow": 1 }));
        assert_eq!(keeping(&stored, &other).unwrap().get("tomorrow"), None);
    }
}
