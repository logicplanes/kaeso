use std::borrow::Cow;
use std::collections::HashSet;
use std::fmt;

use indexmap::IndexMap;
use kaeso_kpp::{DialectId, Extras, HEADER_PREFIX, KppError, Origin, RawJson, Source};
use serde::de::{DeserializeOwned, Error as _, MapAccess, SeqAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;
use serde_json::value::RawValue;

use crate::read::{PIECE, Piece, Reader};
use crate::struct_fields::{write_into, written_names};

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Ext<T> {
    pub known: T,
    pub extra: IndexMap<String, RawJson>,
    pub verbatim: IndexMap<String, RawJson>,
}

impl<T> Ext<T> {
    pub(crate) fn new(known: T) -> Self {
        Ext {
            known,
            extra: IndexMap::new(),
            verbatim: IndexMap::new(),
        }
    }

    pub(crate) fn with(
        known: T,
        extra: IndexMap<String, RawJson>,
        verbatim: IndexMap<String, RawJson>,
    ) -> Self {
        Ext {
            known,
            extra,
            verbatim,
        }
    }
}

impl<T> std::ops::Deref for Ext<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.known
    }
}

impl<T> std::ops::DerefMut for Ext<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.known
    }
}

// Above this many keys a duplicate is found through a set rather than by comparing each new key
// with the ones before it.
const LINEAR_KEYS: usize = 16;

// A key or string as written, borrowed where it needs no unescaping.
pub(crate) struct Key<'a>(pub(crate) Cow<'a, str>);

impl<'de: 'a, 'a> Deserialize<'de> for Key<'a> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Key<'de>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a string")
            }

            fn visit_borrowed_str<E: serde::de::Error>(
                self,
                v: &'de str,
            ) -> Result<Self::Value, E> {
                Ok(Key(Cow::Borrowed(v)))
            }

            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
                Ok(Key(Cow::Owned(v.to_owned())))
            }

            fn visit_string<E: serde::de::Error>(self, v: String) -> Result<Self::Value, E> {
                Ok(Key(Cow::Owned(v)))
            }
        }
        deserializer.deserialize_str(V)
    }
}

// The keys of an object as written, borrowed where they need no unescaping; an object with a
// repeated key is refused.
struct Fields<'a, R = &'a RawValue>(Vec<(Cow<'a, str>, R)>);

impl<'de: 'a, 'a, R: Deserialize<'de>> Deserialize<'de> for Fields<'a, R> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V<R>(std::marker::PhantomData<R>);
        impl<'de, R: Deserialize<'de>> Visitor<'de> for V<R> {
            type Value = Fields<'de, R>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a JSON object")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut out: Vec<(Cow<'de, str>, R)> = Vec::new();
                let mut seen: Option<HashSet<String>> = None;
                while let Some((Key(key), value)) = map.next_entry::<Key<'de>, R>()? {
                    let repeated = match &mut seen {
                        Some(seen) => !seen.insert(key.as_ref().to_owned()),
                        None => out.iter().any(|(k, _)| *k == key),
                    };
                    if repeated {
                        return Err(A::Error::custom(format!("duplicate key `{key}`")));
                    }
                    out.push((key, value));
                    if seen.is_none() && out.len() > LINEAR_KEYS {
                        seen = Some(out.iter().map(|(k, _)| k.as_ref().to_owned()).collect());
                    }
                }
                Ok(Fields(out))
            }
        }
        deserializer.deserialize_map(V(std::marker::PhantomData))
    }
}

// The value of `key` in an object, `None` where `entries_of` gives none or lacks the key, found
// without collecting the other keys as strings.
pub(crate) fn field_of<'a>(raw: &'a RawValue, key: &str) -> Option<&'a RawValue> {
    if !raw.get().starts_with('{') {
        return None;
    }
    let Fields(fields) = serde_json::from_str(raw.get()).ok()?;
    fields.into_iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

pub(crate) fn entries_of(raw: &RawValue) -> Option<Vec<(Cow<'_, str>, &RawValue)>> {
    if !raw.get().starts_with('{') {
        return None;
    }
    let Fields(fields) = serde_json::from_str(raw.get()).ok()?;
    Some(fields)
}

// The pairs `entries_of` gives, with each value as text: a `RawValue` has been read whole
// already, so its members are split by a scan instead of being checked again.
pub(crate) fn members_of<'a>(raw: impl Into<Piece<'a>>) -> Option<Vec<(Cow<'a, str>, &'a str)>> {
    crate::scan::members(raw.into().get())
}

// The parses read `T` from the text they are given, so a `T` that borrows from it, such as one
// with `&RawValue` fields, leaves a large value such as an image's base64 where it is.
impl<T: Serialize> Ext<T> {
    pub(crate) fn from_raw<'de>(raw: impl Into<Piece<'de>>) -> Result<Self, serde_json::Error>
    where
        T: Deserialize<'de>,
    {
        let piece = raw.into();
        #[cfg(test)]
        if crate::read::tests::only_serde_json() {
            return Ext::from_text(piece.get());
        }
        Ext::quick(piece).map_or_else(|| Ext::two_passes(piece.get()), Ok)
    }

    // What `from_text` reads, by the reader for text that is known to be JSON. `None` leaves the
    // text to serde_json, and with it every error; a text `T` refused isn't tried here again.
    pub(crate) fn quick<'de>(piece: Piece<'de>) -> Option<Self>
    where
        T: Deserialize<'de>,
    {
        #[cfg(test)]
        if crate::read::tests::only_serde_json() {
            return None;
        }
        let mut reader = Reader::new(piece);
        match one_pass::read_from::<T, _>(&mut reader) {
            Ok((known, extra, verbatim)) if reader.ended() => Some(Ext {
                known,
                extra,
                verbatim,
            }),
            Err(one_pass::Stop::Respelled) => {
                let Fields(entries) = piece.quick::<Fields<'de, Piece<'de>>>()?;
                Ext::sorted(piece.quick()?, entries).ok()
            }
            _ => None,
        }
    }

    pub(crate) fn from_text<'de>(text: &'de str) -> Result<Self, serde_json::Error>
    where
        T: Deserialize<'de>,
    {
        Ext::in_one_pass(text).map_or_else(|| Ext::two_passes(text), Ok)
    }

    /// `None` leaves the text to [`Ext::from_text`], which reads what one pass can't settle.
    pub(crate) fn in_one_pass<'de>(text: &'de str) -> Option<Self>
    where
        T: Deserialize<'de>,
    {
        let (known, extra, verbatim) = one_pass::read::<T>(text)?;
        Some(Ext {
            known,
            extra,
            verbatim,
        })
    }

    fn two_passes<'de>(text: &'de str) -> Result<Self, serde_json::Error>
    where
        T: Deserialize<'de>,
    {
        #[cfg(test)]
        crate::read::tests::walks(2 * text.len());
        let Fields(entries) = serde_json::from_str::<Fields<'de, Piece<'de>>>(text)?;
        Ext::sorted(serde_json::from_str(text)?, entries)
    }

    fn sorted<'de>(
        known: T,
        entries: Vec<(Cow<'de, str>, Piece<'de>)>,
    ) -> Result<Self, serde_json::Error>
    where
        T: Deserialize<'de>,
    {
        let declared = struct_fields::<T>();
        let written = written_names(&known)?;
        let mut extra = IndexMap::new();
        let mut verbatim = IndexMap::new();
        for (key, value) in entries {
            if !declared.contains(&key.as_ref()) {
                if !carriable(&key) {
                    return Err(serde::de::Error::custom(format!(
                        "the field `{}` has a name Kaeso cannot carry; remove it",
                        Short(&key, 64)
                    )));
                }
                extra.insert(key.into_owned(), RawJson::from(value));
            } else if !written.contains(&key.as_ref()) {
                verbatim.insert(key.into_owned(), RawJson::from(value));
            }
        }
        Ok(Ext {
            known,
            extra,
            verbatim,
        })
    }

    pub(crate) fn from_slice<'de>(bytes: &'de [u8]) -> Result<Self, serde_json::Error>
    where
        T: Deserialize<'de>,
    {
        // A body these parses read whole is valid JSON, so it skips the pass that only checks
        // that; any other gets the errors that pass gives.
        if let Some(ext) = std::str::from_utf8(bytes)
            .ok()
            .and_then(|text| Ext::from_text(text).ok())
        {
            return Ok(ext);
        }
        let raw: &RawValue = serde_json::from_slice(bytes)?;
        Ext::from_raw(raw)
    }
}

