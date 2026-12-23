//! The one-pass reading of a plain `chat.completion.chunk`: one choice at index 0 whose delta
//! adds text, one reasoning field's text or one call's arguments, beside nothing but the envelope
//! and members written as `null`. Every level is read in the same pass, borrowing the text; any
//! other chunk, or one with a repeated key, is refused so that the full reading takes it.

use std::borrow::Cow;
use std::fmt;

use serde::Deserialize;
use serde::de::{DeserializeSeed, Deserializer, Error, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde_json::value::RawValue;
use serde_json::{Map, Value};

use super::stream::ENVELOPE_KEYS;
use crate::wire::{Key, carriable};

pub(super) struct Chunk<'a> {
    pub(super) envelope: [Option<&'a RawValue>; ENVELOPE_KEYS.len()],
    pub(super) obfuscation: Option<&'a RawValue>,
    pub(super) kv: Nulls<'a>,
    pub(super) cv: Nulls<'a>,
    pub(super) dv: Nulls<'a>,
    pub(super) role: Option<Cow<'a, str>>,
    pub(super) text: Option<Cow<'a, str>>,
    pub(super) thought: Option<(&'static str, Cow<'a, str>)>,
    pub(super) call: Option<Call<'a>>,
}

pub(super) struct Call<'a> {
    pub(super) index: u32,
    pub(super) ty: Option<Cow<'a, str>>,
    pub(super) arguments: Cow<'a, str>,
    pub(super) v: Nulls<'a>,
    pub(super) fv: Nulls<'a>,
}

pub(super) fn read<'a>(
    data: &'a str,
    reasoning_fields: &'static [&'static str],
) -> Option<Chunk<'a>> {
    let mut de = serde_json::Deserializer::from_str(data);
    let chunk = Top(reasoning_fields).deserialize(&mut de).ok()?;
    de.end().ok()?;
    Some(chunk)
}

fn refused<E: Error>() -> E {
    E::custom("")
}

fn is_null(value: &RawValue) -> bool {
    value.get() == "null"
}

// Several times the keys any provider's chunk has at one level. Each key is compared with those
// before it, so an object with more is left to the full reading.
const MOST_KEYS: usize = 64;

// The key, refused where the object already had it.
fn first<'a, E: Error>(seen: &mut Vec<Cow<'a, str>>, key: Cow<'a, str>) -> Result<Cow<'a, str>, E> {
    if seen.len() == MOST_KEYS || seen.contains(&key) {
        return Err(refused());
    }
    seen.push(key.clone());
    Ok(key)
}

// The members written as `null` that the full reading keeps verbatim: its declared ones first,
// then the others, each in the order written.
#[derive(Default)]
pub(super) struct Nulls<'a> {
    declared: Vec<Cow<'a, str>>,
    other: Vec<Cow<'a, str>>,
}

impl<'a> Nulls<'a> {
    // Refuses a member that isn't `null`, or whose name the chunk form can't carry.
    fn add<E: Error>(
        &mut self,
        key: Cow<'a, str>,
        value: &RawValue,
        declared: &[&str],
    ) -> Result<(), E> {
        if !is_null(value) {
            return Err(refused());
        }
        self.null(key, declared)
    }

    fn null<E: Error>(&mut self, key: Cow<'a, str>, declared: &[&str]) -> Result<(), E> {
        if declared.contains(&key.as_ref()) {
            self.declared.push(key);
        } else if carriable(&key) {
            self.other.push(key);
        } else {
            return Err(refused());
        }
        Ok(())
    }

    pub(super) fn into_form(self, form: &mut Map<String, Value>, name: &str) {
        if self.declared.is_empty() && self.other.is_empty() {
            return;
        }
        let nulls = self
            .declared
            .into_iter()
            .chain(self.other)
            .map(|k| (k.into_owned(), Value::Null))
            .collect();
        form.insert(name.to_owned(), Value::Object(nulls));
    }
}

struct Top(&'static [&'static str]);

