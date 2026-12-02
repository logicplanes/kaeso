//! Anthropic's Message Batches API (`/v1/messages/batches`) for a project, at providers that run
//! it (https://platform.claude.com/docs/en/build-with-claude/batch-processing).
//!
//! Every request of a batch is decoded and checked as `/v1/messages` checks a live one, and sent
//! on encoded again with its model as the provider names it. A batch gets a Kaeso id and answers
//! only to keys of the project that made it. Limits and budgets are held as for a batch in
//! OpenAI's format, and when it ends each result is recorded as a request at the batch price.

use axum::body::Body;
use axum::extract::{OriginalUri, State};
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::Response;
use bytes::Bytes;
use kaeso_codecs::anthropic_messages::batches::{
    self as wire, BatchList, BatchOutcome, BatchResult, EncodedLine, MessageBatch,
};
use kaeso_codecs::{EgressCtx, EncodeCtx, EncodedRequest, dispatch};
use kaeso_core::catalogue::resolve::Resolved;
use kaeso_core::catalogue::{Effective, Fields, capability};
use kaeso_core::id::{OrgId, ProjectId, RequestId};
use kaeso_core::provider::AuthMethod;
use kaeso_core::providers::ProviderRef;
use kaeso_kpp::{DialectId, ErrorKind, KppError, Reply, Request, RequestKind, StreamMode};
use kaeso_store::pg::batches::{self as store, BatchRow, FileRow, MESSAGES_ENDPOINT};
use serde_json::Value;
use uuid::Uuid;

use super::batches::{Sent, caller, caller_of, reach, send, store_error, translating_busy};
use super::errors::{Served, error, respond};
use super::hooks::Caller;
use super::pipeline;
use crate::http::client_ip::ClientIp;
use crate::state::AppState;

const D: DialectId = DialectId::AnthropicMessages;
const ID_PREFIX: &str = "msgbatch_";
const DEFAULT_PAGE: u32 = 20;

/// The `processing_status` of a batch the provider is done with.
pub(super) const ENDED: &str = "ended";

