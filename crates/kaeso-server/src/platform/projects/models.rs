use std::collections::HashMap;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use kaeso_core::catalogue::prices::PriceSource;
use kaeso_core::catalogue::{self as core, Availability, Fields};
use kaeso_core::decimal_input::FieldsInput;
use kaeso_core::id::{CatalogueModelId, OrgId, ProjectId};
use kaeso_core::provider::ProviderId;
use kaeso_core::providers::{CustomProvider, OrgProviders, ProviderRef};
use kaeso_kpp::{ErrorKind, ModelInfo};
use kaeso_store::pg::catalogue::{self, EntryRow, NewEntry};
use kaeso_store::pg::prices::Schedules;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};

use super::{MODELS_ARCHIVED, ensure_active};
use crate::platform::access::Ctx;
use crate::platform::audit::Action;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::json::Body;
use crate::platform::keys::{Party, creator, creator_of};
use crate::platform::pagination::List;
use crate::platform::params::{Path, Query};
use crate::platform::precondition::{IfMatch, etag};
use crate::services::availability::{self, Unlisted};
use crate::services::catalogue as service;
use crate::services::credentials::ResolveError;
use crate::services::listed_values;
use crate::services::provider_detection;
use crate::state::AppState;
use crate::telemetry::Said;

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "A catalogue entry.")]
pub struct CatalogueModelView {
    #[doc = "Id."]
    pub id: CatalogueModelId,
    #[doc = "The provider."]
    #[schema(example = "anthropic")]
    pub provider: String,
    #[doc = "The provider's model id; apps call it by this name, `provider/model`\n\
        or an alias."]
    #[schema(example = "claude-sonnet-4-5")]
    pub model_id: String,
    #[doc = "Not in KPMR: every required field is an override."]
    pub custom: bool,
    #[doc = "Whether KPMR lists it. An unlisted entry keeps its last known values."]
    pub listed: bool,
    #[doc = "When KPMR stopped listing it."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub delisted_at: Option<OffsetDateTime>,
    #[doc = "Whether KPMR marks it deprecated."]
    pub deprecated: bool,
    #[doc = "For a model line such as `claude-opus-latest`: the model requests go to\n\
        now, whose values `effective` holds. See `/lines` for how it moves."]
    #[schema(example = "claude-opus-5-5")]
    pub line_target: Option<String>,
    #[doc = "Whether the provider serves it to the project's provider key, as the\n\
        last check or request found."]
    pub availability: AvailabilityState,
    #[doc = "When Kaeso last found out, by a check or a request; `null` while\n\
        `unchecked`."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub availability_checked_at: Option<OffsetDateTime>,
    #[doc = "The overridden fields. Its prices are the project's own price for the model in\n\
        force now (`/prices` holds them, with start times, percentages and history)."]
    pub overrides: Fields,
    #[doc = "The values in use: override, else KPMR's; prices the project's own, else\n\
        KPMR's."]
    pub effective: Fields,
    #[doc = "Where the prices in `effective` come from."]
    pub price_source: PriceSource,
    #[doc = "The dialect Kaeso sends to the provider; a decision-only model's is its decisions dialect, and an\n\
        image, video, speech or transcription model's the dialect of the provider's API for it."]
    #[schema(example = "anthropic_messages")]
    pub egress_dialect: String,
    #[doc = "Whether a route's `classify` step can use it."]
    pub labels_requests: bool,
    #[doc = "Aliases pointing at it."]
    pub aliases: Vec<String>,
    #[doc = "Who added it."]
    pub created_by: Party,
    #[doc = "Added."]
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[doc = "Last changed."]
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
    #[doc = "Goes up with every change, also when KPMR stops or starts listing\n\
        it. Send it as `If-Match: \"<revision>\"` to change or remove the entry only\n\
        if nothing changed it since."]
    #[schema(example = 1)]
    pub revision: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(description = "Whether the provider serves a model to the project's provider key.")]
pub enum AvailabilityState {
    #[doc = "The provider serves it."]
    Available,
    #[doc = "The provider answered that it does not serve it to this key: the model is\n\
        retired, or the key has no access. Model listings leave it out; requests\n\
        still go to the provider."]
    Unavailable,
    #[doc = "Not known yet, or a provider key of the org changed since."]
    Unchecked,
}

impl From<Option<Availability>> for AvailabilityState {
    fn from(a: Option<Availability>) -> AvailabilityState {
        match a {
            Some(Availability::Available) => AvailabilityState::Available,
            Some(Availability::Unavailable) => AvailabilityState::Unavailable,
            None => AvailabilityState::Unchecked,
        }
    }
}

type Tagged = [(axum::http::HeaderName, axum::http::HeaderValue); 1];

/// The project's price versions in force and to come, read afresh for views of its models.
pub(super) async fn schedules(
    state: &AppState,
    db: impl sqlx::PgExecutor<'_>,
    project: uuid::Uuid,
) -> ApiResult<Schedules> {
    let rows = kaeso_store::pg::prices::of_project(db, project, state.clock.now()).await?;
    Ok(Schedules::new(&rows)?)
}

pub(super) fn view(
    state: &AppState,
    providers: &OrgProviders,
    row: &EntryRow,
    aliases: &catalogue::ProjectAliases,
    prices: &Schedules,
) -> ApiResult<CatalogueModelView> {
    let names = aliases.using(row.id);
    named_view(state, providers, row, names, prices)
}

/// A model's overrides with the project's own prices in force now, as entered.
fn with_own_prices(state: &AppState, entry: &core::Entry) -> Fields {
    let own = entry
        .prices
        .as_ref()
        .and_then(|s| s.at(state.clock.now()).model)
        .and_then(|v| v.prices.clone());
    match own {
        Some(p) => p.over(&entry.overrides),
        None => entry.overrides.clone(),
    }
}

