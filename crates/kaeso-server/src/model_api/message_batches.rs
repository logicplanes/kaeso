//! Anthropic's Message Batches API (`/v1/messages/batches`) for a project, at providers that run
//! it (https://platform.claude.com/docs/en/build-with-claude/batch-processing).
//!
//! Every request of a batch is decoded and checked as `/v1/messages` checks a live one, and sent
//! on encoded again with its model as the provider names it. A batch gets a Kaeso id and answers
//! only to keys of the project that made it. Limits and budgets are held as for a batch in
//! OpenAI's format. Once it ends, each result is recorded as a request at the batch price, once,
//! even when recording stops halfway and starts again; results stream through line by line.

use std::collections::HashSet;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::{OriginalUri, State};
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::Response;
use bytes::{Bytes, BytesMut};
use futures::StreamExt;
use futures::stream::BoxStream;
use kaeso_codecs::anthropic_messages::batches::{
    self as wire, BatchList, BatchOutcome, DeletedBatch, EncodedLine, MessageBatch,
};
use kaeso_codecs::{EgressCtx, EncodeCtx, EncodedRequest, dispatch};
use kaeso_core::catalogue::resolve::Resolved;
use kaeso_core::catalogue::{Effective, Fields, capability};
use kaeso_core::id::{OrgId, ProjectId, RequestId};
use kaeso_core::provider::AuthMethod;
use kaeso_core::providers::ProviderRef;
use kaeso_kpp::{DialectId, ErrorKind, KppError, Reply, Request, RequestKind, StreamMode, Usage};
use kaeso_store::pg::batches::{self as store, BatchRow, Cursor, FileRow, MESSAGES_ENDPOINT};
use kaeso_upstream::{Call, Outgoing, ResponseBody, Timeouts};
use serde_json::Value;
use uuid::Uuid;

use super::batch_limits::Demand;
use super::batches::{
    Sent, caller, caller_of, current, reach, send, store_error, translating_busy,
};
use super::errors::{Served, error, respond, stamp};
use super::hooks::Caller;
use super::pipeline;
use crate::http::client_ip::ClientIp;
use crate::http::decompress::{self, Encoding};
use crate::state::AppState;

const D: DialectId = DialectId::AnthropicMessages;
const ID_PREFIX: &str = "msgbatch_";
const DEFAULT_PAGE: u32 = 20;
// Results are noted as recorded this many at a time, one statement each.
const RECORDED_AT_ONCE: usize = 500;
// How long a gateway reading a batch's results keeps others out; renewed after every group, so
// it only runs out when that gateway stopped.
const SETTLING_LEASE: time::Duration = time::Duration::minutes(15);

/// The `processing_status` of a batch the provider is done with.
pub(super) const ENDED: &str = "ended";

type Credential = Arc<crate::services::credentials::Resolved>;

fn invalid(param: impl Into<String>, message: impl Into<String>) -> KppError {
    error(ErrorKind::InvalidRequest, 400, message).with_param(param)
}

fn not_found(id: &str) -> KppError {
    error(
        ErrorKind::NotFound,
        404,
        format!("No Message Batch found with id '{id}'."),
    )
    .with_param("message_batch_id")
}

fn unreadable() -> KppError {
    error(
        ErrorKind::ProviderError,
        502,
        "The provider answered in a form Kaeso can't read.",
    )
}

fn still_processing() -> KppError {
    invalid(
        "message_batch_id",
        "This batch is still processing; its results are ready once it has ended.",
    )
}

fn public_id(id: Uuid) -> String {
    format!("{ID_PREFIX}{}", id.simple())
}

fn parse_id(id: &str) -> Option<Uuid> {
    id.strip_prefix(ID_PREFIX)
        .filter(|hex| hex.len() == 32)
        .and_then(|hex| Uuid::try_parse(hex).ok())
}

fn batch_id(uri: &axum::http::Uri) -> String {
    super::batches::segment(uri, "/v1/messages/batches/").to_owned()
}

fn holder_of(caller: &Caller) -> Uuid {
    caller
        .key_id
        .or(caller.user_id)
        .or(caller.service_account_id)
        .unwrap_or(caller.project_id)
}

fn checked(sent: &Sent) -> Result<&[u8], KppError> {
    if (200..300).contains(&sent.status) {
        return Ok(&sent.body);
    }
    Err(pipeline::without_key_fragments(dispatch::decode_error(
        D,
        sent.status,
        &sent.headers,
        &sent.body,
    )))
}

async fn call(
    state: &AppState,
    provider: &ProviderRef,
    credential: &crate::services::credentials::Resolved,
    request: EncodedRequest,
) -> Result<Sent, KppError> {
    send(
        state,
        provider,
        credential,
        request.method,
        request.path,
        request.headers,
        Bytes::from(request.body),
    )
    .await
}

