//! Rows of any type with values made up for each of its columns, a new column's too.

use serde::de::value::Error;
use serde::de::{self, DeserializeOwned, DeserializeSeed, Deserializer, SeqAccess, Visitor};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Made {
    Empty,
    Full,
    Random,
}

pub(crate) struct Maker {
    made: Made,
    state: u64,
    /// The type of a ClickHouse column for each of the last row's fields.
    pub(crate) types: Vec<String>,
}

const PIECES: [&str; 10] = ["a", "Z", "\"", "\\", "\n", "\0", "ß", "Größe", "文字", "🦀"];

impl Maker {
    pub(crate) fn new(made: Made) -> Self {
        Maker {
            made,
            state: 0x9e37_79b9_7f4a_7c15,
            types: Vec::new(),
        }
    }

    pub(crate) fn row<T: DeserializeOwned>(&mut self) -> T {
        self.types.clear();
        T::deserialize(&mut *self).unwrap()
    }

    fn number(&mut self) -> u64 {
        match self.made {
            Made::Empty => 0,
            Made::Full => u64::MAX,
            Made::Random => {
                self.state ^= self.state << 13;
                self.state ^= self.state >> 7;
                self.state ^= self.state << 17;
                self.state
            }
        }
    }

    fn below(&mut self, most: u64) -> u64 {
        self.number() % most
    }

    fn text(&mut self) -> String {
        if self.made == Made::Full {
            return PIECES.concat().repeat(20);
        }
        // Now and then long enough for a length of two and of three bytes.
        let pieces = match self.below(40) {
            39 => 9000,
            38 => 40,
            _ => 3,
        };
        (0..self.below(pieces))
            .filter_map(|_| PIECES.get(self.below(PIECES.len() as u64) as usize))
            .copied()
            .collect()
    }

    fn filled(&mut self) -> bool {
        self.number() & 1 == 1
    }
}

macro_rules! numbers {
    ($($method:ident $visit:ident $type:ty, $column:literal;)*) => {$(
        fn $method<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
            self.types.push($column.to_owned());
            visitor.$visit(self.number() as $type)
        }
    )*};
}

impl<'de> Deserializer<'de> for &mut Maker {
    type Error = Error;

    numbers! {
        deserialize_u16 visit_u16 u16, "UInt16";
        deserialize_u32 visit_u32 u32, "UInt32";
        deserialize_u64 visit_u64 u64, "UInt64";
        deserialize_u8 visit_u8 u8, "UInt8";
        deserialize_f64 visit_f64 f64, "Float64";
    }

    fn deserialize_bool<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        self.types.push("Bool".to_owned());
        visitor.visit_bool(self.filled())
    }

    // Times, which end with the year 2299 in ClickHouse.
    fn deserialize_i64<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        self.types.push("DateTime64(3, 'UTC')".to_owned());
        visitor.visit_i64(self.below(10_413_791_999_999) as i64)
    }

    // Costs, which have up to 38 digits.
    fn deserialize_i128<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        self.types.push("Decimal(38, 12)".to_owned());
        let sign = if self.filled() { -1 } else { 1 };
        visitor.visit_i128(i128::from(self.number() >> 4) * i128::from(self.number() >> 4) * sign)
    }

    fn deserialize_str<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        self.deserialize_string(visitor)
    }

    fn deserialize_string<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        self.types.push("String".to_owned());
        visitor.visit_string(self.text())
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        let at = self.types.len();
        let value = if self.filled() {
            visitor.visit_some(&mut *self)
        } else {
            visitor.visit_none()
        };
        // Without a value nothing says what it would be.
        let inner = self.types.drain(at..).next().unwrap_or("UInt32".to_owned());
        self.types.push(format!("Nullable({inner})"));
        value
    }

    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        let at = self.types.len();
        let items = self.below(4) as usize;
        let value = visitor.visit_seq(Items { maker: self, items });
        let inner = self.types.drain(at..).next().unwrap_or("String".to_owned());
        self.types.push(format!("Array({inner})"));
        value
    }

    fn deserialize_tuple<V: Visitor<'de>>(self, len: usize, visitor: V) -> Result<V::Value, Error> {
        let at = self.types.len();
        let items = Items {
            maker: self,
            items: len,
        };
        let value = visitor.visit_seq(items);
        self.types.truncate(at);
        self.types.push(match len {
            2 => "UUID".to_owned(),
            bytes => format!("FixedString({bytes})"),
        });
        value
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        visitor.visit_seq(Items {
            maker: self,
            items: fields.len(),
        })
    }

    fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Error> {
        Err(de::Error::custom("a type no row has yet"))
    }

    fn is_human_readable(&self) -> bool {
        false
    }

    serde::forward_to_deserialize_any! {
        i8 i16 i32 u128 f32 char bytes byte_buf unit unit_struct newtype_struct tuple_struct map
        enum identifier ignored_any
    }
}

struct Items<'a> {
    maker: &'a mut Maker,
    items: usize,
}

impl<'de> SeqAccess<'de> for Items<'_> {
    type Error = Error;

    fn next_element_seed<T: DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, Error> {
        if self.items == 0 {
            return Ok(None);
        }
        self.items -= 1;
        seed.deserialize(&mut *self.maker).map(Some)
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.items)
    }
}