fn named_view(
    state: &AppState,
    providers: &OrgProviders,
    row: &EntryRow,
    aliases: Vec<String>,
    prices: &Schedules,
) -> ApiResult<CatalogueModelView> {
    let mut entry = row.entry()?;
    entry.prices = prices.of(&entry.provider, &entry.model_id);
    let overrides = with_own_prices(state, &entry);
    let mut price_source = PriceSource::Kpmr;
    let (effective, egress_dialect, labels_requests) =
        match service::effective(state, &entry, providers) {
            Some(eff) => {
                let dialect = eff
                    .decides_only()
                    .then(|| eff.provider.decisions(&eff.model_id))
                    .flatten()
                    .map_or(eff.dialect, |d| d.dialect);
                let dialect = media_dialect(state, &entry, &eff).unwrap_or(dialect);
                let labels = eff.labels_requests();
                price_source = eff.price.source;
                (eff.fields, dialect.as_str(), labels)
            }
            None if row.custom => (
                overrides.clone(),
                overrides.egress_dialect.map_or("", |d| d.as_str()),
                false,
            ),
            None => {
                return Err(ApiError::internal(format!(
                    "unknown provider `{}`",
                    row.provider
                )));
            }
        };
    Ok(CatalogueModelView {
        id: CatalogueModelId::from_uuid(row.id),
        provider: row.provider.clone(),
        model_id: row.model_id.clone(),
        custom: row.custom,
        listed: row.delisted_at.is_none() && !row.custom,
        delisted_at: row.delisted_at,
        deprecated: entry.is_deprecated(&state.kpmr.current().snapshot),
        line_target: entry.target.clone(),
        availability: entry.availability.into(),
        availability_checked_at: row.availability_checked_at,
        overrides,
        effective,
        price_source,
        egress_dialect: egress_dialect.to_owned(),
        labels_requests,
        aliases,
        created_by: creator(&row.created_by_kind, row.created_by_id),
        created_at: row.created_at,
        updated_at: row.updated_at,
        revision: row.revision,
    })
}

fn media_dialect(
    state: &AppState,
    entry: &core::Entry,
    eff: &core::Effective,
) -> Option<kaeso_kpp::DialectId> {
    if eff.fields.egress_dialect.is_some() {
        return None;
    }
    let loaded = state.kpmr.current();
    let listed = loaded
        .snapshot
        .model(&entry.provider, entry.called())
        .or(entry.last_known.as_ref())?;
    let (provider, model) = (&eff.provider, eff.model_id.as_str());
    match listed.kind.as_deref()? {
        "image" => provider.images(model).map(|e| e.dialect),
        "video" => provider.videos(model).map(|e| e.dialect),
        "speech" | "sound_effects" | "music" => provider.speech(model).map(|e| e.dialect),
        "transcription" => provider.transcriptions(model).map(|e| e.dialect),
        _ => None,
    }
}

pub(crate) async fn org_providers(state: &AppState, ctx: &Ctx) -> ApiResult<OrgProviders> {
    let org = ctx.project()?.project.org_id;
    Ok(crate::services::custom_providers::of_org(state, &state.pg, org).await?)
}

fn provider_of(providers: &OrgProviders, id: &str) -> ApiResult<ProviderRef> {
    providers.get(id).ok_or_else(|| {
        ApiError::invalid(
            "provider",
            "This organization has no such provider; choose one under Providers.",
        )
    })
}

fn kpmr_lists(state: &AppState, provider: &ProviderRef, model: &str) -> bool {
    provider.custom().is_none()
        && state
            .kpmr
            .current()
            .snapshot
            .model(provider.id(), model)
            .is_some()
}

fn validate_model_id(id: &str) -> ApiResult<()> {
    if id.is_empty()
        || id.chars().count() > 200
        || id.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(ApiError::invalid(
            "model_id",
            "A model id has 1 to 200 characters and no spaces.",
        ));
    }
    if id.split('/').any(|part| matches!(part, "." | "..")) {
        return Err(ApiError::invalid(
            "model_id",
            "`model_id` can't be `.` or `..`, or have either between slashes.",
        ));
    }
    Ok(())
}

fn overrides_from(
    map: Option<&serde_json::Map<String, serde_json::Value>>,
    base: Fields,
) -> ApiResult<Fields> {
    let mut fields = base;
    if let Some(map) = map {
        fields
            .patch(map)
            .map_err(|e| ApiError::invalid(&e.field, e.message))?;
    }
    Ok(fields)
}

fn check_fields(
    state: &AppState,
    fields: &Fields,
    provider: &ProviderRef,
    custom: bool,
) -> ApiResult<()> {
    fields
        .validate(provider)
        .map_err(|e| ApiError::invalid(&e.field, e.message))?;
    if let Some(code) = fields.currency.as_deref()
        && !crate::services::exchange_rates::known(state, code)
    {
        return Err(ApiError::invalid(
            "currency",
            format!("Kaeso has no exchange rate for {code}; enter the prices in USD."),
        ));
    }
    if custom {
        fields
            .validate_custom()
            .map_err(|e| ApiError::invalid(&e.field, e.message))?;
    }
    Ok(())
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SearchParams {
    #[doc = "Text in the model id or name (case-insensitive); all models when absent."]
    pub q: Option<String>,
    #[doc = "Only this provider."]
    #[param(value_type = Option<ProviderId>)]
    pub provider: Option<String>,
    #[doc = "Include models KPMR marks deprecated (default false)."]
    pub include_deprecated: Option<bool>,
    #[doc = "How many results, 1 to 200 (default 50)."]
    pub limit: Option<u32>,
    #[doc = "Only current models, the ones `all_current` adds: not deprecated,\n\
        producing text or embeddings."]
    pub current: Option<bool>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "A model in KPMR.")]
