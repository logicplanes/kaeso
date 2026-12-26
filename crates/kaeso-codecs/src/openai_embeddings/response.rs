use std::borrow::Cow;

use kaeso_kpp::{
    EmbedEncoding, EmbedResponse, Embedding, EmbeddingVector, Extras, KppError, RawJson, RawUsage,
    Reply, Request, RequestKind, Usage,
};
use serde_json::Value;

use super::DIALECT;
use super::wire::{CreateEmbeddingResponse, EmbeddingWire, RawEmbeddingWire, UsageWire, Vector};
use crate::codec::{EgressCtx, EncodeCtx, HeaderList};
use crate::wire::{
    Entry, Ext, extra_for, extras_from, parse_provider, to_body, verbatim_from_form,
};

const OBJECT: &str = "object";
const NO_USAGE: &str = "no_usage";

fn to_base64(values: &[f64]) -> String {
    use base64::Engine as _;
    let bytes: Vec<u8> = values
        .iter()
        .flat_map(|v| (*v as f32).to_le_bytes())
        .collect();
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn from_base64(data: &str) -> Option<Vec<f64>> {
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .ok()?;
    let (chunks, rest) = bytes.as_chunks::<4>();
    if !rest.is_empty() {
        return None;
    }
    chunks
        .iter()
        .map(|c| f32::from_le_bytes(*c).to_string().parse::<f64>().ok())
        .collect()
}

fn convert(
    vector: &EmbeddingVector,
    want: Option<EmbedEncoding>,
) -> Result<Cow<'_, EmbeddingVector>, KppError> {
    Ok(match (vector, want) {
        (EmbeddingVector::Float(v), Some(EmbedEncoding::Base64)) => {
            Cow::Owned(EmbeddingVector::Base64(to_base64(v)))
        }
        (EmbeddingVector::Base64(s), Some(EmbedEncoding::Float)) => {
            Cow::Owned(EmbeddingVector::Float(from_base64(s).ok_or_else(|| {
                bad("a base64 `embedding` is not a list of 32-bit floats")
            })?))
        }
        (other, _) => Cow::Borrowed(other),
    })
}

fn bad(msg: &str) -> KppError {
    KppError::provider(format!(
        "The provider sent a response that is not a valid {} response: {msg}.",
        DIALECT.display_name()
    ))
}

pub(super) fn decode(
    status: u16,
    headers: &HeaderList,
    body: &[u8],
    ctx: &EgressCtx,
) -> Result<Reply, KppError> {
    if !(200..300).contains(&status) {
        return Err(crate::openai_responses::error::decode(
            DIALECT, status, headers, body,
        ));
    }
    if ctx.kind != RequestKind::Embed {
        return Err(KppError::unsupported_by("generation response", DIALECT, ""));
    }
    let origin = ctx.origin(DIALECT);
    let Ext {
        known: w,
        extra,
        verbatim,
    } = read(body)?;
    let mut data = Vec::with_capacity(w.data.len());
    for item in w.data {
        let Ext {
            known: item,
            extra: item_extra,
            verbatim: item_verbatim,
        } = item;
        let vector = match item.embedding {
            Vector::Base64(s) => EmbeddingVector::Base64(s.into_owned()),
            Vector::Floats(v) => EmbeddingVector::Float(v.into_owned()),
            Vector::NotNumbers => return Err(bad("`embedding` must hold numbers")),
            Vector::Other => return Err(bad("`embedding` must be an array or a base64 string")),
        };
        let mut e = Embedding::new(item.index, vector);
        e.extras = extras_from(&origin, item_extra, item_verbatim);
        if item.object != "embedding" {
            e.extras.form.insert(OBJECT.to_owned(), item.object.into());
        }
        data.push(e);
    }
    let mut resp = EmbedResponse::new(w.model, data);
    if let Some(u) = &w.usage {
        let parsed: UsageWire = u.parse().map_err(|_| bad("`usage` holds no token count"))?;
        let input = parsed
            .prompt_tokens
            .or(parsed.total_tokens)
            .ok_or_else(|| bad("`usage.prompt_tokens` is missing"))?;
        let mut usage = Usage::new(input, 0);
        usage.raw = u.to_value().ok().map(|v| RawUsage::new(origin.clone(), v));
        resp.usage = usage;
    }
    let no_usage = w.usage.is_none() && !verbatim.contains_key("usage");
    let mut extras: Extras = extras_from(&origin, extra, verbatim);
    if no_usage {
        extras.form.insert(NO_USAGE.to_owned(), true.into());
    }
    if w.object != "list" {
        extras.form.insert(OBJECT.to_owned(), w.object.into());
    }
    resp.extras = extras;
    Ok(Reply::Embed(resp))
}

