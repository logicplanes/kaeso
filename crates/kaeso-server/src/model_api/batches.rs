//! OpenAI's Batch and Files APIs (`/v1/files`, `/v1/batches`) for a project, at providers whose
//! batch API takes OpenAI's batch format (https://developers.openai.com/api/docs/guides/batch).
//!
//! An input file is checked line by line and sent on to the provider with each line's model
//! written as the provider names it. Files and batches get Kaeso ids, and answer only to keys of
//! the project that made them. When a batch ends, each line's usage is recorded at the batch
//! price, once, even when recording stops halfway and starts again; the output streams through
//! line by line.

use std::collections::HashSet;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::{OriginalUri, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use bytes::Bytes;
use futures::StreamExt;
use kaeso_codecs::multipart::{FormField, FormLimits, FormWriter, form_boundary, read_form};
use kaeso_codecs::{HeaderList, dispatch};
use kaeso_core::catalogue::Fields;
use kaeso_core::catalogue::resolve::{ResolveError, Resolved};
use kaeso_core::id::{BatchFileId, BatchId, OrgId, ProjectId, RequestId};
use kaeso_core::provider::AuthMethod;
use kaeso_core::providers::ProviderRef;
use kaeso_kpp::{DialectId, ErrorKind, KppError, Reply, RequestKind, Usage};
use kaeso_store::pg::batches::{self as store, BatchRow, FileRow};
use kaeso_upstream::{Call, Outgoing, ResponseBody, Timeouts};
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use super::errors::{Served, error, respond, unkept};
use super::hooks::Caller;
use super::message_batches::{Chunks, Lines};
use super::pipeline;
use crate::http::client_ip::ClientIp;
use crate::services::further_models;
use crate::state::AppState;
use crate::telemetry::Said;

// Errors answer in OpenAI's shape, which every endpoint here belongs to.
const D: DialectId = DialectId::OpenAiChat;

/// The endpoints a batch line may name, with the format each speaks.
const ENDPOINTS: [(&str, DialectId, RequestKind); 3] = [
    (
        "/v1/chat/completions",
        DialectId::OpenAiChat,
        RequestKind::Generate,
    ),
    (
        "/v1/responses",
        DialectId::OpenAiResponses,
        RequestKind::Generate,
    ),
    (
        "/v1/embeddings",
        DialectId::OpenAiEmbeddings,
        RequestKind::Embed,
    ),
];

// OpenAI's limits for a batch input file: 50,000 requests and 200 MB
// (https://developers.openai.com/api/reference/resources/batches/methods/create).
const MAX_LINES: usize = 50_000;

const ENDED: [&str; 4] = ["completed", "failed", "expired", "cancelled"];

// Results are noted as recorded this many at a time, before they are charged: a gateway that is
// killed in between leaves at most these uncharged, and none is ever charged twice.
const RECORDED_AT_ONCE: usize = 50;
// How long a gateway reading a batch's results keeps others out; renewed after every group, so
// it only runs out when that gateway stopped.
const SETTLING_LEASE: time::Duration = time::Duration::minutes(15);

fn invalid(param: &str, message: String) -> KppError {
    error(ErrorKind::InvalidRequest, 400, message).with_param(param)
}

fn at_line(n: usize, message: String) -> KppError {
    invalid("file", format!("Line {n} of the file: {message}"))
}

fn not_found(what: &str, id: &str, param: &str) -> KppError {
    let message = if what == "batch" {
        format!("No batch found with id '{id}'.")
    } else {
        format!("No file found with id '{id}'.")
    };
    error(ErrorKind::NotFound, 404, message).with_param(param)
}

pub(super) fn unavailable() -> KppError {
    super::errors::unavailable("Kaeso cannot read its batches right now. Try again shortly.")
}

pub(super) const BATCH_UNKEPT: &str = "Kaeso started the batch but cannot keep track of it, so it was cancelled; requests that ran until then are billed.";

pub(super) fn store_error(e: kaeso_store::StoreError) -> KppError {
    tracing::error!(error = %e, "cannot read or write a batch");
    unavailable()
}

pub(super) fn replaced() -> KppError {
    error(
        ErrorKind::InvalidRequest,
        409,
        "The provider key this file or batch lives under was replaced, so Kaeso can't reach it.",
    )
    .with_retry(kaeso_kpp::Retry::Futile)
}

fn json_answer(status: StatusCode, body: Result<Value, KppError>) -> Response {
    match body {
        Ok(v) => {
            let mut resp = Response::new(Body::from(v.to_string()));
            *resp.status_mut() = status;
            resp.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/json"),
            );
            resp
        }
        Err(e) => respond(D, &e, &Served::default()),
    }
}

pub(super) fn segment<'a>(uri: &'a axum::http::Uri, prefix: &str) -> &'a str {
    uri.path()
        .strip_prefix(prefix)
        .and_then(|rest| rest.split('/').next())
        .unwrap_or_default()
}

pub(super) async fn caller(
    state: &AppState,
    headers: &HeaderMap,
    ip: ClientIp,
) -> Result<Caller, KppError> {
    let key = super::auth::authenticate(state, headers, ip.0).await?;
    Ok(pipeline::key_caller(&key))
}

fn unix(t: OffsetDateTime) -> i64 {
    t.unix_timestamp()
}

/// The provider key a file or batch lives under, while the project still uses it.
pub(super) async fn reach(
    state: &AppState,
    caller: &Caller,
    provider: &str,
    credential: Uuid,
) -> Result<(ProviderRef, Arc<crate::services::credentials::Resolved>), KppError> {
    let provider = kaeso_core::provider::provider(provider)
        .map(ProviderRef::from)
        .ok_or_else(replaced)?;
    let resolved = crate::services::credentials::for_provider(
        state,
        OrgId::from_uuid(caller.org_id),
        ProjectId::from_uuid(caller.project_id),
        &provider,
    )
    .await
    .map_err(|_| replaced())?;
    if resolved.id.uuid() != credential {
        return Err(replaced());
    }
    Ok((provider, resolved))
}

pub(super) struct Sent {
    pub(super) status: u16,
    pub(super) headers: HeaderList,
    pub(super) body: Bytes,
}

fn no_base_url() -> KppError {
    error(
        ErrorKind::ProviderError,
        500,
        "No base URL is configured for this provider.",
    )
}

pub(super) async fn send(
    state: &AppState,
    provider: &ProviderRef,
    credential: &crate::services::credentials::Resolved,
    method: &'static str,
    path: String,
    headers: HeaderList,
    body: Bytes,
) -> Result<Sent, KppError> {
    let base = pipeline::base_url(state, provider).ok_or_else(no_base_url)?;
    let u = &state.config.upstream;
    let resp = state
        .upstream
        .send(Call {
            base_url: base,
            auth: provider.auth(),
            guard: pipeline::guard_for(provider),
            credential: &credential.secret,
            sigv4: None,
            request: Outgoing {
                method,
                path,
                headers,
                body,
            },
            stream: false,
            timeouts: Timeouts {
                request: u.request_timeout,
                first_byte: u.first_byte_timeout,
                idle: u.stream_idle_timeout,
            },
            max_body: state.config.body_limits.provider_response.as_usize(),
        })
        .await
        .map_err(|e| pipeline::upstream_error_from(&e, provider))?;
    let body = match resp.body {
        ResponseBody::Full(b) => b,
        ResponseBody::Stream(mut s) => {
            let mut all = Vec::new();
            while let Some(chunk) = s.next().await {
                all.extend_from_slice(&chunk.map_err(|e| pipeline::upstream_error(&e))?);
            }
            Bytes::from(all)
        }
    };
    Ok(Sent {
        status: resp.status,
        headers: resp.headers,
        body,
    })
}

/// A provider's JSONL file as it streams in, line by line, each line at most as long as a
/// provider's answer may be: a batch's results can be far larger than any one answer Kaeso reads
/// whole. An error answer is read in `dialect`.
pub(super) async fn stream_lines(
    state: &AppState,
    provider: &ProviderRef,
    credential: &crate::services::credentials::Resolved,
    dialect: DialectId,
    request: Outgoing,
) -> Result<Lines, KppError> {
    let base = pipeline::base_url(state, provider).ok_or_else(no_base_url)?;
    let u = &state.config.upstream;
    let max = state.config.body_limits.provider_response.as_usize();
    let resp = state
        .upstream
        .send(Call {
            base_url: base,
            auth: provider.auth(),
            guard: pipeline::guard_for(provider),
            credential: &credential.secret,
            sigv4: None,
            request,
            stream: true,
            timeouts: Timeouts {
                request: u.request_timeout,
                first_byte: u.first_byte_timeout,
                idle: u.stream_idle_timeout,
            },
            max_body: max,
        })
        .await
        .map_err(|e| pipeline::upstream_error_from(&e, provider))?;
    let chunks: Chunks = match resp.body {
        ResponseBody::Full(b) => futures::stream::once(async move { Ok(b) }).boxed(),
        ResponseBody::Stream(s) => s
            .map(|c| c.map_err(|e| pipeline::upstream_error(&e)))
            .boxed(),
    };
    let lines = Lines::new(chunks, max);
    if (200..300).contains(&resp.status) {
        return Ok(lines);
    }
    let body = lines.whole().await?;
    Err(pipeline::without_key_fragments(dispatch::decode_error(
        dialect,
        resp.status,
        &resp.headers,
        &body,
    )))
}