pub struct SearchHit {
    #[doc = "The provider."]
    pub provider: String,
    #[doc = "The model id."]
    pub model_id: String,
    #[doc = "Its name."]
    pub name: Option<String>,
    #[doc = "Its family."]
    pub family: Option<String>,
    #[doc = "Release date."]
    pub release_date: Option<String>,
    #[doc = "Whether KPMR marks it deprecated."]
    pub deprecated: bool,
    #[doc = "Whether it is a router that picks a model for each request, such as Standard\n\
        Compute's `standardcompute`; routers come first among their provider's models."]
    pub router: bool,
    #[doc = "Whether it answers decision questions at `/v1/decisions`, `/v1/systemone` and\n\
        `/v1beta/decisions`, alone or as well as generating."]
    pub decisions: bool,
    #[doc = "The catalogue entry, if the project has it."]
    pub catalogue_model_id: Option<CatalogueModelId>,
    #[doc = "USD per million input tokens, as an entry would start with it."]
    #[schema(value_type = Option<String>, example = "3.00")]
    pub input_price: Option<rust_decimal::Decimal>,
    #[doc = "USD per million output tokens, as an entry would start with it."]
    #[schema(value_type = Option<String>, example = "15.00")]
    pub output_price: Option<rust_decimal::Decimal>,
    #[doc = "Whether every price KPMR has for it is 0."]
    pub free: bool,
    #[doc = "The context window in tokens."]
    pub context_limit: Option<u64>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(
    description = "The KPMR models matching a search, routers and then the newest first per\n\
    provider."
)]
pub struct ModelSearch {
    #[doc = "The first `limit` matches."]
    pub data: Vec<SearchHit>,
    #[doc = "Whether more models match than `data` holds."]
    pub has_more: bool,
    #[doc = "How many models match."]
    pub total: u32,
    #[doc = "How many of the matches the catalogue doesn't have yet."]
    pub not_in_catalogue: u32,
}

// A router has no release date of its own, so newest first alone would list it last.
fn newest_after_routers(a: &SearchHit, b: &SearchHit) -> std::cmp::Ordering {
    a.provider
        .cmp(&b.provider)
        .then(b.router.cmp(&a.router))
        .then(b.release_date.cmp(&a.release_date))
        .then(a.model_id.cmp(&b.model_id))
}

fn is_current(m: &kaeso_core::kpmr::Model) -> bool {
    if m.is_deprecated() || m.is_decision_only() {
        return false;
    }
    m.egress_dialect() == Some(kaeso_kpp::DialectId::OpenAiEmbeddings)
        || m.outputs()
            .map_or(m.kind.as_deref() == Some("generation"), |o| {
                o.iter().any(|x| x == "text")
            })
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/models/search",
    summary = "Searches KPMR for models to add, routers and then the newest first per provider.",
    tag = "models",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), SearchParams),
    responses((status = 200, body = ModelSearch))
)]
pub async fn search(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Query(p): Query<SearchParams>,
) -> ApiResult<Json<ModelSearch>> {
    let limit = p.limit.unwrap_or(50);
    if !(1..=200).contains(&limit) {
        return Err(ApiError::invalid(
            "limit",
            "`limit` must be between 1 and 200.",
        ));
    }
    let providers = org_providers(&state, &ctx).await?;
    if let Some(pr) = &p.provider {
        provider_of(&providers, pr)?;
    }
    let q = p.q.as_deref().map(str::to_lowercase);
    let rows = catalogue::list(&state.pg, ctx.project()?.project.id).await?;
    let mut in_catalogue: HashMap<(&str, &str), uuid::Uuid> = HashMap::with_capacity(rows.len());
    for r in &rows {
        in_catalogue
            .entry((r.provider.as_str(), r.model_id.as_str()))
            .or_insert(r.id);
    }
    let loaded = state.kpmr.current();
    let mut hits: Vec<SearchHit> = Vec::new();
    for (pid, prov) in &loaded.snapshot.providers {
        if p.provider.as_deref().is_some_and(|x| x != pid)
            || providers.get(pid).is_some_and(|r| r.custom().is_some())
        {
            continue;
        }
        for (mid, m) in &prov.models {
            if m.is_deprecated() && !p.include_deprecated.unwrap_or(false) {
                continue;
            }
            if p.current.unwrap_or(false) && !is_current(m) {
                continue;
            }
            if let Some(q) = &q
                && !mid.to_lowercase().contains(q.as_str())
                && !m
                    .name
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(q.as_str())
            {
                continue;
            }
            hits.push(SearchHit {
                provider: pid.clone(),
                model_id: mid.clone(),
                name: m.name.clone(),
                family: m.family.clone(),
                release_date: m.release_date.clone(),
                deprecated: m.is_deprecated(),
                router: m.is_router(),
                decisions: m.is_decision_only() || m.decisions.is_some(),
                catalogue_model_id: in_catalogue
                    .get(&(pid.as_str(), mid.as_str()))
                    .map(|id| CatalogueModelId::from_uuid(*id)),
                input_price: None,
                output_price: None,
                free: false,
                context_limit: None,
            });
        }
    }
    hits.sort_by(newest_after_routers);
    let total = u32::try_from(hits.len()).unwrap_or(u32::MAX);
    let not_in_catalogue = u32::try_from(
        hits.iter()
            .filter(|h| h.catalogue_model_id.is_none())
            .count(),
    )
    .unwrap_or(u32::MAX);
    hits.truncate(limit as usize);
    for h in &mut hits {
        if let Some(f) = core::preview(&h.provider, &h.model_id, &loaded.snapshot) {
            h.input_price = f.input_price;
            h.output_price = f.output_price;
            h.free = f.is_free();
            h.context_limit = f.context_limit;
        }
    }
    Ok(Json(ModelSearch {
        has_more: hits.len() < total as usize,
        data: hits,
        total,
        not_in_catalogue,
    }))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PreviewParams {
    #[doc = "The provider."]
    #[param(value_type = ProviderId)]
    pub provider: String,
    #[doc = "The model id."]
    pub model: String,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "The values a new entry starts with.")]
pub struct Preview {
    #[doc = "The provider."]
    pub provider: String,
    #[doc = "The model id."]
    pub model_id: String,
    #[doc = "KPMR's values."]
    pub fields: Fields,
    #[doc = "The dialect Kaeso would send."]
    pub egress_dialect: String,
    #[doc = "The catalogue entry, if the project has it."]
    pub catalogue_model_id: Option<CatalogueModelId>,
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/models/preview",
    summary = "The KPMR values of a model, as a form to start an entry from.",
    tag = "models",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), PreviewParams),
    responses((status = 200, body = Preview))
)]
pub async fn preview(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Query(p): Query<PreviewParams>,
) -> ApiResult<Json<Preview>> {
    let providers = org_providers(&state, &ctx).await?;
    let prov = provider_of(&providers, &p.provider)?;
    let loaded = state.kpmr.current();
    let fields = core::preview(&p.provider, &p.model, &loaded.snapshot)
        .filter(|_| prov.custom().is_none())
        .ok_or_else(|| {
            ApiError::NotFound(format!(
                "The model `{}` is not in KPMR for `{}`; add it as a custom model.",
                p.model, p.provider
            ))
        })?;
    let rows = catalogue::list(&state.pg, ctx.project()?.project.id).await?;
    Ok(Json(Preview {
        egress_dialect: fields
            .egress_dialect
            .unwrap_or_else(|| prov.dialect_for(&p.model))
            .as_str()
            .to_owned(),
        catalogue_model_id: rows
            .iter()
            .find(|r| r.provider == p.provider && r.model_id == p.model)
            .map(|r| CatalogueModelId::from_uuid(r.id)),
        provider: p.provider,
        model_id: p.model,
        fields,
    }))
}