fn provider_batch(sent: &Sent) -> Result<MessageBatch, KppError> {
    wire::decode_batch(checked(sent)?).map_err(|e| {
        tracing::warn!(error = %e.message, "cannot read a provider's Message Batch");
        unreadable()
    })
}

fn stored_view(batch: &MessageBatch) -> Result<Value, KppError> {
    let mut view: Value =
        serde_json::from_slice(&wire::encode_batch(batch)?).map_err(|_| unreadable())?;
    kaeso_core::secret::redact_json(&mut view);
    Ok(view)
}

/// The batch as Anthropic's API shows it, with Kaeso's id and Kaeso's address for its results.
fn shown(state: &AppState, row: &BatchRow) -> Result<MessageBatch, KppError> {
    let stored = serde_json::to_vec(&row.view).map_err(|_| unreadable())?;
    let mut batch = wire::decode_batch(&stored).map_err(|_| unreadable())?;
    batch.id = public_id(row.id);
    // Built from the install's own address, never the request's `Host`: the SDKs send the key
    // to whatever this names.
    if batch.results_url.is_some() {
        batch.results_url = Some(format!(
            "{}{}/{}/results",
            state.config.public_origin(),
            wire::BATCHES_PATH,
            batch.id
        ));
    }
    Ok(batch)
}

// ----- reading a batch's body -----

async fn read_body(
    state: &AppState,
    headers: &HeaderMap,
    body: Body,
    holder: Uuid,
) -> Result<Bytes, KppError> {
    let encoding = decompress::encoding(headers).map_err(pipeline::unread_encoding)?;
    let limit = state.config.body_limits.model_api.as_usize();
    let raw = crate::http::body::read(body, limit)
        .await
        .map_err(|e| pipeline::unread_body(&e, limit))?;
    if encoding == Encoding::Identity {
        return Ok(raw);
    }
    // A few kilobytes of gzip or zstd decompress to the whole body limit.
    let window = if encoding == Encoding::Zstd {
        decompress::ZSTD_WINDOW
    } else {
        0
    };
    let held = state
        .translating
        .hold(
            holder,
            u64::try_from(limit)
                .unwrap_or(u64::MAX)
                .saturating_add(window),
        )
        .await
        .map_err(|_| translating_busy())?;
    let (decoded, _held) = pipeline::decompressed(encoding, raw, limit, Some(held)).await?;
    decoded.map_err(|f| pipeline::undecodable(f, encoding, limit))
}

// ----- the model and the provider key -----

struct Target {
    entry: Uuid,
    eff: Effective,
    percent: u8,
    credential: Credential,
}

async fn resolve(
    state: &AppState,
    caller: &Caller,
    models: &kaeso_store::pg::catalogue::ProjectModels,
    model: &str,
) -> Result<Target, KppError> {
    let param = MODEL_PARAM;
    let unknown = || {
        error(
            ErrorKind::NotFound,
            404,
            format!("No model `{model}` is available to this key."),
        )
        .with_param(param)
    };
    let access = models.access(caller.key_id, caller.user_id, caller.service_account_id);
    let entry = match models.catalogue.resolve(model) {
        Ok(Resolved::Model(entry, _)) => entry,
        Ok(Resolved::Alias(alias)) if !pipeline::usable(alias, &access) => return Err(unknown()),
        Ok(Resolved::Alias(_)) => {
            return Err(invalid(
                param,
                format!("`{model}` is an alias; a batch names one model."),
            ));
        }
        Err(_) => return Err(unknown()),
    };
    if !access.allows(entry.id) {
        return Err(unknown());
    }
    let loaded = state.kpmr.current();
    if entry.is_retired(&loaded.snapshot, state.clock.now().date()) {
        let lifecycle = entry
            .lifecycle(&loaded.snapshot)
            .cloned()
            .unwrap_or_default();
        return Err(of_the_model(pipeline::retired_model(entry, &lifecycle)));
    }
    let eff = crate::services::catalogue::effective(state, entry, &models.providers)
        .ok_or_else(unknown)?;
    let Some(percent) = kaeso_core::cost::message_batch_percent(eff.provider.id()) else {
        return Err(invalid(
            param,
            format!(
                "{provider} runs no Message Batches Kaeso can send; Kaeso runs them for Anthropic's models.",
                provider = eff.provider.name()
            ),
        ));
    };
    if entry.is_unavailable() {
        return Err(of_the_model(pipeline::unserved(&eff)));
    }
    let credential = crate::services::credentials::for_provider(
        state,
        OrgId::from_uuid(caller.org_id),
        ProjectId::from_uuid(caller.project_id),
        &eff.provider,
    )
    .await
    .map_err(|e| invalid(param, e.to_string()))?;
    if credential.method != AuthMethod::ApiKey {
        return Err(invalid(
            param,
            format!(
                "This project's {provider} key is an account sign-in, which runs no batches.",
                provider = eff.provider.name()
            ),
        ));
    }
    Ok(Target {
        entry: entry.id,
        eff,
        percent,
        credential,
    })
}

