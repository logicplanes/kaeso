//! Reads typed values from JSON that is known to be valid, without looking for the end of a
//! value twice. serde_json checks a `&RawValue` in one pass and reads it again to find where it
//! ends, and a request nests them: a message, its content, each block. [`Reader`] steps over a
//! nested value once and reads a string in blocks of sixteen bytes.
//!
//! It decides nothing itself: whatever it can't settle, and every error, is read again from the
//! same text by serde_json, so an error is always serde_json's, with its words and its position.

use std::borrow::Cow;
use std::fmt;

use kaeso_kpp::RawJson;
use serde::de::{DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::value::RawValue;

use crate::limits::MAX_DEPTH;
use crate::scan::{first_of, special_in, value_end};

// The name under which a type asks a `Reader` for the text of a value, visited as a borrowed string.
pub(crate) const PIECE: &str = "$kaeso::Piece";
const RAW_VALUE: &str = "$serde_json::private::RawValue";

/// A request body, and whether counting it showed that it is valid JSON once it is UTF-8.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Body<'a> {
    bytes: &'a [u8],
    is_json: bool,
}

impl<'a> Body<'a> {
    pub(crate) fn new(bytes: &'a [u8], is_json: bool) -> Body<'a> {
        Body { bytes, is_json }
    }

    pub(crate) fn bytes(self) -> &'a [u8] {
        self.bytes
    }

    pub(crate) fn is_json(self) -> bool {
        self.is_json
    }

    pub(crate) fn piece(self) -> Option<Piece<'a>> {
        #[cfg(test)]
        if tests::only_serde_json() {
            return None;
        }
        if !self.is_json {
            return None;
        }
        let text = std::str::from_utf8(self.bytes).ok()?;
        Some(Piece(text.trim_matches([' ', '\n', '\t', '\r'])))
    }
}

/// The text of one JSON value, known to be valid and without whitespace around it: part of a body
/// that was read whole, borrowed from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Piece<'a>(&'a str);

impl<'a> Piece<'a> {
    pub(crate) fn get(self) -> &'a str {
        self.0
    }

    /// The text a [`Reader`] visited for [`PIECE`].
    pub(crate) fn visited(text: &'a str) -> Piece<'a> {
        Piece(text)
    }

    pub(crate) fn parse<T: Deserialize<'a>>(self) -> Result<T, serde_json::Error> {
        self.quick().map_or_else(|| self.by_serde_json(), Ok)
    }

    /// [`Piece::parse`] without its error, which costs serde_json another read.
    pub(crate) fn read<T: Deserialize<'a>>(self) -> Option<T> {
        self.settled().unwrap_or_else(|| self.by_serde_json().ok())
    }

    pub(crate) fn quick<T: Deserialize<'a>>(self) -> Option<T> {
        self.settled().flatten()
    }

    // The value, or `Some(None)` where serde_json refuses the text as well.
    fn settled<T: Deserialize<'a>>(self) -> Option<Option<T>> {
        #[cfg(test)]
        if tests::only_serde_json() {
            return None;
        }
        let mut reader = Reader::new(self);
        match T::deserialize(&mut reader) {
            Ok(value) if reader.ended() => Some(Some(value)),
            Err(_) if !reader.unsure => Some(None),
            _ => None,
        }
    }

    fn by_serde_json<T: Deserialize<'a>>(self) -> Result<T, serde_json::Error> {
        #[cfg(test)]
        tests::walks(self.0.len());
        serde_json::from_str(self.0)
    }
}

impl<'a> From<&'a RawValue> for Piece<'a> {
    fn from(raw: &'a RawValue) -> Piece<'a> {
        Piece(raw.get())
    }
}

impl<'a> From<&'a Box<RawValue>> for Piece<'a> {
    fn from(raw: &'a Box<RawValue>) -> Piece<'a> {
        Piece(raw.get())
    }
}

impl<'a> From<&'a RawJson> for Piece<'a> {
    fn from(raw: &'a RawJson) -> Piece<'a> {
        Piece(raw.get())
    }
}

impl From<Piece<'_>> for RawJson {
    fn from(piece: Piece<'_>) -> RawJson {
        // A piece is valid JSON. Were it not, its text would go on as a string, not get lost.
        RawJson::from_string(piece.0.to_owned())
            .or_else(|_| RawJson::from_serialize(piece.0))
            .unwrap_or_else(|_| RawJson::null())
    }
}