fn file_request(upstream_id: &str) -> Outgoing {
    Outgoing {
        method: "GET",
        path: format!("/v1/files/{upstream_id}/content"),
        headers: HeaderList::new(),
        body: Bytes::new(),
    }
}

/// Records a batch's results under its settling lease, and marks it settled once `record` got
/// through all of them, letting the batch's hold go. `false` while another gateway holds the
/// lease, or when `record` stopped for shutdown; whoever comes next records only what is left.
async fn settle_leased(
    state: &AppState,
    row: &BatchRow,
    record: impl Future<Output = Result<bool, KppError>>,
) -> Result<bool, KppError> {
    let now = state.clock.now();
    if !store::lease_settling(&state.pg, row.id, now, now + SETTLING_LEASE)
        .await
        .map_err(store_error)?
    {
        return Ok(false);
    }
    match record.await {
        Ok(true) => {
            if store::mark_accounted(&state.pg, row.id, state.clock.now())
                .await
                .map_err(store_error)?
            {
                super::batch_limits::release_batch(state, row).await;
            }
            Ok(true)
        }
        stopped => {
            let _ = store::hold_settling(&state.pg, row.id, state.clock.now()).await;
            stopped
        }
    }
}

fn provider_json(sent: &Sent) -> Result<Value, KppError> {
    if !(200..300).contains(&sent.status) {
        return Err(pipeline::without_key_fragments(dispatch::decode_error(
            D,
            sent.status,
            &sent.headers,
            &sent.body,
        )));
    }
    serde_json::from_slice(&sent.body).map_err(|_| {
        error(
            ErrorKind::ProviderError,
            502,
            "The provider answered in a form Kaeso can't read.",
        )
    })
}

// ----- the input file -----

/// What every line of an input file asks for, once checked.
struct Checked {
    endpoint: &'static str,
    entry: Uuid,
    called: String,
    model: String,
    upstream_model: String,
    provider: ProviderRef,
    credential: Arc<crate::services::credentials::Resolved>,
    lines: Vec<Vec<u8>>,
    guarded_by: Vec<Uuid>,
}

type RawFields<'a> = Vec<(String, &'a serde_json::value::RawValue)>;

fn within_depth(raw: &[u8], limit: usize) -> bool {
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for &byte in raw {
        if in_string {
            match byte {
                _ if escaped => escaped = false,
                b'\\' => escaped = true,
                b'"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'{' | b'[' => {
                depth += 1;
                if depth > limit {
                    return false;
                }
            }
            b'}' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    true
}

fn raw_object(raw: &[u8]) -> Option<RawFields<'_>> {
    struct MapVisitor;
    impl<'de> serde::de::Visitor<'de> for MapVisitor {
        type Value = RawFields<'de>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a JSON object")
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            mut map: A,
        ) -> Result<Self::Value, A::Error> {
            let mut out: RawFields<'de> = Vec::new();
            let mut index: Option<std::collections::HashMap<String, usize>> = None;
            while let Some((k, v)) = map.next_entry::<String, &'de serde_json::value::RawValue>()? {
                if let Some(idx) = &mut index {
                    if let Some(&pos) = idx.get(&k) {
                        if let Some(slot) = out.get_mut(pos) {
                            slot.1 = v;
                        }
                    } else {
                        let pos = out.len();
                        idx.insert(k.clone(), pos);
                        out.push((k, v));
                    }
                } else if let Some((_, slot)) = out.iter_mut().find(|(existing, _)| existing == &k)
                {
                    *slot = v;
                } else {
                    out.push((k, v));
                    if out.len() > 16 {
                        index = Some(
                            out.iter()
                                .enumerate()
                                .map(|(pos, (key, _))| (key.clone(), pos))
                                .collect(),
                        );
                    }
                }
            }
            Ok(out)
        }
    }
    if raw.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'{') {
        return None;
    }
    let mut de = serde_json::Deserializer::from_slice(raw);
    let fields = serde::Deserializer::deserialize_map(&mut de, MapVisitor).ok()?;
    de.end().ok()?;
    Some(fields)
}

pub(super) fn translating_busy() -> KppError {
    error(
        ErrorKind::Overloaded,
        503,
        "Kaeso is busy translating other requests; try again shortly.",
    )
    .with_retry_after(super::memory::WAIT)
}

fn field_str(fields: &RawFields<'_>, name: &str) -> Option<String> {
    fields
        .iter()
        .find(|(k, _)| k == name)
        .and_then(|(_, v)| serde_json::from_str::<String>(v.get()).ok())
}

fn field_bool(fields: &RawFields<'_>, name: &str) -> Option<bool> {
    fields
        .iter()
        .find(|(k, _)| k == name)
        .and_then(|(_, v)| serde_json::from_str::<bool>(v.get()).ok())
}

fn set_raw_field<'a>(
    fields: &mut RawFields<'a>,
    name: &str,
    value: &'a serde_json::value::RawValue,
) {
    if let Some((_, slot)) = fields.iter_mut().find(|(k, _)| k == name) {
        *slot = value;
    } else {
        fields.push((name.to_owned(), value));
    }
}

fn encode_raw_object(fields: &RawFields<'_>) -> String {
    use serde::ser::SerializeMap as _;
    struct Object<'a>(&'a RawFields<'a>);
    impl serde::Serialize for Object<'_> {
        fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            let mut map = serializer.serialize_map(Some(self.0.len()))?;
            for (k, v) in self.0 {
                map.serialize_entry(k, v)?;
            }
            map.end()
        }
    }
    serde_json::to_string(&Object(fields)).unwrap_or_else(|_| "{}".to_owned())
}

/// Checks each line as the endpoint it names would check a live request, and writes it again
/// with the model as the provider names it. Every line must name the same endpoint and model,
/// as OpenAI's batches require, and the key must be allowed that model.
async fn check(
    state: &AppState,
    caller: &Caller,
    (holder, base_needed, mut held): (Uuid, u64, super::memory::Held),
    file: &[u8],
) -> Result<(Checked, super::memory::Held), KppError> {
    let models = super::listing::project_models(
        state,
        caller.project_id,
        caller.key_id,
        caller.service_account_id,
    )
    .await?;
    let kpmr = state.kpmr.current();
    let armed = guardrails_for_batches(state, caller).await?;
    let mut first: Option<(&'static str, DialectId, RequestKind, String)> = None;
    let mut target = None;
    let mut ids = HashSet::new();
    let mut lines = Vec::new();
    let mut numbers = Vec::new();
    for (i, raw) in file.split(|b| *b == b'\n').enumerate() {
        let n = i + 1;
        let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
        if raw.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        if lines.len() == MAX_LINES {
            return Err(invalid(
                "file",
                format!("A batch file holds at most {MAX_LINES} requests."),
            ));
        }
        let mut line_fields =
            raw_object(raw).ok_or_else(|| at_line(n, "it isn't a JSON object.".to_owned()))?;
        let custom_id = field_str(&line_fields, "custom_id")
            .filter(|s| !s.is_empty())
            .ok_or_else(|| at_line(n, "it has no `custom_id`.".to_owned()))?;
        if !ids.insert(custom_id.clone()) {
            return Err(at_line(
                n,
                format!("`custom_id` `{custom_id}` is used before."),
            ));
        }
        if field_str(&line_fields, "method").as_deref() != Some("POST") {
            return Err(at_line(n, "`method` must be `POST`.".to_owned()));
        }
        let url = field_str(&line_fields, "url").unwrap_or_default();
        let Some(&(endpoint, dialect, kind)) = ENDPOINTS.iter().find(|(e, _, _)| *e == url) else {
            return Err(at_line(
                n,
                format!(
                    "`url` `{url}` isn't one Kaeso runs batches of: `/v1/chat/completions`, `/v1/responses` or `/v1/embeddings`."
                ),
            ));
        };
        let body_raw = line_fields
            .iter()
            .find(|(k, _)| k == "body")
            .map(|(_, v)| *v)
            .filter(|b| b.get().trim_start().starts_with('{'))
            .ok_or_else(|| at_line(n, "`body` must be an object.".to_owned()))?;
        let checked_body = kaeso_codecs::limits::Checked::new(dialect, body_raw.get().as_bytes())
            .map_err(|e| at_line(n, e.message))?;
        if !within_depth(raw, kaeso_codecs::limits::MAX_DEPTH + 1) {
            kaeso_codecs::limits::Checked::new(dialect, raw).map_err(|e| at_line(n, e.message))?;
        }
        let line_peak = base_needed.saturating_add(super::memory::estimate(
            kind,
            body_raw.get().len(),
            checked_body.shape(),
        ));
        if !state.translating.try_grow(&mut held, line_peak) {
            drop(held);
            held = state
                .translating
                .hold(holder, line_peak)
                .await
                .map_err(|_| translating_busy())?;
        }
        let body_fields = raw_object(body_raw.get().as_bytes())
            .ok_or_else(|| at_line(n, "`body` must be an object.".to_owned()))?;
        if field_bool(&body_fields, "stream") == Some(true) {
            return Err(at_line(
                n,
                "a batch can't stream; leave `stream` out.".to_owned(),
            ));
        }
        let model = field_str(&body_fields, "model").unwrap_or_default();
        match &first {
            None => first = Some((endpoint, dialect, kind, model.clone())),
            Some((e, _, _, _)) if *e != endpoint => {
                return Err(at_line(
                    n,
                    format!(
                        "it asks for `{endpoint}`, but the file's first line asks for `{e}`; a batch runs one endpoint."
                    ),
                ));
            }
            Some((_, _, _, m)) if *m != model => {
                return Err(at_line(
                    n,
                    format!(
                        "it names `{model}`, but the file's first line names `{m}`; a batch runs one model."
                    ),
                ));
            }
            Some(_) => {}
        }
        let request = dispatch::decode_checked_request(kind, &checked_body, &HeaderList::new())
            .map_err(|e| at_line(n, e.message))?;
        if target.is_none() {
            target = Some(resolve(state, caller, &models, n, &model, dialect).await?);
        }
        let Some((_, eff, _)) = &target else {
            continue;
        };
        let access = models.access(caller.key_id, caller.user_id, caller.service_account_id);
        let named = kaeso_core::cost::further_models(&request, dialect);
        further_models::usable(&kpmr.snapshot, &models, &access, eff.provider.id(), named)
            .map_err(|f| at_line(n, further_models::refusal(&f).message))?;
        let mut body_fields = body_fields;
        let sent_model = serde_json::value::to_raw_value(eff.sent_model())
            .map_err(|e| at_line(n, e.to_string()))?;
        set_raw_field(&mut body_fields, "model", &sent_model);
        let rewritten_body = encode_raw_object(&body_fields);
        let rewritten_raw = serde_json::value::RawValue::from_string(rewritten_body)
            .map_err(|e| at_line(n, e.to_string()))?;
        set_raw_field(&mut line_fields, "body", &rewritten_raw);
        lines.push(encode_raw_object(&line_fields).into_bytes());
        numbers.push(n);
        held.keep(base_needed);
    }
    let (Some((endpoint, dialect, kind, model)), Some((entry, eff, credential))) = (first, target)
    else {
        return Err(invalid("file", "The file holds no requests.".to_owned()));
    };
    if !armed.is_empty() {
        let guarding = Guarding {
            armed: &armed,
            dialect,
            kind,
            model: &model,
            provider: &eff.provider,
            sent_model: eff.sent_model(),
        };
        held = guard_lines(
            state,
            caller,
            &guarding,
            (holder, base_needed, held),
            &mut lines,
            &numbers,
        )
        .await?;
    }
    Ok((
        Checked {
            endpoint,
            entry,
            called: eff.model_id.clone(),
            upstream_model: eff.sent_model().to_owned(),
            model,
            provider: eff.provider.clone(),
            credential,
            lines,
            guarded_by: checking_requests(&armed),
        },
        held,
    ))
}

fn checking_requests(armed: &crate::services::guardrails::Armed) -> Vec<Uuid> {
    armed.0.iter().filter(|g| g.request).map(|g| g.id).collect()
}

// A batch's requests are checked when its file is uploaded, but its output comes back as a file
// no guardrail reads; a project whose guardrails check replies runs no batches rather than let
// replies pass unchecked.
async fn guardrails_for_batches(
    state: &AppState,
    caller: &Caller,
) -> Result<Arc<crate::services::guardrails::Armed>, KppError> {
    let armed = crate::services::guardrails::of_project(state, caller.project_id)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "cannot load a project's guardrails");
            crate::services::guardrails::unloaded()
        })?;
    if armed.checks_replies(false) {
        return Err(error(
            ErrorKind::InvalidRequest,
            400,
            "This project's guardrails check replies, which batches skip; send the requests one by one.",
        ));
    }
    Ok(armed)
}