pub(super) type Items = CreateEmbeddingResponse<Ext<EmbeddingWire<'static>>>;

fn read(body: &[u8]) -> Result<Ext<Items>, KppError> {
    match read_in_one_pass(body) {
        Some(read) => Ok(read),
        None => parse_provider(body, DIALECT).map_err(|e| embedding_error(body).unwrap_or(e)),
    }
}

// The vectors are nearly all of a reply, so its items are read in the pass over the whole body.
// `None` is a body with anything that pass can't settle, which is read item by item.
pub(super) fn read_in_one_pass(body: &[u8]) -> Option<Ext<Items>> {
    let text = std::str::from_utf8(body).ok()?;
    let read = Ext::<CreateEmbeddingResponse<Entry<EmbeddingWire>>>::in_one_pass(text)?;
    let known = CreateEmbeddingResponse {
        object: read.known.object,
        data: read.known.data.into_iter().map(|Entry(e)| e).collect(),
        model: read.known.model,
        usage: read.known.usage,
    };
    Some(Ext::with(known, read.extra, read.verbatim))
}

// What reading the embeddings one at a time says of a body the one-pass reading refuses, such
// as one with a number out of range: the error each item's embedding gives, else the whole
// body's.
fn embedding_error(body: &[u8]) -> Option<KppError> {
    let w = match parse_provider::<CreateEmbeddingResponse<Ext<RawEmbeddingWire>>>(body, DIALECT) {
        Ok(w) => w.known,
        Err(e) => return Some(e),
    };
    w.data.iter().find_map(|item| {
        let raw = &item.known.embedding;
        match raw.get().as_bytes().first() {
            Some(b'"') => raw.parse::<String>().err().map(|e| bad(&e.to_string())),
            Some(b'[') => raw
                .parse::<Vec<f64>>()
                .err()
                .map(|_| bad("`embedding` must hold numbers")),
            _ => Some(bad("`embedding` must be an array or a base64 string")),
        }
    })
}

fn usage_value(u: &Usage) -> Value {
    let total = u.total_input_tokens();
    let mut v = serde_json::json!({"prompt_tokens": total, "total_tokens": total});
    if let (Some(Value::Object(raw)), Value::Object(map)) = (u.raw_for(DIALECT), &mut v) {
        for (k, x) in raw {
            map.insert(k.clone(), x.clone());
        }
    }
    v
}

pub(super) fn encode(reply: &Reply, ctx: &EncodeCtx) -> Result<Vec<u8>, KppError> {
    let want = match ctx.request.as_deref() {
        Some(Request::Embed(r)) => Some(r.encoding),
        _ => None,
    };
    let Reply::Embed(r) = reply else {
        return Err(KppError::unsupported_by(
            "generation response",
            DIALECT,
            "Embeddings apps can only receive embeddings.",
        ));
    };
    let ser = |e: serde_json::Error| {
        KppError::provider(format!("Kaeso could not serialize the embeddings ({e})."))
    };
    let data = r
        .data
        .iter()
        .map(|e| {
            let embedding = match convert(&e.vector, want)? {
                Cow::Borrowed(EmbeddingVector::Float(v)) => Vector::Floats(Cow::Borrowed(v)),
                Cow::Borrowed(EmbeddingVector::Base64(s)) => Vector::Base64(Cow::Borrowed(s)),
                Cow::Owned(EmbeddingVector::Float(v)) => Vector::Floats(Cow::Owned(v)),
                Cow::Owned(EmbeddingVector::Base64(s)) => Vector::Base64(Cow::Owned(s)),
                _ => {
                    return Err(KppError::unsupported_by(
                        "embedding vector kind",
                        DIALECT,
                        "",
                    ));
                }
            };
            let w = EmbeddingWire {
                object: e
                    .extras
                    .form_str(DIALECT, OBJECT)
                    .unwrap_or("embedding")
                    .to_owned(),
                index: e.index,
                embedding,
            };
            Ok(Ext::with(
                w,
                extra_for(&e.extras, DIALECT),
                verbatim_from_form(&e.extras, DIALECT, ""),
            ))
        })
        .collect::<Result<Vec<_>, KppError>>()?;
    let verbatim = verbatim_from_form(&r.extras, DIALECT, "");
    let usage = if verbatim.contains_key("usage") || r.extras.form_flag(DIALECT, NO_USAGE) {
        None
    } else {
        Some(RawJson::from_serialize(&usage_value(&r.usage)).map_err(ser)?)
    };
    let w = CreateEmbeddingResponse {
        object: r
            .extras
            .form_str(DIALECT, OBJECT)
            .unwrap_or("list")
            .to_owned(),
        data,
        model: r.model.clone(),
        usage,
    };
    to_body(&Ext::with(w, extra_for(&r.extras, DIALECT), verbatim))
}
