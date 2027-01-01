//! ElevenLabs' image generations for ElevenLabs-format apps: `POST /v1/flows/image` starts a
//! generation through the model pipeline, which keeps its provider, key and upstream id in
//! PostgreSQL under an id of Kaeso's own. `GET /v1/flows/image/{generation_id}` asks the
//! provider how it stands, and the first answer that it has ended bills it, once;
//! `GET /v1/flows/image` lists the project's generations as Kaeso last saw them.

use std::sync::Arc;

use axum::body::Body;
use axum::extract::{Extension, OriginalUri, Request, State};
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::Response;
use bytes::Bytes;
use futures::StreamExt;
use kaeso_codecs::elevenlabs::{
    Generation, GenerationStatus, decode_generation, decode_generation_query, encode_generation,
    encode_generation_list,
};
use kaeso_codecs::{EgressCtx, dispatch};
use kaeso_core::catalogue::{Effective, Fields};
use kaeso_core::cost::MediaUnits;
use kaeso_core::id::{CredentialId, ImageGenerationId, OrgId, ProjectId, RequestId};
use kaeso_core::provider::AuthStyle;
use kaeso_core::providers::ProviderRef;
use kaeso_kpp::{DialectId, ErrorKind, KppError, RequestKind, StreamMode};
use kaeso_store::pg::image_generations::{
    self as store, ImageGenerationFilter, ImageGenerationRow, ImageGenerationState,
};
use kaeso_upstream::{Call, Outgoing, ResponseBody, Timeouts};
use url::Url;

use super::errors::{Served, error, respond, unkept};
use super::hooks::{Caller, GaveUp, GenerationCall};
use super::pipeline::{self, Incoming, Recording};
use crate::http::client_ip::ClientIp;
use crate::services::credentials::Resolved;
use crate::state::AppState;
use crate::telemetry::Said;

const D: DialectId = DialectId::ElevenLabs;

/// The generation an image provider just started, and what started it.
pub(super) struct Started<'a> {
    pub caller: &'a Caller,
    pub entry: uuid::Uuid,
    pub eff: &'a Effective,
    pub credential: CredentialId,
    pub dialect: DialectId,
    pub app: &'a kaeso_kpp::Request,
}

// Only ElevenLabs makes an image as a generation an app asks about later; other providers
// answer with the image itself.
pub(super) fn not_elevenlabs(eff: &Effective) -> KppError {
    KppError::unsupported(
        "image_generations",
        format!(
            "`flows.image` takes only ElevenLabs models; send {} models to `/v1/images/generations`.",
            eff.provider.name()
        ),
    )
    .with_status(400)
    .with_param("model_id")
}

fn refuse(err: &KppError) -> Response {
    respond(D, err, &Served::default())
}

fn answer(body: Result<Vec<u8>, KppError>) -> Response {
    match body {
        Ok(bytes) => {
            let mut resp = Response::new(Body::from(bytes));
            resp.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/json"),
            );
            resp
        }
        Err(e) => refuse(&e),
    }
}

fn not_found(id: &str) -> KppError {
    error(
        ErrorKind::NotFound,
        404,
        format!("No image generation `{id}` belongs to this project."),
    )
    .with_param("generation_id")
}

fn unavailable() -> KppError {
    super::errors::unavailable(
        "Kaeso cannot read its image generations right now; try again shortly.",
    )
}

fn status_of(row: &ImageGenerationRow) -> GenerationStatus {
    GenerationStatus::from_wire(&row.status).unwrap_or(GenerationStatus::Pending)
}

/// The generation as the app sees it: under Kaeso's id, with the link Kaeso last got.
fn app_view(row: &ImageGenerationRow) -> Generation {
    let mut g = Generation::new(
        ImageGenerationId::from_uuid(row.id).to_string(),
        status_of(row),
    );
    g.content_url.clone_from(&row.content_url);
    g.content_mime_type.clone_from(&row.content_mime_type);
    g.failure_reason.clone_from(&row.failure_reason);
    g.error_message = row
        .error_message
        .as_deref()
        .map(kaeso_core::secret::redact_tokens);
    g
}

fn state_of(g: &Generation, completed_at: Option<time::OffsetDateTime>) -> ImageGenerationState {
    ImageGenerationState {
        status: g.status.as_wire().to_owned(),
        content_url: g.content_url.clone(),
        content_mime_type: g.content_mime_type.clone(),
        failure_reason: g.failure_reason.clone(),
        error_message: g
            .error_message
            .as_deref()
            .map(kaeso_core::secret::redact_tokens),
        completed_at: g.status.is_done().then_some(completed_at).flatten(),
    }
}