/// Refuses a file whose lines a request guardrail the project uses now didn't check on upload,
/// such as one added since.
fn refuse_unchecked(
    armed: &crate::services::guardrails::Armed,
    file: &FileRow,
) -> Result<(), KppError> {
    let checked = file.guarded_by.as_deref().unwrap_or_default();
    if checking_requests(armed)
        .iter()
        .all(|id| checked.contains(id))
    {
        return Ok(());
    }
    Err(invalid(
        "input_file_id",
        "The project's guardrails haven't checked this file; upload it again so they do."
            .to_owned(),
    ))
}

// How many lines of a file the guardrails check at once. Each line is a question to a guardrail
// service: one at a time, a service that takes 10 ms would hold a 50,000-line upload for over
// eight minutes, and many more at once would flood the service.
const GUARDED_AT_ONCE: usize = 16;

// A rewritten line is held three times before the file goes out: as a line, in the joined file
// and in the form sent to the provider.
const COPIES_OF_A_LINE: u64 = 3;

struct Guarding<'a> {
    armed: &'a crate::services::guardrails::Armed,
    dialect: DialectId,
    kind: RequestKind,
    model: &'a str,
    provider: &'a ProviderRef,
    sent_model: &'a str,
}

async fn reserved(
    state: &AppState,
    holder: Uuid,
    mut held: super::memory::Held,
    bytes: u64,
) -> Result<super::memory::Held, KppError> {
    if state.translating.try_grow(&mut held, bytes) {
        return Ok(held);
    }
    drop(held);
    state
        .translating
        .hold(holder, bytes)
        .await
        .map_err(|_| translating_busy())
}

// A batch file's lines pass the project's request-phase guardrails as live requests do, once
// the whole file is known to be well formed. A block or a guardrail that fails refuses the file
// and names the first such line; a line a guardrail rewrites is written again from the checked
// request, and the others go to the provider as the app wrote them.
async fn guard_lines(
    state: &AppState,
    caller: &Caller,
    g: &Guarding<'_>,
    (holder, base_needed, mut held): (Uuid, u64, super::memory::Held),
    lines: &mut [Vec<u8>],
    numbers: &[usize],
) -> Result<super::memory::Held, KppError> {
    // As for a live request, a caller over one of its request rates is refused before a
    // guardrail is asked.
    crate::services::limits::within_request_rates(state, caller, state.clock.now())
        .await
        .map_err(pipeline::limited)?;
    let mut grown = 0u64;
    let mut at = 0;
    while at < lines.len() {
        let upto = (at + GUARDED_AT_ONCE).min(lines.len());
        let mut window = Vec::with_capacity(upto - at);
        let mut peak = base_needed.saturating_add(grown);
        for (i, line) in lines.iter().enumerate().take(upto).skip(at) {
            let n = numbers.get(i).copied().unwrap_or(i + 1);
            let body = raw_object(line)
                .and_then(|f| f.into_iter().find(|(k, _)| k == "body").map(|(_, v)| v))
                .ok_or_else(|| at_line(n, "`body` must be an object.".to_owned()))?;
            let checked = kaeso_codecs::limits::Checked::new(g.dialect, body.get().as_bytes())
                .map_err(|e| at_line(n, e.message))?;
            peak = peak.saturating_add(super::memory::estimate(
                g.kind,
                body.get().len(),
                checked.shape(),
            ));
            window.push((i, n, body.get().len(), checked));
        }
        held = reserved(state, holder, held, peak).await?;
        let mut asked = Vec::with_capacity(window.len());
        for (i, n, bytes, checked) in window {
            let req = dispatch::decode_checked_request(g.kind, &checked, &HeaderList::new())
                .map_err(|e| at_line(n, e.message))?;
            asked.push((i, n, bytes, req));
        }
        let answers =
            futures::future::join_all(asked.into_iter().map(|(i, n, bytes, req)| async move {
                (i, n, guard_line(state, caller, g, (n, bytes), req).await)
            }))
            .await;
        for (i, n, answer) in answers {
            let body = match answer {
                Ok(Some(body)) => body,
                Ok(None) => continue,
                Err(e) => {
                    // A refused file reached no provider; it still counts against the request
                    // rates, as a blocked request does.
                    let _ = crate::services::limits::admit_follow_up(
                        state,
                        caller,
                        None,
                        state.clock.now(),
                    )
                    .await;
                    return Err(e);
                }
            };
            let Some(line) = lines.get_mut(i) else {
                continue;
            };
            let rewritten = rewrite_line(line, &body, g.sent_model, n)?;
            let more =
                u64::try_from(rewritten.len().saturating_sub(line.len())).unwrap_or(u64::MAX);
            grown = grown.saturating_add(more.saturating_mul(COPIES_OF_A_LINE));
            *line = rewritten;
        }
        held = reserved(state, holder, held, base_needed.saturating_add(grown)).await?;
        at = upto;
    }
    Ok(held)
}

fn rewrite_line(line: &[u8], body: &str, sent_model: &str, n: usize) -> Result<Vec<u8>, KppError> {
    let mut line_fields =
        raw_object(line).ok_or_else(|| at_line(n, "it isn't a JSON object.".to_owned()))?;
    let mut body_fields = raw_object(body.as_bytes())
        .ok_or_else(|| at_line(n, "`body` must be an object.".to_owned()))?;
    let sent_model =
        serde_json::value::to_raw_value(sent_model).map_err(|e| at_line(n, e.to_string()))?;
    set_raw_field(&mut body_fields, "model", &sent_model);
    let rewritten = serde_json::value::RawValue::from_string(encode_raw_object(&body_fields))
        .map_err(|e| at_line(n, e.to_string()))?;
    set_raw_field(&mut line_fields, "body", &rewritten);
    Ok(encode_raw_object(&line_fields).into_bytes())
}

