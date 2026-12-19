//! The members of a text or tool argument delta that the logged fast path reads.

use std::borrow::Cow;
use std::fmt;

use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};

/// A delta event, read in one pass. Every member it doesn't keep is still read whole the way
/// `serde_json::Value` reads it (lone surrogates, numbers out of range, nesting depth), so an
/// event this accepts is one the full path reads as JSON too; one the full path can't read goes
/// there and is kept as it came. That includes serde_json's own private keys, which its
/// `RawValue` refuses as the first key of an object: any key of theirs sends the event there.
pub(super) struct DeltaEvent<'a> {
    pub(super) ty: &'a str,
    pub(super) output_index: i64,
    pub(super) content_index: Option<i64>,
    pub(super) delta: Cow<'a, str>,
}

enum Field {
    Type,
    OutputIndex,
    ContentIndex,
    Delta,
    Other,
}

impl<'de> Deserialize<'de> for Field {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_identifier(FieldVisitor)
    }
}

struct FieldVisitor;

impl Visitor<'_> for FieldVisitor {
    type Value = Field;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a member name")
    }

    fn visit_str<E: Error>(self, v: &str) -> Result<Field, E> {
        private(v)?;
        Ok(match v {
            "type" => Field::Type,
            "output_index" => Field::OutputIndex,
            "content_index" => Field::ContentIndex,
            "delta" => Field::Delta,
            _ => Field::Other,
        })
    }
}

struct Text<'a>(Cow<'a, str>);

impl<'de> Deserialize<'de> for Text<'de> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Text<'de>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a string")
            }

            fn visit_borrowed_str<E: Error>(self, v: &'de str) -> Result<Text<'de>, E> {
                Ok(Text(Cow::Borrowed(v)))
            }

            fn visit_str<E: Error>(self, v: &str) -> Result<Text<'de>, E> {
                Ok(Text(Cow::Owned(v.to_owned())))
            }
        }
        d.deserialize_str(V)
    }
}

fn private<E: Error>(key: &str) -> Result<(), E> {
    if key.starts_with("$serde_json::private::") {
        return Err(E::custom("a key serde_json keeps for itself"));
    }
    Ok(())
}

/// An object key, refused where it is one of serde_json's own.
struct Key;

impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_str(Key)
    }
}

impl Visitor<'_> for Key {
    type Value = Key;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a member name")
    }

    fn visit_str<E: Error>(self, v: &str) -> Result<Key, E> {
        private(v)?;
        Ok(Key)
    }
}

/// Any JSON value, read through and dropped with the checks `serde_json::Value` applies.
struct Checked;

impl<'de> Deserialize<'de> for Checked {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(Checked)
    }
}

impl<'de> Visitor<'de> for Checked {
    type Value = Checked;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JSON")
    }

    fn visit_bool<E: Error>(self, _: bool) -> Result<Checked, E> {
        Ok(Checked)
    }

    fn visit_i64<E: Error>(self, _: i64) -> Result<Checked, E> {
        Ok(Checked)
    }

    fn visit_u64<E: Error>(self, _: u64) -> Result<Checked, E> {
        Ok(Checked)
    }

    fn visit_f64<E: Error>(self, _: f64) -> Result<Checked, E> {
        Ok(Checked)
    }

    fn visit_str<E: Error>(self, _: &str) -> Result<Checked, E> {
        Ok(Checked)
    }

    fn visit_unit<E: Error>(self) -> Result<Checked, E> {
        Ok(Checked)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Checked, A::Error> {
        while seq.next_element::<Checked>()?.is_some() {}
        Ok(Checked)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Checked, A::Error> {
        while map.next_entry::<Key, Checked>()?.is_some() {}
        Ok(Checked)
    }
}

fn once<T, E: Error>(slot: &mut Option<T>, value: T, name: &'static str) -> Result<(), E> {
    if slot.replace(value).is_some() {
        return Err(E::duplicate_field(name));
    }
    Ok(())
}

impl<'de> Deserialize<'de> for DeltaEvent<'de> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = DeltaEvent<'de>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a delta event")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let (mut ty, mut output_index, mut content_index, mut delta) =
                    (None, None, None, None);
                while let Some(key) = map.next_key::<Field>()? {
                    match key {
                        Field::Type => once(&mut ty, map.next_value::<&str>()?, "type")?,
                        Field::OutputIndex => {
                            once(&mut output_index, map.next_value()?, "output_index")?;
                        }
                        Field::ContentIndex => once(
                            &mut content_index,
                            map.next_value::<Option<i64>>()?,
                            "content_index",
                        )?,
                        Field::Delta => once(&mut delta, map.next_value::<Text<'de>>()?, "delta")?,
                        Field::Other => {
                            map.next_value::<Checked>()?;
                        }
                    }
                }
                Ok(DeltaEvent {
                    ty: ty.ok_or_else(|| A::Error::missing_field("type"))?,
                    output_index: output_index
                        .ok_or_else(|| A::Error::missing_field("output_index"))?,
                    content_index: content_index.flatten(),
                    delta: delta.ok_or_else(|| A::Error::missing_field("delta"))?.0,
                })
            }
        }
        d.deserialize_map(V)
    }
}