/// Keeps the generation the provider started under an id of Kaeso's own, and answers with it
/// as the app sees it.
pub(super) async fn register(
    state: &AppState,
    rec: &mut Recording,
    s: &Started<'_>,
    started: Generation,
) -> Result<Vec<u8>, KppError> {
    let kaeso_kpp::Request::Image(app) = s.app else {
        return Err(KppError::provider(
            "An image generation started for another kind of request.",
        ));
    };
    let now = state.clock.now();
    let id = ImageGenerationId::new();
    let asked = super::media::units_of_request(app);
    let upstream = state_of(&started, Some(now));
    let row = ImageGenerationRow {
        id: id.uuid(),
        org_id: s.caller.org_id,
        project_id: s.caller.project_id,
        api_key_id: s.caller.key_id,
        user_id: s.caller.user_id,
        service_account_id: s.caller.service_account_id,
        provider: s.eff.provider.id().to_owned(),
        credential_id: s.credential.uuid(),
        catalogue_model_id: Some(s.entry),
        model: app.model.clone(),
        upstream_model: s.eff.model_id.clone(),
        dialect: s.dialect.as_str().to_owned(),
        upstream_id: started.id.clone(),
        request_id: rec.outcome().request_id.uuid(),
        params: serde_json::to_value(&asked).unwrap_or_default(),
        prices: serde_json::to_value(&s.eff.fields).ok(),
        price_origin: serde_json::to_value(&s.eff.price).ok(),
        status: upstream.status,
        content_url: upstream.content_url,
        content_mime_type: upstream.content_mime_type,
        failure_reason: upstream.failure_reason,
        error_message: upstream.error_message,
        units: None,
        cost: None,
        created_at: rec.outcome().started_at,
        completed_at: upstream.completed_at,
        accounted_at: None,
        tags: rec.outcome().tags.clone(),
        user_agent: rec.outcome().user_agent.clone(),
        alias: rec.outcome().alias.clone(),
        line: rec.outcome().line.clone(),
    };
    store::insert(&state.pg, &row).await.map_err(|e| {
        tracing::error!(error = %e, "cannot keep a started image generation");
        unkept("Kaeso started the image but cannot keep track of it; sending the request again starts, and costs, another one.")
    })?;
    let row = if started.status.is_done() {
        // The next look at it settles it.
        Box::pin(settle(state, row.clone(), &started))
            .await
            .unwrap_or(row)
    } else {
        row
    };
    rec.outcome().job_billed = row.accounted_at.is_some();
    // ElevenLabs documents the create call's answer as always `pending`, whatever follows.
    encode_generation(&Generation::new(
        ImageGenerationId::from_uuid(row.id).to_string(),
        GenerationStatus::Pending,
    ))
}

/// `POST /v1/flows/image`.
pub(super) async fn create(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
    ip: ClientIp,
    req: Request,
) -> Response {
    let (parts, body) = req.into_parts();
    let max_body = state.config.body_limits.images.as_usize();
    pipeline::serve(
        state,
        Incoming {
            http1: false,
            ingress: D,
            kind: RequestKind::Image,
            headers: parts.headers,
            body,
            request_id,
            client_ip: ip.0,
            caller: None,
            source: super::hooks::Source::Api,
            stream_only: false,
            max_body,
            alias: None,
            gemini: None,
            image: None,
            transcription: None,
            elevenlabs: None,
            video: None,
            generation: Some(GenerationCall::Create),
            eval_run: None,
            classifying: None,
        },
    )
    .await
}

// An id that isn't Kaeso's or belongs to another project is answered the same way, so ids
// never tell whether a generation exists elsewhere.
async fn load(state: &AppState, caller: &Caller, id: &str) -> Result<ImageGenerationRow, KppError> {
    let parsed: ImageGenerationId = id.parse().map_err(|_| not_found(id))?;
    let row = store::get(&state.pg, caller.org_id, caller.project_id, parsed.uuid())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "cannot load an image generation");
            unavailable()
        })?
        .ok_or_else(|| not_found(id))?;
    if !super::listing::ModelAccess::of(caller, state)
        .await?
        .allows(row.catalogue_model_id)
    {
        return Err(not_found(id));
    }
    Ok(row)
}

