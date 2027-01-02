//! Rows in ClickHouse's `RowBinaryWithNamesAndTypes`. The client crate writes the same bytes and
//! makes the same checks, but it looks each value's column up in a tree of types. Here the tree is
//! read once a table, into a few bytes a column, and each value is checked against those.

use clickhouse::error::Error;
use serde::ser::{Impossible, SerializeSeq, SerializeStruct, SerializeTuple, Serializer};
use serde::{Deserialize, Serialize};

/// A column as `DESCRIBE TABLE` lists it.
#[derive(clickhouse::Row, Deserialize)]
pub(super) struct Described {
    name: String,
    r#type: String,
    default_type: String,
    #[expect(dead_code)]
    default_expression: String,
    #[expect(dead_code)]
    comment: String,
    #[expect(dead_code)]
    codec_expression: String,
    #[expect(dead_code)]
    ttl_expression: String,
}

/// A table as the rows of one type are written to it.
pub(super) struct Table {
    pub(super) insert: String,
    /// The columns' names and the table's own types. ClickHouse compares them with the table and
    /// refuses the rows when a type has changed since.
    pub(super) header: Vec<u8>,
    columns: Vec<Column>,
}

struct Column {
    shape: Shape,
    name: &'static str,
    type_name: String,
}

#[derive(Clone, Copy)]
enum Shape {
    Row,
    One(Kind),
    Maybe(Kind),
    Many(Kind),
}

#[derive(Clone, Copy)]
enum Kind {
    Bool,
    U8,
    U16,
    U32,
    U64,
    I64,
    I128,
    F64,
    Text,
    Uuid,
    Fixed(usize),
    HalfUuid,
    FixedByte,
    Other,
}

fn within<'a>(type_name: &'a str, around: &str) -> Option<&'a str> {
    type_name
        .strip_prefix(around)?
        .strip_prefix('(')?
        .strip_suffix(')')
}

// What a type is once the wrappers that leave its bytes as they are have been taken off.
fn bare(mut type_name: &str) -> &str {
    loop {
        let inner = within(type_name, "LowCardinality").or_else(|| {
            let (_, inner) = within(type_name, "SimpleAggregateFunction")?.split_once(", ")?;
            Some(inner)
        });
        match inner {
            Some(inner) => type_name = inner,
            None => return type_name,
        }
    }
}

impl Kind {
    fn of(type_name: &str) -> Kind {
        match bare(type_name) {
            "Bool" => Kind::Bool,
            "UInt8" => Kind::U8,
            "UInt16" => Kind::U16,
            "UInt32" | "DateTime" => Kind::U32,
            "UInt64" => Kind::U64,
            "Int64" => Kind::I64,
            "Int128" => Kind::I128,
            "Float64" => Kind::F64,
            "String" => Kind::Text,
            "UUID" => Kind::Uuid,
            other => {
                let decimal = within(other, "Decimal").and_then(|d| d.split(',').next());
                if within(other, "DateTime").is_some() {
                    Kind::U32
                } else if within(other, "DateTime64").is_some() {
                    Kind::I64
                } else if decimal.is_some_and(|digits| {
                    digits
                        .parse()
                        .is_ok_and(|digits: u8| (19..=38).contains(&digits))
                }) {
                    Kind::I128
                } else {
                    within(other, "FixedString")
                        .and_then(|len| len.parse().ok())
                        .map_or(Kind::Other, Kind::Fixed)
                }
            }
        }
    }
}

impl Shape {
    fn of(type_name: &str) -> Shape {
        let type_name = bare(type_name);
        if let Some(inner) = within(type_name, "Nullable") {
            Shape::Maybe(Kind::of(inner))
        } else if let Some(inner) = within(type_name, "Array") {
            Shape::Many(Kind::of(inner))
        } else {
            Shape::One(Kind::of(type_name))
        }
    }
}

fn put_len(out: &mut Vec<u8>, mut len: usize) {
    while len >= 0x80 {
        out.push((len & 0x7f) as u8 | 0x80);
        len >>= 7;
    }
    out.push(len as u8);
}

fn put_text(out: &mut Vec<u8>, text: &str) {
    put_len(out, text.len());
    out.extend_from_slice(text.as_bytes());
}