// Reads an object into `T` and its undeclared entries in one pass over it. Anything that pass
// can't settle the way `two_passes` would, such as a repeated key, a declared value `T` doesn't
// write back, a name that can't be carried or any error, gives `None`, and `two_passes` decides.
mod one_pass {
    use std::borrow::Cow;
    use std::collections::HashSet;

    use indexmap::IndexMap;
    use kaeso_kpp::RawJson;
    use serde::de::value::CowStrDeserializer;
    use serde::de::{DeserializeSeed, MapAccess, Visitor};
    use serde::{Deserialize, Deserializer, Serialize};

    use super::{Key, LINEAR_KEYS, carriable, struct_fields, written_names};
    use crate::read::{Piece, Reader};

    #[derive(Default)]
    struct Seen<'de> {
        fields: Vec<(Cow<'de, str>, Option<Piece<'de>>, bool)>,
        // Their names, once there are more than comparing each of them is worth.
        names: Option<HashSet<Cow<'de, str>>>,
    }

    impl<'de> Seen<'de> {
        fn add(&mut self, key: Cow<'de, str>) -> Result<(), Unsettled> {
            let new = match &mut self.names {
                Some(names) => names.insert(key.clone()),
                None => !self.fields.iter().any(|(k, _, _)| *k == key),
            };
            if !new {
                return Err(Unsettled);
            }
            self.fields.push((key, None, false));
            if self.names.is_none() && self.fields.len() > LINEAR_KEYS {
                self.names = Some(self.fields.iter().map(|(k, _, _)| k.clone()).collect());
            }
            Ok(())
        }
    }

    type Parsed<T> = (T, IndexMap<String, RawJson>, IndexMap<String, RawJson>);

    pub(super) fn read<'de, T: Deserialize<'de> + Serialize>(text: &'de str) -> Option<Parsed<T>> {
        #[cfg(test)]
        crate::read::tests::walks(text.len());
        let mut de = serde_json::Deserializer::from_str(text);
        let parsed = read_from(&mut de).ok()?;
        de.end().ok()?;
        Some(parsed)
    }

    /// Why one pass didn't settle an object.
    pub(super) enum Stop {
        /// `T` read it, but wouldn't write back a value it declares.
        Respelled,
        /// Two passes refuse it too, or it is no struct.
        Refused,
    }

    pub(super) fn read_from<'de, T, D>(deserializer: D) -> Result<Parsed<T>, Stop>
    where
        T: Deserialize<'de> + Serialize,
        D: Deserializer<'de>,
    {
        let declared = struct_fields::<T>();
        let mut seen = Seen::default();
        let known = T::deserialize(Spy {
            inner: deserializer,
            declared,
            seen: &mut seen,
        })
        .map_err(|_| Stop::Refused)?;
        let written = written_names(&known).map_err(|_| Stop::Refused)?;
        let mut extra = IndexMap::new();
        let mut verbatim = IndexMap::new();
        for (key, raw, is_null) in seen.fields {
            if declared.contains(&key.as_ref()) {
                if !written.contains(&key.as_ref()) {
                    // Most omitted declared fields in streamed chunks are explicit `null`s such
                    // as `finish_reason: null`; keep them verbatim without re-parsing the object.
                    if is_null {
                        verbatim.insert(key.into_owned(), RawJson::null());
                    } else {
                        return Err(Stop::Respelled);
                    }
                }
            } else if let Some(raw) = raw.filter(|_| carriable(&key)) {
                extra.insert(key.into_owned(), RawJson::from(raw));
            } else {
                return Err(Stop::Refused);
            }
        }
        Ok((known, extra, verbatim))
    }

    #[derive(Debug)]
    struct Unsettled;

    impl std::fmt::Display for Unsettled {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("unsettled")
        }
    }

    impl std::error::Error for Unsettled {}

    impl serde::de::Error for Unsettled {
        fn custom<M: std::fmt::Display>(_: M) -> Self {
            Unsettled
        }
    }

    fn unsettled<E>(_: E) -> Unsettled {
        Unsettled
    }

    struct Spy<'s, 'de, D> {
        inner: D,
        declared: &'static [&'static str],
        seen: &'s mut Seen<'de>,
    }

    impl<'de, D: Deserializer<'de>> Deserializer<'de> for Spy<'_, 'de, D> {
        type Error = Unsettled;

        fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Unsettled> {
            Err(Unsettled)
        }

        fn deserialize_struct<V: Visitor<'de>>(
            self,
            _: &'static str,
            _: &'static [&'static str],
            visitor: V,
        ) -> Result<V::Value, Unsettled> {
            self.deserialize_map(visitor)
        }

        fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Unsettled> {
            let Spy {
                inner,
                declared,
                seen,
            } = self;
            inner
                .deserialize_map(Wrap {
                    visitor,
                    declared,
                    seen,
                })
                .map_err(unsettled)
        }

        serde::forward_to_deserialize_any! {
            bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes
            byte_buf option unit unit_struct newtype_struct seq tuple tuple_struct enum
            identifier ignored_any
        }
    }

    struct Wrap<'s, 'de, V> {
        visitor: V,
        declared: &'static [&'static str],
        seen: &'s mut Seen<'de>,
    }

    impl<'de, V: Visitor<'de>> Visitor<'de> for Wrap<'_, 'de, V> {
        type Value = V::Value;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a JSON object")
        }

        fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
            self.visitor
                .visit_map(Entries {
                    map,
                    declared: self.declared,
                    seen: self.seen,
                })
                .map_err(serde::de::Error::custom)
        }
    }

    struct Entries<'s, 'de, A> {
        map: A,
        declared: &'static [&'static str],
        seen: &'s mut Seen<'de>,
    }

    impl<'de, A: MapAccess<'de>> MapAccess<'de> for Entries<'_, 'de, A> {
        type Error = Unsettled;

        fn next_key_seed<K: DeserializeSeed<'de>>(
            &mut self,
            seed: K,
        ) -> Result<Option<K::Value>, Unsettled> {
            let Some(Key(key)) = self.map.next_key::<Key<'de>>().map_err(unsettled)? else {
                return Ok(None);
            };
            self.seen.add(key.clone())?;
            seed.deserialize(CowStrDeserializer::<Unsettled>::new(key))
                .map(Some)
        }

        fn next_value_seed<S: DeserializeSeed<'de>>(
            &mut self,
            seed: S,
        ) -> Result<S::Value, Unsettled> {
            let Some((key, raw, is_null)) = self.seen.fields.last_mut() else {
                return Err(Unsettled);
            };
            if self.declared.contains(&key.as_ref()) {
                return self
                    .map
                    .next_value_seed(TrackNull {
                        inner: seed,
                        is_null,
                    })
                    .map_err(unsettled);
            }
            let value: Piece<'de> = self.map.next_value().map_err(unsettled)?;
            *raw = Some(value);
            seed.deserialize(&mut Reader::new(value)).map_err(unsettled)
        }
    }

    struct TrackNull<'a, S> {
        inner: S,
        is_null: &'a mut bool,
    }

    impl<'de, S: DeserializeSeed<'de>> DeserializeSeed<'de> for TrackNull<'_, S> {
        type Value = S::Value;

        fn deserialize<D: Deserializer<'de>>(
            self,
            deserializer: D,
        ) -> Result<Self::Value, D::Error> {
            self.inner.deserialize(NullSpy {
                inner: deserializer,
                is_null: self.is_null,
            })
        }
    }

    struct NullSpy<'a, D> {
        inner: D,
        is_null: &'a mut bool,
    }

    impl<'de, D: Deserializer<'de>> Deserializer<'de> for NullSpy<'_, D> {
        type Error = D::Error;

        fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
            self.inner.deserialize_any(NullVisitor {
                inner: visitor,
                is_null: self.is_null,
            })
        }

        fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
            self.inner.deserialize_option(NullVisitor {
                inner: visitor,
                is_null: self.is_null,
            })
        }

        fn deserialize_newtype_struct<V: Visitor<'de>>(
            self,
            name: &'static str,
            visitor: V,
        ) -> Result<V::Value, Self::Error> {
            self.inner.deserialize_newtype_struct(name, visitor)
        }

        fn deserialize_struct<V: Visitor<'de>>(
            self,
            name: &'static str,
            fields: &'static [&'static str],
            visitor: V,
        ) -> Result<V::Value, Self::Error> {
            self.inner.deserialize_struct(name, fields, visitor)
        }

        fn deserialize_enum<V: Visitor<'de>>(
            self,
            name: &'static str,
            variants: &'static [&'static str],
            visitor: V,
        ) -> Result<V::Value, Self::Error> {
            self.inner.deserialize_enum(name, variants, visitor)
        }

        serde::forward_to_deserialize_any! {
            bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
            bytes byte_buf unit unit_struct seq tuple tuple_struct map identifier
            ignored_any
        }
    }

    struct NullVisitor<'a, V> {
        inner: V,
        is_null: &'a mut bool,
    }

    impl<'de, V: Visitor<'de>> Visitor<'de> for NullVisitor<'_, V> {
        type Value = V::Value;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            self.inner.expecting(f)
        }

        fn visit_none<E: serde::de::Error>(self) -> Result<Self::Value, E> {
            *self.is_null = true;
            self.inner.visit_none()
        }

        fn visit_unit<E: serde::de::Error>(self) -> Result<Self::Value, E> {
            *self.is_null = true;
            self.inner.visit_unit()
        }

        fn visit_some<D: Deserializer<'de>>(
            self,
            deserializer: D,
        ) -> Result<Self::Value, D::Error> {
            self.inner.visit_some(deserializer)
        }

        fn visit_bool<E: serde::de::Error>(self, v: bool) -> Result<Self::Value, E> {
            self.inner.visit_bool(v)
        }

        fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Self::Value, E> {
            self.inner.visit_i64(v)
        }

        fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Self::Value, E> {
            self.inner.visit_u64(v)
        }

        fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<Self::Value, E> {
            self.inner.visit_f64(v)
        }

        fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
            self.inner.visit_str(v)
        }

        fn visit_borrowed_str<E: serde::de::Error>(self, v: &'de str) -> Result<Self::Value, E> {
            self.inner.visit_borrowed_str(v)
        }

        fn visit_string<E: serde::de::Error>(self, v: String) -> Result<Self::Value, E> {
            self.inner.visit_string(v)
        }

        fn visit_seq<A: serde::de::SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
            self.inner.visit_seq(seq)
        }

        fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
            self.inner.visit_map(map)
        }
    }

    #[cfg(test)]
    mod tests {
        use serde_json::value::RawValue;

        use super::*;

        #[derive(Debug, Serialize, serde::Deserialize)]
        struct Block {
            #[serde(rename = "type")]
            ty: String,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            text: Option<String>,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            raw: Option<Box<RawValue>>,
        }

        #[test]
        fn one_pass_reads_what_two_passes_read_or_leaves_it_to_them() {
            let (known, extra, verbatim) =
                read::<Block>(r#"{"type":"text","z":{"a": 1},"text":"hi","raw":[1, 2],"y":null}"#)
                    .unwrap();
            assert_eq!(known.ty, "text");
            assert_eq!(known.raw.as_ref().unwrap().get(), "[1, 2]");
            assert_eq!(
                extra
                    .iter()
                    .map(|(k, v)| (k.as_str(), v.get()))
                    .collect::<Vec<_>>(),
                [("z", r#"{"a": 1}"#), ("y", "null")]
            );
            assert!(verbatim.is_empty());
            let (known, extra, verbatim) = read::<Block>(r#"{"type":"text","text":null}"#).unwrap();
            assert_eq!(known.text, None);
            assert!(extra.is_empty());
            assert_eq!(
                verbatim
                    .iter()
                    .map(|(k, v)| (k.as_str(), v.get()))
                    .collect::<Vec<_>>(),
                [("text", "null")]
            );
            for unsettled in [
                r#"{"type":"text","type":"text"}"#,
                r#"{"type":"text","z":1,"z":2}"#,
                r#"{"type":"text","a.b":1}"#,
                r#"{"type":5}"#,
                r#"["text"]"#,
                r#"{"type":"text"} x"#,
            ] {
                assert!(read::<Block>(unsettled).is_none(), "{unsettled}");
            }
        }

        #[test]
        fn a_repeated_key_is_found_among_any_number_of_others() {
            for others in [0, LINEAR_KEYS - 1, LINEAR_KEYS, LINEAR_KEYS + 1, 5_000] {
                let mut text = r#"{"type":"text""#.to_owned();
                for i in 0..others {
                    text.push_str(&format!(r#","k{i}":{i}"#));
                }
                let (_, extra, _) = read::<Block>(&format!("{text}}}")).unwrap();
                assert_eq!(extra.len(), others);
                assert!(read::<Block>(&format!(r#"{text},"type":"text"}}"#)).is_none());
                if others > 0 {
                    assert!(read::<Block>(&format!(r#"{text},"k0":0}}"#)).is_none());
                }
            }
        }

        #[test]
        fn a_type_that_is_not_a_struct_is_left_to_two_passes() {
            assert!(read::<serde_json::Value>(r#"{"a":1}"#).is_none());
        }
    }
}

impl<'de, T: DeserializeOwned + Serialize> Deserialize<'de> for Ext<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V<T>(std::marker::PhantomData<T>);
        impl<'de, T: DeserializeOwned + Serialize> Visitor<'de> for V<T> {
            type Value = Ext<T>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("any valid JSON value")
            }

            // The reader's: what it can't settle fails the text around it as well, which
            // serde_json then reads whole.
            fn visit_borrowed_str<E: serde::de::Error>(self, text: &'de str) -> Result<Ext<T>, E> {
                Ext::quick(Piece::visited(text)).ok_or_else(|| E::custom("unsettled"))
            }

            fn visit_newtype_struct<D: Deserializer<'de>>(
                self,
                deserializer: D,
            ) -> Result<Ext<T>, D::Error> {
                let raw = <Box<RawValue>>::deserialize(deserializer)?;
                Ext::from_text(raw.get()).map_err(D::Error::custom)
            }
        }
        deserializer.deserialize_newtype_struct(PIECE, V(std::marker::PhantomData))
    }
}

/// An entry of a list, read in the pass over the text around it instead of being copied out and
/// read again. One that a pass can't settle fails the whole text, which is then read with `Ext`.
pub(crate) struct Entry<T>(pub(crate) Ext<T>);

impl<'de, T: Deserialize<'de> + Serialize> Deserialize<'de> for Entry<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let (known, extra, verbatim) = one_pass::read_from(deserializer)
            .map_err(|_| D::Error::custom("one pass can't settle this entry"))?;
        Ok(Entry(Ext {
            known,
            extra,
            verbatim,
        }))
    }
}

impl<T: Serialize> Serialize for Entry<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

impl<T: Serialize> Serialize for Ext<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.extra.is_empty() && self.verbatim.is_empty() {
            return self.known.serialize(serializer);
        }
        let mut map = serializer.serialize_map(None)?;
        let known = write_into(&self.known, &mut map)?;
        let rest = self.verbatim.iter().chain(&self.extra);
        // A reply's few keys are found sooner by comparing them than by hashing each one; a
        // payload with many unknown keys keeps the set, so it never compares every pair.
        if known.len() + self.verbatim.len() + self.extra.len() <= COMPARED_KEYS {
            let mut written: Vec<&str> = known;
            for (key, value) in rest {
                if !written.contains(&key.as_str()) {
                    written.push(key);
                    map.serialize_entry(key, value)?;
                }
            }
        } else {
            let mut written: HashSet<&str> = known.into_iter().collect();
            for (key, value) in rest {
                if written.insert(key) {
                    map.serialize_entry(key, value)?;
                }
            }
        }
        map.end()
    }
}

const COMPARED_KEYS: usize = 32;

pub(crate) fn carriable(key: &str) -> bool {
    !key.contains('.') && !key.starts_with(HEADER_PREFIX)
}

pub(crate) fn struct_fields<'de, T: Deserialize<'de>>() -> &'static [&'static str] {
    struct Grab<'a>(&'a mut Option<&'static [&'static str]>);

    // An error that carries no message: `T::deserialize` always fails here, once per decoded
    // object, and a message would be built and dropped each time.
    #[derive(Debug)]
    struct Stop;

    impl fmt::Display for Stop {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("stop")
        }
    }

    impl std::error::Error for Stop {}

    impl serde::de::Error for Stop {
        fn custom<M: fmt::Display>(_: M) -> Self {
            Stop
        }
    }

    impl<'de> Deserializer<'de> for Grab<'_> {
        type Error = Stop;

        fn deserialize_any<V: Visitor<'de>>(self, _visitor: V) -> Result<V::Value, Self::Error> {
            Err(Stop)
        }

        fn deserialize_struct<V: Visitor<'de>>(
            self,
            _name: &'static str,
            fields: &'static [&'static str],
            _visitor: V,
        ) -> Result<V::Value, Self::Error> {
            *self.0 = Some(fields);
            Err(Stop)
        }

        serde::forward_to_deserialize_any! {
            bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
            bytes byte_buf option unit unit_struct newtype_struct seq tuple
            tuple_struct map enum identifier ignored_any
        }
    }

    let mut fields = None;
    let _ = T::deserialize(Grab(&mut fields));
    fields.unwrap_or(&[])
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Maybe<T> {
    #[default]
    Absent,
    Null,
    Value(T),
}

