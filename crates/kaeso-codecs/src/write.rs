//! Writes JSON exactly as serde_json's compact form does, texts in blocks of sixteen bytes, and
//! keeps JSON that is already written as text. serde_json reads each `RawValue` it makes once
//! more, and a request nests them: a block, its message, the body.
//!
//! What [`Writer`] doesn't know how to write is written by serde_json.

use kaeso_kpp::RawJson;
use serde::ser::{
    Error as _, Impossible, SerializeMap, SerializeSeq, SerializeStruct, SerializeStructVariant,
    SerializeTuple, SerializeTupleStruct, SerializeTupleVariant,
};
use serde::{Serialize, Serializer};
use serde_json::Error;
use serde_json::value::RawValue;

use crate::scan::to_escape_in;

const WRITTEN: &str = "$kaeso::Written";
const RAW_VALUE: &str = "$serde_json::private::RawValue";

/// The text of a JSON value that was written here or that serde_json has read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Written(String);

impl Written {
    pub(crate) fn of<T: Serialize + ?Sized>(value: &T) -> Result<Written, Error> {
        Written::sized(value, 0)
    }

    /// With room for a text of `len` bytes beside what is around it.
    pub(crate) fn sized<T: Serialize + ?Sized>(value: &T, len: usize) -> Result<Written, Error> {
        let bytes = write(value, Vec::with_capacity(len.saturating_add(128)))?;
        String::from_utf8(bytes).map(Written).map_err(Error::custom)
    }

    pub(crate) fn get(&self) -> &str {
        &self.0
    }
}

// `null`, as serde_json's raw value is by default.
impl Default for Written {
    fn default() -> Written {
        Written("null".to_owned())
    }
}

impl From<&RawValue> for Written {
    fn from(raw: &RawValue) -> Written {
        Written(raw.get().to_owned())
    }
}

impl From<&RawJson> for Written {
    fn from(raw: &RawJson) -> Written {
        Written(raw.get().to_owned())
    }
}

impl Serialize for Written {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // To `Writer` its text is text as it stands. Any other serializer gets a raw value.
        struct Text<'a>(&'a str);
        impl Serialize for Text<'_> {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                if !serializer.is_human_readable() {
                    return serializer.serialize_str(self.0);
                }
                serde_json::from_str::<&RawValue>(self.0)
                    .map_err(S::Error::custom)?
                    .serialize(serializer)
            }
        }
        serializer.serialize_newtype_struct(WRITTEN, &Text(&self.0))
    }
}

/// Writes `value` behind what `out` holds already.
pub(crate) fn write<T: Serialize + ?Sized>(value: &T, out: Vec<u8>) -> Result<Vec<u8>, Error> {
    let start = out.len();
    let mut writer = Writer { out };
    #[cfg(test)]
    if crate::read::tests::only_serde_json() {
        serde_json::to_writer(&mut writer.out, value)?;
        return Ok(writer.out);
    }
    if value.serialize(&mut writer).is_err() {
        writer.out.truncate(start);
        serde_json::to_writer(&mut writer.out, value)?;
    }
    Ok(writer.out)
}

fn unknown() -> Error {
    Error::custom("left to serde_json")
}

struct Writer {
    out: Vec<u8>,
}

impl Writer {
    fn text(&mut self, text: &str) {
        self.out.push(b'"');
        let mut rest = text.as_bytes();
        while let Some((block, after)) = rest.split_first_chunk::<16>() {
            self.out.extend_from_slice(block);
            rest = match to_escape_in(block) {
                Some((at, byte)) => {
                    self.out.truncate(self.out.len() - (16 - at));
                    self.escape(byte);
                    rest.get(at + 1..).unwrap_or_default()
                }
                None => after,
            };
        }
        for &byte in rest {
            match byte {
                b'"' | b'\\' | ..b' ' => self.escape(byte),
                _ => self.out.push(byte),
            }
        }
        self.out.push(b'"');
    }

    fn escape(&mut self, byte: u8) {
        let short = match byte {
            b'"' | b'\\' => byte,
            b'\n' => b'n',
            b'\t' => b't',
            b'\r' => b'r',
            0x08 => b'b',
            0x0c => b'f',
            _ => {
                let digit = |d: u8| if d < 10 { b'0' + d } else { b'a' + d - 10 };
                self.out.extend_from_slice(&[
                    b'\\',
                    b'u',
                    b'0',
                    b'0',
                    digit(byte >> 4),
                    digit(byte & 15),
                ]);
                return;
            }
        };
        self.out.extend_from_slice(&[b'\\', short]);
    }