impl<'de: 'a, 'a> Deserialize<'de> for Piece<'a> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Piece<'de>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("any valid JSON value")
            }

            fn visit_borrowed_str<E>(self, text: &'de str) -> Result<Self::Value, E> {
                Ok(Piece(text))
            }

            fn visit_newtype_struct<D: Deserializer<'de>>(
                self,
                deserializer: D,
            ) -> Result<Self::Value, D::Error> {
                let piece = <&RawValue>::deserialize(deserializer).map(Piece::from)?;
                #[cfg(test)]
                tests::walks(piece.0.len());
                Ok(piece)
            }
        }
        deserializer.deserialize_newtype_struct(PIECE, V)
    }
}

impl Serialize for Piece<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serde_json::from_str::<&RawValue>(self.0)
            .map_err(serde::ser::Error::custom)?
            .serialize(serializer)
    }
}

/// Why a [`Reader`] stopped is of no use to anyone: serde_json reads the text again.
#[derive(Debug)]
pub(crate) struct Unsettled;

impl fmt::Display for Unsettled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("unsettled")
    }
}

impl std::error::Error for Unsettled {}

impl serde::de::Error for Unsettled {
    fn custom<M: fmt::Display>(_: M) -> Self {
        Unsettled
    }
}

pub(crate) struct Reader<'de> {
    text: &'de str,
    at: usize,
    depth: usize,
    // It was asked for something only serde_json reads, or for a struct written as a list.
    unsure: bool,
}

impl<'de> Reader<'de> {
    pub(crate) fn new(piece: Piece<'de>) -> Reader<'de> {
        #[cfg(test)]
        tests::walks(piece.0.len());
        Reader {
            text: piece.0,
            at: 0,
            depth: 0,
            unsure: false,
        }
    }

    pub(crate) fn ended(&mut self) -> bool {
        self.peek().is_err() && self.at == self.text.len()
    }

    fn peek(&mut self) -> Result<u8, Unsettled> {
        let bytes = self.text.as_bytes();
        while let Some(&byte) = bytes.get(self.at) {
            if !matches!(byte, b' ' | b'\n' | b'\t' | b'\r') {
                return Ok(byte);
            }
            self.at += 1;
        }
        Err(Unsettled)
    }

    fn take(&mut self, byte: u8) -> Result<(), Unsettled> {
        if self.peek()? != byte {
            return Err(Unsettled);
        }
        self.at += 1;
        Ok(())
    }

    fn piece(&mut self) -> Result<Piece<'de>, Unsettled> {
        self.peek()?;
        let end = value_end(self.text.as_bytes(), self.at);
        let piece = self.text.get(self.at..end).ok_or(Unsettled)?;
        self.at = end;
        Ok(Piece(piece))
    }

    fn string(&mut self) -> Result<Cow<'de, str>, Unsettled> {
        self.take(b'"')?;
        let bytes = self.text.as_bytes();
        let rest = bytes.get(self.at..).ok_or(Unsettled)?;
        let plain = first_of(rest, b'"', b'\\');
        let start = self.at;
        if rest.get(plain) == Some(&b'"') {
            self.at += plain + 1;
            let text = self.text.get(start..start + plain).ok_or(Unsettled)?;
            return Ok(Cow::Borrowed(text));
        }
        let mut text = Unescaped::new(rest.len());
        text.push(rest.get(..plain).ok_or(Unsettled)?);
        self.at += plain;
        loop {
            self.at += text.push_plain(bytes.get(self.at..).ok_or(Unsettled)?);
            match bytes.get(self.at) {
                Some(b'"') => {
                    self.at += 1;
                    return text.finish().map(Cow::Owned).ok_or(Unsettled);
                }
                Some(b'\\') => {
                    self.at += text
                        .push_escape(bytes.get(self.at + 1..))
                        .ok_or(Unsettled)?
                }
                _ => return Err(Unsettled),
            }
        }
    }

    // Numbers, literals and types nothing here reads are serde_json's to read, from their text.
    fn scalar(
        &mut self,
    ) -> Result<serde_json::Deserializer<serde_json::de::StrRead<'de>>, Unsettled> {
        Ok(serde_json::Deserializer::from_str(self.piece()?.0))
    }

    fn nested<T>(
        &mut self,
        close: u8,
        read: impl FnOnce(&mut Self) -> Result<T, Unsettled>,
    ) -> Result<T, Unsettled> {
        self.at += 1;
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(Unsettled);
        }
        let value = read(self)?;
        self.depth -= 1;
        self.take(close)?;
        Ok(value)
    }
}