impl<T> Maybe<T> {
    pub(crate) fn is_absent(&self) -> bool {
        matches!(self, Maybe::Absent)
    }

    pub(crate) fn as_option(&self) -> Option<&T> {
        match self {
            Maybe::Value(v) => Some(v),
            Maybe::Absent | Maybe::Null => None,
        }
    }

    pub(crate) fn into_option(self) -> Option<T> {
        match self {
            Maybe::Value(v) => Some(v),
            Maybe::Absent | Maybe::Null => None,
        }
    }

    pub(crate) fn from_option(value: Option<T>, if_none: Maybe<T>) -> Self {
        match value {
            Some(v) => Maybe::Value(v),
            None => if_none,
        }
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Maybe<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match Option::<T>::deserialize(deserializer)? {
            Some(v) => Maybe::Value(v),
            None => Maybe::Null,
        })
    }
}

impl<T: Serialize> Serialize for Maybe<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Maybe::Value(v) => v.serialize(serializer),
            Maybe::Absent | Maybe::Null => serializer.serialize_none(),
        }
    }
}

pub(crate) const FORM_INTEGERS: &str = "integers";

pub(crate) fn note_integers(extras: &mut Extras, numbers: &[(&str, Option<&serde_json::Number>)]) {
    let keys: Vec<Value> = numbers
        .iter()
        .filter(|(_, n)| n.is_some_and(|n| !n.is_f64()))
        .map(|(key, _)| Value::from(*key))
        .collect();
    if !keys.is_empty() {
        extras
            .form
            .insert(FORM_INTEGERS.to_owned(), Value::Array(keys));
    }
}