async fn guard_line(
    state: &AppState,
    caller: &Caller,
    g: &Guarding<'_>,
    (n, bytes): (usize, usize),
    mut req: kaeso_kpp::Request,
) -> Result<Option<String>, KppError> {
    use crate::services::guardrails::{self, Action};
    let Some(endpoint) = guardrails::endpoints::Endpoint::of(&req) else {
        return Ok(None);
    };
    let ctx = guardrails::Context {
        request_id: RequestId::new().to_string(),
        organization: OrgId::from_uuid(caller.org_id).to_string(),
        project: ProjectId::from_uuid(caller.project_id).to_string(),
        key: caller
            .key_id
            .map(|k| kaeso_core::id::ApiKeyId::from_uuid(k).to_string()),
        member: caller
            .user_id
            .map(|u| kaeso_core::id::UserId::from_uuid(u).to_string()),
        service_account: caller
            .service_account_id
            .map(|s| kaeso_core::id::ServiceAccountId::from_uuid(s).to_string()),
        model: g.model.to_owned(),
        format: g.dialect.as_str(),
        source: "batch",
        endpoint,
        request_bytes: bytes,
    };
    let mut runs = Vec::new();
    // A line's own log entry has no content, and a batch's output is stored as it came.
    let (mut masks, mut restorer) = Default::default();
    Box::pin(guardrails::check_request(
        state,
        g.armed,
        &ctx,
        &mut req,
        &mut runs,
        &mut masks,
        &mut restorer,
    ))
    .await
    .map_err(|e| {
        let status = e.status.unwrap_or(400);
        error(
            e.kind,
            status,
            format!("Line {n} of the file: {}", e.message),
        )
        .with_param("file")
    })?;
    if !runs.iter().any(|r| r.action == Action::Replace) {
        return Ok(None);
    }
    let mut ectx = kaeso_codecs::EgressCtx::for_kind(req.kind(), kaeso_kpp::StreamMode::Off)
        .with_provider(g.provider.id())
        .with_responses_profile(g.provider.responses());
    let encoded =
        dispatch::encode_request(g.dialect, &req, &mut ectx).map_err(|e| at_line(n, e.message))?;
    String::from_utf8(encoded.body)
        .map(Some)
        .map_err(|e| at_line(n, e.to_string()))
}

type Target = (
    Uuid,
    kaeso_core::catalogue::Effective,
    Arc<crate::services::credentials::Resolved>,
);

async fn resolve(
    state: &AppState,
    caller: &Caller,
    models: &kaeso_store::pg::catalogue::ProjectModels,
    n: usize,
    model: &str,
    dialect: DialectId,
) -> Result<Target, KppError> {
    let unknown = || at_line(n, format!("no model `{model}` is available to this key."));
    let access = models.access(caller.key_id, caller.user_id, caller.service_account_id);
    let entry = match models.catalogue.resolve(model) {
        Ok(Resolved::Model(entry, _)) => entry,
        Ok(Resolved::Alias(alias)) if !super::pipeline::usable(alias, &access) => {
            return Err(unknown());
        }
        Ok(Resolved::Alias(_)) => {
            return Err(at_line(
                n,
                format!("`{model}` is an alias; a batch names one model."),
            ));
        }
        Err(ref e @ ResolveError::Unreadable { ref models, .. }) => {
            let refused = super::pipeline::unreadable_alias(model, e, models, &access);
            return Err(at_line(n, refused.message));
        }
        Err(_) => return Err(unknown()),
    };
    if !access.allows(entry.id) {
        return Err(unknown());
    }
    let eff = crate::services::catalogue::effective(state, entry, &models.providers)
        .ok_or_else(unknown)?;
    if kaeso_core::cost::batch_percent(eff.provider.id()).is_none() {
        return Err(at_line(
            n,
            format!(
                "{provider} runs no batches Kaeso can send.",
                provider = eff.provider.name()
            ),
        ));
    }
    // A batch line goes in its endpoint's format, which the provider may take for the model even
    // where live requests use another, as OpenAI takes chat models in Chat Completions and in
    // Responses.
    let embeds = dialect == DialectId::OpenAiEmbeddings;
    if eff.is_embeddings() != embeds || !eff.provider.dialects().contains(&dialect) {
        return Err(at_line(
            n,
            format!(
                "`{model}` isn't served in this endpoint's format; Kaeso doesn't translate batches yet."
            ),
        ));
    }
    if eff.transcribes_only {
        return Err(at_line(
            n,
            format!(
                "The model `{model}` is a transcription model; send it to `/v1/audio/transcriptions`."
            ),
        ));
    }
    let credential = crate::services::credentials::for_provider(
        state,
        OrgId::from_uuid(caller.org_id),
        ProjectId::from_uuid(caller.project_id),
        &eff.provider,
    )
    .await
    .map_err(|e| invalid("file", e.to_string()))?;
    if credential.method != AuthMethod::ApiKey {
        return Err(at_line(
            n,
            format!(
                "this project's {provider} key is an account sign-in, which runs no batches.",
                provider = eff.provider.name()
            ),
        ));
    }
    Ok((entry.id, eff, credential))
}

// With `models`, also checks which further models the lines name, as the upload did: the lists may
// have changed since.
async fn check_stored_lines(
    state: &AppState,
    models: Option<&kaeso_store::pg::catalogue::ProjectModels>,
    caller: &Caller,
    checked: &Checked,
    joined: Vec<u8>,
) -> Result<Vec<u8>, KppError> {
    use serde::ser::SerializeMap as _;
    type Pairs<'a> = Vec<(String, &'a serde_json::value::RawValue)>;
    fn read_pairs(raw: &[u8]) -> Option<Pairs<'_>> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = Pairs<'de>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a JSON object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Self::Value, A::Error> {
                let mut out: Pairs<'de> = Vec::new();
                let mut idx: Option<std::collections::HashMap<String, usize>> = None;
                while let Some((k, v)) =
                    map.next_entry::<String, &'de serde_json::value::RawValue>()?
                {
                    if let Some(m) = &mut idx {
                        if let Some(&p) = m.get(&k) {
                            if let Some(slot) = out.get_mut(p) {
                                slot.1 = v;
                            }
                        } else {
                            m.insert(k.clone(), out.len());
                            out.push((k, v));
                        }
                    } else if let Some((_, slot)) = out.iter_mut().find(|(ek, _)| ek == &k) {
                        *slot = v;
                    } else {
                        out.push((k, v));
                        if out.len() > 16 {
                            idx = Some(
                                out.iter()
                                    .enumerate()
                                    .map(|(p, (ek, _))| (ek.clone(), p))
                                    .collect(),
                            );
                        }
                    }
                }
                Ok(out)
            }
        }
        let mut de = serde_json::Deserializer::from_slice(raw);
        let pairs = serde::Deserializer::deserialize_map(&mut de, V).ok()?;
        de.end().ok()?;
        Some(pairs)
    }
    fn write_pairs(pairs: &Pairs<'_>) -> String {
        struct Obj<'a>(&'a Pairs<'a>);
        impl serde::Serialize for Obj<'_> {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                let mut m = s.serialize_map(Some(self.0.len()))?;
                for (k, v) in self.0 {
                    m.serialize_entry(k, v)?;
                }
                m.end()
            }
        }
        serde_json::to_string(&Obj(pairs)).unwrap_or_else(|_| "{}".to_owned())
    }
    if checked.endpoint != "/v1/responses" {
        return Ok(joined);
    }
    let kpmr = state.kpmr.current();
    let false_raw = serde_json::value::RawValue::from_string("false".to_owned())
        .map_err(|e| invalid("file", e.to_string()))?;
    let mut out = Vec::with_capacity(joined.len() + 64);
    for (idx, raw) in joined.split(|b| *b == b'\n').enumerate() {
        if raw.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let n = idx + 1;
        let mut outer =
            read_pairs(raw).ok_or_else(|| at_line(n, "it isn't a JSON object.".to_owned()))?;
        let body_raw = outer
            .iter()
            .find(|(k, _)| k == "body")
            .map(|(_, v)| *v)
            .ok_or_else(|| at_line(n, "`body` must be an object.".to_owned()))?;
        let checked_body = kaeso_codecs::limits::Checked::new(
            DialectId::OpenAiResponses,
            body_raw.get().as_bytes(),
        )
        .map_err(|e| at_line(n, e.message))?;
        let req = dispatch::decode_checked_request(
            RequestKind::Generate,
            &checked_body,
            &HeaderList::new(),
        )
        .map_err(|e| at_line(n, e.message))?;
        if let Some(models) = models {
            let access = models.access(caller.key_id, caller.user_id, caller.service_account_id);
            let named = kaeso_core::cost::further_models(&req, DialectId::OpenAiResponses);
            let provider = checked.provider.id();
            further_models::usable(&kpmr.snapshot, models, &access, provider, named)
                .map_err(|f| at_line(n, further_models::refusal(&f).message))?;
        }
        crate::services::stored_responses::admit(
            state,
            &crate::services::stored_responses::Asked {
                caller,
                ingress: DialectId::OpenAiResponses,
                egress: DialectId::OpenAiResponses,
                provider: &checked.provider,
                model: &checked.upstream_model,
                credential: &checked.credential,
                resolves_references: false,
            },
            &req,
        )
        .await
        .map_err(|r| match r {
            crate::services::stored_responses::Refusal::Unsupported(e)
            | crate::services::stored_responses::Refusal::Final(e) => at_line(n, e.message),
        })?;
        let wants_store = match &req {
            kaeso_kpp::Request::Generate(g) => {
                kaeso_codecs::openai_responses::stored_state(g).store == Some(true)
            }
            _ => false,
        };
        if checked.provider.responses().stores_responses && !wants_store {
            let mut inner = read_pairs(body_raw.get().as_bytes())
                .ok_or_else(|| at_line(n, "`body` must be an object.".to_owned()))?;
            if let Some((_, slot)) = inner.iter_mut().find(|(k, _)| k == "store") {
                *slot = &false_raw;
            } else {
                inner.push(("store".to_owned(), &false_raw));
            }
            let rewritten = serde_json::value::RawValue::from_string(write_pairs(&inner))
                .map_err(|e| at_line(n, e.to_string()))?;
            if let Some((_, slot)) = outer.iter_mut().find(|(k, _)| k == "body") {
                *slot = &rewritten;
            }
            out.extend_from_slice(write_pairs(&outer).as_bytes());
        } else {
            out.extend_from_slice(raw);
        }
        out.push(b'\n');
    }
    Ok(out)
}