impl<'de> DeserializeSeed<'de> for Top {
    type Value = Chunk<'de>;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Chunk<'de>, D::Error> {
        deserializer.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for Top {
    type Value = Chunk<'de>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a chunk")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Chunk<'de>, A::Error> {
        let mut seen = Vec::new();
        let mut envelope = [None; ENVELOPE_KEYS.len()];
        let mut obfuscation = None;
        let mut kv = Nulls::default();
        let mut choice = None;
        while let Some(Key(key)) = map.next_key::<Key<'de>>()? {
            let key = first(&mut seen, key)?;
            if let Some(i) = ENVELOPE_KEYS.iter().position(|k| *k == key) {
                *envelope.get_mut(i).ok_or_else(refused)? = Some(map.next_value()?);
                continue;
            }
            match key.as_ref() {
                "obfuscation" => obfuscation = Some(map.next_value()?),
                "choices" => choice = Some(map.next_value_seed(OnlyChoice(self.0))?),
                _ => kv.add(key, map.next_value()?, &["usage"])?,
            }
        }
        let (cv, delta) = choice.ok_or_else(refused)?;
        Ok(Chunk {
            envelope,
            obfuscation,
            kv,
            cv,
            dv: delta.dv,
            role: delta.role,
            text: delta.text,
            thought: delta.thought,
            call: delta.call,
        })
    }
}

struct Delta<'a> {
    dv: Nulls<'a>,
    role: Option<Cow<'a, str>>,
    text: Option<Cow<'a, str>>,
    thought: Option<(&'static str, Cow<'a, str>)>,
    call: Option<Call<'a>>,
}

// The only choice of `choices`, at index 0.
struct OnlyChoice(&'static [&'static str]);

impl<'de> DeserializeSeed<'de> for OnlyChoice {
    type Value = (Nulls<'de>, Delta<'de>);

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_seq(self)
    }
}

impl<'de> Visitor<'de> for OnlyChoice {
    type Value = (Nulls<'de>, Delta<'de>);

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("one choice")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let choice = seq.next_element_seed(Choice(self.0))?.ok_or_else(refused)?;
        if seq.next_element::<IgnoredAny>()?.is_some() {
            return Err(refused());
        }
        Ok(choice)
    }
}

struct Choice(&'static [&'static str]);

impl<'de> DeserializeSeed<'de> for Choice {
    type Value = (Nulls<'de>, Delta<'de>);

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for Choice {
    type Value = (Nulls<'de>, Delta<'de>);

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a choice")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut seen = Vec::new();
        let mut cv = Nulls::default();
        let mut indexed = false;
        let mut delta = None;
        while let Some(Key(key)) = map.next_key::<Key<'de>>()? {
            let key = first(&mut seen, key)?;
            match key.as_ref() {
                "index" => {
                    let index: &RawValue = map.next_value()?;
                    if index.get() != "0" {
                        return Err(refused());
                    }
                    indexed = true;
                }
                "delta" => delta = Some(map.next_value_seed(DeltaSeed(self.0))?),
                _ => cv.add(key, map.next_value()?, &["index", "delta", "finish_reason"])?,
            }
        }
        match delta {
            Some(delta) if indexed => Ok((cv, delta)),
            _ => Err(refused()),
        }
    }
}

struct DeltaSeed(&'static [&'static str]);