pub(crate) fn spelled_number(
    value: Option<f64>,
    key: &str,
    extras: &Extras,
    dialect: DialectId,
) -> Option<serde_json::Number> {
    let value = value?;
    let integer = extras
        .form_value(dialect, FORM_INTEGERS)
        .and_then(Value::as_array)
        .is_some_and(|keys| keys.iter().any(|k| k == key));
    if integer
        && value.fract() == 0.0
        && let Ok(number) = value.to_string().parse::<serde_json::Number>()
    {
        return Some(number);
    }
    serde_json::Number::from_f64(value)
}

// The `type` of an object that writes it first and plainly, as every SDK does, read without
// parsing the rest; `None` for any other spelling, which `type_tag` then reads.
pub(crate) fn leading_type<'a>(raw: impl Into<Piece<'a>>) -> Option<&'a str> {
    let rest = raw.into().get().strip_prefix("{\"type\":\"")?;
    let ty = rest.get(..rest.find('"')?)?;
    (!ty.contains('\\')).then_some(ty)
}

pub(crate) fn type_tag<'a>(raw: impl Into<Piece<'a>>) -> Result<Option<String>, serde_json::Error> {
    let raw: Piece<'a> = raw.into();
    #[derive(Deserialize)]
    struct Tag {
        #[serde(rename = "type", default)]
        ty: Option<String>,
    }
    if !raw.get().trim_start().starts_with('{') {
        return Ok(None);
    }
    // Most objects settle with a look at their keys; serde_json reads the rest whole.
    if let Some(found) = crate::scan::object_type(raw.get()) {
        return Ok(found.map(str::to_owned));
    }
    Ok(serde_json::from_str::<Tag>(raw.get())?.ty)
}

