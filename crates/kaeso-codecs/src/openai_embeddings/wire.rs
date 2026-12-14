use std::borrow::Cow;
use std::fmt;

use kaeso_kpp::RawJson;
use serde::de::{IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::wire::Ext;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct CreateEmbeddingRequest {
    pub input: RawJson,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encoding_format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dimensions: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct CreateEmbeddingResponse<'a> {
    pub object: String,
    pub data: Vec<Ext<EmbeddingWire<'a>>>,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<RawJson>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct EmbeddingWire<'a> {
    pub object: String,
    pub index: u32,
    pub embedding: Vector<'a>,
}

// The reply as it was read before embeddings were read in one pass: only for a body that one
// pass refuses, so a malformed embedding gets the message it always got.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct RawEmbeddingResponse {
    pub object: String,
    pub data: Vec<Ext<RawEmbeddingWire>>,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<RawJson>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct RawEmbeddingWire {
    pub object: String,
    pub index: u32,
    pub embedding: RawJson,
}

/// An embedding as a provider writes it, read in the pass that reads its item: a list of numbers
/// or a base64 string. Anything else is kept as what it is, for the decoder's error message.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Vector<'a> {
    Floats(Cow<'a, [f64]>),
    Base64(Cow<'a, str>),
    NotNumbers,
    Other,
}

impl Serialize for Vector<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Vector::Floats(v) => v.serialize(serializer),
            Vector::Base64(s) => s.serialize(serializer),
            Vector::NotNumbers | Vector::Other => serializer.serialize_unit(),
        }
    }
}

impl<'de, 'a> Deserialize<'de> for Vector<'a> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(VectorVisitor)
    }
}

struct VectorVisitor;

impl<'de> Visitor<'de> for VectorVisitor {
    type Value = Vector<'static>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an embedding")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        // Grows with what is read: an item's embedding may be empty, and a reply may hold many.
        let mut floats = Vec::new();
        let mut numbers = true;
        while let Some(Number(n)) = seq.next_element::<Number>()? {
            match n {
                Some(n) if numbers => floats.push(n),
                _ => numbers = false,
            }
        }
        Ok(if numbers {
            Vector::Floats(Cow::Owned(floats))
        } else {
            Vector::NotNumbers
        })
    }

    fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
        Ok(Vector::Base64(Cow::Owned(v.to_owned())))
    }

    fn visit_string<E: serde::de::Error>(self, v: String) -> Result<Self::Value, E> {
        Ok(Vector::Base64(Cow::Owned(v)))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
        Ok(Vector::Other)
    }

    fn visit_unit<E: serde::de::Error>(self) -> Result<Self::Value, E> {
        Ok(Vector::Other)
    }

    fn visit_bool<E: serde::de::Error>(self, _: bool) -> Result<Self::Value, E> {
        Ok(Vector::Other)
    }

    fn visit_i64<E: serde::de::Error>(self, _: i64) -> Result<Self::Value, E> {
        Ok(Vector::Other)
    }

    fn visit_u64<E: serde::de::Error>(self, _: u64) -> Result<Self::Value, E> {
        Ok(Vector::Other)
    }

    fn visit_f64<E: serde::de::Error>(self, _: f64) -> Result<Self::Value, E> {
        Ok(Vector::Other)
    }
}

// One entry of an embedding: its number, or `None` for any other value, which is read past.
struct Number(Option<f64>);

impl<'de> Deserialize<'de> for Number {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Number;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a number")
            }

            fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<Number, E> {
                Ok(Number(Some(v)))
            }

            #[expect(
                clippy::cast_precision_loss,
                reason = "serde_json reads such a number as f64 too"
            )]
            fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Number, E> {
                Ok(Number(Some(v as f64)))
            }

            #[expect(
                clippy::cast_precision_loss,
                reason = "serde_json reads such a number as f64 too"
            )]
            fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Number, E> {
                Ok(Number(Some(v as f64)))
            }

            fn visit_str<E: serde::de::Error>(self, _: &str) -> Result<Number, E> {
                Ok(Number(None))
            }

            fn visit_bool<E: serde::de::Error>(self, _: bool) -> Result<Number, E> {
                Ok(Number(None))
            }

            fn visit_unit<E: serde::de::Error>(self) -> Result<Number, E> {
                Ok(Number(None))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Number, A::Error> {
                while seq.next_element::<IgnoredAny>()?.is_some() {}
                Ok(Number(None))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Number, A::Error> {
                while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(Number(None))
            }
        }
        deserializer.deserialize_any(V)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub(super) struct UsageWire {
    #[serde(default)]
    pub prompt_tokens: Option<u64>,
    /// Voyage AI reports only `total_tokens`, which embeddings bill as input.
    #[serde(default)]
    pub total_tokens: Option<u64>,
}