// Text without its escapes. It grows no further than the text left to read.
struct Unescaped {
    text: Vec<u8>,
    most: usize,
}

impl Unescaped {
    fn new(most: usize) -> Unescaped {
        Unescaped {
            text: Vec::new(),
            most,
        }
    }

    fn make_room(&mut self, more: usize) {
        let needed = self.text.len() + more;
        if needed > self.text.capacity() {
            let grown = needed
                .max(self.text.capacity() * 2)
                .min(self.most.max(needed));
            self.text.reserve_exact(grown - self.text.len());
        }
    }

    fn push(&mut self, bytes: &[u8]) {
        self.make_room(bytes.len());
        self.text.extend_from_slice(bytes);
    }

    // Takes what comes before the next quote or backslash, whole blocks first: the text between
    // two escapes is short, and a block copied and cut back costs less than a copy measured first.
    fn push_plain(&mut self, bytes: &[u8]) -> usize {
        let (blocks, rest) = bytes.as_chunks::<16>();
        for (i, block) in blocks.iter().enumerate() {
            self.make_room(16);
            self.text.extend_from_slice(block);
            if let Some(found) = special_in(block) {
                self.text.truncate(self.text.len() - (16 - found));
                return i * 16 + found;
            }
        }
        let found = first_of(rest, b'"', b'\\');
        self.push(rest.get(..found).unwrap_or_default());
        blocks.len() * 16 + found
    }

    // The escape after its backslash, and how long it was with it. Half of a surrogate pair is left
    // to serde_json, which refuses it.
    fn push_escape(&mut self, escape: Option<&[u8]>) -> Option<usize> {
        let escape = escape?;
        let byte = match escape.first()? {
            b @ (b'"' | b'\\' | b'/') => *b,
            b'n' => b'\n',
            b't' => b'\t',
            b'r' => b'\r',
            b'b' => 0x08,
            b'f' => 0x0c,
            b'u' => {
                let unit = hex(escape.get(1..5)?)?;
                let (c, length) = match char::from_u32(unit) {
                    Some(c) => (c, 6),
                    None => {
                        let [b'\\', b'u', low @ ..] = escape.get(5..11)? else {
                            return None;
                        };
                        let pair = [u16::try_from(unit).ok()?, u16::try_from(hex(low)?).ok()?];
                        let mut chars = char::decode_utf16(pair);
                        (chars.next()?.ok()?, 12)
                    }
                };
                self.push(c.encode_utf8(&mut [0; 4]).as_bytes());
                return Some(length);
            }
            _ => return None,
        };
        self.make_room(1);
        self.text.push(byte);
        Some(2)
    }

    fn finish(self) -> Option<String> {
        let mut text = String::from_utf8(self.text).ok()?;
        if text.capacity() - text.len() > text.len() / 8 {
            text.shrink_to_fit();
        }
        Some(text)
    }
}

fn hex(digits: &[u8]) -> Option<u32> {
    digits
        .iter()
        .try_fold(0, |n, d| Some(n * 16 + char::from(*d).to_digit(16)?))
}

macro_rules! by_serde_json {
    ($($method:ident)*) => {$(
        fn $method<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Unsettled> {
            (&mut self.scalar()?).$method(visitor).map_err(|_| Unsettled)
        }
    )*};
}