/// Reads a list into one with room for exactly its values. Collecting into a `Result` doesn't know
/// how many come and makes room for four, and most messages hold one block of half a kilobyte.
pub(crate) fn read_each<T, U, E>(
    list: &[T],
    mut read: impl FnMut(&T) -> Result<U, E>,
) -> Result<Vec<U>, E> {
    let mut values = Vec::with_capacity(list.len());
    for value in list {
        values.push(read(value)?);
    }
    Ok(values)
}

/// Pushes a value and doubles the room when it is full, from one and not from four.
pub(crate) fn push_tightly<T>(values: &mut Vec<T>, value: T) {
    if values.len() == values.capacity() {
        values.reserve_exact(values.len().max(1));
    }
    values.push(value);
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum StringOr<T> {
    String(String),
    List(Vec<T>),
}

// Read in the one pass over the value, not captured and parsed again: message content, the
// bulk of a request, goes through here.
impl<'de, T: Deserialize<'de>> Deserialize<'de> for StringOr<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V<T>(std::marker::PhantomData<T>);

        fn neither<E: serde::de::Error, X>() -> Result<X, E> {
            Err(E::custom("expected a string or an array"))
        }

        impl<'de, T: Deserialize<'de>> Visitor<'de> for V<T> {
            type Value = StringOr<T>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a string or an array")
            }

            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
                Ok(StringOr::String(v.to_owned()))
            }

            fn visit_string<E: serde::de::Error>(self, v: String) -> Result<Self::Value, E> {
                Ok(StringOr::String(v))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut list = Vec::new();
                while let Some(item) = seq.next_element::<T>()? {
                    list.push(item);
                }
                Ok(StringOr::List(list))
            }

            fn visit_bool<E: serde::de::Error>(self, _: bool) -> Result<Self::Value, E> {
                neither()
            }

            fn visit_i64<E: serde::de::Error>(self, _: i64) -> Result<Self::Value, E> {
                neither()
            }

            fn visit_u64<E: serde::de::Error>(self, _: u64) -> Result<Self::Value, E> {
                neither()
            }

            fn visit_f64<E: serde::de::Error>(self, _: f64) -> Result<Self::Value, E> {
                neither()
            }

            fn visit_unit<E: serde::de::Error>(self) -> Result<Self::Value, E> {
                neither()
            }

            fn visit_map<A: MapAccess<'de>>(self, _: A) -> Result<Self::Value, A::Error> {
                neither()
            }
        }

        deserializer.deserialize_any(V(std::marker::PhantomData))
    }
}

impl<T: Serialize> Serialize for StringOr<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            StringOr::String(s) => s.serialize(serializer),
            StringOr::List(l) => l.serialize(serializer),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Text<'a>(pub(crate) Cow<'a, str>);

impl Text<'_> {
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

// `Cow<str>`'s own impl always copies.
impl<'de: 'a, 'a> Deserialize<'de> for Text<'a> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;

        impl<'de> Visitor<'de> for V {
            type Value = Text<'de>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a string")
            }

            fn visit_borrowed_str<E: serde::de::Error>(
                self,
                v: &'de str,
            ) -> Result<Self::Value, E> {
                Ok(Text(Cow::Borrowed(v)))
            }

            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
                Ok(Text(Cow::Owned(v.to_owned())))
            }

            fn visit_string<E: serde::de::Error>(self, v: String) -> Result<Self::Value, E> {
                Ok(Text(Cow::Owned(v)))
            }
        }

        deserializer.deserialize_str(V)
    }
}

impl Serialize for Text<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

pub(crate) const VERBATIM_FORM_KEY: &str = "verbatim";
pub(crate) const NO_ARGUMENTS: &str = "{}";

pub(crate) fn extras_from(
    origin: &Origin,
    extra: IndexMap<String, RawJson>,
    verbatim: IndexMap<String, RawJson>,
) -> Extras {
    let mut e = Extras::new(origin.clone());
    e.fields = extra;
    verbatim_into_form(&mut e, "", verbatim);
    e
}