// Every request of a batch names the same model, so what is wrong with it is the batch's.
const MODEL_PARAM: &str = "requests.0.params.model";

fn of_the_model(e: KppError) -> KppError {
    e.with_param(MODEL_PARAM)
}

fn at_request(i: usize, mut e: KppError) -> KppError {
    e.param = Some(match e.param.take() {
        Some(p) => format!("params.{p}"),
        None => "params".to_owned(),
    });
    wire::in_request(i, e)
}

fn note(names: &mut Vec<String>, name: &str) {
    if !names.iter().any(|n| n == name) {
        names.push(name.to_owned());
    }
}

/// Checks and encodes one request for the provider as `/v1/messages` does a live one, and notes
/// in `served` what it left out of the request or adapted. `req` is left as sent.
fn encode_line(
    i: usize,
    req: &mut Request,
    eff: &Effective,
    served: &mut Served,
) -> Result<EncodedRequest, KppError> {
    if let Request::Generate(g) = &*req
        && kaeso_codecs::anthropic_messages::asks_for_thread(g)
    {
        return Err(at_request(i, pipeline::no_threads()));
    }
    req.validate().map_err(|e| at_request(i, e))?;
    let app_req = req.clone();
    let plan = capability::prepare(req, D, eff).map_err(|u| at_request(i, pipeline::refused(u)))?;
    if plan.dialect != D {
        return Err(invalid(
            MODEL_PARAM,
            "This model isn't served in Anthropic's format; Kaeso doesn't translate batches yet.",
        ));
    }
    if let Request::Generate(g) = &mut *req {
        eff.sent_model().clone_into(&mut g.model);
    }
    let mut ectx = pipeline::egress_ctx(
        &app_req,
        &eff.provider,
        D,
        &eff.model_id,
        pipeline::ModelFlags::of(&plan),
    );
    let encoded = dispatch::encode_request(D, req, &mut ectx).map_err(|e| at_request(i, e))?;
    for name in plan.left_out.iter().chain(&ectx.left_out) {
        note(&mut served.left_out, name);
    }
    for name in plan.adapted.iter().chain(&ectx.adapted) {
        note(&mut served.adapted, name);
    }
    Ok(encoded)
}

// A guardrail checks one request or reply as it passes; a batch's go to the provider at once and
// come back later, so a project with guardrails runs no batches rather than skip them.
async fn refuse_guarded(state: &AppState, caller: &Caller) -> Result<(), KppError> {
    let armed = crate::services::guardrails::of_project(state, caller.project_id)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "cannot load a project's guardrails");
            crate::services::guardrails::unloaded()
        })?;
    if armed.is_empty() {
        return Ok(());
    }
    Err(error(
        ErrorKind::InvalidRequest,
        400,
        "This project's guardrails can't check a batch; send its requests one by one.",
    ))
}

// ----- create -----