// What the editor starts a custom provider's model from, and which of it the provider's own
// listing gives. A custom server's prices are its operator's own, so the same model's price in
// KPMR would charge budgets at someone else's rate; what KPMR knows about how Kaeso calls a
// provider's model says nothing about another server. Inference server software such as vLLM or
// Ollama charges nothing per token, so its models start at 0 unless the listing names prices.
fn detected_fields(
    snapshot: &kaeso_core::kpmr::Catalogue,
    m: &ModelInfo,
    custom: &CustomProvider,
    priced: bool,
) -> (Fields, Vec<&'static str>, Vec<String>) {
    let same = snapshot.same_model(&m.id);
    let format = format_of(custom, m);
    let listed = if priced {
        listed_values::prices(m, same)
    } else {
        listed_values::Listed::default()
    };
    let known = same.map(Fields::from_kpmr).unwrap_or_default();
    let context = provider_detection::context_limit(m);
    let output = listed_values::output_limit(m);
    let from_listing = [
        ("context_limit", context.is_some()),
        ("output_limit", output.is_some()),
        ("input_price", listed.prices.input_price.is_some()),
        ("output_price", listed.prices.output_price.is_some()),
        ("cache_read_price", listed.prices.cache_read_price.is_some()),
        (
            "cache_write_price",
            listed.prices.cache_write_price.is_some(),
        ),
        (
            "cache_write_1h_price",
            listed.prices.cache_write_1h_price.is_some(),
        ),
        ("price_tiers", listed.prices.price_tiers.is_some()),
        ("unit_prices", listed.prices.unit_prices.is_some()),
        ("egress_dialect", format.is_some()),
    ]
    .into_iter()
    .filter_map(|(name, given)| given.then_some(name))
    .collect();
    // A listing whose prices can't be read isn't one of a server that charges nothing.
    let free = (custom.server().is_some() && !listed_values::mentions_prices(m))
        .then_some(rust_decimal::Decimal::ZERO);
    let fields = Fields {
        display_name: known.display_name,
        input_modalities: known.input_modalities,
        output_modalities: known.output_modalities,
        context_limit: context.or(known.context_limit),
        output_limit: output.or(known.output_limit),
        reasoning: known.reasoning,
        tool_call: known.tool_call,
        structured_output: known.structured_output,
        temperature: known.temperature,
        input_price: listed.prices.input_price.or(free),
        output_price: listed.prices.output_price.or(free),
        egress_dialect: known
            .egress_dialect
            .filter(|d| *d == kaeso_kpp::DialectId::OpenAiEmbeddings)
            .or(format),
        efforts: known.efforts,
        decisions: known.decisions,
        ..listed.prices
    };
    (fields, from_listing, listed.left_out)
}

// The format to send `m` in, for a provider with several whose listing says which ones each
// model takes: Messages for Claude, which loses nothing there, and for the others the first the
// provider has.
fn format_of(custom: &CustomProvider, m: &ModelInfo) -> Option<kaeso_kpp::DialectId> {
    if custom.more_formats().is_empty() {
        return None;
    }
    let takes = provider_detection::formats_of(m)?;
    let messages = kaeso_kpp::DialectId::AnthropicMessages;
    let both: Vec<_> = custom
        .generation_formats()
        .filter(|d| takes.contains(d))
        .collect();
    if both.contains(&messages) && m.id.to_ascii_lowercase().contains("claude") {
        return Some(messages);
    }
    both.first().copied()
}

// How long the listing in the other form may take; the models wait for it.
const SECOND_LISTING: std::time::Duration = std::time::Duration::from_secs(10);

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct OfferedParams {
    #[doc = "One of the organization's custom providers."]
    #[param(value_type = ProviderId)]
    pub provider: String,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "A model id a custom provider lists.")]