async fn recheck_stored_batch_file(
    state: &AppState,
    models: &kaeso_store::pg::catalogue::ProjectModels,
    caller: &Caller,
    file: &FileRow,
    endpoint: &str,
    upstream_model: &str,
) -> Result<(), KppError> {
    if endpoint != "/v1/responses" {
        return Ok(());
    }
    let (provider, credential) = reach(state, caller, &file.provider, file.credential_id).await?;
    if !provider.responses().stores_responses {
        return Ok(());
    }
    let sent = send(
        state,
        &provider,
        &credential,
        "GET",
        format!("/v1/files/{}/content", file.upstream_id),
        HeaderList::new(),
        Bytes::new(),
    )
    .await?;
    if !(200..300).contains(&sent.status) {
        return Err(dispatch::decode_error(
            D,
            sent.status,
            &sent.headers,
            &sent.body,
        ));
    }
    let dummy = Checked {
        endpoint: "/v1/responses",
        entry: file.catalogue_model_id.unwrap_or_default(),
        called: file
            .called_model
            .clone()
            .unwrap_or_else(|| upstream_model.to_owned()),
        model: file.model.clone().unwrap_or_default(),
        upstream_model: upstream_model.to_owned(),
        provider,
        credential,
        lines: Vec::new(),
        guarded_by: Vec::new(),
    };
    check_stored_lines(state, Some(models), caller, &dummy, sent.body.to_vec())
        .await
        .map(|_| ())
        .map_err(|e| e.with_param("input_file_id"))
}

fn file_view(f: &FileRow) -> Value {
    json!({
        "id": BatchFileId::from_uuid(f.id).to_string(),
        "object": "file",
        "bytes": f.bytes,
        "created_at": unix(f.created_at),
        "filename": f.filename,
        "purpose": f.purpose,
        "status": "processed",
        "expires_at": f.expires_at.map(unix),
    })
}

async fn upload(
    state: &AppState,
    caller: &Caller,
    headers: &HeaderMap,
    body: Body,
) -> Result<Value, KppError> {
    let limit = state.config.body_limits.model_api.as_usize();
    let bytes = crate::http::body::read(body, limit).await.map_err(|e| {
        if crate::http::body_timeout::timed_out(&e) {
            error(
                ErrorKind::InvalidRequest,
                400,
                "The request body did not arrive in time; send it again.",
            )
        } else if crate::http::body::over_limit(&e) {
            error(
                ErrorKind::RequestTooLarge,
                413,
                "The file is larger than this install accepts.",
            )
        } else {
            error(
                ErrorKind::InvalidRequest,
                400,
                "The request body broke off before it was complete; send it again.",
            )
        }
    })?;
    let holder = caller
        .key_id
        .or(caller.user_id)
        .or(caller.service_account_id)
        .unwrap_or(caller.project_id);
    let base_needed = u64::try_from(bytes.len())
        .unwrap_or(u64::MAX)
        .saturating_mul(5);
    let held = state
        .translating
        .hold(holder, base_needed)
        .await
        .map_err(|_| translating_busy())?;
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    let boundary = form_boundary(content_type).map_err(|e| {
        invalid(
            "file",
            format!("Send the file as `multipart/form-data`: {e}."),
        )
    })?;
    let (filename, checked, held) = {
        let parts = read_form(&bytes, &boundary, FormLimits::new(8, limit))
            .map_err(|e| invalid("file", format!("The form can't be read: {e}.")))?;
        let purpose = parts
            .iter()
            .find(|p| p.name == "purpose")
            .and_then(|p| p.text())
            .unwrap_or_default();
        if purpose != "batch" {
            return Err(invalid(
                "purpose",
                "Kaeso takes files with the purpose `batch` only.".to_owned(),
            ));
        }
        let file = parts
            .iter()
            .find(|p| p.name == "file")
            .ok_or_else(|| invalid("file", "The form has no `file`.".to_owned()))?;
        let filename = file
            .filename
            .clone()
            .unwrap_or_else(|| "batch.jsonl".to_owned());
        let (checked, held) = check(state, caller, (holder, base_needed, held), file.body).await?;
        (filename, checked, held)
    };
    drop(bytes);
    pipeline::admit_follow_up(
        state,
        caller,
        kaeso_core::limits::Target::new(checked.entry, &checked.called, checked.provider.id()),
    )
    .await?;
    let mut joined = checked.lines.join(&b'\n');
    joined.push(b'\n');
    let joined = check_stored_lines(state, None, caller, &checked, joined).await?;
    let form = FormWriter::write(&[
        FormField::Text("purpose", "batch"),
        FormField::File("file", &filename, "application/jsonl", &joined),
    ]);
    let content_type = form.content_type();
    let form_body = Bytes::from(form.into_body());
    drop(held);
    let sent = send(
        state,
        &checked.provider,
        &checked.credential,
        "POST",
        "/v1/files".to_owned(),
        HeaderList::new().with("content-type", content_type),
        form_body,
    )
    .await?;
    let answer = provider_json(&sent)?;
    let upstream_id = answer
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let now = state.clock.now();
    let demand = super::batch_limits::summarize(
        state,
        caller,
        checked.credential.id.uuid(),
        checked.endpoint,
        &checked.provider,
        &checked.lines,
    )
    .await;
    let row = FileRow {
        id: Uuid::now_v7(),
        org_id: caller.org_id,
        project_id: caller.project_id,
        api_key_id: caller.key_id,
        user_id: caller.user_id,
        service_account_id: caller.service_account_id,
        credential_id: checked.credential.id.uuid(),
        provider: checked.provider.id().to_owned(),
        upstream_id,
        purpose: "batch".to_owned(),
        filename,
        bytes: i64::try_from(joined.len()).unwrap_or(i64::MAX),
        lines: i32::try_from(checked.lines.len()).unwrap_or(i32::MAX),
        endpoint: Some(checked.endpoint.to_owned()),
        catalogue_model_id: Some(checked.entry),
        model: Some(checked.model),
        upstream_model: Some(checked.upstream_model),
        called_model: Some(checked.called),
        demand: Some(demand),
        created_at: now,
        expires_at: answer
            .get("expires_at")
            .and_then(Value::as_i64)
            .and_then(|t| OffsetDateTime::from_unix_timestamp(t).ok()),
        guarded_by: Some(checked.guarded_by),
    };
    store::insert_file(&state.pg, &row)
        .await
        .map_err(store_error)?;
    Ok(file_view(&row))
}

async fn load_file(
    state: &AppState,
    caller: &Caller,
    id: &str,
    param: &str,
) -> Result<FileRow, KppError> {
    let parsed: BatchFileId = id.parse().map_err(|_| not_found("file", id, param))?;
    store::file(&state.pg, caller.org_id, caller.project_id, parsed.uuid())
        .await
        .map_err(store_error)?
        .ok_or_else(|| not_found("file", id, param))
}

/// A line of a batch's output with provider keys left out of its errors.
fn scrubbed(line: Bytes) -> Bytes {
    let Ok(mut v) = serde_json::from_slice::<Value>(&line) else {
        return with_newline(line);
    };
    let mut changed = false;
    if let Some(err) = v.get_mut("error").filter(|e| !e.is_null()) {
        kaeso_core::secret::redact_json(err);
        changed = true;
    }
    let failed_status = v
        .get("response")
        .and_then(|r| r.get("status_code"))
        .and_then(Value::as_u64)
        .is_some_and(|s| !(200..300).contains(&s));
    if failed_status {
        if let Some(resp_body) = v.get_mut("response").and_then(|r| r.get_mut("body")) {
            kaeso_core::secret::redact_json(resp_body);
            changed = true;
        }
    } else if let Some(body_err) = v
        .get_mut("response")
        .and_then(|r| r.get_mut("body"))
        .and_then(|b| b.get_mut("error"))
        .filter(|e| !e.is_null())
    {
        kaeso_core::secret::redact_json(body_err);
        changed = true;
    }
    if changed {
        with_newline(Bytes::from(v.to_string()))
    } else {
        with_newline(line)
    }
}

fn with_newline(line: Bytes) -> Bytes {
    let mut out = Vec::with_capacity(line.len() + 1);
    out.extend_from_slice(&line);
    out.push(b'\n');
    Bytes::from(out)
}