async fn create(
    state: &AppState,
    caller: &Caller,
    headers: &HeaderMap,
    body: Body,
) -> Result<(BatchRow, Served), KppError> {
    refuse_guarded(state, caller).await?;
    let holder = holder_of(caller);
    let body = read_body(state, headers, body, holder).await?;
    let held_memory = state
        .translating
        .hold(
            holder,
            u64::try_from(body.len())
                .unwrap_or(u64::MAX)
                .saturating_mul(5),
        )
        .await
        .map_err(|_| translating_busy())?;
    kaeso_codecs::limits::Checked::new(D, &body[..])?;
    let requests = wire::decode_create(&body, &pipeline::header_list(headers))?;
    drop(body);
    let model = match requests.first().map(|r| &r.request) {
        Some(Request::Generate(g)) => g.model.clone(),
        _ => return Err(invalid("requests", "`requests` holds no Messages request.")),
    };
    if let Some(i) = requests
        .iter()
        .position(|r| !matches!(&r.request, Request::Generate(g) if g.model == model))
    {
        return Err(wire::in_request(
            i,
            invalid(
                "params.model",
                format!(
                    "It names another model than the first request, `{model}`; a batch runs one model."
                ),
            ),
        ));
    }
    let models = super::listing::project_models(
        state,
        caller.project_id,
        caller.key_id,
        caller.service_account_id,
    )
    .await?;
    let target = resolve(state, caller, &models, &model).await?;
    let eff = &target.eff;
    let entry = models.catalogue.entry(target.entry).ok_or_else(|| {
        error(
            ErrorKind::NotFound,
            404,
            format!("No model `{model}` is available to this key."),
        )
    })?;
    let mut served = Served {
        model: Some(eff.model_id.clone()),
        provider: Some(eff.provider.id().to_owned()),
        ..Served::default()
    };
    let mut demand = Demand::default();
    let mut lines = Vec::with_capacity(requests.len());
    for (i, r) in requests.into_iter().enumerate() {
        let wire::BatchRequest {
            custom_id,
            request: mut req,
            ..
        } = r;
        let encoded = encode_line(i, &mut req, eff, &mut served)?;
        demand.add(&req, D, &eff.provider, (encoded.body.len(), 0));
        lines.push(EncodedLine::new(custom_id, encoded));
    }
    let request = wire::encode_create(&lines)?;
    let count = lines.len();
    drop(lines);
    let batch_id = Uuid::now_v7();
    let now = state.clock.now();
    // The requests as a file's demand, which is what a batch's hold is worked out from; a
    // Message Batch has no file, so this one is never stored.
    let asked = FileRow {
        id: batch_id,
        org_id: caller.org_id,
        project_id: caller.project_id,
        api_key_id: caller.key_id,
        user_id: caller.user_id,
        service_account_id: caller.service_account_id,
        credential_id: target.credential.id.uuid(),
        provider: eff.provider.id().to_owned(),
        upstream_id: String::new(),
        purpose: "batch".to_owned(),
        filename: String::new(),
        bytes: i64::try_from(request.body.len()).unwrap_or(i64::MAX),
        lines: i32::try_from(count).unwrap_or(i32::MAX),
        endpoint: Some(MESSAGES_ENDPOINT.to_owned()),
        catalogue_model_id: Some(target.entry),
        model: Some(model.clone()),
        upstream_model: Some(eff.sent_model().to_owned()),
        called_model: Some(eff.model_id.clone()),
        demand: Some(demand.into_value()),
        created_at: now,
        expires_at: None,
    };
    let held = super::batch_limits::admit_batch(
        state,
        caller,
        (batch_id, now),
        (entry, eff, target.percent),
        &asked,
        &eff.provider,
    )
    .await?;
    drop(held_memory);
    let req_id = RequestId::from_uuid(batch_id).to_string();
    let answered = match call(state, &eff.provider, &target.credential, request).await {
        Ok(sent) => provider_batch(&sent).and_then(|b| Ok((stored_view(&b)?, b))),
        Err(e) => Err(e),
    };
    let (view, batch) = match answered {
        Ok(a) => a,
        Err(e) => {
            state.limits.release(state, &held, &req_id).await;
            return Err(e);
        }
    };
    let prices: Fields = kaeso_core::cost::at_share(&eff.fields, target.percent);
    let row = BatchRow {
        id: batch_id,
        org_id: caller.org_id,
        project_id: caller.project_id,
        api_key_id: caller.key_id,
        user_id: caller.user_id,
        service_account_id: caller.service_account_id,
        credential_id: target.credential.id.uuid(),
        provider: eff.provider.id().to_owned(),
        upstream_id: batch.id.clone(),
        input_file_id: None,
        output_file_id: None,
        error_file_id: None,
        endpoint: MESSAGES_ENDPOINT.to_owned(),
        catalogue_model_id: target.entry,
        model,
        upstream_model: eff.sent_model().to_owned(),
        called_model: Some(eff.model_id.clone()),
        prices: serde_json::to_value(&prices).ok(),
        metadata: None,
        status: batch.status.as_wire().to_owned(),
        view,
        created_at: now,
        accounted_at: None,
    };
    if let Err(e) = store::insert(&state.pg, &row).await {
        // A batch Kaeso can't keep track of would run unbilled; it is canceled instead.
        let _ = call(
            state,
            &eff.provider,
            &target.credential,
            wire::cancel_request(&batch.id),
        )
        .await;
        state.limits.release(state, &held, &req_id).await;
        return Err(store_error(e));
    }
    if row.status == ENDED {
        settle_later(state, &row, eff.provider.clone(), target.credential.clone());
    }
    Ok((row, served))
}

// ----- reading and settling a batch -----

async fn load(state: &AppState, caller: &Caller, id: &str) -> Result<BatchRow, KppError> {
    let parsed = parse_id(id).ok_or_else(|| not_found(id))?;
    store::get(&state.pg, caller.org_id, caller.project_id, parsed)
        .await
        .map_err(store_error)?
        .filter(|row| row.endpoint == MESSAGES_ENDPOINT)
        .ok_or_else(|| not_found(id))
}

/// Takes the provider's answer about the batch into its row, unless the row already has a later
/// one.
async fn take(state: &AppState, mut row: BatchRow, sent: &Sent) -> Result<BatchRow, KppError> {
    let batch = provider_batch(sent)?;
    let view = stored_view(&batch)?;
    let status = batch.status.as_wire().to_owned();
    if !store::update(
        &state.pg,
        row.id,
        (status.as_str(), &[ENDED][..]),
        &view,
        None,
        None,
    )
    .await
    .map_err(store_error)?
    {
        return current(state, row).await;
    }
    row.status = status;
    row.view = view;
    Ok(row)
}

