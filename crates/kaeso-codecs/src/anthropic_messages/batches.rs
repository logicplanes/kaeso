//! Anthropic's Message Batches API: the request of `POST /v1/messages/batches`, the batch object,
//! the list of batches, the answer of a delete and the lines of a batch's results.
//!
//! Sources: <https://platform.claude.com/docs/en/build-with-claude/batch-processing> and
//! <https://platform.claude.com/docs/en/api/messages/batches>.

use std::collections::HashSet;

use kaeso_kpp::{Extras, KppError, Origin, RawJson, Reply, Request, RequestKind, StreamMode};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use super::common::D as DIALECT;
use super::{ANTHROPIC_VERSION, error, request, response};
use crate::codec::{EgressCtx, EncodeCtx, EncodedRequest, HeaderList};
use crate::models::{bad_listing, none_or, percent_encode, query_pairs, record_none};
use crate::read::Body;
use crate::wire::{
    Ext, Maybe, add_nested_extra, extra_for, extras_from, nested_extra_for, to_body, type_tag,
    verbatim_from_form, without_position,
};

/// The path of the Message Batches API.
pub const BATCHES_PATH: &str = "/v1/messages/batches";
/// The most requests Anthropic takes in one batch.
pub const MAX_REQUESTS: usize = 100_000;
/// The most bytes Anthropic takes in one batch.
pub const MAX_BYTES: usize = 256 * 1024 * 1024;

const MAX_CUSTOM_ID: usize = 64;
// The Messages parameters a batch request refuses, besides `stream: true` and `max_tokens: 0`
// (https://platform.claude.com/docs/en/build-with-claude/batch-processing#what-can-be-batched).
const NOT_IN_A_BATCH: [&str; 2] = ["speed", "fallbacks"];
const LIMIT_RANGE: std::ops::RangeInclusive<u32> = 1..=1000;
const BATCH_TYPE: &str = "message_batch";
const DELETED_TYPE: &str = "message_batch_deleted";
const COUNTS: &str = "request_counts";
const RESULT: &str = "result";
const TYPE: &str = "type";

/// One request of a batch: the id its result carries and the Messages request, decoded.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct BatchRequest {
    pub custom_id: String,
    pub request: Request,
}

/// One request of a batch, encoded for the provider.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct EncodedLine {
    pub custom_id: String,
    pub request: EncodedRequest,
}

impl EncodedLine {
    pub fn new(custom_id: impl Into<String>, request: EncodedRequest) -> Self {
        EncodedLine {
            custom_id: custom_id.into(),
            request,
        }
    }
}

/// Where a batch is in its life (`processing_status`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum BatchStatus {
    #[default]
    InProgress,
    Canceling,
    Ended,
    Other(String),
}

impl BatchStatus {
    pub fn from_wire(s: &str) -> Self {
        match s {
            "in_progress" => BatchStatus::InProgress,
            "canceling" => BatchStatus::Canceling,
            "ended" => BatchStatus::Ended,
            other => BatchStatus::Other(other.to_owned()),
        }
    }

    pub fn as_wire(&self) -> &str {
        match self {
            BatchStatus::InProgress => "in_progress",
            BatchStatus::Canceling => "canceling",
            BatchStatus::Ended => "ended",
            BatchStatus::Other(s) => s,
        }
    }
}

/// How many requests of a batch are in each state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct RequestCounts {
    pub processing: u64,
    pub succeeded: u64,
    pub errored: u64,
    pub canceled: u64,
    pub expired: u64,
}

/// A Message Batch. Times are RFC 3339 date-times as the API writes them.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct MessageBatch {
    pub id: String,
    pub status: BatchStatus,
    pub counts: RequestCounts,
    pub created_at: String,
    pub expires_at: String,
    pub ended_at: Option<String>,
    pub cancel_initiated_at: Option<String>,
    pub archived_at: Option<String>,
    pub results_url: Option<String>,
    pub extras: Extras,
}