/// A file's content. A batch's output streams through line by line, as it can be far larger
/// than any one answer Kaeso reads whole; a line that can't be read breaks the body off, since
/// its status has gone out already.
async fn file_content(state: &AppState, caller: &Caller, id: &str) -> Result<Body, KppError> {
    let f = load_file(state, caller, id, "file_id").await?;
    let (provider, credential) = reach(state, caller, &f.provider, f.credential_id).await?;
    if f.purpose == "batch_output" {
        let lines = stream_lines(
            state,
            &provider,
            &credential,
            D,
            file_request(&f.upstream_id),
        )
        .await?;
        let stream = futures::stream::unfold(lines, |mut lines| async move {
            let shown = match lines.next().await? {
                Ok(line) => pipeline::off_thread(line.len(), move || scrubbed(line)).await,
                Err(e) => Err(e),
            };
            let item = shown.map_err(|e| {
                lines.fail();
                std::io::Error::other(pipeline::without_key_fragments(e).message)
            });
            Some((item, lines))
        });
        return Ok(Body::from_stream(stream));
    }
    let sent = send(
        state,
        &provider,
        &credential,
        "GET",
        format!("/v1/files/{}/content", f.upstream_id),
        HeaderList::new(),
        Bytes::new(),
    )
    .await?;
    if !(200..300).contains(&sent.status) {
        return Err(pipeline::without_key_fragments(dispatch::decode_error(
            D,
            sent.status,
            &sent.headers,
            &sent.body,
        )));
    }
    Ok(Body::from(sent.body))
}

async fn delete_file(state: &AppState, caller: &Caller, id: &str) -> Result<Value, KppError> {
    let f = load_file(state, caller, id, "file_id").await?;
    let (provider, credential) = reach(state, caller, &f.provider, f.credential_id).await?;
    let sent = send(
        state,
        &provider,
        &credential,
        "DELETE",
        format!("/v1/files/{}", f.upstream_id),
        HeaderList::new(),
        Bytes::new(),
    )
    .await?;
    if !(200..300).contains(&sent.status) && sent.status != 404 {
        return Err(pipeline::without_key_fragments(dispatch::decode_error(
            D,
            sent.status,
            &sent.headers,
            &sent.body,
        )));
    }
    store::delete_file(&state.pg, caller.project_id, f.id)
        .await
        .map_err(store_error)?;
    Ok(json!({ "id": id, "object": "file", "deleted": true }))
}

// ----- batches -----

/// The batch as OpenAI's API shows it, with Kaeso's ids and the model as the app named it.
fn batch_view(row: &BatchRow) -> Value {
    let mut v = row.view.clone();
    kaeso_core::secret::redact_json(&mut v);
    if let Some(o) = v.as_object_mut() {
        o.insert("id".into(), BatchId::from_uuid(row.id).to_string().into());
        o.insert(
            "input_file_id".into(),
            row.input_file_id.map_or(Value::Null, |id| {
                BatchFileId::from_uuid(id).to_string().into()
            }),
        );
        for (key, id) in [
            ("output_file_id", row.output_file_id),
            ("error_file_id", row.error_file_id),
        ] {
            o.insert(
                key.into(),
                id.map_or(Value::Null, |id| {
                    BatchFileId::from_uuid(id).to_string().into()
                }),
            );
        }
        if o.contains_key("model") {
            o.insert("model".into(), row.model.clone().into());
        }
    }
    v
}

fn has_nul(v: &Value) -> bool {
    match v {
        Value::String(s) => s.contains('\0'),
        Value::Array(items) => items.iter().any(has_nul),
        Value::Object(map) => map.iter().any(|(k, val)| k.contains('\0') || has_nul(val)),
        _ => false,
    }
}

fn strip_nul(v: Value) -> Value {
    match v {
        Value::String(s) if s.contains('\0') => Value::String(s.replace('\0', "")),
        Value::Array(items) => Value::Array(items.into_iter().map(strip_nul).collect()),
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(k, val)| (k.replace('\0', ""), strip_nul(val)))
                .collect(),
        ),
        other => other,
    }
}

async fn create(state: &AppState, caller: &Caller, body: &[u8]) -> Result<BatchRow, KppError> {
    let asked: Value = serde_json::from_slice(body)
        .ok()
        .filter(Value::is_object)
        .ok_or_else(|| invalid("body", "The body must be a JSON object.".to_owned()))?;
    let file_id = asked
        .get("input_file_id")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("input_file_id", "`input_file_id` is required.".to_owned()))?;
    let file = load_file(state, caller, file_id, "input_file_id").await?;
    let (Some(endpoint), Some(entry), Some(model), Some(upstream_model)) = (
        file.endpoint.clone(),
        file.catalogue_model_id,
        file.model.clone(),
        file.upstream_model.clone(),
    ) else {
        return Err(not_found("file", file_id, "input_file_id"));
    };
    if asked.get("endpoint").and_then(Value::as_str) != Some(endpoint.as_str()) {
        return Err(invalid(
            "endpoint",
            format!("The file's requests ask for `{endpoint}`; give that `endpoint`."),
        ));
    }
    if asked.get("completion_window").and_then(Value::as_str) != Some("24h") {
        return Err(invalid(
            "completion_window",
            "`completion_window` must be `24h`.".to_owned(),
        ));
    }
    if asked.get("metadata").is_some_and(has_nul) {
        return Err(invalid(
            "metadata",
            "`metadata` must be text without a NUL character.".to_owned(),
        ));
    }
    refuse_unchecked(&*guardrails_for_batches(state, caller).await?, &file)?;
    let models = super::listing::project_models(
        state,
        caller.project_id,
        caller.key_id,
        caller.service_account_id,
    )
    .await?;
    let unknown = || not_found("file", file_id, "input_file_id");
    let entry_ref = models.catalogue.entry(entry).ok_or_else(unknown)?;
    if !models
        .access(caller.key_id, caller.user_id, caller.service_account_id)
        .allows(entry)
    {
        return Err(unknown());
    }
    recheck_stored_batch_file(state, &models, caller, &file, &endpoint, &upstream_model).await?;
    let eff = crate::services::catalogue::effective(state, entry_ref, &models.providers)
        .ok_or_else(unknown)?;
    let percent = kaeso_core::cost::batch_percent(eff.provider.id()).ok_or_else(unknown)?;
    let (provider, credential) = reach(state, caller, &file.provider, file.credential_id).await?;
    let batch_id = Uuid::now_v7();
    let now = state.clock.now();
    let held = super::batch_limits::admit_batch(
        state,
        &models,
        caller,
        (batch_id, now),
        (entry_ref, &eff, percent),
        &file,
        &provider,
    )
    .await?;
    let req_id = RequestId::from_uuid(batch_id).to_string();
    let mut sent_body = json!({
        "input_file_id": file.upstream_id,
        "endpoint": endpoint,
        "completion_window": "24h",
    });
    if let (Some(m), Some(o)) = (
        asked.get("metadata").filter(|m| !m.is_null()),
        sent_body.as_object_mut(),
    ) {
        o.insert("metadata".into(), m.clone());
    }
    let sent = match send(
        state,
        &provider,
        &credential,
        "POST",
        "/v1/batches".to_owned(),
        HeaderList::new().with("content-type", "application/json"),
        Bytes::from(sent_body.to_string()),
    )
    .await
    {
        Ok(s) => s,
        Err(e) => {
            state.limits.release(state, &held, &req_id).await;
            return Err(e);
        }
    };
    let answer = match provider_json(&sent) {
        Ok(a) => strip_nul(a),
        Err(e) => {
            state.limits.release(state, &held, &req_id).await;
            return Err(e);
        }
    };
    let prices: Fields = kaeso_core::cost::at_share(&eff.fields, percent);
    let row = BatchRow {
        id: batch_id,
        org_id: caller.org_id,
        project_id: caller.project_id,
        api_key_id: caller.key_id,
        user_id: caller.user_id,
        service_account_id: caller.service_account_id,
        credential_id: credential.id.uuid(),
        provider: provider.id().to_owned(),
        upstream_id: answer
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        input_file_id: Some(file.id),
        output_file_id: None,
        error_file_id: None,
        endpoint,
        catalogue_model_id: entry,
        model,
        upstream_model,
        called_model: file.called_model.clone(),
        prices: serde_json::to_value(&prices).ok(),
        price_origin: serde_json::to_value(&eff.price).ok(),
        metadata: asked.get("metadata").cloned(),
        status: answer
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or("validating")
            .to_owned(),
        view: {
            let mut v = answer;
            kaeso_core::secret::redact_json(&mut v);
            v
        },
        created_at: now,
        accounted_at: None,
    };
    if let Err(e) = store::insert(&state.pg, &row).await {
        // A batch Kaeso can't keep track of would run unbilled; it is cancelled instead.
        let _ = send(
            state,
            &provider,
            &credential,
            "POST",
            format!("/v1/batches/{}/cancel", row.upstream_id),
            HeaderList::new(),
            Bytes::new(),
        )
        .await;
        state.limits.release(state, &held, &req_id).await;
        tracing::error!(error = %e, "cannot keep a started batch");
        return Err(unkept(BATCH_UNKEPT));
    }
    if !ENDED.contains(&row.status.as_str()) {
        return Ok(row);
    }
    // A batch that ended as it was created is recorded now, with its files registered first,
    // since asking about it later finds it settled and reads nothing more.
    let answer = row.view.clone();
    let ended = async {
        let row = take(state, row.clone(), answer).await?;
        settle(state, &row, &provider, &credential).await?;
        Ok::<_, KppError>(row)
    };
    match ended.await {
        Ok(row) => Ok(row),
        Err(e) => {
            tracing::warn!(error = %e.message, "cannot record a batch that ended as it was created; a later look does");
            Ok(row)
        }
    }
}