/// Asks the provider how the batch stands, unless its results are recorded already.
async fn ask(
    state: &AppState,
    row: BatchRow,
) -> Result<(BatchRow, Option<(ProviderRef, Credential)>), KppError> {
    if row.accounted_at.is_some() {
        return Ok((row, None));
    }
    let (provider, credential) =
        reach(state, &caller_of(&row), &row.provider, row.credential_id).await?;
    let sent = call(
        state,
        &provider,
        &credential,
        wire::retrieve_request(&row.upstream_id),
    )
    .await?;
    let row = take(state, row, &sent).await?;
    Ok((row, Some((provider, credential))))
}

/// Asks the provider how the batch stands, and records its results once it has ended. The
/// `batches` job's.
pub(super) async fn refresh(state: &AppState, row: BatchRow) -> Result<BatchRow, KppError> {
    let (row, reached) = ask(state, row).await?;
    if let Some((provider, credential)) = reached
        && row.status == ENDED
        && row.accounted_at.is_none()
    {
        settle(state, &row, &provider, &credential).await?;
        return current(state, row).await;
    }
    Ok(row)
}

/// Asks the provider how the batch stands for an app, and starts recording its results once it
/// has ended, without making the app wait for them.
async fn refreshed(state: &AppState, row: BatchRow) -> Result<BatchRow, KppError> {
    let (row, reached) = ask(state, row).await?;
    if let Some((provider, credential)) = reached
        && row.status == ENDED
        && row.accounted_at.is_none()
    {
        settle_later(state, &row, provider, credential);
    }
    Ok(row)
}

fn settle_later(state: &AppState, row: &BatchRow, provider: ProviderRef, credential: Credential) {
    let task = state.clone();
    let row = row.clone();
    state.in_flight.finish(async move {
        if let Err(e) = settle(&task, &row, &provider, &credential).await {
            let e = pipeline::without_key_fragments(e);
            tracing::warn!(error = %e.message, "cannot record a Message Batch's results");
        }
    });
}

fn result_ctx(provider: &ProviderRef) -> EgressCtx {
    EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off)
        .with_provider(provider.id())
        .with_messages_profile(provider.messages())
}

type Chunks = BoxStream<'static, Result<Bytes, KppError>>;

/// The lines of a JSONL body as its chunks arrive, each at most `max` bytes long.
struct Lines {
    chunks: Chunks,
    buf: BytesMut,
    scanned: usize,
    max: usize,
    ended: bool,
}

impl Lines {
    fn new(chunks: Chunks, max: usize) -> Self {
        Lines {
            chunks,
            buf: BytesMut::new(),
            scanned: 0,
            max,
            ended: false,
        }
    }

    async fn next(&mut self) -> Option<Result<Bytes, KppError>> {
        loop {
            let found = self
                .buf
                .get(self.scanned..)
                .and_then(|rest| rest.iter().position(|b| *b == b'\n'));
            let end = found.map_or(self.buf.len(), |at| self.scanned + at);
            if end > self.max {
                self.fail();
                tracing::warn!(
                    max = self.max,
                    "a line of a batch's results is longer than a provider's answer may be"
                );
                return Some(Err(unreadable()));
            }
            if found.is_some() {
                let mut line = self.buf.split_to(end + 1).freeze();
                self.scanned = 0;
                line.truncate(end);
                if line.iter().all(u8::is_ascii_whitespace) {
                    continue;
                }
                return Some(Ok(line));
            }
            self.scanned = self.buf.len();
            if self.ended {
                self.scanned = 0;
                let line = self.buf.split().freeze();
                return (!line.iter().all(u8::is_ascii_whitespace)).then_some(Ok(line));
            }
            match self.chunks.next().await {
                Some(Ok(chunk)) => self.buf.extend_from_slice(&chunk),
                Some(Err(e)) => {
                    self.fail();
                    return Some(Err(e));
                }
                None => self.ended = true,
            }
        }
    }

    fn fail(&mut self) {
        self.ended = true;
        self.buf.clear();
        self.scanned = 0;
    }

    async fn whole(mut self) -> Result<Bytes, KppError> {
        while let Some(chunk) = self.chunks.next().await {
            self.buf.extend_from_slice(&chunk?);
            if self.buf.len() > self.max {
                return Err(unreadable());
            }
        }
        Ok(self.buf.freeze())
    }
}

/// The batch's results as the provider streams them, line by line; a batch's results can be far
/// larger than any one answer Kaeso reads whole.
async fn results_of(
    state: &AppState,
    provider: &ProviderRef,
    credential: &crate::services::credentials::Resolved,
    upstream_id: &str,
) -> Result<Lines, KppError> {
    let base = pipeline::base_url(state, provider).ok_or_else(|| {
        error(
            ErrorKind::ProviderError,
            500,
            "No base URL is configured for this provider.",
        )
    })?;
    let request = wire::results_request(upstream_id);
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
            request: Outgoing {
                method: request.method,
                path: request.path,
                headers: request.headers,
                body: Bytes::from(request.body),
            },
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
    Err(checked(&Sent {
        status: resp.status,
        headers: resp.headers,
        body,
    })
    .err()
    .unwrap_or_else(unreadable))
}