pub(crate) fn add_nested_extra(
    extras: &mut Extras,
    prefix: &str,
    extra: IndexMap<String, RawJson>,
) {
    for (k, v) in extra {
        extras.fields.insert(format!("{prefix}.{k}"), v);
    }
}

pub(crate) fn verbatim_into_form(
    extras: &mut Extras,
    prefix: &str,
    verbatim: IndexMap<String, RawJson>,
) {
    if verbatim.is_empty() {
        return;
    }
    let object: serde_json::Map<String, Value> = verbatim
        .into_iter()
        .filter_map(|(k, v)| Some((k, v.to_value().ok()?)))
        .collect();
    extras
        .form
        .insert(verbatim_key(prefix), Value::Object(object));
}

fn verbatim_key(prefix: &str) -> String {
    if prefix.is_empty() {
        VERBATIM_FORM_KEY.to_owned()
    } else {
        format!("{VERBATIM_FORM_KEY}:{prefix}")
    }
}

pub(crate) fn verbatim_from_form(
    extras: &Extras,
    dialect: DialectId,
    prefix: &str,
) -> IndexMap<String, RawJson> {
    if extras.form.is_empty() {
        return IndexMap::new();
    }
    match extras.form_value(dialect, &verbatim_key(prefix)) {
        Some(Value::Object(map)) => map
            .iter()
            .filter_map(|(k, v)| Some((k.clone(), RawJson::from_serialize(v).ok()?)))
            .collect(),
        _ => IndexMap::new(),
    }
}

pub(crate) fn extra_for(extras: &Extras, dialect: DialectId) -> IndexMap<String, RawJson> {
    if !extras.is_from(dialect) {
        return IndexMap::new();
    }
    // As a whole, which needs no key hashed again.
    if extras.fields.keys().all(|k| carriable(k)) {
        return extras.fields.clone();
    }
    extras
        .body_fields()
        .filter(|(k, _)| !k.contains('.'))
        .map(|(k, v)| (k.to_owned(), v.clone()))
        .collect()
}

pub(crate) fn nested_extra_for(
    extras: &Extras,
    dialect: DialectId,
    prefix: &str,
) -> IndexMap<String, RawJson> {
    if !extras.is_from(dialect) {
        return IndexMap::new();
    }
    extras
        .nested_fields(prefix)
        .filter(|(k, _)| !k.contains('.'))
        .map(|(k, v)| (k.to_owned(), v.clone()))
        .collect()
}

pub(crate) fn parse_provider<T: DeserializeOwned + Serialize>(
    body: &[u8],
    dialect: DialectId,
) -> Result<Ext<T>, KppError> {
    Ext::from_slice(body).map_err(|e| {
        KppError::provider(format!(
            "The provider sent a response that is not a valid {} response: {}.",
            dialect.display_name(),
            without_position(&e)
        ))
    })
}

pub(crate) fn without_position(e: &impl fmt::Display) -> String {
    let text = e.to_string();
    match text.rfind(" at line ") {
        Some(i) => text.get(..i).unwrap_or(&text).to_owned(),
        None => text,
    }
}

pub(crate) fn to_body<T: Serialize>(value: &T) -> Result<Vec<u8>, KppError> {
    to_body_sized(value, 128)
}

pub(crate) fn to_body_sized<T: Serialize>(value: &T, capacity: usize) -> Result<Vec<u8>, KppError> {
    crate::write::write(value, Vec::with_capacity(capacity)).map_err(|e| {
        KppError::provider(format!(
            "Kaeso could not serialize a message ({e}). This is a bug in Kaeso; please report it."
        ))
    })
}

pub(crate) struct Short<'a>(pub &'a str, pub usize);

impl fmt::Display for Short<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.len() <= self.1 {
            return f.write_str(self.0);
        }
        let mut end = self.1;
        while !self.0.is_char_boundary(end) {
            end -= 1;
        }
        write!(f, "{}…", self.0.get(..end).unwrap_or_default())
    }
}

/// A wire field of base64 media: the text as an app or provider wrote it when decoding, or
/// inline bytes written as base64 straight into the output when encoding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum B64 {
    Text(String),
    Bytes(bytes::Bytes),
}

impl Default for B64 {
    fn default() -> Self {
        B64::Text(String::new())
    }
}

impl B64 {
    /// The media these bytes are, decoded; text that isn't base64 is refused naming `param`.
    pub(crate) fn into_source(
        self,
        media_type: impl Into<String>,
        param: &str,
    ) -> Result<Source, KppError> {
        match self {
            B64::Text(t) => crate::media::from_base64(media_type, t, param),
            B64::Bytes(b) => Ok(Source::bytes(media_type, b)),
        }
    }
}

impl serde::Serialize for B64 {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            B64::Text(t) => s.serialize_str(t),
            B64::Bytes(b) => kaeso_kpp::Base64Text::new(b).serialize(s),
        }
    }
}

impl<'de> serde::Deserialize<'de> for B64 {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d).map(B64::Text)
    }
}

pub(crate) fn is_data_url(url: &str) -> bool {
    url.get(..5)
        .is_some_and(|p| p.eq_ignore_ascii_case("data:"))
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct DataUrl<'a> {
    pub(crate) media_type: &'a str,
    pub(crate) data: &'a str,
    pub(crate) header: Option<&'a str>,
}

pub(crate) fn parse_data_url(url: &str) -> Option<DataUrl<'_>> {
    if !is_data_url(url) {
        return None;
    }
    let (header, data) = url.split_once(',')?;
    let params = header.get(5..)?;
    let (rest, last) = params.rsplit_once(';')?;
    if !last.eq_ignore_ascii_case("base64") {
        return None;
    }
    let media_type = rest.split(';').next().unwrap_or_default();
    if media_type.is_empty() {
        return None;
    }
    let canonical = header.len() == "data:".len() + media_type.len() + ";base64".len()
        && header.starts_with("data:")
        && header.ends_with(";base64");
    Some(DataUrl {
        media_type,
        data,
        header: (!canonical).then_some(header),
    })
}