async fn load_batch(state: &AppState, caller: &Caller, id: &str) -> Result<BatchRow, KppError> {
    let parsed: BatchId = id.parse().map_err(|_| not_found("batch", id, "batch_id"))?;
    store::get(&state.pg, caller.org_id, caller.project_id, parsed.uuid())
        .await
        .map_err(store_error)?
        .filter(|row| row.endpoint != store::MESSAGES_ENDPOINT)
        .ok_or_else(|| not_found("batch", id, "batch_id"))
}

pub(super) fn caller_of(row: &BatchRow) -> Caller {
    Caller {
        org_id: row.org_id,
        project_id: row.project_id,
        key_id: row.api_key_id,
        user_id: row.user_id,
        service_account_id: row.service_account_id,
    }
}

/// The Kaeso id of an output or error file the provider names, registered the first time.
async fn output_file(
    state: &AppState,
    row: &BatchRow,
    upstream: Option<&str>,
) -> Result<Option<Uuid>, KppError> {
    let Some(upstream) = upstream.filter(|u| !u.is_empty()) else {
        return Ok(None);
    };
    if let Some(id) = store::file_by_upstream(&state.pg, row.project_id, &row.provider, upstream)
        .await
        .map_err(store_error)?
    {
        return Ok(Some(id));
    }
    let f = FileRow {
        id: Uuid::now_v7(),
        org_id: row.org_id,
        project_id: row.project_id,
        api_key_id: row.api_key_id,
        user_id: row.user_id,
        service_account_id: row.service_account_id,
        credential_id: row.credential_id,
        provider: row.provider.clone(),
        upstream_id: upstream.to_owned(),
        purpose: "batch_output".to_owned(),
        filename: format!("{upstream}.jsonl"),
        bytes: 0,
        lines: 0,
        endpoint: None,
        catalogue_model_id: None,
        model: None,
        upstream_model: None,
        called_model: None,
        demand: None,
        created_at: state.clock.now(),
        expires_at: None,
        guarded_by: None,
    };
    store::insert_file(&state.pg, &f)
        .await
        .map_err(store_error)?;
    store::file_by_upstream(&state.pg, row.project_id, &row.provider, upstream)
        .await
        .map_err(store_error)
}

/// Takes the provider's answer about the batch into its row.
async fn take(
    state: &AppState,
    mut row: BatchRow,
    mut answer: Value,
) -> Result<BatchRow, KppError> {
    let status = answer
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or(&row.status)
        .to_owned();
    row.output_file_id = output_file(
        state,
        &row,
        answer.get("output_file_id").and_then(Value::as_str),
    )
    .await?;
    row.error_file_id = output_file(
        state,
        &row,
        answer.get("error_file_id").and_then(Value::as_str),
    )
    .await?;
    kaeso_core::secret::redact_json(&mut answer);
    if !store::update(
        &state.pg,
        row.id,
        (status.as_str(), &ENDED[..]),
        &answer,
        row.output_file_id,
        row.error_file_id,
    )
    .await
    .map_err(store_error)?
    {
        return current(state, row).await;
    }
    row.status = status;
    row.view = answer;
    Ok(row)
}

/// The batch as stored now, after another gateway took a newer answer about it.
pub(super) async fn current(state: &AppState, row: BatchRow) -> Result<BatchRow, KppError> {
    Ok(store::get(&state.pg, row.org_id, row.project_id, row.id)
        .await
        .map_err(store_error)?
        .unwrap_or(row))
}

/// Asks the provider how the batch stands, and records its usage once it ended.
pub(crate) async fn refresh(state: &AppState, row: BatchRow) -> Result<BatchRow, KppError> {
    if row.accounted_at.is_some() {
        return Ok(row);
    }
    if row.endpoint == store::MESSAGES_ENDPOINT {
        return super::message_batches::refresh(state, row).await;
    }
    let caller = caller_of(&row);
    let (provider, credential) = reach(state, &caller, &row.provider, row.credential_id).await?;
    let sent = send(
        state,
        &provider,
        &credential,
        "GET",
        format!("/v1/batches/{}", row.upstream_id),
        HeaderList::new(),
        Bytes::new(),
    )
    .await?;
    let answer = provider_json(&sent)?;
    let row = take(state, row, answer).await?;
    if ENDED.contains(&row.status.as_str()) {
        settle(state, &row, &provider, &credential).await?;
    }
    Ok(row)
}

/// Records each result of an ended batch as a request at the batch price, once, and lets the
/// batch's hold go once all are. It goes on when the app that asked leaves, since a result is noted
/// as recorded before it is charged. `false` while another gateway records them, or when this one
/// stopped for shutdown; whoever comes next records only what is left.
pub(super) async fn settle(
    state: &AppState,
    row: &BatchRow,
    provider: &ProviderRef,
    credential: &Arc<crate::services::credentials::Resolved>,
) -> Result<bool, KppError> {
    let (task, row) = (state.clone(), row.clone());
    let (provider, credential) = (provider.clone(), credential.clone());
    state
        .in_flight
        .through(async move {
            let recording = async {
                if row.endpoint == store::MESSAGES_ENDPOINT {
                    super::message_batches::record(&task, &row, &provider, &credential).await
                } else {
                    record(&task, &row, &provider, &credential).await
                }
            };
            settle_leased(&task, &row, recording).await
        })
        .await
        .unwrap_or_else(|| Err(pipeline::shutting_down()))
}

/// The provider's id of the batch's output file, once it has one.
async fn output_upstream(state: &AppState, row: &BatchRow) -> Result<Option<String>, KppError> {
    let upstream = match row.output_file_id {
        Some(id) => store::file(&state.pg, row.org_id, row.project_id, id)
            .await
            .map_err(store_error)?
            .map(|f| f.upstream_id),
        None => row
            .view
            .get("output_file_id")
            .and_then(Value::as_str)
            .map(str::to_owned),
    };
    Ok(upstream.filter(|u| !u.is_empty()))
}

async fn record(
    state: &AppState,
    row: &BatchRow,
    provider: &ProviderRef,
    credential: &crate::services::credentials::Resolved,
) -> Result<bool, KppError> {
    let Some(&(_, dialect, kind)) = ENDPOINTS.iter().find(|(e, _, _)| *e == row.endpoint) else {
        return Ok(true);
    };
    let Some(upstream) = output_upstream(state, row).await? else {
        return Ok(true);
    };
    let lines = stream_lines(state, provider, credential, D, file_request(&upstream)).await?;
    let results = Results {
        dialect,
        kind,
        read: ran,
    };
    record_results(state, row, provider, lines, &results).await
}

/// What one of a batch's results recorded as a request says.
pub(super) struct Ran {
    pub(super) custom_id: String,
    pub(super) status: u16,
    pub(super) usage: Option<Usage>,
    pub(super) model: Option<String>,
    /// The response the provider keeps for the project.
    pub(super) stored: Option<String>,
}

type ReadLine = fn(&[u8], (DialectId, RequestKind), &ProviderRef) -> Result<Option<Ran>, KppError>;

/// The format of a batch's results, and what reads a line of them: `None` for one that is no
/// request to record.
pub(super) struct Results {
    pub(super) dialect: DialectId,
    pub(super) kind: RequestKind,
    pub(super) read: ReadLine,
}

fn ran(
    line: &[u8],
    (dialect, kind): (DialectId, RequestKind),
    provider: &ProviderRef,
) -> Result<Option<Ran>, KppError> {
    let Ok(v) = serde_json::from_slice::<Value>(line) else {
        return Ok(None);
    };
    let Some(custom_id) = v.get("custom_id").and_then(Value::as_str) else {
        tracing::warn!(
            "a line of a batch's output has no `custom_id`, so it can't be recorded once"
        );
        return Ok(None);
    };
    let response = v.get("response").unwrap_or(&Value::Null);
    let reply = response.get("body").unwrap_or(&Value::Null);
    let status = response
        .get("status_code")
        .and_then(Value::as_u64)
        .and_then(|s| u16::try_from(s).ok())
        .unwrap_or(500);
    let body = serde_json::to_vec(reply).unwrap_or_default();
    let ectx = kaeso_codecs::EgressCtx::for_kind(kind, kaeso_kpp::StreamMode::Off)
        .with_provider(provider.id())
        .with_responses_profile(provider.responses());
    let usage = match dispatch::decode_response(dialect, status, &HeaderList::new(), &body, &ectx) {
        Ok(Reply::Generate(r)) => Some(r.usage),
        Ok(Reply::Embed(e)) => Some(e.usage),
        _ => None,
    };
    let text = |name: &str| reply.get(name).and_then(Value::as_str).map(str::to_owned);
    let kept = dialect == DialectId::OpenAiResponses
        && (200..300).contains(&status)
        && reply.get("store").and_then(Value::as_bool) == Some(true)
        && usage.is_some();
    Ok(Some(Ran {
        custom_id: custom_id.to_owned(),
        status,
        usage,
        model: text("model"),
        stored: text("id").filter(|_| kept),
    }))
}