impl<'de> DeserializeSeed<'de> for DeltaSeed {
    type Value = Delta<'de>;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Delta<'de>, D::Error> {
        deserializer.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for DeltaSeed {
    type Value = Delta<'de>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a delta")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Delta<'de>, A::Error> {
        const DECLARED: &[&str] = &["role", "content", "refusal", "tool_calls"];
        let mut seen = Vec::new();
        let mut delta = Delta {
            dv: Nulls::default(),
            role: None,
            text: None,
            thought: None,
            call: None,
        };
        while let Some(Key(key)) = map.next_key::<Key<'de>>()? {
            let key = first(&mut seen, key)?;
            match key.as_ref() {
                "role" => match map.next_value::<Option<Key<'de>>>()? {
                    Some(Key(role)) => delta.role = Some(role),
                    None => delta.dv.null(key, DECLARED)?,
                },
                "content" => match map.next_value::<Option<Key<'de>>>()? {
                    Some(Key(text)) => delta.text = Some(text),
                    None => delta.dv.null(key, DECLARED)?,
                },
                "tool_calls" => match map.next_value::<Option<OnlyCall<'de>>>()? {
                    Some(OnlyCall(call)) => delta.call = Some(call),
                    None => delta.dv.null(key, DECLARED)?,
                },
                name => match self.0.iter().find(|f| **f == name) {
                    Some(field) => match map.next_value::<Option<Key<'de>>>()? {
                        Some(Key(piece)) if !piece.is_empty() && delta.thought.is_none() => {
                            delta.thought = Some((*field, piece));
                        }
                        Some(_) => return Err(refused()),
                        None => delta.dv.null(key, DECLARED)?,
                    },
                    None => delta.dv.add(key, map.next_value()?, DECLARED)?,
                },
            }
        }
        Ok(delta)
    }
}

// The only entry of `tool_calls`: a call's index and arguments, beside its type and `null`s.
struct OnlyCall<'a>(Call<'a>);

impl<'de: 'a, 'a> Deserialize<'de> for OnlyCall<'a> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Entries;
        impl<'de> Visitor<'de> for Entries {
            type Value = OnlyCall<'de>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("one call")
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let call = seq.next_element::<Entry<'de>>()?.ok_or_else(refused)?;
                if seq.next_element::<IgnoredAny>()?.is_some() {
                    return Err(refused());
                }
                Ok(OnlyCall(call.0))
            }
        }
        deserializer.deserialize_seq(Entries)
    }
}

struct Entry<'a>(Call<'a>);

impl<'de: 'a, 'a> Deserialize<'de> for Entry<'a> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Members;
        impl<'de> Visitor<'de> for Members {
            type Value = Entry<'de>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a call")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                const DECLARED: &[&str] = &["index", "id", "type", "function"];
                let mut seen = Vec::new();
                let mut v = Nulls::default();
                let mut index = None;
                let mut ty = None;
                let mut function = None;
                while let Some(Key(key)) = map.next_key::<Key<'de>>()? {
                    let key = first(&mut seen, key)?;
                    match key.as_ref() {
                        "index" => index = Some(map.next_value::<u32>()?),
                        "type" => match map.next_value::<Option<Key<'de>>>()? {
                            Some(Key(t)) => ty = Some(t),
                            None => v.null(key, DECLARED)?,
                        },
                        "function" => function = Some(map.next_value::<Function<'de>>()?),
                        _ => v.add(key, map.next_value()?, DECLARED)?,
                    }
                }
                let (Some(index), Some(Function { arguments, fv })) = (index, function) else {
                    return Err(refused());
                };
                Ok(Entry(Call {
                    index,
                    ty,
                    arguments,
                    v,
                    fv,
                }))
            }
        }
        deserializer.deserialize_map(Members)
    }
}

struct Function<'a> {
    arguments: Cow<'a, str>,
    fv: Nulls<'a>,
}

impl<'de: 'a, 'a> Deserialize<'de> for Function<'a> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Members;
        impl<'de> Visitor<'de> for Members {
            type Value = Function<'de>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a function")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut seen = Vec::new();
                let mut fv = Nulls::default();
                let mut arguments = None;
                while let Some(Key(key)) = map.next_key::<Key<'de>>()? {
                    let key = first(&mut seen, key)?;
                    match key.as_ref() {
                        "arguments" => arguments = Some(map.next_value::<Key<'de>>()?.0),
                        _ => fv.add(key, map.next_value()?, &["name", "arguments"])?,
                    }
                }
                Ok(Function {
                    arguments: arguments.ok_or_else(refused)?,
                    fv,
                })
            }
        }
        deserializer.deserialize_map(Members)
    }
}