impl Table {
    pub(super) fn of<T: clickhouse::Row>(
        name: &str,
        described: &[Described],
    ) -> Result<Table, Error> {
        let refused = |why: String| Error::SchemaMismatch(format!("the table {name} {why}"));
        let mut columns = Vec::with_capacity(T::COLUMN_NAMES.len());
        for field in T::COLUMN_NAMES {
            let column = described
                .iter()
                .find(|c| c.name == *field)
                .ok_or_else(|| refused(format!("has no column {field}")))?;
            if matches!(column.default_type.as_str(), "MATERIALIZED" | "ALIAS") {
                return Err(refused(format!("computes its column {field}")));
            }
            columns.push(Column {
                shape: Shape::of(&column.r#type),
                name: field,
                type_name: column.r#type.clone(),
            });
        }
        if let Some(missing) = described.iter().find(|c| {
            !T::COLUMN_NAMES.contains(&c.name.as_str())
                && !matches!(
                    c.default_type.as_str(),
                    "DEFAULT" | "MATERIALIZED" | "EPHEMERAL" | "ALIAS"
                )
        }) {
            return Err(refused(format!(
                "has a column {} without a default, which this version doesn't write",
                missing.name
            )));
        }
        let names: Vec<String> = T::COLUMN_NAMES.iter().map(|c| format!("`{c}`")).collect();
        let mut header = Vec::new();
        put_len(&mut header, columns.len());
        for column in &columns {
            put_text(&mut header, column.name);
        }
        for column in &columns {
            put_text(&mut header, &column.type_name);
        }
        Ok(Table {
            insert: format!(
                "INSERT INTO `{name}`({}) FORMAT RowBinaryWithNamesAndTypes",
                names.join(",")
            ),
            header,
            columns,
        })
    }

    /// Whether its columns are in the order of this type's fields.
    pub(super) fn is_for<T: clickhouse::Row>(&self) -> bool {
        let names = self.columns.iter().map(|c| c.name);
        names.eq(T::COLUMN_NAMES.iter().copied())
    }

    pub(super) fn encode<T: Serialize>(&self, row: &T, out: &mut Vec<u8>) -> Result<(), Error> {
        row.serialize(Value {
            out,
            columns: &self.columns,
            shape: Shape::Row,
        })
    }
}

struct Value<'a> {
    out: &'a mut Vec<u8>,
    // From the value's column on.
    columns: &'a [Column],
    shape: Shape,
}

impl Value<'_> {
    #[cold]
    fn refused(&self, written: &str) -> Error {
        Error::SchemaMismatch(match (self.shape, self.columns.first()) {
            (Shape::Row, _) | (_, None) => format!("a row is no {written}"),
            (
                _,
                Some(Column {
                    name, type_name, ..
                }),
            ) => {
                format!("the column {name} is {type_name}, and this version writes {written} to it")
            }
        })
    }
}

macro_rules! numbers {
    ($($method:ident($type:ty) => $fits:pat,)*) => {$(
        #[inline]
        fn $method(self, v: $type) -> Result<(), Error> {
            let Shape::One($fits) = self.shape else {
                return Err(self.refused(stringify!($type)));
            };
            self.out.extend_from_slice(&v.to_le_bytes());
            Ok(())
        }
    )*};
}

// Types none of the rows have.
macro_rules! refused {
    ($($method:ident($($arg:ty),*) -> $ok:ty;)*) => {$(
        fn $method(self, $(_: $arg),*) -> Result<$ok, Error> {
            Err(self.refused(stringify!($method)))
        }
    )*};
}

impl<'a> Serializer for Value<'a> {
    type Ok = ();
    type Error = Error;
    type SerializeSeq = Items<'a>;
    type SerializeTuple = Items<'a>;
    type SerializeStruct = Fields<'a>;
    type SerializeTupleStruct = Impossible<(), Error>;
    type SerializeTupleVariant = Impossible<(), Error>;
    type SerializeMap = Impossible<(), Error>;
    type SerializeStructVariant = Impossible<(), Error>;

    numbers! {
        serialize_u8(u8) => Kind::U8 | Kind::FixedByte,
        serialize_u16(u16) => Kind::U16,
        serialize_u32(u32) => Kind::U32,
        serialize_u64(u64) => Kind::U64 | Kind::HalfUuid,
        serialize_i64(i64) => Kind::I64,
        serialize_i128(i128) => Kind::I128,
        serialize_f64(f64) => Kind::F64,
    }