    fn raw<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        value.serialize(AsItStands(&mut self.out))
    }

    fn by_serde_json<T: Serialize>(&mut self, value: T) -> Result<(), Error> {
        serde_json::to_writer(&mut self.out, &value)
    }

    fn open(&mut self, bracket: u8, close: u8) -> List<'_> {
        self.out.push(bracket);
        List {
            writer: self,
            first: true,
            raw: false,
            close,
            closes_variant: false,
        }
    }

    fn open_variant(&mut self, variant: &str, bracket: u8, close: u8) -> List<'_> {
        self.out.push(b'{');
        self.text(variant);
        self.out.push(b':');
        let mut list = self.open(bracket, close);
        list.closes_variant = true;
        list
    }
}

macro_rules! by_serde_json {
    ($($method:ident($ty:ty))*) => {$(
        fn $method(self, value: $ty) -> Result<(), Error> {
            self.by_serde_json(value)
        }
    )*};
}

impl<'w> Serializer for &'w mut Writer {
    type Ok = ();
    type Error = Error;
    type SerializeSeq = List<'w>;
    type SerializeTuple = List<'w>;
    type SerializeTupleStruct = List<'w>;
    type SerializeTupleVariant = List<'w>;
    type SerializeMap = List<'w>;
    type SerializeStruct = List<'w>;
    type SerializeStructVariant = List<'w>;

    by_serde_json! {
        serialize_i8(i8) serialize_i16(i16) serialize_i32(i32) serialize_i64(i64)
        serialize_i128(i128) serialize_u8(u8) serialize_u16(u16) serialize_u32(u32)
        serialize_u64(u64) serialize_u128(u128) serialize_f32(f32) serialize_f64(f64)
        serialize_char(char)
    }

    fn serialize_bool(self, value: bool) -> Result<(), Error> {
        let word: &[u8] = if value { b"true" } else { b"false" };
        self.out.extend_from_slice(word);
        Ok(())
    }

    fn serialize_str(self, value: &str) -> Result<(), Error> {
        self.text(value);
        Ok(())
    }

    fn serialize_bytes(self, value: &[u8]) -> Result<(), Error> {
        self.by_serde_json(value)
    }

    fn serialize_none(self) -> Result<(), Error> {
        self.serialize_unit()
    }

    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<(), Error> {
        value.serialize(self)
    }

    fn serialize_unit(self) -> Result<(), Error> {
        self.out.extend_from_slice(b"null");
        Ok(())
    }

    fn serialize_unit_struct(self, _: &'static str) -> Result<(), Error> {
        self.serialize_unit()
    }

    fn serialize_unit_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
    ) -> Result<(), Error> {
        self.serialize_str(variant)
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        name: &'static str,
        value: &T,
    ) -> Result<(), Error> {
        if name == WRITTEN {
            return self.raw(value);
        }
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        value: &T,
    ) -> Result<(), Error> {
        let mut map = self.serialize_map(Some(1))?;
        map.serialize_entry(variant, value)?;
        SerializeMap::end(map)
    }

    fn serialize_seq(self, _: Option<usize>) -> Result<List<'w>, Error> {
        Ok(self.open(b'[', b']'))
    }

    fn serialize_tuple(self, _: usize) -> Result<List<'w>, Error> {
        Ok(self.open(b'[', b']'))
    }

    fn serialize_tuple_struct(self, _: &'static str, _: usize) -> Result<List<'w>, Error> {
        Ok(self.open(b'[', b']'))
    }

    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<List<'w>, Error> {
        Ok(self.open_variant(variant, b'[', b']'))
    }

    fn serialize_map(self, _: Option<usize>) -> Result<List<'w>, Error> {
        Ok(self.open(b'{', b'}'))
    }

    fn serialize_struct(self, name: &'static str, _: usize) -> Result<List<'w>, Error> {
        if name == RAW_VALUE {
            return Ok(List {
                writer: self,
                first: true,
                raw: true,
                close: b'}',
                closes_variant: false,
            });
        }
        // Another name of serde_json's own means something else than a struct.
        if name.starts_with('$') {
            return Err(unknown());
        }
        Ok(self.open(b'{', b'}'))
    }

    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<List<'w>, Error> {
        Ok(self.open_variant(variant, b'{', b'}'))
    }
}

struct List<'w> {
    writer: &'w mut Writer,
    first: bool,
    // A raw value, which serde_json hands over as a struct with one field: its text.
    raw: bool,
    close: u8,
    closes_variant: bool,
}