pub struct OfferedModel {
    #[doc = "The provider's model id."]
    #[schema(example = "meta-llama/Llama-3.3-70B-Instruct")]
    pub model_id: String,
    #[doc = "The catalogue entry, if the project has it."]
    pub catalogue_model_id: Option<CatalogueModelId>,
    #[doc = "Values to start its entry from: the limits and prices the listing gives, and the\n\
        inputs, outputs, limits and capabilities of the model KPMR lists\n\
        under the same name. Prices never come from KPMR. A provider that names its\n\
        inference server software and lists none starts at 0."]
    pub detected: Fields,
    #[doc = "The values of `detected` that the provider's own listing gives, by their names."]
    #[schema(example = json!(["context_limit", "input_price", "output_price"]))]
    pub from_listing: Vec<&'static str>,
    #[doc = "Prices the listing has besides, by its own names, which `detected` can't hold; a\n\
        request that runs into one costs more than Kaeso counts."]
    #[schema(example = json!(["audio"]))]
    pub prices_left_out: Vec<String>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(
    description = "The model ids a custom provider's model listing names, with the values Kaeso\n\
    could find for them. Nothing is saved until one is added."
)]
pub struct OfferedModels {
    #[doc = "The ids, sorted."]
    pub data: Vec<OfferedModel>,
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/models/offered",
    summary = "Asks a custom provider which models it lists, with the project's key for it.",
    description = "Calls the provider's model listing (`GET /v1/models`) in its generation\n\
    format, through the same address checks as requests, and for a Messages provider once more\n\
    in OpenAI's, which can name prices. Prices are read in one form only: `pricing` with\n\
    `prompt` and `completion` as text, in US dollars per token, and `web_search` per search. Nothing is recorded. A public demo\n\
    (`auth.demo_user`) answers 403 and calls no provider.",
    tag = "models",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), OfferedParams),
    responses((status = 200, body = OfferedModels))
)]
pub async fn offered(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Query(p): Query<OfferedParams>,
) -> ApiResult<Json<OfferedModels>> {
    if state.config.auth.demo_user().is_some() {
        return Err(ApiError::PermissionDenied(
            crate::platform::auth::demo::NO_PROVIDERS.into(),
        ));
    }
    let providers = org_providers(&state, &ctx).await?;
    let prov = provider_of(&providers, &p.provider)?;
    let Some(custom) = prov.custom() else {
        return Err(ApiError::invalid(
            "provider",
            "Only custom providers list their models here; search KPMR for the others.",
        ));
    };
    let id = custom.id().as_str();
    let project = &ctx.project()?.project;
    let credential = crate::services::credentials::for_provider(
        &state,
        OrgId::from_uuid(project.org_id),
        ProjectId::from_uuid(project.id),
        &prov,
    )
    .await
    .map_err(|e| match e {
        ResolveError::Missing { .. } => ApiError::Conflict(format!(
            "No provider key for {} is set up for this project; an org admin can add one.",
            prov.name()
        )),
        ResolveError::Store(e) => e.into(),
        other => ApiError::internal(other),
    })?;
    let unlisted = |status: StatusCode, message: String| ApiError::Provider {
        status,
        message,
        retry_after: None,
    };
    // Anthropic's form of a listing has no place for prices, and gateways that write both forms
    // name them in the other. Without it the models are offered all the same.
    let in_openais_form = async {
        if prov.generation() != kaeso_kpp::DialectId::AnthropicMessages {
            return Vec::new();
        }
        let asked = availability::listed_in_openais_form(&state, &credential, &prov);
        match tokio::time::timeout(SECOND_LISTING, asked).await {
            Ok(Ok(models)) => models,
            _ => Vec::new(),
        }
    };
    let (listed, other) = tokio::join!(
        availability::listed_models(&state, &credential, &prov),
        in_openais_form
    );
    let mut listed = listed
        .map_err(|e| match e {
            Unlisted::Unreached(e) => unlisted(StatusCode::BAD_GATEWAY, e.message),
            Unlisted::Answered(e) => {
                tracing::info!(provider = id, kind = e.kind.as_str(), error = %Said(&e.message), "a custom provider did not list its models");
                match e.kind {
                    ErrorKind::Authentication if credential.is_keyless() => unlisted(
                        StatusCode::BAD_GATEWAY,
                        format!("The custom provider `{id}` asks for a key; set how it signs in under Providers."),
                    ),
                    ErrorKind::Authentication => unlisted(
                        StatusCode::BAD_GATEWAY,
                        format!("The custom provider `{id}` refused this project's key; check it under Providers."),
                    ),
                    ErrorKind::PermissionDenied if !credential.is_keyless() => unlisted(
                        StatusCode::BAD_GATEWAY,
                        format!("The custom provider `{id}` doesn't let this project's key list models; type the model id."),
                    ),
                    ErrorKind::Billing => unlisted(
                        StatusCode::BAD_GATEWAY,
                        format!("The custom provider `{id}` did not list its models for billing reasons; check its account."),
                    ),
                    ErrorKind::NotFound => ApiError::NotFound(format!(
                        "The custom provider `{id}` has no model listing; type the model id instead."
                    )),
                    _ => unlisted(
                        StatusCode::BAD_GATEWAY,
                        format!("The custom provider `{id}` did not list its models; type the model id instead."),
                    ),
                }
            }
        })?;
    for m in &mut listed {
        if let Ok(at) = other.binary_search_by(|o| o.id.cmp(&m.id))
            && let Some(o) = other.get(at)
        {
            for (name, value) in &o.extras.fields {
                m.extras
                    .fields
                    .entry(name.clone())
                    .or_insert_with(|| value.clone());
            }
        }
    }
    let loaded = state.kpmr.current();
    let priced = listed_values::names_prices_per_token(&listed, &loaded.snapshot);
    if !priced {
        tracing::info!(
            provider = id,
            "a custom provider's listing names prices in a unit that isn't US dollars per token, so none is taken"
        );
    }
    let rows = catalogue::list(&state.pg, project.id).await?;
    Ok(Json(OfferedModels {
        data: listed
            .into_iter()
            .map(|m| {
                let (detected, from_listing, prices_left_out) =
                    detected_fields(&loaded.snapshot, &m, custom, priced);
                OfferedModel {
                    catalogue_model_id: rows
                        .iter()
                        .find(|r| r.provider == id && r.model_id == m.id)
                        .map(|r| CatalogueModelId::from_uuid(r.id)),
                    detected,
                    from_listing,
                    prices_left_out,
                    model_id: m.id,
                }
            })
            .collect(),
    }))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A new catalogue entry.")]
pub struct ModelCreate {
    #[doc = "The provider."]
    #[schema(value_type = ProviderId, example = "anthropic")]
    pub provider: String,
    #[doc = "The provider's model id."]
    #[schema(example = "claude-sonnet-4-5")]
    pub model_id: String,
    #[doc = "Fields to override (see the entry's `effective` fields for names)."]
    #[schema(value_type = Option<FieldsInput>)]
    pub overrides: Option<serde_json::Map<String, serde_json::Value>>,
    #[doc = "`true` for a model KPMR does not list; its required fields\n\
        (modalities, limits, input and output prices, egress dialect) must\n\
        then be overrides. An embeddings model has no output limit."]
    #[serde(default)]
    pub custom: bool,
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/models",
    summary = "Adds a model to the project's catalogue.",
    tag = "models",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    request_body = ModelCreate,
    responses((status = 201, body = CatalogueModelView, headers(("ETag" = String, description = "The entry's revision as an entity tag."))))
)]
pub async fn create(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Body(req): Body<ModelCreate>,
) -> ApiResult<(StatusCode, Tagged, Json<CatalogueModelView>)> {
    ensure_active(&ctx, MODELS_ARCHIVED)?;
    let providers = org_providers(&state, &ctx).await?;
    let prov = provider_of(&providers, &req.provider)?;
    validate_model_id(&req.model_id)?;
    let listed = kpmr_lists(&state, &prov, &req.model_id);
    match (listed, req.custom) {
        (false, false) if prov.custom().is_some() => {
            return Err(ApiError::invalid(
                "custom",
                format!(
                    "`{}` is a custom provider; send `custom: true` with the model's values.",
                    req.provider
                ),
            ));
        }
        (false, false) => {
            return Err(ApiError::invalid(
                "model_id",
                format!(
                    "The model `{}` is not in KPMR for `{}`; send `custom: true` to add it anyway.",
                    req.model_id, req.provider
                ),
            ));
        }
        (true, true) => {
            return Err(ApiError::invalid(
                "custom",
                format!(
                    "The model `{}` is in KPMR; add it without `custom`.",
                    req.model_id
                ),
            ));
        }
        _ => {}
    }
    let mut overrides = overrides_from(req.overrides.as_ref(), Fields::default())?;
    if req.custom && overrides.egress_dialect.is_none() {
        overrides.egress_dialect = prov.route(&req.model_id);
    }
    check_fields(&state, &overrides, &prov, req.custom)?;
    if overrides.sets_a_price() && !req.custom {
        super::prices::may_set_prices(&ctx)?;
    }
    let mut tx = state.pg.begin().await?;
    let row = insert_entry(&ctx, &mut tx, &prov, &req.model_id, &overrides, req.custom)
        .await?
        .ok_or_else(|| {
            ApiError::Conflict(format!(
                "The catalogue already has `{}/{}`.",
                req.provider, req.model_id
            ))
        })?;
    if overrides.sets_a_price() {
        super::prices::set_from_overrides(
            &state,
            &ctx,
            &mut tx,
            &providers,
            (prov.id(), &req.model_id),
            super::prices::Patched {
                prices: Some(overrides.prices_only()),
                percent: None,
                removed: false,
                over: None,
            },
        )
        .await?;
    }
    tx.commit().await?;
    let project = ctx.project()?.project.id;
    service::forget(&state, project).await;
    let prices = schedules(&state, &state.pg, project).await?;
    Ok((
        StatusCode::CREATED,
        etag(row.revision),
        Json(view(
            &state,
            &providers,
            &row,
            &catalogue::ProjectAliases::default(),
            &prices,
        )?),
    ))
}