pub(crate) fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, b| {
        (hash ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

pub(crate) fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

pub(crate) fn rewrite_name(
    original: &str,
    valid: fn(&str) -> bool,
    max_len: usize,
    sent_to_original: &mut IndexMap<String, String>,
) -> String {
    if valid(original) {
        return original.to_owned();
    }
    let suffix = format!("_{:016x}", fnv1a(original.as_bytes()));
    let keep = max_len.saturating_sub(suffix.len());
    let mut sent: String = original
        .chars()
        .map(|c| if is_name_char(c) { c } else { '_' })
        .take(keep)
        .collect();
    sent.push_str(&suffix);
    let mut candidate = sent.clone();
    let mut n = 0u32;
    while sent_to_original
        .get(&candidate)
        .is_some_and(|o| o != original)
    {
        n = n.saturating_add(1);
        candidate = format!(
            "{}{n}",
            sent.get(..sent.len().saturating_sub(4)).unwrap_or(&sent)
        );
    }
    sent_to_original.insert(candidate.clone(), original.to_owned());
    candidate
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, Default, Serialize, Deserialize)]
    struct Block {
        #[serde(rename = "type")]
        ty: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        input: Option<Box<RawValue>>,
        #[serde(default, skip_serializing_if = "Maybe::is_absent")]
        refusal: Maybe<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        nested: Option<Ext<Inner>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        opt: Option<u32>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        flag: bool,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        list: Vec<u32>,
    }

    #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
    struct Inner {
        a: u32,
    }

    fn round_trip(text: &str) -> (Ext<Block>, String) {
        let parsed: Ext<Block> = serde_json::from_str(text).unwrap();
        let out = serde_json::to_string(&parsed).unwrap();
        let a: Value = serde_json::from_str(text).unwrap();
        let b: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(a, b, "{out}");
        (parsed, out)
    }

    #[test]
    fn every_key_is_written_once_however_many_there_are() {
        for unknown in [2, COMPARED_KEYS * 3] {
            let mut ext = Ext::new(Block {
                ty: "text".into(),
                ..Block::default()
            });
            let raw = |n: usize| RawJson::from_string(n.to_string()).unwrap();
            for i in 0..unknown {
                ext.extra.insert(format!("k{i}"), raw(i));
                if i % 2 == 0 {
                    ext.verbatim.insert(format!("k{}", i / 2), raw(i + 1000));
                }
            }
            ext.extra.insert("type".into(), raw(0));
            let out = serde_json::to_string(&ext).unwrap();
            let keys = out.matches("\"k").count() + out.matches("\"type\"").count();
            let object: serde_json::Map<String, Value> = serde_json::from_str(&out).unwrap();
            assert_eq!(keys, object.len(), "{out}");
            assert_eq!(object.len(), unknown + 1, "{out}");
            assert_eq!(object["type"], "text");
            assert_eq!(object["k0"], 1000, "the verbatim value comes first: {out}");
        }
    }

    #[test]
    fn field_lookup_agrees_with_the_entries_of_an_object() {
        let wide: String = (0..20).map(|i| format!("\"k{i}\":{i},")).collect();
        for text in [
            r#"{"a":1,"b\u0022":"x","c":{"d":2}}"#.to_owned(),
            r#"{"a":1,"a":2}"#.to_owned(),
            format!("{{{wide}\"k3\":0}}"),
            format!("{{{wide}\"last\":true}}"),
            r#"[{"a":1}]"#.to_owned(),
        ] {
            let raw: Box<RawValue> = serde_json::from_str(&text).unwrap();
            let entries = entries_of(&raw);
            for key in ["a", "b\"", "c", "k3", "last", "missing"] {
                let via_entries = entries
                    .as_ref()
                    .and_then(|e| e.iter().find(|(k, _)| k == key).map(|(_, v)| v.get()));
                assert_eq!(
                    field_of(&raw, key).map(RawValue::get),
                    via_entries,
                    "{text} {key}"
                );
            }
        }
        let repeated: Box<RawValue> = serde_json::from_str(&format!("{{{wide}\"k3\":0}}")).unwrap();
        assert!(
            entries_of(&repeated).is_none(),
            "a repeat past the linear check is found"
        );
    }

    #[test]
    fn struct_fields_lists_declared_names_after_renames() {
        assert_eq!(
            struct_fields::<Block>(),
            ["type", "input", "refusal", "nested", "opt", "flag", "list"]
        );
        assert_eq!(struct_fields::<Inner>(), ["a"]);
    }

    #[test]
    fn ext_keeps_unknown_keys_raw_bytes_and_nulls() {
        let text = r#"{"type":"tool_use","zeta":1,"input":{"b": 2, "a": 1},"refusal":null,"nested":{"a":3,"x":[true]},"alpha":123456789012345678901234567890}"#;
        let (parsed, out) = round_trip(text);
        assert_eq!(parsed.ty, "tool_use");
        assert_eq!(parsed.input.as_ref().unwrap().get(), r#"{"b": 2, "a": 1}"#);
        assert_eq!(parsed.refusal, Maybe::Null);
        assert_eq!(parsed.extra.keys().collect::<Vec<_>>(), ["zeta", "alpha"]);
        let nested = parsed.nested.as_ref().unwrap();
        assert_eq!(nested.a, 3);
        assert_eq!(nested.extra.get("x").unwrap().get(), "[true]");
        assert!(out.contains(r#"{"b": 2, "a": 1}"#), "raw bytes kept: {out}");
        assert!(out.contains("123456789012345678901234567890"), "{out}");
    }

    #[test]
    fn ext_keeps_spellings_the_struct_cannot_reproduce() {
        let (parsed, _) = round_trip(r#"{"type":"x","opt":null,"flag":false,"list":[]}"#);
        assert_eq!(
            parsed.verbatim.keys().collect::<Vec<_>>(),
            ["opt", "flag", "list"]
        );
        assert!(parsed.extra.is_empty());

        let mut changed = parsed.clone();
        changed.opt = Some(7);
        let out = serde_json::to_string(&changed).unwrap();
        assert!(out.contains(r#""opt":7"#), "typed value wins: {out}");
        assert_eq!(out.matches("opt").count(), 1);
    }

    #[test]
    fn verbatim_survives_a_trip_through_kpp_extras() {
        let parsed: Ext<Block> = serde_json::from_str(r#"{"type":"x","opt":null,"z":1}"#).unwrap();
        let origin = Origin::new(DialectId::OpenAiChat);
        let extras = extras_from(&origin, parsed.extra.clone(), parsed.verbatim.clone());
        assert_eq!(extra_for(&extras, DialectId::OpenAiChat), parsed.extra);
        assert_eq!(
            verbatim_from_form(&extras, DialectId::OpenAiChat, ""),
            parsed.verbatim
        );
        assert!(extra_for(&extras, DialectId::AnthropicMessages).is_empty());
        assert!(verbatim_from_form(&extras, DialectId::AnthropicMessages, "").is_empty());
    }

    #[test]
    fn nested_extras_use_key_paths() {
        let origin = Origin::new(DialectId::OpenAiChat);
        let mut extras = extras_from(&origin, IndexMap::new(), IndexMap::new());
        let mut inner = IndexMap::new();
        inner.insert("detail".to_owned(), RawJson::from_serialize("low").unwrap());
        add_nested_extra(&mut extras, "image_url", inner.clone());
        assert_eq!(
            nested_extra_for(&extras, DialectId::OpenAiChat, "image_url"),
            inner
        );
        assert!(extra_for(&extras, DialectId::OpenAiChat).is_empty());
    }

    #[test]
    fn a_body_takes_the_fields_of_its_own_level_in_their_order() {
        let fields = |names: &[&str]| -> IndexMap<String, RawJson> {
            names
                .iter()
                .map(|n| ((*n).to_owned(), RawJson::from_serialize(n).unwrap()))
                .collect()
        };
        let dialect = DialectId::OpenAiChat;
        let extras =
            |names: &[&str]| extras_from(&Origin::new(dialect), fields(names), IndexMap::new());
        let own = extra_for(&extras(&["z", "a", "m"]), dialect);
        assert!(own.iter().eq(fields(&["z", "a", "m"]).iter()));
        let header = format!("{HEADER_PREFIX}x-request-id");
        for other in ["message.z", header.as_str()] {
            let own = extra_for(&extras(&["z", other, "a"]), dialect);
            assert!(own.iter().eq(fields(&["z", "a"]).iter()), "{other}");
        }
    }

    #[test]
    fn duplicate_keys_and_non_objects_are_rejected() {
        assert!(serde_json::from_str::<Ext<Block>>(r#"{"type":"a","z":1,"z":2}"#).is_err());
        assert!(serde_json::from_str::<Ext<Block>>(r#"{"type":"a","type":"b"}"#).is_err());
        assert!(serde_json::from_str::<Ext<Block>>("[1]").is_err());
    }

    #[test]
    fn maybe_distinguishes_absent_from_null() {
        let absent: Ext<Block> = serde_json::from_str(r#"{"type":"x"}"#).unwrap();
        assert_eq!(absent.refusal, Maybe::Absent);
        assert_eq!(serde_json::to_string(&absent).unwrap(), r#"{"type":"x"}"#);
        let value: Ext<Block> = serde_json::from_str(r#"{"type":"x","refusal":"no"}"#).unwrap();
        assert_eq!(value.refusal.as_option().map(String::as_str), Some("no"));
    }

    #[test]
    fn string_or_list_keeps_the_spelling() {
        let s: StringOr<Value> = serde_json::from_str(r#""hi""#).unwrap();
        assert_eq!(s, StringOr::String("hi".into()));
        let l: StringOr<Value> = serde_json::from_str(r#"[{"type":"text"}]"#).unwrap();
        assert!(matches!(l, StringOr::List(ref v) if v.len() == 1));
        assert_eq!(serde_json::to_string(&l).unwrap(), r#"[{"type":"text"}]"#);
        assert!(serde_json::from_str::<StringOr<Value>>("3").is_err());
    }

    #[test]
    fn type_tag_reads_only_the_tag() {
        let raw: Box<RawValue> =
            serde_json::from_str(r#"{"text":"x","type":"future_block","z":{}}"#).unwrap();
        assert_eq!(type_tag(&raw).unwrap().as_deref(), Some("future_block"));
        let raw: Box<RawValue> = serde_json::from_str("[1]").unwrap();
        assert_eq!(type_tag(&raw).unwrap(), None);
    }

    #[test]
    fn parse_errors_have_no_parser_positions() {
        let e = parse_provider::<Inner>(br#"{"a":"x"}"#, DialectId::OpenAiChat).unwrap_err();
        assert!(!e.message.contains("line"), "{}", e.message);
        assert!(e.message.contains("invalid type"), "{}", e.message);
    }

    #[test]
    fn short_truncates_on_char_boundaries() {
        assert_eq!(Short("héllo", 2).to_string(), "h…");
        assert_eq!(Short("hi", 5).to_string(), "hi");
    }

    #[test]
    fn struct_fields_of_a_type_that_is_not_a_struct_are_empty() {
        assert!(struct_fields::<Value>().is_empty());
        assert!(struct_fields::<IndexMap<String, u32>>().is_empty());
    }

    #[test]
    fn string_or_list_refuses_anything_else_naming_what_it_takes() {
        for text in ["-3", "1.5", "{}", "{\"a\":1}", "null", "true", "3"] {
            let err = serde_json::from_str::<StringOr<Value>>(text).unwrap_err();
            assert!(
                err.to_string().starts_with("expected a string or an array"),
                "{text}: {err}"
            );
        }
    }

    #[test]
    fn text_borrows_plain_strings_and_copies_escaped_ones() {
        let plain: Text<'_> = serde_json::from_str(r#""hi""#).unwrap();
        assert!(matches!(plain.0, Cow::Borrowed("hi")));
        let escaped: Text<'_> = serde_json::from_str(r#""a\nb""#).unwrap();
        assert!(matches!(escaped.0, Cow::Owned(_)));
        assert_eq!(escaped.as_str(), "a\nb");
        assert_eq!(serde_json::to_string(&escaped).unwrap(), r#""a\nb""#);
        let owned = Text::deserialize(Value::String("from a value".into())).unwrap();
        assert_eq!(owned.as_str(), "from a value");
        let err = serde_json::from_str::<Text<'_>>("3").unwrap_err();
        assert!(err.to_string().contains("expected a string"), "{err}");
    }

    #[test]
    fn a_body_json_cannot_hold_is_reported_as_a_kaeso_bug() {
        let map: std::collections::BTreeMap<(u8, u8), u8> = [((1, 2), 3)].into();
        let err = to_body(&map).unwrap_err();
        assert_eq!(err.kind, kaeso_kpp::ErrorKind::ProviderError);
        assert!(
            err.message
                .starts_with("Kaeso could not serialize a message (")
                && err
                    .message
                    .ends_with("This is a bug in Kaeso; please report it."),
            "{}",
            err.message
        );
    }

    #[test]
    fn b64_defaults_to_empty_text_and_writes_bytes_as_base64() {
        assert_eq!(B64::default(), B64::Text(String::new()));
        let bytes = bytes::Bytes::from_static(b"\x89PNG");
        assert_eq!(
            B64::Bytes(bytes.clone())
                .into_source("image/png", "image")
                .unwrap(),
            Source::bytes("image/png", bytes.clone())
        );
        assert_eq!(
            serde_json::to_string(&B64::Bytes(bytes)).unwrap(),
            r#""iVBORw==""#
        );
        let err = B64::Text("not base64!".into())
            .into_source("image/png", "image")
            .unwrap_err();
        assert_eq!(err.param.as_deref(), Some("image"));
    }

    #[test]
    fn data_urls_that_are_not_base64_are_not_read_as_media() {
        assert_eq!(parse_data_url("data:text/plain;charset=utf-8,hello"), None);
    }
}