impl List<'_> {
    fn next(&mut self) {
        if !std::mem::take(&mut self.first) {
            self.writer.out.push(b',');
        }
    }

    fn element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        self.next();
        value.serialize(&mut *self.writer)
    }

    fn field<T: Serialize + ?Sized>(&mut self, key: &str, value: &T) -> Result<(), Error> {
        if self.raw {
            return self.writer.raw(value);
        }
        self.next();
        self.writer.text(key);
        self.writer.out.push(b':');
        value.serialize(&mut *self.writer)
    }

    fn close(self) -> Result<(), Error> {
        if !self.raw {
            self.writer.out.push(self.close);
        }
        if self.closes_variant {
            self.writer.out.push(b'}');
        }
        Ok(())
    }
}

macro_rules! lists {
    ($($kind:ident $method:ident)*) => {$(
        impl $kind for List<'_> {
            type Ok = ();
            type Error = Error;

            fn $method<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
                self.element(value)
            }

            fn end(self) -> Result<(), Error> {
                self.close()
            }
        }
    )*};
}

lists! {
    SerializeSeq serialize_element SerializeTuple serialize_element
    SerializeTupleStruct serialize_field SerializeTupleVariant serialize_field
}

macro_rules! structs {
    ($($kind:ident)*) => {$(
        impl $kind for List<'_> {
            type Ok = ();
            type Error = Error;

            fn serialize_field<T: Serialize + ?Sized>(
                &mut self,
                key: &'static str,
                value: &T,
            ) -> Result<(), Error> {
                self.field(key, value)
            }

            fn end(self) -> Result<(), Error> {
                self.close()
            }
        }
    )*};
}

structs! { SerializeStruct SerializeStructVariant }

impl SerializeMap for List<'_> {
    type Ok = ();
    type Error = Error;

    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), Error> {
        self.next();
        let start = self.writer.out.len();
        key.serialize(&mut *self.writer)?;
        // serde_json writes a number as a key in quotes and refuses other values.
        if self.writer.out.get(start) != Some(&b'"') {
            return Err(unknown());
        }
        self.writer.out.push(b':');
        Ok(())
    }

    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        value.serialize(&mut *self.writer)
    }

    fn end(self) -> Result<(), Error> {
        self.close()
    }
}

// Takes one string and writes it without quotes.
struct AsItStands<'w>(&'w mut Vec<u8>);

macro_rules! refuse {
    ($($method:ident($($ty:ty),*) -> $ok:ty)*) => {$(
        fn $method(self, $(_: $ty),*) -> Result<$ok, Error> {
            Err(unknown())
        }
    )*};
}

type Never = Impossible<(), Error>;

impl Serializer for AsItStands<'_> {
    type Ok = ();
    type Error = Error;
    type SerializeSeq = Never;
    type SerializeTuple = Never;
    type SerializeTupleStruct = Never;
    type SerializeTupleVariant = Never;
    type SerializeMap = Never;
    type SerializeStruct = Never;
    type SerializeStructVariant = Never;

    fn is_human_readable(&self) -> bool {
        false
    }

    fn serialize_str(self, text: &str) -> Result<(), Error> {
        self.0.extend_from_slice(text.as_bytes());
        Ok(())
    }

    refuse! {
        serialize_bool(bool) -> () serialize_i8(i8) -> () serialize_i16(i16) -> ()
        serialize_i32(i32) -> () serialize_i64(i64) -> () serialize_u8(u8) -> ()
        serialize_u16(u16) -> () serialize_u32(u32) -> () serialize_u64(u64) -> ()
        serialize_f32(f32) -> () serialize_f64(f64) -> () serialize_char(char) -> ()
        serialize_bytes(&[u8]) -> () serialize_none() -> () serialize_unit() -> ()
        serialize_unit_struct(&'static str) -> ()
        serialize_unit_variant(&'static str, u32, &'static str) -> ()
        serialize_seq(Option<usize>) -> Never serialize_tuple(usize) -> Never
        serialize_tuple_struct(&'static str, usize) -> Never
        serialize_tuple_variant(&'static str, u32, &'static str, usize) -> Never
        serialize_map(Option<usize>) -> Never serialize_struct(&'static str, usize) -> Never
        serialize_struct_variant(&'static str, u32, &'static str, usize) -> Never
    }

    fn serialize_some<T: Serialize + ?Sized>(self, _: &T) -> Result<(), Error> {
        Err(unknown())
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: &T,
    ) -> Result<(), Error> {
        Err(unknown())
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: &T,
    ) -> Result<(), Error> {
        Err(unknown())
    }
}

#[cfg(test)]
#[path = "tests_write.rs"]
pub(crate) mod tests;