async fn insert_entry(
    ctx: &Ctx,
    tx: &mut sqlx::PgConnection,
    prov: &ProviderRef,
    model_id: &str,
    overrides: &Fields,
    custom: bool,
) -> ApiResult<Option<EntryRow>> {
    let project = ctx.project()?;
    let id = CatalogueModelId::new();
    let (kind, by) = creator_of(ctx);
    let json = serde_json::to_value(overrides).map_err(ApiError::internal)?;
    let added = catalogue::insert(
        &mut *tx,
        &NewEntry {
            id: id.uuid(),
            org_id: project.project.org_id,
            project_id: project.project.id,
            provider: prov.id(),
            model_id,
            overrides: &json,
            custom,
            created_by_kind: kind,
            created_by_id: by,
        },
    )
    .await?;
    if !added {
        return Ok(None);
    }
    let row = catalogue::get(&mut *tx, project.project.id, id.uuid())
        .await?
        .ok_or_else(|| ApiError::internal("new catalogue model vanished"))?;
    ctx.audit(Some(ctx.org()?.id()), Action::CatalogueModelCreate)
        .target("catalogue_model", id)
        .after(serde_json::json!({ "provider": prov.id(), "model_id": model_id, "custom": custom, "overrides": json }))
        .write(tx)
        .await?;
    Ok(Some(row))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "Several models of one provider at once.")]
pub struct ModelBatch {
    #[doc = "The provider."]
    #[schema(value_type = ProviderId, example = "anthropic")]
    pub provider: String,
    #[doc = "The model ids to add (KPMR models only)."]
    pub model_ids: Option<Vec<String>>,
    #[doc = "Add every current model of the provider instead: listed by KPMR,\n\
        not deprecated, producing text or embeddings."]
    #[serde(default)]
    pub all_current: bool,
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "What a batch added.")]
pub struct BatchResult {
    #[doc = "The new entries."]
    pub added: Vec<CatalogueModelView>,
    #[doc = "Model ids the catalogue already had."]
    pub skipped: Vec<String>,
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/models/batch",
    summary = "Adds several models of one provider, for example every current Anthropic\n\
    model, in one action.",
    tag = "models",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    request_body = ModelBatch,
    responses((status = 201, body = BatchResult))
)]
pub async fn batch(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Body(req): Body<ModelBatch>,
) -> ApiResult<(StatusCode, Json<BatchResult>)> {
    ensure_active(&ctx, MODELS_ARCHIVED)?;
    let providers = org_providers(&state, &ctx).await?;
    let prov = provider_of(&providers, &req.provider)?;
    if prov.custom().is_some() {
        return Err(ApiError::invalid(
            "provider",
            "Add a custom provider's models one at a time, with their values.",
        ));
    }
    let loaded = state.kpmr.current();
    let models = loaded.snapshot.providers.get(prov.id()).map(|p| &p.models);
    let ids: Vec<String> = match (&req.model_ids, req.all_current) {
        (Some(ids), false) => {
            if ids.is_empty() || ids.len() > 200 {
                return Err(ApiError::invalid("model_ids", "List 1 to 200 model ids."));
            }
            if let Some(missing) = ids
                .iter()
                .find(|m| models.is_none_or(|ms| !ms.contains_key(*m)))
            {
                return Err(ApiError::invalid(
                    "model_ids",
                    format!(
                        "The model `{missing}` is not in KPMR for `{}`; add it alone as a custom model.",
                        prov.id()
                    ),
                ));
            }
            ids.clone()
        }
        (None, true) => models
            .into_iter()
            .flatten()
            .filter(|(_, m)| is_current(m))
            .map(|(id, _)| id.clone())
            .collect(),
        _ => {
            return Err(ApiError::bad_request(
                "Send either `model_ids` or `all_current: true`.",
            ));
        }
    };
    let mut tx = state.pg.begin().await?;
    let mut added_rows = Vec::new();
    let mut skipped = Vec::new();
    for id in &ids {
        match insert_entry(&ctx, &mut tx, &prov, id, &Fields::default(), false).await? {
            Some(row) => added_rows.push(row),
            None => skipped.push(id.clone()),
        }
    }
    tx.commit().await?;
    let project = ctx.project()?.project.id;
    service::forget(&state, project).await;
    let prices = schedules(&state, &state.pg, project).await?;
    let added = added_rows
        .iter()
        .map(|r| {
            view(
                &state,
                &providers,
                r,
                &catalogue::ProjectAliases::default(),
                &prices,
            )
        })
        .collect::<ApiResult<Vec<_>>>()?;
    Ok((StatusCode::CREATED, Json(BatchResult { added, skipped })))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/models",
    summary = "The project's catalogue.",
    tag = "models",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    responses((status = 200, body = List<CatalogueModelView>))
)]
pub async fn list(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
) -> ApiResult<Json<List<CatalogueModelView>>> {
    let project = ctx.project()?.project.id;
    let providers = org_providers(&state, &ctx).await?;
    let rows = catalogue::list(&state.pg, project).await?;
    let prices = schedules(&state, &state.pg, project).await?;
    let mut aliases = catalogue::list_aliases(&state.pg, project)
        .await?
        .by_model();
    Ok(Json(List::complete(
        rows.iter()
            .map(|r| {
                named_view(
                    &state,
                    &providers,
                    r,
                    aliases.remove(&r.id).unwrap_or_default(),
                    &prices,
                )
            })
            .collect::<ApiResult<Vec<_>>>()?,
    )))
}