    refused! {
        serialize_i8(i8) -> ();
        serialize_i16(i16) -> ();
        serialize_i32(i32) -> ();
        serialize_f32(f32) -> ();
        serialize_char(char) -> ();
        serialize_bytes(&[u8]) -> ();
        serialize_unit() -> ();
        serialize_unit_struct(&'static str) -> ();
        serialize_unit_variant(&'static str, u32, &'static str) -> ();
        serialize_tuple_struct(&'static str, usize) -> Self::SerializeTupleStruct;
        serialize_tuple_variant(&'static str, u32, &'static str, usize) -> Self::SerializeTupleVariant;
        serialize_map(Option<usize>) -> Self::SerializeMap;
        serialize_struct_variant(&'static str, u32, &'static str, usize) -> Self::SerializeStructVariant;
    }

    #[inline]
    fn serialize_bool(self, v: bool) -> Result<(), Error> {
        let Shape::One(Kind::Bool | Kind::U8) = self.shape else {
            return Err(self.refused("bool"));
        };
        self.out.push(u8::from(v));
        Ok(())
    }

    #[inline]
    fn serialize_str(self, v: &str) -> Result<(), Error> {
        let Shape::One(Kind::Text) = self.shape else {
            return Err(self.refused("text"));
        };
        put_text(self.out, v);
        Ok(())
    }

    #[inline]
    fn serialize_none(self) -> Result<(), Error> {
        let Shape::Maybe(_) = self.shape else {
            return Err(self.refused("nothing"));
        };
        self.out.push(1);
        Ok(())
    }

    #[inline]
    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Result<(), Error> {
        let Shape::Maybe(kind) = self.shape else {
            return Err(self.refused("a value or nothing"));
        };
        self.out.push(0);
        value.serialize(Value {
            shape: Shape::One(kind),
            ..self
        })
    }

    #[inline]
    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        value: &T,
    ) -> Result<(), Error> {
        value.serialize(self)
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        _: &'static str,
        _: &T,
    ) -> Result<(), Error> {
        Err(self.refused("a variant"))
    }

    #[inline]
    fn serialize_seq(self, len: Option<usize>) -> Result<Items<'a>, Error> {
        let Shape::Many(kind) = self.shape else {
            return Err(self.refused("a list"));
        };
        put_len(self.out, len.ok_or(Error::SequenceMustHaveLength)?);
        Ok(Items(Value {
            shape: Shape::One(kind),
            ..self
        }))
    }

    #[inline]
    fn serialize_tuple(self, len: usize) -> Result<Items<'a>, Error> {
        let kind = match self.shape {
            Shape::One(Kind::Uuid) if len == 2 => Kind::HalfUuid,
            Shape::One(Kind::Fixed(bytes)) if len == bytes => Kind::FixedByte,
            _ => return Err(self.refused("a tuple")),
        };
        Ok(Items(Value {
            shape: Shape::One(kind),
            ..self
        }))
    }

    #[inline]
    fn serialize_struct(self, _: &'static str, _: usize) -> Result<Fields<'a>, Error> {
        let Shape::Row = self.shape else {
            return Err(self.refused("a struct"));
        };
        Ok(Fields(self))
    }

    #[inline]
    fn is_human_readable(&self) -> bool {
        false
    }
}

struct Items<'a>(Value<'a>);

impl Items<'_> {
    #[inline]
    fn put<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        value.serialize(Value {
            out: self.0.out,
            columns: self.0.columns,
            shape: self.0.shape,
        })
    }
}

impl SerializeSeq for Items<'_> {
    type Ok = ();
    type Error = Error;

    #[inline]
    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        self.put(value)
    }

    fn end(self) -> Result<(), Error> {
        Ok(())
    }
}

impl SerializeTuple for Items<'_> {
    type Ok = ();
    type Error = Error;

    #[inline]
    fn serialize_element<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), Error> {
        self.put(value)
    }

    fn end(self) -> Result<(), Error> {
        Ok(())
    }
}

struct Fields<'a>(Value<'a>);

impl SerializeStruct for Fields<'_> {
    type Ok = ();
    type Error = Error;

    #[inline]
    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        _: &'static str,
        value: &T,
    ) -> Result<(), Error> {
        let Some((column, rest)) = self.0.columns.split_first() else {
            return Err(Error::SchemaMismatch(
                "a row has more fields than columns".to_owned(),
            ));
        };
        value.serialize(Value {
            out: self.0.out,
            columns: self.0.columns,
            shape: column.shape,
        })?;
        self.0.columns = rest;
        Ok(())
    }

    fn end(self) -> Result<(), Error> {
        if self.0.columns.is_empty() {
            Ok(())
        } else {
            Err(Error::SchemaMismatch(
                "a row has fewer fields than columns".to_owned(),
            ))
        }
    }
}

#[cfg(test)]
mod made;
#[cfg(test)]
mod tests;