impl<'de> Deserializer<'de> for &mut Reader<'de> {
    type Error = Unsettled;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Unsettled> {
        match self.peek()? {
            b'"' => self.deserialize_str(visitor),
            b'{' => self.deserialize_map(visitor),
            b'[' => self.deserialize_seq(visitor),
            _ => (&mut self.scalar()?)
                .deserialize_any(visitor)
                .map_err(|_| Unsettled),
        }
    }

    fn deserialize_str<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Unsettled> {
        match self.string()? {
            Cow::Borrowed(text) => visitor.visit_borrowed_str(text),
            Cow::Owned(text) => visitor.visit_string(text),
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Unsettled> {
        if self.peek()? == b'n' {
            self.piece()?;
            return visitor.visit_none();
        }
        visitor.visit_some(self)
    }

    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Unsettled> {
        if self.peek()? != b'[' {
            return Err(Unsettled);
        }
        self.nested(b']', |reader| {
            visitor.visit_seq(Entries {
                reader,
                first: true,
            })
        })
    }

    fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Unsettled> {
        if self.peek()? != b'{' {
            return Err(Unsettled);
        }
        self.nested(b'}', |reader| {
            visitor.visit_map(Entries {
                reader,
                first: true,
            })
        })
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Unsettled> {
        self.unsure |= self.peek()? == b'[';
        self.deserialize_map(visitor)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        name: &'static str,
        visitor: V,
    ) -> Result<V::Value, Unsettled> {
        match name {
            PIECE => visitor.visit_borrowed_str(self.piece()?.0),
            RAW_VALUE => (&mut self.scalar()?)
                .deserialize_newtype_struct(name, visitor)
                .map_err(|_| Unsettled),
            _ => visitor.visit_newtype_struct(self),
        }
    }

    fn deserialize_ignored_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Unsettled> {
        self.piece()?;
        visitor.visit_unit()
    }

    fn deserialize_string<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Unsettled> {
        self.deserialize_str(visitor)
    }

    fn deserialize_identifier<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Unsettled> {
        self.deserialize_str(visitor)
    }

    by_serde_json! {
        deserialize_bool deserialize_i8 deserialize_i16 deserialize_i32 deserialize_i64
        deserialize_i128 deserialize_u8 deserialize_u16 deserialize_u32 deserialize_u64
        deserialize_u128 deserialize_f32 deserialize_f64
    }

    // No type the codecs read a body into asks for one of these.
    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        _: V,
    ) -> Result<V::Value, Unsettled> {
        self.unsure = true;
        Err(Unsettled)
    }

    fn deserialize_unit_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: V,
    ) -> Result<V::Value, Unsettled> {
        self.unsure = true;
        Err(Unsettled)
    }

    fn deserialize_tuple<V: Visitor<'de>>(self, _: usize, _: V) -> Result<V::Value, Unsettled> {
        self.unsure = true;
        Err(Unsettled)
    }

    fn deserialize_tuple_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: usize,
        _: V,
    ) -> Result<V::Value, Unsettled> {
        self.unsure = true;
        Err(Unsettled)
    }

    fn deserialize_unit<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Unsettled> {
        self.unsure = true;
        Err(Unsettled)
    }

    fn deserialize_char<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Unsettled> {
        self.unsure = true;
        Err(Unsettled)
    }

    fn deserialize_bytes<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Unsettled> {
        self.unsure = true;
        Err(Unsettled)
    }

    fn deserialize_byte_buf<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Unsettled> {
        self.unsure = true;
        Err(Unsettled)
    }
}

struct Entries<'r, 'de> {
    reader: &'r mut Reader<'de>,
    first: bool,
}

impl Entries<'_, '_> {
    fn more(&mut self, close: u8) -> Result<bool, Unsettled> {
        if self.reader.peek()? == close {
            return Ok(false);
        }
        if !std::mem::take(&mut self.first) {
            self.reader.take(b',')?;
        }
        Ok(true)
    }
}

impl<'de> SeqAccess<'de> for Entries<'_, 'de> {
    type Error = Unsettled;

    fn next_element_seed<S: DeserializeSeed<'de>>(
        &mut self,
        seed: S,
    ) -> Result<Option<S::Value>, Unsettled> {
        if !self.more(b']')? {
            return Ok(None);
        }
        seed.deserialize(&mut *self.reader).map(Some)
    }
}

impl<'de> MapAccess<'de> for Entries<'_, 'de> {
    type Error = Unsettled;

    fn next_key_seed<S: DeserializeSeed<'de>>(
        &mut self,
        seed: S,
    ) -> Result<Option<S::Value>, Unsettled> {
        if !self.more(b'}')? {
            return Ok(None);
        }
        seed.deserialize(&mut *self.reader).map(Some)
    }

    fn next_value_seed<S: DeserializeSeed<'de>>(&mut self, seed: S) -> Result<S::Value, Unsettled> {
        self.reader.take(b':')?;
        seed.deserialize(&mut *self.reader)
    }
}

#[cfg(test)]
#[path = "tests_read.rs"]
pub(crate) mod tests;