pub(crate) async fn entry_row(state: &AppState, ctx: &Ctx, id: &str) -> ApiResult<EntryRow> {
    let id: CatalogueModelId = id
        .parse()
        .map_err(|_| ApiError::not_found("catalogue model"))?;
    catalogue::get(&state.pg, ctx.project()?.project.id, id.uuid())
        .await?
        .ok_or_else(|| ApiError::not_found("catalogue model"))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/models/{model}",
    summary = "One catalogue entry.",
    tag = "models",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("model" = CatalogueModelId, Path)),
    responses((status = 200, body = CatalogueModelView, headers(("ETag" = String, description = "The entry's revision as an entity tag."))))
)]
pub async fn get(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
) -> ApiResult<(Tagged, Json<CatalogueModelView>)> {
    let row = entry_row(&state, &ctx, &id).await?;
    let providers = org_providers(&state, &ctx).await?;
    let aliases = catalogue::list_aliases(&state.pg, row.project_id).await?;
    let prices = schedules(&state, &state.pg, row.project_id).await?;
    Ok((
        etag(row.revision),
        Json(view(&state, &providers, &row, &aliases, &prices)?),
    ))
}

async fn locked_entry(
    ctx: &Ctx,
    tx: &mut sqlx::PgConnection,
    id: &str,
    if_match: &IfMatch,
) -> ApiResult<EntryRow> {
    let id: CatalogueModelId = id
        .parse()
        .map_err(|_| ApiError::not_found("catalogue model"))?;
    let row = catalogue::get_for_update(&mut *tx, ctx.project()?.project.id, id.uuid())
        .await?
        .ok_or_else(|| ApiError::not_found("catalogue model"))?;
    if_match.check(row.revision, "catalogue model")?;
    Ok(row)
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "Override changes.")]
pub struct ModelUpdate {
    #[doc = "Fields to set; a field set to `null` returns to KPMR's value."]
    #[schema(value_type = FieldsInput)]
    pub overrides: serde_json::Map<String, serde_json::Value>,
}

#[utoipa::path(
    patch,
    path = "/orgs/{org}/projects/{project}/models/{model}",
    summary = "Changes an entry's overrides.",
    description = "With `If-Match`, only while the entry is still at that revision; a\n\
    newer one answers 412.",
    tag = "models",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("model" = CatalogueModelId, Path), ("If-Match" = Option<String>, Header, description = "The `ETag` the change is meant for, such as `\"3\"`.")),
    request_body = ModelUpdate,
    responses((status = 200, body = CatalogueModelView, headers(("ETag" = String, description = "The entry's revision as an entity tag."))))
)]
pub async fn update(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
    if_match: IfMatch,
    Body(req): Body<ModelUpdate>,
) -> ApiResult<(Tagged, Json<CatalogueModelView>)> {
    ensure_active(&ctx, MODELS_ARCHIVED)?;
    let providers = org_providers(&state, &ctx).await?;
    let mut tx = state.pg.begin().await?;
    // A price change takes the project's price lock and then the model's row, as `/prices` does.
    kaeso_store::pg::prices::lock_project(&mut *tx, ctx.project()?.project.id).await?;
    let row = locked_entry(&ctx, &mut tx, &id, &if_match).await?;
    let prov = provider_of(&providers, &row.provider)?;
    let own = super::prices::own_prices(
        &mut *tx,
        row.project_id,
        &row.provider,
        &row.model_id,
        state.clock.now(),
    )
    .await?;
    let own_prices = own.as_ref().map(|o| o.prices()).transpose()?.flatten();
    let rest = row.entry()?.overrides;
    let before = match &own_prices {
        Some(p) => p.clone().over(&rest),
        None => rest,
    };
    let after = overrides_from(Some(&req.overrides), before.clone())?;
    check_fields(&state, &after, &prov, row.custom)?;
    let json = kaeso_core::stored::keeping(&row.overrides, &after).map_err(ApiError::internal)?;
    if !catalogue::set_overrides(&mut *tx, row.project_id, row.id, &json).await? {
        return Err(ApiError::not_found("catalogue model"));
    }
    if after.prices_only() != before.prices_only() {
        super::prices::may_set_prices(&ctx)?;
        let percent = own.as_ref().and_then(|o| o.percent);
        let prices = Some(after.prices_only()).filter(Fields::sets_a_price);
        super::prices::set_from_overrides(
            &state,
            &ctx,
            &mut tx,
            &providers,
            (&row.provider, &row.model_id),
            super::prices::Patched {
                removed: prices.is_none() && percent.is_none(),
                prices,
                percent,
                over: own.and_then(|o| o.prices),
            },
        )
        .await?;
    }
    ctx.audit(Some(ctx.org()?.id()), Action::CatalogueModelUpdate)
        .target("catalogue_model", CatalogueModelId::from_uuid(row.id))
        .before(&before)
        .after(json)
        .write(&mut tx)
        .await?;
    let row = catalogue::get(&mut *tx, row.project_id, row.id)
        .await?
        .ok_or_else(|| ApiError::internal("changed catalogue model vanished"))?;
    tx.commit().await?;
    service::forget(&state, row.project_id).await;
    let aliases = catalogue::list_aliases(&state.pg, row.project_id).await?;
    let prices = schedules(&state, &state.pg, row.project_id).await?;
    Ok((
        etag(row.revision),
        Json(view(&state, &providers, &row, &aliases, &prices)?),
    ))
}