impl MessageBatch {
    pub fn new(
        id: impl Into<String>,
        status: BatchStatus,
        created_at: impl Into<String>,
        expires_at: impl Into<String>,
    ) -> Self {
        MessageBatch {
            id: id.into(),
            status,
            created_at: created_at.into(),
            expires_at: expires_at.into(),
            ..MessageBatch::default()
        }
    }
}

/// A page of Message Batches.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct BatchList {
    pub batches: Vec<MessageBatch>,
    pub has_more: bool,
    pub first_id: Option<String>,
    pub last_id: Option<String>,
    pub extras: Extras,
}

impl BatchList {
    /// A page whose `first_id` and `last_id` are those of its first and last batch.
    pub fn new(batches: Vec<MessageBatch>, has_more: bool) -> Self {
        BatchList {
            first_id: batches.first().map(|b| b.id.clone()),
            last_id: batches.last().map(|b| b.id.clone()),
            batches,
            has_more,
            extras: Extras::default(),
        }
    }
}

/// What `DELETE /v1/messages/batches/{id}` answers: the id of the batch it deleted.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct DeletedBatch {
    pub id: String,
    pub extras: Extras,
}

impl DeletedBatch {
    pub fn new(id: impl Into<String>) -> Self {
        DeletedBatch {
            id: id.into(),
            extras: Extras::default(),
        }
    }
}

/// The query of `GET /v1/messages/batches`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct BatchListQuery {
    pub limit: Option<u32>,
    pub after_id: Option<String>,
    pub before_id: Option<String>,
}

/// What became of one request of a batch.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum BatchOutcome {
    Succeeded(Box<Reply>),
    Errored(Box<KppError>),
    Canceled,
    Expired,
    /// A `result` of a type this codec doesn't know, as it came.
    Other(RawJson),
}

/// One line of a batch's results.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct BatchResult {
    pub custom_id: String,
    pub outcome: BatchOutcome,
    pub extras: Extras,
}