/// What one result recorded as a request says: `None` for a request that never ran.
struct Ran {
    custom_id: String,
    status: u16,
    usage: Option<Usage>,
    model: Option<String>,
}

fn ran(line: &[u8], provider: &ProviderRef) -> Result<Option<Ran>, KppError> {
    let result = wire::decode_result(line, &result_ctx(provider)).map_err(|e| {
        tracing::warn!(error = %e.message, "cannot read a line of a batch's results");
        unreadable()
    })?;
    let (status, usage, model) = match &result.outcome {
        BatchOutcome::Succeeded(reply) => match reply.as_ref() {
            Reply::Generate(r) => (200, Some(r.usage.clone()), Some(r.model.clone())),
            _ => (200, None, None),
        },
        BatchOutcome::Errored(e) => (dispatch::encode_error(D, e).status, None, None),
        _ => return Ok(None),
    };
    Ok(Some(Ran {
        custom_id: result.custom_id,
        status,
        usage,
        model,
    }))
}

/// Records each request of an ended batch that ran as a request at the batch price, and lets
/// the batch's hold go once all are. A request that was canceled or expired never reached the
/// model and is not recorded. `false` while another gateway records them, or when this one
/// stopped for shutdown; whoever comes next records only what is left.
async fn settle(
    state: &AppState,
    row: &BatchRow,
    provider: &ProviderRef,
    credential: &crate::services::credentials::Resolved,
) -> Result<bool, KppError> {
    let now = state.clock.now();
    if !store::lease_settling(&state.pg, row.id, now, now + SETTLING_LEASE)
        .await
        .map_err(store_error)?
    {
        return Ok(false);
    }
    match record(state, row, provider, credential).await {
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
            let _ = store::hold_settling(&state.pg, row.id, None).await;
            stopped
        }
    }
}

async fn record(
    state: &AppState,
    row: &BatchRow,
    provider: &ProviderRef,
    credential: &crate::services::credentials::Resolved,
) -> Result<bool, KppError> {
    let shutdown = state.in_flight.cut();
    let prices: Option<Fields> = row
        .prices
        .clone()
        .and_then(|p| serde_json::from_value(p).ok());
    let mut lines = results_of(state, provider, credential, &row.upstream_id).await?;
    let mut group = Vec::with_capacity(RECORDED_AT_ONCE);
    loop {
        let line = lines.next().await.transpose()?;
        if let Some(line) = line.clone() {
            let p = provider.clone();
            let len = line.len();
            if let Some(r) = pipeline::off_thread(len, move || ran(&line, &p)).await?? {
                group.push(r);
            }
        }
        if group.len() >= RECORDED_AT_ONCE || (line.is_none() && !group.is_empty()) {
            record_group(state, row, prices.as_ref(), std::mem::take(&mut group)).await?;
            if shutdown.is_cancelled() {
                return Ok(false);
            }
            store::hold_settling(&state.pg, row.id, Some(state.clock.now() + SETTLING_LEASE))
                .await
                .map_err(store_error)?;
        }
        if line.is_none() {
            return Ok(true);
        }
    }
}

async fn record_group(
    state: &AppState,
    row: &BatchRow,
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
        o.caller = Some(caller_of(row));
        o.ingress = D;
        o.egress = Some(D);
        o.kind = RequestKind::Generate;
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
        o.status = r.status;
        o.usage = r.usage;
        o.started_at = state.clock.now();
        o.upstream_request_id = Some(r.custom_id);
        state.sink.finish(state, o).await;
    }
    Ok(())
}

// ----- the other endpoints -----

async fn cancel(state: &AppState, caller: &Caller, id: &str) -> Result<BatchRow, KppError> {
    let row = load(state, caller, id).await?;
    let (provider, credential) = reach(state, caller, &row.provider, row.credential_id).await?;
    let sent = call(
        state,
        &provider,
        &credential,
        wire::cancel_request(&row.upstream_id),
    )
    .await?;
    let row = take(state, row, &sent).await?;
    if row.status == ENDED && row.accounted_at.is_none() {
        settle_later(state, &row, provider, credential);
    }
    Ok(row)
}

fn shown_result(line: &[u8], provider: &ProviderRef) -> Result<Vec<u8>, KppError> {
    let mut result = wire::decode_result(line, &result_ctx(provider)).map_err(|e| {
        tracing::warn!(error = %e.message, "cannot read a line of a batch's results");
        unreadable()
    })?;
    if let BatchOutcome::Errored(e) = &mut result.outcome {
        let mut clean = pipeline::without_key_fragments(e.as_ref().clone());
        if let Some(raw) = clean.raw.as_mut() {
            kaeso_core::secret::redact_json(raw);
        }
        **e = clean;
    }
    let mut out = wire::encode_result(
        &result,
        &EncodeCtx::new(RequestKind::Generate, StreamMode::Off),
    )?;
    out.push(b'\n');
    Ok(out)
}