#[utoipa::path(
    delete,
    path = "/orgs/{org}/projects/{project}/models/{model}",
    summary = "Removes a model from the catalogue, with the aliases that route only to\n\
    it, and from every member and key model list. Requests for it fail from now\n\
    on, and routes that also use other models skip it.",
    description = "With `If-Match`, only while the entry is still at that revision; a\n\
    newer one answers 412.",
    tag = "models",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("model" = CatalogueModelId, Path), ("If-Match" = Option<String>, Header, description = "The `ETag` the change is meant for, such as `\"3\"`.")),
    responses((status = 204))
)]
pub async fn delete(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
    if_match: IfMatch,
) -> ApiResult<StatusCode> {
    ensure_active(&ctx, MODELS_ARCHIVED)?;
    let providers = org_providers(&state, &ctx).await?;
    let mut tx = state.pg.begin().await?;
    // The model leaves the scopes of the project's limits and ends its price: their locks come
    // before the model's row, in the order a limit or price change takes them.
    kaeso_store::pg::limits::lock_project(&mut *tx, ctx.project()?.project.id).await?;
    kaeso_store::pg::prices::lock_project(&mut *tx, ctx.project()?.project.id).await?;
    let row = locked_entry(&ctx, &mut tx, &id, &if_match).await?;
    let aliases = catalogue::list_aliases(&mut *tx, row.project_id).await?;
    crate::services::lifecycle::check_readable(&aliases, row.id)?;
    let model = CatalogueModelId::from_uuid(row.id);
    let only_this: Vec<uuid::Uuid> = aliases
        .readable
        .iter()
        .filter(|a| a.route.models() == std::collections::BTreeSet::from([model]))
        .map(|a| a.id)
        .collect();
    let prices = schedules(&state, &mut *tx, row.project_id).await?;
    let before = view(&state, &providers, &row, &aliases, &prices)?;
    catalogue::delete_aliases(&mut *tx, row.project_id, &only_this).await?;
    super::prices::end_for_model(
        &state,
        &ctx,
        &mut tx,
        &providers,
        (&row.provider, &row.model_id),
    )
    .await?;
    if !catalogue::delete(&mut tx, row.project_id, row.id).await? {
        return Err(ApiError::not_found("catalogue model"));
    }
    ctx.audit(Some(ctx.org()?.id()), Action::CatalogueModelDelete)
        .target("catalogue_model", CatalogueModelId::from_uuid(row.id))
        .before(before)
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    service::forget(&state, row.project_id).await;
    crate::services::limits::forget(&state, row.project_id).await;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(provider: &str, model: &str, release: Option<&str>, router: bool) -> SearchHit {
        SearchHit {
            provider: provider.to_owned(),
            model_id: model.to_owned(),
            name: None,
            family: None,
            release_date: release.map(str::to_owned),
            deprecated: false,
            router,
            decisions: false,
            catalogue_model_id: None,
            input_price: None,
            output_price: None,
            free: false,
            context_limit: None,
        }
    }

    #[test]
    fn a_router_comes_first_among_its_providers_models_then_the_newest() {
        let mut hits = [
            hit("standardcompute", "z-ai/glm-5.3", Some("2026-08-14"), false),
            hit("openrouter", "openrouter/auto", None, true),
            hit("standardcompute", "standardcompute", None, true),
            hit(
                "standardcompute",
                "openai/gpt-6.1-sol",
                Some("2026-10-30"),
                false,
            ),
            hit("standardcompute", "example/undated", None, false),
        ];
        hits.sort_by(newest_after_routers);
        let order: Vec<(&str, &str)> = hits
            .iter()
            .map(|h| (h.provider.as_str(), h.model_id.as_str()))
            .collect();
        assert_eq!(
            order,
            [
                ("openrouter", "openrouter/auto"),
                ("standardcompute", "standardcompute"),
                ("standardcompute", "openai/gpt-6.1-sol"),
                ("standardcompute", "z-ai/glm-5.3"),
                ("standardcompute", "example/undated"),
            ]
        );
    }

    #[test]
    fn decision_only_models_are_not_current_and_dual_models_are() {
        let snapshot = kaeso_core::kpmr::embedded().unwrap();
        let model = |p: &str, m: &str| snapshot.model(p, m).unwrap().clone();
        assert!(!is_current(&model("google", "gemini-decision-1")));
        assert!(!is_current(&model("openrouter", "typesafe/jev-1.14")));
        assert!(is_current(&model("openai", "gpt-6-luna")));
        let mut decision = model("openai", "gpt-6-luna");
        decision.kind = Some("decision".into());
        assert!(
            !is_current(&decision),
            "output text or not, kind decision is not current"
        );
    }

    #[test]
    fn a_generation_model_of_unknown_modalities_is_current_and_a_media_model_is_not() {
        let snapshot = kaeso_core::kpmr::embedded().unwrap();
        let mut unknown = snapshot.model("openai", "gpt-5.5").unwrap().clone();
        unknown.modalities = Some(kaeso_core::kpmr::Modalities::default());
        assert!(is_current(&unknown));
        unknown.kind = Some("image".into());
        assert!(!is_current(&unknown));
    }
}