/// Records the results `lines` hold, group by group, renewing the batch's lease after each.
pub(super) async fn record_results(
    state: &AppState,
    row: &BatchRow,
    provider: &ProviderRef,
    mut lines: Lines,
    results: &Results,
) -> Result<bool, KppError> {
    let shutdown = state.in_flight.cut();
    let prices = crate::services::catalogue::stored_prices(row.prices.as_ref());
    let (read, format) = (results.read, (results.dialect, results.kind));
    let mut group = Vec::with_capacity(RECORDED_AT_ONCE);
    loop {
        let line = lines.next().await.transpose()?;
        let last = line.is_none();
        if let Some(line) = line {
            let p = provider.clone();
            if let Some(r) =
                pipeline::off_thread(line.len(), move || read(&line, format, &p)).await??
            {
                group.push(r);
            }
        }
        if group.len() >= RECORDED_AT_ONCE || (last && !group.is_empty()) {
            record_group(
                state,
                row,
                results,
                prices.as_ref(),
                std::mem::take(&mut group),
            )
            .await?;
            if shutdown.is_cancelled() {
                return Ok(false);
            }
            store::hold_settling(&state.pg, row.id, state.clock.now() + SETTLING_LEASE)
                .await
                .map_err(store_error)?;
        }
        if last {
            return Ok(true);
        }
    }
}

async fn record_group(
    state: &AppState,
    row: &BatchRow,
    results: &Results,
    prices: Option<&Fields>,
    group: Vec<Ran>,
) -> Result<(), KppError> {
    let ids: Vec<String> = group.iter().map(|r| r.custom_id.clone()).collect();
    let mut fresh: HashSet<String> = store::note_recorded(&state.pg, row.id, &ids)
        .await
        .map_err(store_error)?
        .into_iter()
        .collect();
    for r in group {
        if !fresh.remove(&r.custom_id) {
            continue;
        }
        let mut o = pipeline::blank_outcome(RequestId::new());
        if let (Some(id), Some(u)) = (r.stored, &r.usage) {
            crate::services::stored_responses::record(
                state,
                &caller_of(row),
                o.request_id.uuid(),
                &crate::services::stored_responses::Kept {
                    credential: row.credential_id,
                    provider: row.provider.clone(),
                    model: row.upstream_model.clone(),
                    catalogue_model_id: row.catalogue_model_id,
                    response_id: Some(id),
                },
                kaeso_core::cost::total_tokens(u),
            )
            .await;
        }
        o.caller = Some(caller_of(row));
        o.ingress = results.dialect;
        o.egress = Some(results.dialect);
        o.kind = results.kind;
        o.provider = kaeso_core::provider::provider(&row.provider).map(|p| p.id);
        o.requested_model = Some(row.model.clone());
        o.catalogue_model_id = Some(row.catalogue_model_id);
        o.credential_id = Some(row.credential_id);
        // Counted under the model its entry called, as every other request is.
        o.model_id = Some(
            row.called_model
                .clone()
                .unwrap_or_else(|| row.upstream_model.clone()),
        );
        o.response_model = r.model;
        o.prices = prices.cloned();
        o.price_origin = crate::services::catalogue::stored_origin(row.price_origin.as_ref());
        o.status = r.status;
        o.usage = r.usage;
        o.started_at = state.clock.now();
        o.upstream_request_id = Some(r.custom_id);
        state.sink.finish(state, o).await;
    }
    Ok(())
}

/// Asks the providers about the batches whose usage isn't recorded yet.
pub(crate) async fn settle_open(
    state: &AppState,
) -> Result<crate::jobs::Ran, kaeso_store::StoreError> {
    let open = store::open(&state.pg, 200).await?;
    let mut ended = 0;
    let mut failed = 0;
    for row in open {
        match refresh(state, row).await {
            Ok(r)
                if r.accounted_at.is_some()
                    || ENDED.contains(&r.status.as_str())
                    || r.status == super::message_batches::ENDED =>
            {
                ended += 1;
            }
            Ok(_) => {}
            Err(e) => {
                failed += 1;
                let e = pipeline::without_key_fragments(e);
                tracing::warn!(error = %Said(&e.message), "cannot ask the provider about a batch");
            }
        }
    }
    Ok(crate::jobs::Ran::of(
        format!("{ended} batches ended"),
        ended + failed > 0,
    ))
}

async fn cancel(state: &AppState, caller: &Caller, id: &str) -> Result<BatchRow, KppError> {
    let row = load_batch(state, caller, id).await?;
    let (provider, credential) = reach(state, caller, &row.provider, row.credential_id).await?;
    let sent = send(
        state,
        &provider,
        &credential,
        "POST",
        format!("/v1/batches/{}/cancel", row.upstream_id),
        HeaderList::new(),
        Bytes::new(),
    )
    .await?;
    let answer = provider_json(&sent)?;
    let row = take(state, row, answer).await?;
    if ENDED.contains(&row.status.as_str()) {
        settle(state, &row, &provider, &credential).await?;
    }
    Ok(row)
}

async fn list(state: &AppState, caller: &Caller, query: Option<&str>) -> Result<Value, KppError> {
    let mut after = None;
    let mut limit = 20_i64;
    for (k, v) in url::form_urlencoded::parse(query.unwrap_or_default().as_bytes()) {
        match k.as_ref() {
            "after" => {
                after = Some(
                    v.parse::<BatchId>()
                        .map_err(|_| invalid("after", "`after` isn't a batch id.".to_owned()))?
                        .uuid(),
                );
            }
            "limit" => {
                limit = v
                    .parse::<i64>()
                    .ok()
                    .filter(|n| (1..=100).contains(n))
                    .ok_or_else(|| invalid("limit", "`limit` must be 1 to 100.".to_owned()))?;
            }
            _ => {}
        }
    }
    let rows = store::list(
        &state.pg,
        caller.org_id,
        caller.project_id,
        false,
        after.map_or(store::Cursor::Newest, store::Cursor::After),
        limit + 1,
    )
    .await
    .map_err(store_error)?;
    let has_more = rows.len() > usize::try_from(limit).unwrap_or(usize::MAX);
    let data: Vec<Value> = rows
        .iter()
        .take(usize::try_from(limit).unwrap_or(usize::MAX))
        .map(batch_view)
        .collect();
    Ok(json!({
        "object": "list",
        "first_id": data.first().and_then(|b| b["id"].as_str()),
        "last_id": data.last().and_then(|b| b["id"].as_str()),
        "has_more": has_more,
        "data": data,
    }))
}

// ----- handlers -----

pub(super) async fn files_create(
    State(state): State<AppState>,
    ip: ClientIp,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let answer = async {
        let c = caller(&state, &headers, ip).await?;
        upload(&state, &c, &headers, body).await
    }
    .await;
    json_answer(StatusCode::OK, answer)
}

pub(super) async fn files_get(
    State(state): State<AppState>,
    ip: ClientIp,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Response {
    let id = segment(&uri, "/v1/files/");
    let answer = async {
        let c = caller(&state, &headers, ip).await?;
        load_file(&state, &c, id, "file_id")
            .await
            .map(|f| file_view(&f))
    }
    .await;
    json_answer(StatusCode::OK, answer)
}

pub(super) async fn files_content(
    State(state): State<AppState>,
    ip: ClientIp,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Response {
    let id = segment(&uri, "/v1/files/");
    let answer = async {
        let c = caller(&state, &headers, ip).await?;
        file_content(&state, &c, id).await
    }
    .await;
    match answer {
        Ok(body) => {
            let mut resp = Response::new(body);
            resp.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/octet-stream"),
            );
            resp
        }
        Err(e) => respond(D, &e, &Served::default()),
    }
}

pub(super) async fn files_delete(
    State(state): State<AppState>,
    ip: ClientIp,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Response {
    let id = segment(&uri, "/v1/files/").to_owned();
    let answer = async {
        let c = caller(&state, &headers, ip).await?;
        delete_file(&state, &c, &id).await
    }
    .await;
    json_answer(StatusCode::OK, answer)
}

// The provider bills a batch it started even when the app hangs up, so starting one runs to its end.
pub(super) async fn batches_create(
    State(state): State<AppState>,
    ip: ClientIp,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let task = state.clone();
    let created = state
        .in_flight
        .through(async move {
            let c = caller(&task, &headers, ip).await?;
            create(&task, &c, &body).await.map(|r| batch_view(&r))
        })
        .await;
    json_answer(
        StatusCode::OK,
        created.unwrap_or_else(|| Err(pipeline::shutting_down())),
    )
}

pub(super) async fn batches_list(
    State(state): State<AppState>,
    ip: ClientIp,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Response {
    let answer = async {
        let c = caller(&state, &headers, ip).await?;
        list(&state, &c, uri.query()).await
    }
    .await;
    json_answer(StatusCode::OK, answer)
}

pub(super) async fn batches_get(
    State(state): State<AppState>,
    ip: ClientIp,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Response {
    let id = segment(&uri, "/v1/batches/").to_owned();
    let answer = async {
        let c = caller(&state, &headers, ip).await?;
        let row = load_batch(&state, &c, &id).await?;
        refresh(&state, row).await.map(|r| batch_view(&r))
    }
    .await;
    json_answer(StatusCode::OK, answer)
}

pub(super) async fn batches_cancel(
    State(state): State<AppState>,
    ip: ClientIp,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Response {
    let id = segment(&uri, "/v1/batches/").to_owned();
    let answer = async {
        let c = caller(&state, &headers, ip).await?;
        cancel(&state, &c, &id).await.map(|r| batch_view(&r))
    }
    .await;
    json_answer(StatusCode::OK, answer)
}