/// The results, each line decoded and encoded again as it arrives. A line that can't be read
/// breaks the body off, since its status has gone out already.
async fn results(state: &AppState, caller: &Caller, id: &str) -> Result<Body, KppError> {
    let row = refreshed(state, load(state, caller, id).await?).await?;
    if row.status != ENDED {
        return Err(still_processing());
    }
    let (provider, credential) = reach(state, caller, &row.provider, row.credential_id).await?;
    let lines = results_of(state, &provider, &credential, &row.upstream_id).await?;
    let stream = futures::stream::unfold((lines, provider), |(mut lines, provider)| async move {
        let shown = match lines.next().await? {
            Ok(line) => {
                let p = provider.clone();
                pipeline::off_thread(line.len(), move || shown_result(&line, &p))
                    .await
                    .and_then(|r| r)
            }
            Err(e) => Err(e),
        };
        let item = shown.map(Bytes::from).map_err(|e| {
            lines.fail();
            std::io::Error::other(pipeline::without_key_fragments(e).message)
        });
        Some((item, (lines, provider)))
    });
    Ok(Body::from_stream(stream))
}

async fn delete(state: &AppState, caller: &Caller, id: &str) -> Result<Vec<u8>, KppError> {
    let row = load(state, caller, id).await?;
    let (provider, credential) = reach(state, caller, &row.provider, row.credential_id).await?;
    let mut row = if row.accounted_at.is_some() {
        row
    } else {
        let sent = call(
            state,
            &provider,
            &credential,
            wire::retrieve_request(&row.upstream_id),
        )
        .await?;
        take(state, row, &sent).await?
    };
    if row.status != ENDED {
        return Err(invalid(
            "message_batch_id",
            "This batch is still processing; cancel it, then delete it once it has ended.",
        ));
    }
    // Deleting a batch deletes its results at the provider, so they are recorded first.
    if row.accounted_at.is_none() && !settle(state, &row, &provider, &credential).await? {
        row = current(state, row).await?;
        if row.accounted_at.is_none() {
            return Err(error(
                ErrorKind::InvalidRequest,
                409,
                "Kaeso is still recording this batch's results; try again shortly.",
            ));
        }
    }
    let sent = call(
        state,
        &provider,
        &credential,
        wire::delete_request(&row.upstream_id),
    )
    .await?;
    // A batch the provider no longer has is deleted there already.
    if sent.status != 404 {
        wire::decode_deleted(checked(&sent)?).map_err(|e| {
            tracing::warn!(error = %e.message, "cannot read a provider's deleted Message Batch");
            unreadable()
        })?;
    }
    store::delete(&state.pg, row.org_id, row.project_id, row.id)
        .await
        .map_err(store_error)?;
    wire::encode_deleted(&DeletedBatch::new(public_id(row.id)))
}

fn cursor(param: &str, id: &str) -> Result<Uuid, KppError> {
    parse_id(id).ok_or_else(|| invalid(param, format!("`{param}` isn't a Message Batch id.")))
}

async fn list(state: &AppState, caller: &Caller, query: Option<&str>) -> Result<Vec<u8>, KppError> {
    let q = wire::decode_list_query(query.unwrap_or_default())?;
    let at = match (&q.after_id, &q.before_id) {
        (Some(id), _) => Cursor::After(cursor("after_id", id)?),
        (None, Some(id)) => Cursor::Before(cursor("before_id", id)?),
        (None, None) => Cursor::Newest,
    };
    let limit = usize::try_from(q.limit.unwrap_or(DEFAULT_PAGE)).unwrap_or(usize::MAX);
    let rows = store::list(
        &state.pg,
        caller.org_id,
        caller.project_id,
        true,
        at,
        i64::try_from(limit).unwrap_or(i64::MAX).saturating_add(1),
    )
    .await
    .map_err(store_error)?;
    let has_more = rows.len() > limit;
    // Newest first either way; past a `before_id` the page holds the batches closest to it.
    let skipped = match at {
        Cursor::Before(_) => rows.len().saturating_sub(limit),
        _ => 0,
    };
    let batches = rows
        .iter()
        .skip(skipped)
        .take(limit)
        .map(|row| shown(state, row))
        .collect::<Result<Vec<_>, _>>()?;
    wire::encode_batch_list(&BatchList::new(batches, has_more))
}

// ----- handlers -----

fn answer(content_type: &'static str, body: Result<Vec<u8>, KppError>) -> Response {
    match body {
        Ok(bytes) => {
            let mut resp = Response::new(Body::from(bytes));
            resp.headers_mut()
                .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
            resp
        }
        Err(e) => respond(D, &e, &Served::default()),
    }
}