type Credential = std::sync::Arc<crate::services::credentials::Resolved>;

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
    let param = "requests.0.params.model";
    let unknown = || {
        error(
            ErrorKind::NotFound,
            404,
            format!("No model `{model}` is available to this key."),
        )
        .with_param(param)
    };
    let entry = match models.catalogue.resolve(model) {
        Ok(Resolved::Model(entry, _)) => entry,
        Ok(Resolved::Alias(_)) => {
            return Err(invalid(
                param,
                format!("`{model}` is an alias; a batch names one model."),
            ));
        }
        Err(_) => return Err(unknown()),
    };
    if !models
        .access(caller.key_id, caller.user_id, caller.service_account_id)
        .allows(entry.id)
    {
        return Err(unknown());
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

fn at_request(i: usize, mut e: KppError) -> KppError {
    e.param = Some(match e.param.take() {
        Some(p) => format!("requests.{i}.params.{p}"),
        None => format!("requests.{i}.params"),
    });
    e
}

/// Encodes one request for the provider as `/v1/messages` encodes a live one: the model's
/// capabilities are checked, and the model is written as the provider names it.
fn encode_line(i: usize, mut req: Request, eff: &Effective) -> Result<EncodedRequest, KppError> {
    let plan =
        capability::prepare(&mut req, D, eff).map_err(|u| at_request(i, pipeline::refused(u)))?;
    if plan.dialect != D {
        return Err(invalid(
            format!("requests.{i}.params.model"),
            "This model isn't served in Anthropic's format; Kaeso doesn't translate batches yet.",
        ));
    }
    let app_req = req.clone();
    if let Request::Generate(g) = &mut req {
        eff.sent_model().clone_into(&mut g.model);
    }
    let mut ectx = pipeline::egress_ctx(
        &app_req,
        &eff.provider,
        D,
        &eff.model_id,
        pipeline::ModelFlags::of(&plan),
    );
    dispatch::encode_request(D, &req, &mut ectx).map_err(|e| at_request(i, e))
}

async fn create(
    state: &AppState,
    caller: &Caller,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<BatchRow, KppError> {
    let holder = caller
        .key_id
        .or(caller.user_id)
        .or(caller.service_account_id)
        .unwrap_or(caller.project_id);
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
    kaeso_codecs::limits::Checked::new(D, body)?;
    let requests = wire::decode_create(body, &pipeline::header_list(headers))?;
    let model = match requests.first().map(|r| &r.request) {
        Some(Request::Generate(g)) => g.model.clone(),
        _ => return Err(invalid("requests", "`requests` holds no Messages request.")),
    };
    if let Some(i) = requests
        .iter()
        .position(|r| !matches!(&r.request, Request::Generate(g) if g.model == model))
    {
        return Err(invalid(
            format!("requests.{i}.params.model"),
            format!(
                "Request {i} names another model than the first, `{model}`; a batch runs one model."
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
    let mut lines = Vec::with_capacity(requests.len());
    let mut demand_lines = Vec::with_capacity(requests.len());
    for (i, r) in requests.into_iter().enumerate() {
        let encoded = encode_line(i, r.request, eff)?;
        let mut demand_line = Vec::with_capacity(encoded.body.len() + 9);
        demand_line.extend_from_slice(b"{\"body\":");
        demand_line.extend_from_slice(&encoded.body);
        demand_line.push(b'}');
        demand_lines.push(demand_line);
        lines.push(EncodedLine::new(r.custom_id, encoded));
    }
    pipeline::admit_follow_up(
        state,
        caller,
        kaeso_core::limits::Target::new(target.entry, &eff.model_id, eff.provider.id()),
    )
    .await?;
    let request = wire::encode_create(&lines)?;
    let demand = super::batch_limits::summarize(
        state,
        caller,
        target.credential.id.uuid(),
        MESSAGES_ENDPOINT,
        &eff.provider,
        &demand_lines,
    )
    .await;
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
        lines: i32::try_from(lines.len()).unwrap_or(i32::MAX),
        endpoint: Some(MESSAGES_ENDPOINT.to_owned()),
        catalogue_model_id: Some(target.entry),
        model: Some(model.clone()),
        upstream_model: Some(eff.sent_model().to_owned()),
        called_model: Some(eff.model_id.clone()),
        demand: Some(demand),
        created_at: now,
        expires_at: None,
    };
    drop(demand_lines);
    drop(lines);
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
    store::insert(&state.pg, &row).await.map_err(store_error)?;
    if row.status == ENDED {
        account(state, &row, &eff.provider, &target.credential).await?;
    }
    Ok(row)
}

async fn load(state: &AppState, caller: &Caller, id: &str) -> Result<BatchRow, KppError> {
    let parsed = parse_id(id).ok_or_else(|| not_found(id))?;
    store::get(&state.pg, caller.org_id, caller.project_id, parsed)
        .await
        .map_err(store_error)?
        .filter(|row| row.endpoint == MESSAGES_ENDPOINT)
        .ok_or_else(|| not_found(id))
}

/// Takes the provider's answer about the batch into its row.
async fn take(state: &AppState, mut row: BatchRow, sent: &Sent) -> Result<BatchRow, KppError> {
    let batch = provider_batch(sent)?;
    let view = stored_view(&batch)?;
    let status = batch.status.as_wire().to_owned();
    store::update(&state.pg, row.id, &status, &view, None, None)
        .await
        .map_err(store_error)?;
    row.status = status;
    row.view = view;
    Ok(row)
}

/// Asks the provider how the batch stands, and records its usage once it ended.
pub(super) async fn refresh(state: &AppState, row: BatchRow) -> Result<BatchRow, KppError> {
    if row.accounted_at.is_some() {
        return Ok(row);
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
    if row.status == ENDED {
        account(state, &row, &provider, &credential).await?;
    }
    Ok(row)
}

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
    if row.status == ENDED {
        account(state, &row, &provider, &credential).await?;
    }
    Ok(row)
}

fn result_ctx(provider: &ProviderRef) -> EgressCtx {
    EgressCtx::for_kind(RequestKind::Generate, StreamMode::Off)
        .with_provider(provider.id())
        .with_messages_profile(provider.messages())
}

async fn provider_results(
    state: &AppState,
    row: &BatchRow,
    provider: &ProviderRef,
    credential: &crate::services::credentials::Resolved,
) -> Result<Vec<BatchResult>, KppError> {
    let sent = call(
        state,
        provider,
        credential,
        wire::results_request(&row.upstream_id),
    )
    .await?;
    let ctx = result_ctx(provider);
    checked(&sent)?
        .split(|b| *b == b'\n')
        .filter(|line| !line.iter().all(u8::is_ascii_whitespace))
        .map(|line| {
            wire::decode_result(line, &ctx).map_err(|e| {
                tracing::warn!(error = %e.message, "cannot read a line of a batch's results");
                unreadable()
            })
        })
        .collect()
}

/// Records each request of an ended batch that ran as a request at the batch price, once. A
/// request that was canceled or expired never reached the model and is not recorded.
async fn account(
    state: &AppState,
    row: &BatchRow,
    provider: &ProviderRef,
    credential: &crate::services::credentials::Resolved,
) -> Result<(), KppError> {
    let results = provider_results(state, row, provider, credential).await?;
    if !store::mark_accounted(&state.pg, row.id, state.clock.now())
        .await
        .map_err(store_error)?
    {
        return Ok(());
    }
    let prices: Option<Fields> = row
        .prices
        .clone()
        .and_then(|p| serde_json::from_value(p).ok());
    for result in results {
        let (status, usage, response_model) = match &result.outcome {
            BatchOutcome::Succeeded(reply) => match reply.as_ref() {
                Reply::Generate(r) => (200, Some(r.usage.clone()), Some(r.model.clone())),
                _ => (200, None, None),
            },
            BatchOutcome::Errored(e) => (dispatch::encode_error(D, e).status, None, None),
            _ => continue,
        };
        let mut o = pipeline::blank_outcome(RequestId::new());
        o.caller = Some(caller_of(row));
        o.ingress = D;
        o.egress = Some(D);
        o.kind = RequestKind::Generate;
        o.provider = provider.built_in().map(|p| p.id);
        o.requested_model = Some(row.model.clone());
        o.catalogue_model_id = Some(row.catalogue_model_id);
        // Counted under the model its entry called, as every other request is.
        o.model_id = Some(
            row.called_model
                .clone()
                .unwrap_or_else(|| row.upstream_model.clone()),
        );
        o.response_model = response_model;
        o.prices = prices.clone();
        o.status = status;
        o.usage = usage;
        o.started_at = state.clock.now();
        o.upstream_request_id = Some(result.custom_id);
        state.sink.finish(state, o).await;
    }
    super::batch_limits::release_batch(state, row).await;
    Ok(())
}

async fn results(state: &AppState, caller: &Caller, id: &str) -> Result<Vec<u8>, KppError> {
    let row = refresh(state, load(state, caller, id).await?).await?;
    if row.status != ENDED {
        return Err(invalid(
            "message_batch_id",
            "This batch is still processing; its results are ready once it has ended.",
        ));
    }
    let (provider, credential) = reach(state, caller, &row.provider, row.credential_id).await?;
    let ctx = EncodeCtx::new(RequestKind::Generate, StreamMode::Off);
    let mut out = Vec::new();
    for mut result in provider_results(state, &row, &provider, &credential).await? {
        if let BatchOutcome::Errored(e) = &mut result.outcome {
            let mut clean = pipeline::without_key_fragments(e.as_ref().clone());
            if let Some(raw) = clean.raw.as_mut() {
                kaeso_core::secret::redact_json(raw);
            }
            **e = clean;
        }
        out.extend_from_slice(&wire::encode_result(&result, &ctx)?);
        out.push(b'\n');
    }
    Ok(out)
}

async fn list(state: &AppState, caller: &Caller, query: Option<&str>) -> Result<Vec<u8>, KppError> {
    let q = wire::decode_list_query(query.unwrap_or_default())?;
    if q.before_id.is_some() {
        return Err(KppError::unsupported(
            "before_id",
            "Kaeso pages through Message Batches forward only; use `after_id`.",
        )
        .with_status(400)
        .with_param("before_id"));
    }
    let after = q
        .after_id
        .as_deref()
        .map(|id| {
            parse_id(id).ok_or_else(|| invalid("after_id", "`after_id` isn't a Message Batch id."))
        })
        .transpose()?;
    let limit = usize::try_from(q.limit.unwrap_or(DEFAULT_PAGE)).unwrap_or(usize::MAX);
    let rows = store::list(
        &state.pg,
        caller.org_id,
        caller.project_id,
        true,
        after,
        i64::try_from(limit).unwrap_or(i64::MAX).saturating_add(1),
    )
    .await
    .map_err(store_error)?;
    let has_more = rows.len() > limit;
    let batches = rows
        .iter()
        .take(limit)
        .map(|row| shown(state, row))
        .collect::<Result<Vec<_>, _>>()?;
    wire::encode_batch_list(&BatchList::new(batches, has_more))
}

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
    body: Bytes,
) -> Response {
    let row = async {
        let c = caller(&state, &headers, ip).await?;
        create(&state, &c, &headers, &body).await
    }
    .await;
    batch_answer(&state, row)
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
        refresh(&state, load(&state, &c, &id).await?).await
    }
    .await;
    batch_answer(&state, row)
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
    answer("application/x-jsonl", body)
}