fn generation_id(uri: &axum::http::Uri) -> String {
    uri.path()
        .strip_prefix("/v1/flows/image/")
        .unwrap_or_default()
        .to_owned()
}

/// `GET /v1/flows/image/{generation_id}`: the generation, after asking its provider how it
/// stands, with a fresh link once it is completed.
pub(super) async fn retrieve(
    State(state): State<AppState>,
    ip: ClientIp,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Response {
    let id = generation_id(&uri);
    let found = async {
        let key = super::auth::authenticate(&state, &headers, ip.0).await?;
        let caller = pipeline::key_caller(&key);
        let row = load(&state, &caller, &id).await?;
        let row = refresh(&state, Some(&caller), row).await?;
        encode_generation(&app_view(&row))
    }
    .await;
    answer(found)
}

/// `GET /v1/flows/image`: the project's generations, newest first, as Kaeso last saw them,
/// without asking providers.
pub(super) async fn list(
    State(state): State<AppState>,
    ip: ClientIp,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Response {
    let listed = async {
        let key = super::auth::authenticate(&state, &headers, ip.0).await?;
        let caller = pipeline::key_caller(&key);
        let q = decode_generation_query(uri.query().unwrap_or(""))?;
        let before = match &q.cursor {
            Some(c) => Some(
                load(&state, &caller, c)
                    .await
                    .map_err(|e| {
                        if e.status == Some(404) {
                            error(
                                ErrorKind::InvalidRequest,
                                400,
                                format!(
                                    "`cursor` names no image generation of this project: `{c}`."
                                ),
                            )
                            .with_param("cursor")
                        } else {
                            e
                        }
                    })?
                    .id,
            ),
            None => None,
        };
        let mut filter = ImageGenerationFilter {
            before,
            status: q.status.map(|s| s.as_wire().to_owned()),
            model: q.model_id.clone(),
        };
        let size = usize::try_from(q.page_size).unwrap_or(usize::MAX);
        let models = super::listing::ModelAccess::of(&caller, &state).await?;
        let mut rows = Vec::with_capacity(size + 1);
        loop {
            let page = store::list(
                &state.pg,
                caller.org_id,
                caller.project_id,
                &filter,
                i64::from(q.page_size) + 1,
            )
            .await
            .map_err(|e| {
                tracing::error!(error = %e, "cannot list image generations");
                unavailable()
            })?;
            let full = page.len() > size;
            filter.before = page.last().map(|r| r.id);
            rows.extend(
                page.into_iter()
                    .filter(|r| models.allows(r.catalogue_model_id)),
            );
            if !full || rows.len() > size {
                break;
            }
        }
        let has_more = rows.len() > size;
        let page: Vec<Generation> = rows.iter().take(size).map(app_view).collect();
        let next = has_more
            .then(|| page.last().map(|g| g.id.clone()))
            .flatten();
        encode_generation_list(&page, next.as_deref(), has_more)
    }
    .await;
    answer(listed)
}

/// Where and how a generation's provider is reached: with the key that started it.
struct Reached {
    provider: ProviderRef,
    credential: Arc<Resolved>,
    base: Url,
    auth: Option<AuthStyle>,
    dialect: DialectId,
}

fn replaced_key() -> KppError {
    error(
        ErrorKind::InvalidRequest,
        409,
        "The provider key that started this image was replaced, so Kaeso can't reach it.",
    )
    .with_param("generation_id")
    .with_retry(kaeso_kpp::Retry::Futile)
}

// An app asking about a generation spends the provider's quota with the org's key, so it counts
// against the key's request rates; Kaeso asking on its own behalf (`caller` none) doesn't.
async fn reach(
    state: &AppState,
    caller: Option<&Caller>,
    row: &ImageGenerationRow,
) -> Result<Reached, KppError> {
    if let Some(caller) = caller {
        pipeline::admit_follow_up(
            state,
            caller,
            kaeso_core::limits::Target {
                model: row.catalogue_model_id,
                model_id: &row.upstream_model,
                provider: &row.provider,
            },
        )
        .await?;
    }
    let dialect: DialectId = row.dialect.parse().map_err(|_| unavailable())?;
    let provider = match kaeso_core::provider::provider(&row.provider) {
        Some(p) => ProviderRef::from(p),
        None => super::listing::project_models(
            state,
            row.project_id,
            row.api_key_id,
            row.service_account_id,
        )
        .await?
        .providers
        .get(&row.provider)
        .ok_or_else(unavailable)?,
    };
    let egress = super::media::egress_of(&provider, RequestKind::Image, &row.upstream_model)
        .ok_or_else(|| {
            error(
                ErrorKind::ProviderError,
                502,
                format!("{} no longer serves this image's model.", provider.name()),
            )
        })?;
    let credential = crate::services::credentials::for_provider(
        state,
        OrgId::from_uuid(row.org_id),
        ProjectId::from_uuid(row.project_id),
        &provider,
    )
    .await
    .map_err(|e| {
        tracing::warn!(error = %e, "cannot load the provider key of an image generation");
        replaced_key()
    })?;
    if credential.id.uuid() != row.credential_id {
        return Err(replaced_key());
    }
    let base = pipeline::base_url(state, &provider)
        .cloned()
        .ok_or_else(|| {
            error(
                ErrorKind::ProviderError,
                500,
                "No base URL is configured for this provider.",
            )
        })?;
    let base = if egress.from_root {
        super::media::host_root(&base)
    } else {
        base
    };
    let auth = egress.auth.or_else(|| provider.auth());
    Ok(Reached {
        provider,
        credential,
        base,
        auth,
        dialect,
    })
}

async fn poll(
    state: &AppState,
    up: &Reached,
    row: &ImageGenerationRow,
) -> Result<Generation, KppError> {
    let ctx =
        EgressCtx::for_kind(RequestKind::Image, StreamMode::Off).with_provider(up.provider.id());
    let req = dispatch::encode_task_poll(up.dialect, &row.upstream_id, &ctx)?;
    let u = &state.config.upstream;
    let resp = state
        .upstream
        .send(Call {
            base_url: &up.base,
            auth: up.auth,
            guard: pipeline::guard_for(&up.provider),
            credential: &up.credential.secret,
            sigv4: None,
            request: Outgoing::from(req),
            stream: false,
            timeouts: Timeouts {
                request: u.request_timeout,
                first_byte: u.first_byte_timeout,
                idle: u.stream_idle_timeout,
            },
            max_body: state.config.body_limits.provider_response.as_usize(),
        })
        .await
        .map_err(|e| pipeline::upstream_error_from(&e, &up.provider))?;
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
    decode_generation(resp.status, &resp.headers, &body).map_err(pipeline::without_key_fragments)
}

/// The generation after asking its provider, for one that hasn't failed: a running one may
/// have ended, and a completed one gets a fresh link, since ElevenLabs' links last about an
/// hour. Asking is best effort: when the provider can't answer, the app gets the generation
/// as Kaeso last saw it.
async fn refresh(
    state: &AppState,
    caller: Option<&Caller>,
    row: ImageGenerationRow,
) -> Result<ImageGenerationRow, KppError> {
    if status_of(&row) == GenerationStatus::Failed && row.accounted_at.is_some() {
        return Ok(row);
    }
    if let Err(e) = store::checked(&state.pg, row.org_id, row.id, state.clock.now()).await {
        tracing::warn!(error = %e, "cannot note when Kaeso asked about an image generation");
    }
    let seen = match reach(state, caller, &row).await {
        Ok(up) => match poll(state, &up, &row).await {
            Ok(g) => g,
            Err(e) => {
                tracing::warn!(provider = %row.provider, kind = e.kind.as_str(), error = %Said(&e.message), "a provider did not say how an image generation stands");
                return Ok(row);
            }
        },
        Err(e) if matches!(e.status, Some(409 | 429)) => return Err(e),
        Err(e) => {
            tracing::warn!(provider = %row.provider, error = %Said(&e.message), "cannot reach an image generation's provider");
            return Ok(row);
        }
    };
    if status_of(&row) == GenerationStatus::Completed
        && seen.status != GenerationStatus::Completed
        && row.accounted_at.is_some()
    {
        return Ok(row);
    }
    // The generation is marked billed before it is charged, so both happen also when the app leaves.
    let task = state.clone();
    state
        .in_flight
        .through(async move { settle(&task, row, &seen).await })
        .await
        .unwrap_or_else(|| Err(pipeline::shutting_down()))
}

/// Writes what the provider said; the first request to see the generation end bills it.
async fn settle(
    state: &AppState,
    mut row: ImageGenerationRow,
    seen: &Generation,
) -> Result<ImageGenerationRow, KppError> {
    let now = state.clock.now();
    let failed_store = |e: kaeso_store::StoreError| {
        tracing::error!(error = %e, "cannot keep an image generation's progress");
        unavailable()
    };
    let next = state_of(seen, Some(row.completed_at.unwrap_or(now)));
    store::update(&state.pg, row.org_id, row.id, &next)
        .await
        .map_err(failed_store)?;
    row.status.clone_from(&next.status);
    row.content_url = next.content_url;
    row.content_mime_type = next.content_mime_type;
    row.failure_reason = next.failure_reason;
    row.error_message = next.error_message;
    row.completed_at = row.completed_at.or(next.completed_at);
    if !seen.status.is_done() || row.accounted_at.is_some() {
        return Ok(row);
    }
    let completed = seen.status == GenerationStatus::Completed;
    let mut units = serde_json::from_value::<MediaUnits>(row.params.clone()).unwrap_or_default();
    units.output_images = u64::from(completed);
    let prices = crate::services::catalogue::stored_prices(row.prices.as_ref());
    let cost = completed
        .then(|| {
            prices.as_ref().map(|p| {
                kaeso_core::cost::cost_with_media(&kaeso_kpp::Usage::default(), p, Some(&units))
            })
        })
        .flatten();
    let won = store::account(
        &state.pg,
        row.org_id,
        row.id,
        serde_json::to_value(&units).ok().as_ref(),
        cost,
        now,
    )
    .await
    .map_err(failed_store)?;
    if won {
        if completed {
            record_completion(state, &row, units.clone(), prices).await;
        }
        super::media::release_hold(state, row.request_id).await;
        row.units = serde_json::to_value(&units).ok();
        row.cost = cost;
        row.accounted_at = Some(now);
    }
    Ok(row)
}

/// Asks ElevenLabs about started generations that nobody has billed yet, so one its app never
/// asks about again is billed when it ends, and renews what the running ones hold of their
/// budgets; a day after a generation started it ends, billed or not. Returns how many it billed
/// or ended and how many still run.
pub(crate) async fn look_after(
    state: &AppState,
) -> Result<(usize, usize), kaeso_store::StoreError> {
    use super::media::{ASK_TIMEOUT, ASKED_AT_ONCE, ASKED_PER_RUN};
    use futures::stream::{self, StreamExt as _};
    let given_up = super::media::given_up_before(state);
    super::media::renew_holds(state, store::unsettled_requests(&state.pg, given_up).await?).await;
    let rows = store::unsettled(
        &state.pg,
        given_up,
        super::media::asked_again(state),
        ASKED_PER_RUN,
    )
    .await?;
    let billed: Vec<bool> = stream::iter(rows)
        .map(|row| async move {
            matches!(
                tokio::time::timeout(ASK_TIMEOUT, refresh(state, None, row)).await,
                Ok(Ok(row)) if row.accounted_at.is_some()
            )
        })
        .buffer_unordered(ASKED_AT_ONCE)
        .collect()
        .await;
    let done = billed.iter().filter(|b| **b).count();
    let ended = end_overdue(state, given_up).await?;
    Ok((done + ended, billed.len() - done))
}

/// Ends the generations nobody billed a day after they started, also those an earlier release
/// gave up on: ElevenLabs is asked once more, a generation it reports ended is billed as usual,
/// and one it still makes, or can't be asked about, ends as failed. Returns how many it ended.
async fn end_overdue(
    state: &AppState,
    given_up: time::OffsetDateTime,
) -> Result<usize, kaeso_store::StoreError> {
    use super::media::{ASK_TIMEOUT, ASKED_AT_ONCE, ASKED_PER_RUN};
    use futures::stream::{self, StreamExt as _};
    let rows = store::overdue(&state.pg, given_up, ASKED_PER_RUN).await?;
    let ended: Vec<bool> = stream::iter(rows)
        .map(|row| async move {
            let heard = tokio::time::timeout(ASK_TIMEOUT, last_word(state, &row))
                .await
                .ok()
                .flatten();
            match heard {
                Some(seen) if seen.status.is_done() => Box::pin(settle(state, row, &seen))
                    .await
                    .is_ok_and(|row| row.accounted_at.is_some()),
                Some(_) => give_up(state, &row, GaveUp::StillRunning).await,
                None => give_up(state, &row, GaveUp::Unasked).await,
            }
        })
        .buffer_unordered(ASKED_AT_ONCE)
        .collect()
        .await;
    Ok(ended.iter().filter(|e| **e).count())
}

// How ElevenLabs says the generation stands; `None` when it can't be asked.
async fn last_word(state: &AppState, row: &ImageGenerationRow) -> Option<Generation> {
    let up = reach(state, None, row).await.ok()?;
    match poll(state, &up, row).await {
        Ok(seen) => Some(seen),
        Err(e) => {
            tracing::warn!(provider = %row.provider, kind = e.kind.as_str(), error = %Said(&e.message), "a provider did not say how an image generation stands");
            None
        }
    }
}

// Ends a generation that never ended as failed, with ElevenLabs' own reason for one that took
// too long. ElevenLabs bills an image once it is made, so one still being made cost nothing; one
// whose provider couldn't be asked may have, so its cost is unknown and it keeps no units.
async fn give_up(state: &AppState, row: &ImageGenerationRow, gave_up: GaveUp) -> bool {
    let now = state.clock.now();
    let message = match gave_up {
        GaveUp::StillRunning => {
            "Kaeso stopped waiting a day after the image started; ElevenLabs never finished it."
        }
        GaveUp::Unasked => {
            "Kaeso stopped waiting a day after the image started; it couldn't ask ElevenLabs."
        }
    };
    let units = (gave_up == GaveUp::StillRunning)
        .then(|| {
            let mut units =
                serde_json::from_value::<MediaUnits>(row.params.clone()).unwrap_or_default();
            units.output_images = 0;
            serde_json::to_value(&units).ok()
        })
        .flatten();
    let won = match store::expire(
        &state.pg,
        row.org_id,
        row.id,
        "timeout",
        message,
        units.as_ref(),
        now,
    )
    .await
    {
        Ok(won) => won,
        Err(e) => {
            tracing::error!(error = %e, "cannot end an image generation that never ended");
            return false;
        }
    };
    if won {
        metrics::counter!(crate::metrics::MEDIA_JOBS_GIVEN_UP, "kind" => "image").increment(1);
        tracing::warn!(generation_id = %row.id, heard = gave_up == GaveUp::StillRunning, "an image generation that never ended is ended as failed a day after it started");
        let mut o = ended(state, row);
        o.status = 504;
        o.error_kind = Some(ErrorKind::Timeout.as_str().to_owned());
        o.error_message = Some(message.to_owned());
        o.generation = Some(GenerationCall::Expired(gave_up));
        state.sink.finish(state, o).await;
        super::media::release_hold(state, row.request_id).await;
    }
    won
}

async fn record_completion(
    state: &AppState,
    row: &ImageGenerationRow,
    units: MediaUnits,
    prices: Option<Fields>,
) {
    let mut o = ended(state, row);
    o.prices = prices;
    o.price_origin = crate::services::catalogue::stored_origin(row.price_origin.as_ref());
    o.status = 200;
    o.media = Some(units);
    o.generation = Some(GenerationCall::Completed);
    state.sink.finish(state, o).await;
}

// The outcome of a generation's end, logged under the request that started it and billed to its
// budget period.
fn ended(state: &AppState, row: &ImageGenerationRow) -> super::hooks::Outcome {
    let mut o = pipeline::blank_outcome(RequestId::new());
    o.caller = Some(Caller {
        org_id: row.org_id,
        project_id: row.project_id,
        key_id: row.api_key_id,
        user_id: row.user_id,
        service_account_id: row.service_account_id,
    });
    o.ingress = D;
    o.kind = RequestKind::Image;
    o.egress = row.dialect.parse().ok();
    match kaeso_core::provider::provider(&row.provider) {
        Some(p) => o.provider = Some(p.id),
        None => {
            o.provider = Some(kaeso_core::providers::METRIC_LABEL);
            o.custom_provider = Some(row.provider.clone());
        }
    }
    o.requested_model = Some(row.model.clone());
    o.tags.clone_from(&row.tags);
    o.user_agent.clone_from(&row.user_agent);
    o.alias.clone_from(&row.alias);
    o.line.clone_from(&row.line);
    o.credential_id = Some(row.credential_id);
    o.catalogue_model_id = row.catalogue_model_id;
    o.model_id = Some(row.upstream_model.clone());
    o.response_model = Some(row.upstream_model.clone());
    o.started_at = state.clock.now();
    o.budget_at = Some(row.created_at);
    o.upstream_request_id = Some(row.upstream_id.clone());
    o
}