fn batch_answer(state: &AppState, row: Result<BatchRow, KppError>) -> Response {
    answer(
        "application/json",
        row.and_then(|r| wire::encode_batch(&shown(state, &r)?)),
    )
}

pub(super) async fn create_batch(
    State(state): State<AppState>,
    ip: ClientIp,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let created = async {
        let c = caller(&state, &headers, ip).await?;
        create(&state, &c, &headers, body).await
    }
    .await;
    match created {
        Ok((row, served)) => {
            let mut resp = batch_answer(&state, Ok(row));
            stamp(&mut resp, &served);
            resp
        }
        Err(e) => respond(D, &e, &Served::default()),
    }
}

pub(super) async fn list_batches(
    State(state): State<AppState>,
    ip: ClientIp,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Response {
    let body = async {
        let c = caller(&state, &headers, ip).await?;
        list(&state, &c, uri.query()).await
    }
    .await;
    answer("application/json", body)
}

pub(super) async fn get_batch(
    State(state): State<AppState>,
    ip: ClientIp,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Response {
    let id = batch_id(&uri);
    let row = async {
        let c = caller(&state, &headers, ip).await?;
        refreshed(&state, load(&state, &c, &id).await?).await
    }
    .await;
    batch_answer(&state, row)
}

pub(super) async fn delete_batch(
    State(state): State<AppState>,
    ip: ClientIp,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Response {
    let id = batch_id(&uri);
    let body = async {
        let c = caller(&state, &headers, ip).await?;
        delete(&state, &c, &id).await
    }
    .await;
    answer("application/json", body)
}

pub(super) async fn cancel_batch(
    State(state): State<AppState>,
    ip: ClientIp,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Response {
    let id = batch_id(&uri);
    let row = async {
        let c = caller(&state, &headers, ip).await?;
        cancel(&state, &c, &id).await
    }
    .await;
    batch_answer(&state, row)
}

pub(super) async fn batch_results(
    State(state): State<AppState>,
    ip: ClientIp,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Response {
    let id = batch_id(&uri);
    let body = async {
        let c = caller(&state, &headers, ip).await?;
        results(&state, &c, &id).await
    }
    .await;
    match body {
        Ok(body) => {
            let mut resp = Response::new(body);
            resp.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/x-jsonl"),
            );
            resp
        }
        Err(e) => respond(D, &e, &Served::default()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines_of(chunks: &[&str], max: usize) -> Lines {
        let chunks: Vec<Result<Bytes, KppError>> = chunks
            .iter()
            .map(|c| Ok(Bytes::from(c.to_string())))
            .collect();
        Lines::new(futures::stream::iter(chunks).boxed(), max)
    }

    async fn all(mut lines: Lines) -> Vec<Result<String, ErrorKind>> {
        let mut out = Vec::new();
        while let Some(line) = lines.next().await {
            out.push(
                line.map(|l| String::from_utf8(l.to_vec()).unwrap_or_default())
                    .map_err(|e| e.kind),
            );
        }
        out
    }

    #[tokio::test]
    async fn lines_come_whole_however_the_chunks_split_them() {
        let got = all(lines_of(
            &["{\"a\"", ":1}\n{\"b\":2}\r\n\n  \n{\"c\"", ":3}"],
            64,
        ))
        .await;
        assert_eq!(
            got,
            vec![
                Ok("{\"a\":1}".to_owned()),
                Ok("{\"b\":2}\r".to_owned()),
                Ok("{\"c\":3}".to_owned()),
            ]
        );
        assert!(all(lines_of(&["\n", " \n"], 64)).await.is_empty());
    }

    #[tokio::test]
    async fn a_line_longer_than_the_limit_ends_the_lines() {
        let got = all(lines_of(
            &["{\"a\":1}\n", "0123456789", "0123456789\n{}"],
            12,
        ))
        .await;
        assert_eq!(
            got,
            vec![Ok("{\"a\":1}".to_owned()), Err(ErrorKind::ProviderError)]
        );
    }

    #[tokio::test]
    async fn a_broken_stream_ends_the_lines_with_its_error() {
        let chunks: Vec<Result<Bytes, KppError>> = vec![
            Ok(Bytes::from_static(b"{\"a\":1}\n{\"b\"")),
            Err(KppError::provider("cut")),
            Ok(Bytes::from_static(b":2}\n")),
        ];
        let got = all(Lines::new(futures::stream::iter(chunks).boxed(), 64)).await;
        assert_eq!(
            got,
            vec![Ok("{\"a\":1}".to_owned()), Err(ErrorKind::ProviderError)]
        );
    }

    #[test]
    fn ids_are_kaesos_own() {
        let id = Uuid::now_v7();
        assert_eq!(parse_id(&public_id(id)), Some(id));
        for other in ["msgbatch_01HkcTjaV5uDC8jWR4ZsDV8d", "batch_x", "msgbatch_"] {
            assert_eq!(parse_id(other), None, "{other}");
        }
    }
}