impl BatchResult {
    pub fn new(custom_id: impl Into<String>, outcome: BatchOutcome) -> Self {
        BatchResult {
            custom_id: custom_id.into(),
            outcome,
            extras: Extras::default(),
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
struct CreateW {
    #[serde(default, skip_serializing_if = "Maybe::is_absent")]
    requests: Maybe<Vec<Box<RawValue>>>,
}

#[derive(Default, Serialize, Deserialize)]
struct LineW {
    #[serde(default, skip_serializing_if = "Maybe::is_absent")]
    custom_id: Maybe<String>,
    #[serde(default, skip_serializing_if = "Maybe::is_absent")]
    params: Maybe<Box<RawValue>>,
}

#[derive(Serialize)]
struct LineOutW<'a> {
    custom_id: &'a str,
    params: &'a RawValue,
}

#[derive(Serialize)]
struct CreateOutW<'a> {
    requests: Vec<LineOutW<'a>>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct BatchW {
    id: String,
    #[serde(rename = "type")]
    ty: String,
    processing_status: String,
    request_counts: Ext<RequestCounts>,
    #[serde(default, skip_serializing_if = "Maybe::is_absent")]
    ended_at: Maybe<String>,
    created_at: String,
    expires_at: String,
    #[serde(default, skip_serializing_if = "Maybe::is_absent")]
    archived_at: Maybe<String>,
    #[serde(default, skip_serializing_if = "Maybe::is_absent")]
    cancel_initiated_at: Maybe<String>,
    #[serde(default, skip_serializing_if = "Maybe::is_absent")]
    results_url: Maybe<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct ListW {
    data: Vec<Ext<BatchW>>,
    #[serde(default, skip_serializing_if = "Maybe::is_absent")]
    first_id: Maybe<String>,
    #[serde(default, skip_serializing_if = "Maybe::is_absent")]
    has_more: Maybe<bool>,
    #[serde(default, skip_serializing_if = "Maybe::is_absent")]
    last_id: Maybe<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct DeletedW {
    id: String,
    #[serde(rename = "type")]
    ty: String,
}

#[derive(Serialize, Deserialize)]
struct ResultLineW {
    custom_id: String,
    result: Box<RawValue>,
}

#[derive(Serialize, Deserialize)]
struct SucceededW {
    #[serde(rename = "type")]
    ty: String,
    message: Box<RawValue>,
}

#[derive(Serialize, Deserialize)]
struct ErroredW {
    #[serde(rename = "type")]
    ty: String,
    error: Box<RawValue>,
}

#[derive(Serialize, Deserialize)]
struct BareW {
    #[serde(rename = "type")]
    ty: String,
}

fn invalid(param: impl Into<String>, message: impl Into<String>) -> KppError {
    KppError::invalid_request(message).with_param(param)
}

fn valid_custom_id(id: &str) -> bool {
    (1..=MAX_CUSTOM_ID).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

/// Decodes the body of `POST /v1/messages/batches`: every `params` to a KPP request, as
/// `POST /v1/messages` would. `headers` are the request's, and apply to every line.
pub fn decode_create(body: &[u8], headers: &HeaderList) -> Result<Vec<BatchRequest>, KppError> {
    let w: Ext<CreateW> = Ext::from_slice(body).map_err(|e| {
        KppError::invalid_request(format!(
            "The request body is not a valid Message Batch: {}.",
            without_position(&e)
        ))
    })?;
    if let Some(key) = w.extra.keys().chain(w.verbatim.keys()).next() {
        return Err(invalid(
            key.clone(),
            format!("A Message Batch takes `requests` only, not `{key}`."),
        ));
    }
    let lines = w
        .known
        .requests
        .into_option()
        .filter(|l| !l.is_empty())
        .ok_or_else(|| {
            invalid(
                "requests",
                "`requests` is required and holds at least one request.",
            )
        })?;
    if lines.len() > MAX_REQUESTS {
        return Err(invalid(
            "requests",
            format!(
                "A Message Batch holds up to {MAX_REQUESTS} requests, this one has {}; split it.",
                lines.len()
            ),
        ));
    }
    let mut seen = HashSet::with_capacity(lines.len());
    let mut out = Vec::with_capacity(lines.len());
    for (i, raw) in lines.iter().enumerate() {
        out.push(decode_line(raw, headers, &mut seen).map_err(|e| in_request(i, e))?);
    }
    Ok(out)
}

/// `err`, about one request of a batch, as the request's own: its param is the path from the
/// batch's body, and since Anthropic's error body has no `param`, its message names the request
/// too.
pub fn in_request(i: usize, mut err: KppError) -> KppError {
    let at = format!("requests.{i}");
    err.param = Some(match err.param.take() {
        Some(p) => format!("{at}.{p}"),
        None => at.clone(),
    });
    err.message = format!("`{at}`: {}", err.message);
    err
}

// One entry of `requests`; errors name their field from the entry.
fn decode_line(
    raw: &RawValue,
    headers: &HeaderList,
    seen: &mut HashSet<String>,
) -> Result<BatchRequest, KppError> {
    let line: Ext<LineW> = Ext::from_raw(raw).map_err(|e| {
        KppError::invalid_request(format!(
            "It is not a batch request with a `custom_id` and `params`: {}.",
            without_position(&e)
        ))
    })?;
    if let Some(key) = line.extra.keys().chain(line.verbatim.keys()).next() {
        return Err(invalid(
            key.clone(),
            format!("A batch request takes `custom_id` and `params` only, not `{key}`."),
        ));
    }
    let custom_id = line
        .known
        .custom_id
        .into_option()
        .filter(|id| valid_custom_id(id))
        .ok_or_else(|| {
            invalid(
                "custom_id",
                format!(
                    "`custom_id` is required: 1 to {MAX_CUSTOM_ID} letters, digits, `_` or `-`."
                ),
            )
        })?;
    if !seen.insert(custom_id.clone()) {
        return Err(invalid(
            "custom_id",
            format!(
                "The `custom_id` `{custom_id}` is used more than once; each request needs its own."
            ),
        ));
    }
    let params = line.known.params.into_option().ok_or_else(|| {
        invalid(
            "params",
            "`params` is required: the body of a Messages request.",
        )
    })?;
    let request = request::decode_request(
        RequestKind::Generate,
        Body::new(params.get().as_bytes(), true),
        headers,
    )
    .map_err(|mut e| {
        e.param = Some(match e.param.take() {
            Some(p) => format!("params.{p}"),
            None => "params".to_owned(),
        });
        e
    })?;
    if let Request::Generate(r) = &request {
        if r.stream != StreamMode::Off {
            return Err(invalid(
                "params.stream",
                "A batch request can't stream; leave `stream` out.",
            ));
        }
        if r.sampling.max_output_tokens == Some(0) {
            return Err(invalid(
                "params.max_tokens",
                "A batch request needs `max_tokens` of at least 1.",
            ));
        }
        if let Some(key) = NOT_IN_A_BATCH
            .iter()
            .find(|k| r.extras.fields.contains_key(**k))
        {
            return Err(invalid(
                format!("params.{key}"),
                format!("A batch request can't take `{key}`; leave it out."),
            ));
        }
    }
    Ok(BatchRequest { custom_id, request })
}

/// Builds `POST /v1/messages/batches` from requests already encoded as Messages requests. The
/// lines' headers are sent once; their `anthropic-beta` values are joined.
pub fn encode_create(lines: &[EncodedLine]) -> Result<EncodedRequest, KppError> {
    let mut headers = HeaderList::new().with("content-type", "application/json");
    let mut betas: Vec<&str> = Vec::new();
    let mut version = ANTHROPIC_VERSION;
    let mut others: Vec<(&str, &str)> = Vec::new();
    let mut requests = Vec::with_capacity(lines.len());
    for line in lines {
        for (name, value) in line.request.headers.iter() {
            if name.eq_ignore_ascii_case("content-type") {
                continue;
            }
            if name.eq_ignore_ascii_case("anthropic-beta") {
                for beta in value.split(',').map(str::trim).filter(|b| !b.is_empty()) {
                    if !betas.contains(&beta) {
                        betas.push(beta);
                    }
                }
            } else if name.eq_ignore_ascii_case("anthropic-version") {
                version = value;
            } else if !others.contains(&(name, value)) {
                others.push((name, value));
            }
        }
        let params: &RawValue = serde_json::from_slice(&line.request.body).map_err(|e| {
            KppError::provider(format!(
                "Kaeso could not put a request into the batch ({e}). This is a bug in Kaeso; please report it."
            ))
        })?;
        requests.push(LineOutW {
            custom_id: &line.custom_id,
            params,
        });
    }
    headers.push("anthropic-version", version);
    if !betas.is_empty() {
        headers.push("anthropic-beta", betas.join(","));
    }
    for (name, value) in others {
        headers.push(name, value);
    }
    Ok(EncodedRequest::post_json(
        BATCHES_PATH,
        headers,
        to_body(&CreateOutW { requests })?,
    ))
}

fn batch_path(id: &str, suffix: &str) -> String {
    let mut path = format!("{BATCHES_PATH}/");
    percent_encode(&mut path, id);
    path.push_str(suffix);
    path
}

fn version_header() -> HeaderList {
    HeaderList::new().with("anthropic-version", ANTHROPIC_VERSION)
}

/// `GET /v1/messages/batches/{id}`.
pub fn retrieve_request(id: &str) -> EncodedRequest {
    EncodedRequest::get(batch_path(id, ""), version_header())
}

/// `POST /v1/messages/batches/{id}/cancel`.
pub fn cancel_request(id: &str) -> EncodedRequest {
    EncodedRequest::post_json(batch_path(id, "/cancel"), version_header(), Vec::new())
}

/// `GET /v1/messages/batches/{id}/results`.
pub fn results_request(id: &str) -> EncodedRequest {
    EncodedRequest::get(batch_path(id, "/results"), version_header())
}

/// `DELETE /v1/messages/batches/{id}`.
pub fn delete_request(id: &str) -> EncodedRequest {
    EncodedRequest::delete(batch_path(id, ""), version_header())
}

/// Decodes the query of `GET /v1/messages/batches`.
pub fn decode_list_query(query: &str) -> Result<BatchListQuery, KppError> {
    let mut q = BatchListQuery::default();
    for (name, value) in query_pairs(query)? {
        let slot = match name.as_str() {
            "limit" => {
                let n = Some(value.as_str())
                    .filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
                    .and_then(|v| v.parse::<u32>().ok())
                    .filter(|n| LIMIT_RANGE.contains(n))
                    .ok_or_else(|| {
                        invalid(
                            "limit",
                            format!(
                                "The query parameter `limit` must be a whole number from 1 to 1000, got `{value}`."
                            ),
                        )
                    })?;
                q.limit = Some(n);
                continue;
            }
            "after_id" => &mut q.after_id,
            "before_id" => &mut q.before_id,
            _ => {
                return Err(invalid(
                    name.clone(),
                    format!(
                        "The query parameter `{name}` is not known; send `limit`, `after_id` or `before_id`."
                    ),
                ));
            }
        };
        if value.is_empty() {
            return Err(invalid(
                name.clone(),
                format!("The query parameter `{name}` is empty; send a batch id or leave it out."),
            ));
        }
        *slot = Some(value);
    }
    if q.before_id.is_some() && q.after_id.is_some() {
        return Err(invalid(
            "before_id",
            "Send either `before_id` or `after_id`, not both.",
        ));
    }
    Ok(q)
}

fn decode_batch_wire(w: Ext<BatchW>) -> MessageBatch {
    let Ext {
        known: w,
        extra,
        verbatim,
    } = w;
    let mut extras = extras_from(&Origin::new(DIALECT), extra, verbatim);
    if w.ty != BATCH_TYPE {
        extras
            .form
            .insert(TYPE.to_owned(), serde_json::Value::from(w.ty));
    }
    record_none(&mut extras, "ended_at", &w.ended_at, true);
    record_none(&mut extras, "archived_at", &w.archived_at, true);
    record_none(
        &mut extras,
        "cancel_initiated_at",
        &w.cancel_initiated_at,
        true,
    );
    record_none(&mut extras, "results_url", &w.results_url, true);
    add_nested_extra(&mut extras, COUNTS, w.request_counts.extra);
    MessageBatch {
        id: w.id,
        status: BatchStatus::from_wire(&w.processing_status),
        counts: w.request_counts.known,
        created_at: w.created_at,
        expires_at: w.expires_at,
        ended_at: w.ended_at.into_option(),
        cancel_initiated_at: w.cancel_initiated_at.into_option(),
        archived_at: w.archived_at.into_option(),
        results_url: w.results_url.into_option(),
        extras,
    }
}

fn encode_batch_wire(b: &MessageBatch) -> Ext<BatchW> {
    let ex = &b.extras;
    let time = |key: &str, value: &Option<String>| {
        Maybe::from_option(value.clone(), none_or(ex, DIALECT, key, Maybe::Null))
    };
    let w = BatchW {
        id: b.id.clone(),
        ty: ex.form_str(DIALECT, TYPE).unwrap_or(BATCH_TYPE).to_owned(),
        processing_status: b.status.as_wire().to_owned(),
        request_counts: Ext::with(
            b.counts,
            nested_extra_for(ex, DIALECT, COUNTS),
            indexmap::IndexMap::new(),
        ),
        ended_at: time("ended_at", &b.ended_at),
        created_at: b.created_at.clone(),
        expires_at: b.expires_at.clone(),
        archived_at: time("archived_at", &b.archived_at),
        cancel_initiated_at: time("cancel_initiated_at", &b.cancel_initiated_at),
        results_url: time("results_url", &b.results_url),
    };
    Ext::with(
        w,
        extra_for(ex, DIALECT),
        verbatim_from_form(ex, DIALECT, ""),
    )
}

fn parse<T: serde::de::DeserializeOwned + Serialize>(body: &[u8]) -> Result<Ext<T>, KppError> {
    Ext::from_slice(body).map_err(|e| bad_batch(&without_position(&e)))
}

fn bad_batch(problem: &str) -> KppError {
    KppError::provider(format!(
        "The provider sent a Message Batch that is not valid: {problem}."
    ))
}

/// Decodes a Message Batch, as create, retrieve and cancel answer with.
pub fn decode_batch(body: &[u8]) -> Result<MessageBatch, KppError> {
    Ok(decode_batch_wire(parse(body)?))
}

/// Encodes a Message Batch.
pub fn encode_batch(batch: &MessageBatch) -> Result<Vec<u8>, KppError> {
    to_body(&encode_batch_wire(batch))
}

/// Decodes the answer of `DELETE /v1/messages/batches/{id}`.
pub fn decode_deleted(body: &[u8]) -> Result<DeletedBatch, KppError> {
    let Ext {
        known: w,
        extra,
        verbatim,
    } = parse::<DeletedW>(body)?;
    let mut extras = extras_from(&Origin::new(DIALECT), extra, verbatim);
    if w.ty != DELETED_TYPE {
        extras
            .form
            .insert(TYPE.to_owned(), serde_json::Value::from(w.ty));
    }
    Ok(DeletedBatch { id: w.id, extras })
}

/// Encodes the answer of `DELETE /v1/messages/batches/{id}`.
pub fn encode_deleted(deleted: &DeletedBatch) -> Result<Vec<u8>, KppError> {
    let ex = &deleted.extras;
    to_body(&Ext::with(
        DeletedW {
            id: deleted.id.clone(),
            ty: ex
                .form_str(DIALECT, TYPE)
                .unwrap_or(DELETED_TYPE)
                .to_owned(),
        },
        extra_for(ex, DIALECT),
        verbatim_from_form(ex, DIALECT, ""),
    ))
}

/// Decodes a page of `GET /v1/messages/batches`.
pub fn decode_batch_list(body: &[u8]) -> Result<BatchList, KppError> {
    let Ext {
        known: w,
        extra,
        verbatim,
    } = Ext::<ListW>::from_slice(body).map_err(|e| bad_listing(DIALECT, &without_position(&e)))?;
    let mut extras = extras_from(&Origin::new(DIALECT), extra, verbatim);
    record_none(&mut extras, "has_more", &w.has_more, false);
    record_none(&mut extras, "first_id", &w.first_id, true);
    record_none(&mut extras, "last_id", &w.last_id, true);
    Ok(BatchList {
        batches: w.data.into_iter().map(decode_batch_wire).collect(),
        has_more: w.has_more.into_option().unwrap_or(false),
        first_id: w.first_id.into_option(),
        last_id: w.last_id.into_option(),
        extras,
    })
}

/// Encodes a page of `GET /v1/messages/batches`.
pub fn encode_batch_list(list: &BatchList) -> Result<Vec<u8>, KppError> {
    let ex = &list.extras;
    let w = ListW {
        data: list.batches.iter().map(encode_batch_wire).collect(),
        first_id: Maybe::from_option(
            list.first_id.clone(),
            none_or(ex, DIALECT, "first_id", Maybe::Null),
        ),
        has_more: if list.has_more {
            Maybe::Value(true)
        } else {
            none_or(ex, DIALECT, "has_more", Maybe::Value(false))
        },
        last_id: Maybe::from_option(
            list.last_id.clone(),
            none_or(ex, DIALECT, "last_id", Maybe::Null),
        ),
    };
    to_body(&Ext::with(
        w,
        extra_for(ex, DIALECT),
        verbatim_from_form(ex, DIALECT, ""),
    ))
}

fn bad_result(problem: &str) -> KppError {
    KppError::provider(format!(
        "The provider sent a batch result that is not valid: {problem}."
    ))
}

fn result_part<T: serde::de::DeserializeOwned + Serialize>(
    raw: &RawValue,
    extras: &mut Extras,
) -> Result<T, KppError> {
    let part: Ext<T> = Ext::from_raw(raw).map_err(|e| bad_result(&without_position(&e)))?;
    add_nested_extra(extras, RESULT, part.extra);
    add_nested_extra(extras, RESULT, part.verbatim);
    Ok(part.known)
}

/// Decodes one line of a batch's results; `ctx` is the one a Messages reply is decoded with.
pub fn decode_result(line: &[u8], ctx: &EgressCtx) -> Result<BatchResult, KppError> {
    let Ext {
        known: w,
        extra,
        verbatim,
    } = Ext::<ResultLineW>::from_slice(line).map_err(|e| bad_result(&without_position(&e)))?;
    let mut extras = extras_from(&ctx.origin(DIALECT), extra, verbatim);
    let ty = type_tag(&w.result).map_err(|e| bad_result(&without_position(&e)))?;
    let outcome = match ty.as_deref() {
        Some("succeeded") => {
            let part: SucceededW = result_part(&w.result, &mut extras)?;
            let reply = response::decode_response(
                200,
                &HeaderList::new(),
                part.message.get().as_bytes(),
                ctx,
            )?;
            BatchOutcome::Succeeded(Box::new(reply))
        }
        Some("errored") => {
            let part: ErroredW = result_part(&w.result, &mut extras)?;
            BatchOutcome::Errored(Box::new(error::decode_stream_error(part.error.get())))
        }
        Some("canceled") => {
            result_part::<BareW>(&w.result, &mut extras)?;
            BatchOutcome::Canceled
        }
        Some("expired") => {
            result_part::<BareW>(&w.result, &mut extras)?;
            BatchOutcome::Expired
        }
        Some(_) => BatchOutcome::Other(RawJson::from(w.result)),
        None => return Err(bad_result("`result` has no `type`")),
    };
    Ok(BatchResult {
        custom_id: w.custom_id,
        outcome,
        extras,
    })
}

/// Encodes one line of a batch's results, without the line feed; `ctx` is the one a Messages
/// reply is encoded with.
pub fn encode_result(result: &BatchResult, ctx: &EncodeCtx) -> Result<Vec<u8>, KppError> {
    let ex = &result.extras;
    let nested = || nested_extra_for(ex, DIALECT, RESULT);
    let none = indexmap::IndexMap::new;
    let bare = |ty: &str| to_body(&Ext::with(BareW { ty: ty.to_owned() }, nested(), none()));
    let body = match &result.outcome {
        BatchOutcome::Succeeded(reply) => {
            let message = response::encode_response(reply, ctx)?;
            to_body(&Ext::with(
                SucceededW {
                    ty: "succeeded".to_owned(),
                    message: raw_of(message)?,
                },
                nested(),
                none(),
            ))?
        }
        BatchOutcome::Errored(err) => to_body(&Ext::with(
            ErroredW {
                ty: "errored".to_owned(),
                error: raw_of(to_body(&error::error_value(err))?)?,
            },
            nested(),
            none(),
        ))?,
        BatchOutcome::Canceled => bare("canceled")?,
        BatchOutcome::Expired => bare("expired")?,
        BatchOutcome::Other(raw) => raw.get().as_bytes().to_vec(),
    };
    to_body(&Ext::with(
        ResultLineW {
            custom_id: result.custom_id.clone(),
            result: raw_of(body)?,
        },
        extra_for(ex, DIALECT),
        verbatim_from_form(ex, DIALECT, ""),
    ))
}

fn raw_of(bytes: Vec<u8>) -> Result<Box<RawValue>, KppError> {
    String::from_utf8(bytes)
        .ok()
        .and_then(|s| RawValue::from_string(s).ok())
        .ok_or_else(|| {
            KppError::provider(
                "Kaeso could not serialize a batch result. This is a bug in Kaeso; please report it.",
            )
        })
}
