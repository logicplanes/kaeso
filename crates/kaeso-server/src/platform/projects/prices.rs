use std::collections::BTreeMap;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use kaeso_core::catalogue::prices::{self as core, PriceSource};
use kaeso_core::catalogue::{Entry, Fields};
use kaeso_core::decimal_input::{FieldsInput, Percent};
use kaeso_core::id::{CatalogueModelId, OrgId, ProjectId, ProjectPriceId};
use kaeso_core::provider::ProviderId;
use kaeso_core::providers::OrgProviders;
use kaeso_store::pg::catalogue as entries;
use kaeso_store::pg::prices::{self as store, NewPrice, PriceRow};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::{MODELS_ARCHIVED, ensure_active};
use crate::platform::access::Ctx;
use crate::platform::audit::Action;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::json::Body;
use crate::platform::keys::{Party, creator, creator_of};
use crate::platform::pagination::{List, PageParams};
use crate::platform::params::{Path, Query, id_param};
use crate::services::catalogue as service;
use crate::state::AppState;

// Each model or provider with a price of its own is one entry in every gateway's cached catalogue.
const MAX_PRICED: i64 = 2000;
const MAX_SCHEDULED: usize = 20;
const MAX_BATCH: usize = 500;
const MAX_NOTE: usize = 200;
const LATEST_START: time::Duration = time::Duration::days(5 * 366);
// A start the client meant as "now" arrives a moment late; it starts now.
const LATE_START: time::Duration = time::Duration::minutes(1);

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(
    description = "One version of a project's price for a model, or for every model of a\n\
    provider, in force from `starts_at` until the next version starts."
)]
pub struct PriceVersionView {
    #[doc = "Id."]
    pub id: ProjectPriceId,
    #[doc = "The provider."]
    #[schema(example = "anthropic")]
    pub provider: String,
    #[doc = "The model; `null` for a percentage that applies to every model of the provider."]
    #[schema(example = "claude-sonnet-4-5")]
    pub model_id: Option<String>,
    #[doc = "When it takes effect."]
    #[serde(with = "time::serde::rfc3339")]
    pub starts_at: OffsetDateTime,
    #[doc = "The prices it sets, as entered, in their `currency` (USD when it names none)."]
    pub prices: Option<Fields>,
    #[doc = "The percentage of the catalogue price paid for the prices `prices` leaves out."]
    #[schema(value_type = Option<String>, example = "80")]
    pub percent: Option<Decimal>,
    #[doc = "From `starts_at` on, the project pays the catalogue price again."]
    pub removed: bool,
    #[doc = "A note, such as the contract it comes from."]
    pub note: String,
    #[doc = "The catalogue's prices in USD when it was set, to see whether they moved since;\n\
        `null` for a provider's percentage and for prices moved from model overrides."]
    pub catalogue: Option<Fields>,
    #[doc = "Who set it."]
    pub created_by: Party,
    #[doc = "When it was set."]
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

impl PriceVersionView {
    fn of(row: &PriceRow) -> ApiResult<PriceVersionView> {
        Ok(PriceVersionView {
            id: ProjectPriceId::from_uuid(row.id),
            provider: row.provider.clone(),
            model_id: row.model_id.clone(),
            starts_at: row.starts_at,
            prices: row.prices()?,
            percent: row.percent.map(|p| p.normalize()),
            removed: row.removed,
            note: row.note.clone(),
            catalogue: row.catalogue(),
            created_by: creator(&row.created_by_kind, row.created_by_id),
            created_at: row.created_at,
        })
    }
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(
    description = "A model, or every model of a provider, with a price of the project's own,\n\
    now or later."
)]
pub struct ProjectPriceView {
    #[doc = "The provider."]
    #[schema(example = "anthropic")]
    pub provider: String,
    #[doc = "The model; `null` for a percentage of every model of the provider."]
    pub model_id: Option<String>,
    #[doc = "The model's entry in the project's catalogue."]
    pub catalogue_model_id: Option<CatalogueModelId>,
    #[doc = "The version in force now; `null` while only scheduled versions exist."]
    pub current: Option<PriceVersionView>,
    #[doc = "Versions that start later, soonest first."]
    pub scheduled: Vec<PriceVersionView>,
    #[doc = "The model's catalogue prices now, in USD per million tokens or per unit."]
    pub catalogue: Option<Fields>,
    #[doc = "The prices the project's requests to the model cost now, in USD: its own\n\
        price, else the catalogue's."]
    pub effective: Option<Fields>,
    #[doc = "Where `effective` comes from."]
    pub source: Option<PriceSource>,
    #[doc = "Whether the catalogue's prices changed since `current` was set."]
    pub catalogue_changed: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(
    description = "A price for a model, a percentage for every model of a provider, or the\n\
    end of one, from a start time."
)]
pub struct PriceSet {
    #[doc = "The provider."]
    #[schema(value_type = ProviderId, example = "anthropic")]
    pub provider: String,
    #[doc = "A model of the project's catalogue; leave it out for a percentage that applies to\n\
        every model of the provider."]
    #[serde(default)]
    pub model_id: Option<String>,
    #[doc = "The prices the project pays, any price field of a catalogue entry, with\n\
        `currency`. A field left out costs the catalogue's price, at `percent` when set."]
    #[schema(value_type = Option<FieldsInput>)]
    #[serde(default)]
    pub prices: Option<serde_json::Map<String, serde_json::Value>>,
    #[doc = "The percentage of the catalogue price the project pays for what `prices` leaves\n\
        out, such as `80` for a 20 % discount."]
    #[schema(value_type = Option<Percent>)]
    #[serde(default, deserialize_with = "kaeso_core::limits::amount")]
    pub percent: Option<Decimal>,
    #[doc = "End the project's price instead: from `starts_at` on, the catalogue price holds."]
    #[serde(default)]
    pub removed: bool,
    #[doc = "When it takes effect, at the earliest now and at most five years ahead; now when\n\
        absent. A version already set to start at that time is replaced."]
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub starts_at: Option<OffsetDateTime>,
    #[doc = "A note of up to 200 characters, such as `Contract 2027`."]
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "Several prices set together, all or none.")]
pub struct PriceBatch {
    #[doc = "Up to 500 prices, applied in order."]
    pub prices: Vec<PriceSet>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct HistoryParams {
    #[doc = "Only this provider's versions."]
    #[param(value_type = Option<ProviderId>)]
    #[serde(default, deserialize_with = "crate::platform::params::text")]
    pub provider: Option<String>,
    #[doc = "Only this model's versions; an empty value for the provider's own percentage."]
    #[serde(default, deserialize_with = "crate::platform::params::text")]
    pub model_id: Option<String>,
    #[doc = "How many, 1 to 100 (default 20), newest start first."]
    #[param(minimum = 1, maximum = 100, example = 20)]
    pub limit: Option<u32>,
    #[doc = "The `next_cursor` of the previous page."]
    pub after: Option<String>,
}

fn catalogue_prices(state: &AppState, entry: &Entry, providers: &OrgProviders) -> Option<Fields> {
    let bare = Entry {
        prices: None,
        ..entry.clone()
    };
    service::effective(state, &bare, providers).map(|e| e.fields.prices_only())
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/prices",
    summary = "The models and providers with a price of the project's own, now or later, with\n\
    their catalogue and effective prices.",
    tag = "models",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    responses((status = 200, body = List<ProjectPriceView>))
)]
pub async fn list(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
) -> ApiResult<Json<List<ProjectPriceView>>> {
    let project = ctx.project()?.project.id;
    let now = state.clock.now();
    let rows = store::of_project(&state.pg, project, now).await?;
    let models = service::project_models(&state, project).await?;
    let mut keyed: BTreeMap<(String, Option<String>), Vec<&PriceRow>> = BTreeMap::new();
    for r in &rows {
        keyed
            .entry((r.provider.clone(), r.model_id.clone()))
            .or_default()
            .push(r);
    }
    let mut out = Vec::new();
    for ((provider, model), versions) in keyed {
        let current = versions
            .iter()
            .rfind(|v| v.starts_at <= now)
            .filter(|v| !v.removed);
        let scheduled: Vec<&&PriceRow> = versions.iter().filter(|v| v.starts_at > now).collect();
        if current.is_none() && scheduled.is_empty() {
            continue;
        }
        let entry = model.as_deref().and_then(|m| {
            models
                .catalogue
                .entries()
                .iter()
                .find(|e| e.provider == provider && e.model_id == m)
        });
        let catalogue = entry.and_then(|e| catalogue_prices(&state, e, &models.providers));
        let effective = entry.and_then(|e| service::effective(&state, e, &models.providers));
        let catalogue_changed = match (current.and_then(|c| c.catalogue()), &catalogue) {
            (Some(then), Some(now)) => then != *now,
            _ => false,
        };
        out.push(ProjectPriceView {
            provider,
            model_id: model,
            catalogue_model_id: entry.map(|e| CatalogueModelId::from_uuid(e.id)),
            current: current.map(|c| PriceVersionView::of(c)).transpose()?,
            scheduled: scheduled
                .into_iter()
                .map(|v| PriceVersionView::of(v))
                .collect::<ApiResult<_>>()?,
            catalogue,
            source: effective.as_ref().map(|e| e.price.source),
            effective: effective.map(|e| e.fields.prices_only()),
            catalogue_changed,
        });
    }
    Ok(Json(List::complete(out)))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/prices/history",
    summary = "Every version of the project's prices, past, in force and scheduled.",
    tag = "models",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), HistoryParams),
    responses((status = 200, body = List<PriceVersionView>))
)]
pub async fn history(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Query(q): Query<HistoryParams>,
) -> ApiResult<Json<List<PriceVersionView>>> {
    let project = ctx.project()?.project.id;
    let page = PageParams {
        limit: q.limit,
        after: q.after.clone(),
    }
    .page()?;
    let after = match page.after {
        Some(id) => Some(
            store::get(&state.pg, project, id)
                .await?
                .map(|r| (r.starts_at, r.id))
                .ok_or_else(|| {
                    ApiError::invalid("after", "`after` is not a cursor from a previous page.")
                })?,
        ),
        None => None,
    };
    let rows = store::history(
        &state.pg,
        project,
        (q.provider.as_deref(), q.model_id.as_deref()),
        after,
        page.fetch(),
    )
    .await?;
    let rows = rows
        .into_iter()
        .map(|r| PriceVersionView::of(&r).map(|v| (r.id, v)))
        .collect::<ApiResult<Vec<_>>>()?;
    Ok(Json(List::from_rows(
        &page,
        rows,
        |(id, _)| *id,
        |(_, v)| v,
    )))
}

/// A price set through the overrides of a model: the patched prices of the version in force,
/// from now on.
pub(crate) struct Patched {
    pub prices: Option<Fields>,
    pub percent: Option<Decimal>,
    pub removed: bool,
    /// The prices in force as stored, whose fields this release doesn't know stay.
    pub over: Option<serde_json::Value>,
}

struct Change {
    provider: String,
    model: Option<String>,
    prices: Option<Fields>,
    percent: Option<Decimal>,
    removed: bool,
    starts_at: OffsetDateTime,
    note: String,
    over: Option<serde_json::Value>,
}

fn param(at: Option<usize>, name: &str) -> String {
    match at {
        Some(i) => format!("prices[{i}].{name}"),
        None => name.to_owned(),
    }
}

fn read_set(
    state: &AppState,
    req: PriceSet,
    providers: &OrgProviders,
    now: OffsetDateTime,
    at: Option<usize>,
) -> ApiResult<Change> {
    let provider = req
        .provider
        .parse::<ProviderId>()
        .ok()
        .and_then(|p| providers.get(p.as_str()))
        .ok_or_else(|| {
            ApiError::invalid(
                &param(at, "provider"),
                "This organization has no such provider; choose one under Providers.",
            )
        })?;
    let prices = match req.prices {
        Some(map) => {
            let mut f = Fields::default();
            f.patch(&map)
                .map_err(|e| ApiError::invalid(&param(at, &e.field), e.message))?;
            Some(f)
        }
        None => None,
    };
    if req.removed {
        if prices.is_some() || req.percent.is_some() {
            return Err(ApiError::invalid(
                &param(at, "removed"),
                "Removing a price takes no `prices` or `percent`.",
            ));
        }
    } else {
        core::validate(prices.as_ref(), req.percent)
            .map_err(|e| ApiError::invalid(&param(at, &e.field), e.message))?;
        if req.model_id.is_none() && prices.is_some() {
            return Err(ApiError::invalid(
                &param(at, "prices"),
                "A provider takes a `percent` only; set prices on its models.",
            ));
        }
    }
    if let Some(code) = prices.as_ref().and_then(|p| p.currency.as_deref())
        && !crate::services::exchange_rates::known(state, code)
    {
        return Err(ApiError::invalid(
            &param(at, "currency"),
            format!("Kaeso has no exchange rate for {code}; enter the prices in USD."),
        ));
    }
    let starts_at = match req.starts_at {
        None => now,
        Some(t) if t < now - LATE_START => {
            return Err(ApiError::invalid(
                &param(at, "starts_at"),
                "`starts_at` can't be in the past; a price applies from now on.",
            ));
        }
        Some(t) if t > now + LATEST_START => {
            return Err(ApiError::invalid(
                &param(at, "starts_at"),
                "`starts_at` can be at most five years ahead.",
            ));
        }
        Some(t) => t.max(now),
    };
    let note = req.note.unwrap_or_default().trim().to_owned();
    if note.chars().count() > MAX_NOTE || note.chars().any(char::is_control) {
        return Err(ApiError::invalid(
            &param(at, "note"),
            "A note is up to 200 characters on one line.",
        ));
    }
    Ok(Change {
        provider: provider.id().to_owned(),
        model: req.model_id,
        prices: prices.filter(Fields::sets_a_price).map(|p| p.prices_only()),
        percent: req.percent,
        removed: req.removed,
        starts_at,
        note,
        over: None,
    })
}

/// Records a version and everything that follows from it: the audit event and the copy an
/// earlier release reads. The caller holds the project's price lock and commits.
async fn record(
    state: &AppState,
    ctx: &Ctx,
    tx: &mut sqlx::PgConnection,
    providers: &OrgProviders,
    change: Change,
    now: OffsetDateTime,
    at: Option<usize>,
) -> ApiResult<PriceRow> {
    let project = &ctx.project()?.project;
    let entry = match &change.model {
        Some(m) => Some(
            entries::by_model(&mut *tx, project.id, &change.provider, m)
                .await?
                .ok_or_else(|| {
                    ApiError::invalid(
                        &param(at, "model_id"),
                        format!(
                            "`{}/{m}` isn't in the project's catalogue; add the model first.",
                            change.provider
                        ),
                    )
                })?
                .entry()?,
        ),
        None => None,
    };
    let model = change.model.as_deref();
    let before = store::in_force(
        &mut *tx,
        project.id,
        &change.provider,
        model,
        change.starts_at,
    )
    .await?
    .filter(|b| !b.removed);
    let scheduled = store::scheduled(&mut *tx, project.id, &change.provider, model, now).await?;
    if change.removed && before.is_none() {
        return Err(ApiError::NotFound(
            "That model or provider has no price of the project's own then.".to_owned(),
        ));
    }
    let replaces = scheduled.iter().any(|s| s.starts_at == change.starts_at);
    if change.starts_at > now && !replaces && scheduled.len() >= MAX_SCHEDULED {
        return Err(ApiError::invalid(
            &param(at, "starts_at"),
            "A price takes up to 20 scheduled changes; cancel one first.",
        ));
    }
    if before.is_none()
        && scheduled.is_empty()
        && store::priced(&mut *tx, project.id, now).await? >= MAX_PRICED
    {
        return Err(ApiError::invalid(
            &param(at, "model_id"),
            "A project takes prices for up to 2,000 models and providers.",
        ));
    }
    let catalogue = entry
        .as_ref()
        .and_then(|e| catalogue_prices(state, e, providers))
        .and_then(|f| serde_json::to_value(f).ok());
    let prices = change
        .prices
        .as_ref()
        .map(|prices| match &change.over {
            Some(stored) => kaeso_core::stored::keeping(stored, prices),
            None => serde_json::to_value(prices),
        })
        .transpose()
        .map_err(ApiError::internal)?;
    let (kind, by) = creator_of(ctx);
    let id = ProjectPriceId::new().uuid();
    let replaced = store::insert(
        &mut *tx,
        &NewPrice {
            id,
            org_id: project.org_id,
            project_id: project.id,
            provider: &change.provider,
            model_id: model,
            starts_at: change.starts_at,
            prices: prices.as_ref(),
            percent: change.percent,
            removed: change.removed,
            note: &change.note,
            catalogue: catalogue.as_ref(),
            created_by_kind: kind,
            created_by_id: by,
            created_at: now,
        },
    )
    .await?;
    let row = store::get(&mut *tx, project.id, id)
        .await?
        .ok_or_else(|| ApiError::internal("new project price vanished"))?;
    let was = replaced.as_ref().or(before.as_ref());
    let action = if change.removed {
        Action::ProjectPriceRemove
    } else {
        Action::ProjectPriceSet
    };
    let mut event = ctx
        .audit(Some(OrgId::from_uuid(project.org_id)), action)
        .target("project_price", ProjectPriceId::from_uuid(id))
        .after(PriceVersionView::of(&row)?);
    if let Some(w) = was {
        event = event.before(PriceVersionView::of(w)?);
    }
    event.write(&mut *tx).await?;
    if let Some(m) = model {
        mirror(tx, project.id, &change.provider, m, now).await?;
    }
    Ok(row)
}

// An earlier release reads a model's prices from its overrides: they get the absolute prices in
// force now, or none.
async fn mirror(
    tx: &mut sqlx::PgConnection,
    project: Uuid,
    provider: &str,
    model: &str,
    now: OffsetDateTime,
) -> ApiResult<()> {
    let in_force = store::in_force(&mut *tx, project, provider, Some(model), now)
        .await?
        .filter(|v| !v.removed)
        .and_then(|v| v.prices);
    store::mirror(&mut *tx, project, provider, model, in_force.as_ref()).await?;
    Ok(())
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/prices",
    summary = "Sets the price the project pays for a model, or a percentage for every model of\n\
    a provider, or ends one, from now or a later start.",
    description = "Requests admitted from `starts_at` on are costed at it; earlier requests keep\n\
    what they cost. A model's own prices come first, then its percentage, then the provider's,\n\
    then the catalogue's price.",
    tag = "models",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    request_body = PriceSet,
    responses((status = 201, body = PriceVersionView))
)]
pub async fn set(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Body(req): Body<PriceSet>,
) -> ApiResult<(StatusCode, Json<PriceVersionView>)> {
    ensure_active(&ctx, MODELS_ARCHIVED)?;
    let providers = super::models::org_providers(&state, &ctx).await?;
    let now = state.clock.now();
    let change = read_set(&state, req, &providers, now, None)?;
    let project = ctx.project()?.project.id;
    let mut tx = state.pg.begin().await?;
    store::lock_project(&mut *tx, project).await?;
    let row = record(&state, &ctx, &mut tx, &providers, change, now, None).await?;
    tx.commit().await?;
    service::forget(&state, project).await;
    Ok((StatusCode::CREATED, Json(PriceVersionView::of(&row)?)))
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/prices/batch",
    summary = "Sets several prices together, such as a price list from a file: all of them, or\n\
    none when one is refused.",
    tag = "models",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    request_body = PriceBatch,
    responses((status = 201, body = List<PriceVersionView>))
)]
pub async fn batch(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Body(req): Body<PriceBatch>,
) -> ApiResult<(StatusCode, Json<List<PriceVersionView>>)> {
    ensure_active(&ctx, MODELS_ARCHIVED)?;
    if req.prices.is_empty() || req.prices.len() > MAX_BATCH {
        return Err(ApiError::invalid("prices", "Send 1 to 500 prices."));
    }
    let providers = super::models::org_providers(&state, &ctx).await?;
    let now = state.clock.now();
    let changes = req
        .prices
        .into_iter()
        .enumerate()
        .map(|(i, p)| read_set(&state, p, &providers, now, Some(i)))
        .collect::<ApiResult<Vec<_>>>()?;
    let project = ctx.project()?.project.id;
    let mut tx = state.pg.begin().await?;
    store::lock_project(&mut *tx, project).await?;
    let mut rows = Vec::with_capacity(changes.len());
    for (i, change) in changes.into_iter().enumerate() {
        rows.push(record(&state, &ctx, &mut tx, &providers, change, now, Some(i)).await?);
    }
    tx.commit().await?;
    service::forget(&state, project).await;
    let data = rows
        .iter()
        .map(PriceVersionView::of)
        .collect::<ApiResult<Vec<_>>>()?;
    Ok((StatusCode::CREATED, Json(List::complete(data))))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/prices/{price}",
    summary = "One version of a project's price.",
    tag = "models",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("price" = ProjectPriceId, Path)),
    responses((status = 200, body = PriceVersionView))
)]
pub async fn get(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
) -> ApiResult<Json<PriceVersionView>> {
    let id: ProjectPriceId = id_param(&id, "project price")?;
    let row = store::get(&state.pg, ctx.project()?.project.id, id.uuid())
        .await?
        .ok_or_else(|| ApiError::not_found("project price"))?;
    Ok(Json(PriceVersionView::of(&row)?))
}

#[utoipa::path(
    delete,
    path = "/orgs/{org}/projects/{project}/prices/{price}",
    summary = "Cancels a scheduled price before it starts.",
    description = "A version in force or past stays as history; set a new price instead.",
    tag = "models",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("price" = ProjectPriceId, Path)),
    responses((status = 204))
)]
pub async fn cancel(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
) -> ApiResult<StatusCode> {
    ensure_active(&ctx, MODELS_ARCHIVED)?;
    let id: ProjectPriceId = id_param(&id, "project price")?;
    let project = &ctx.project()?.project;
    let now = state.clock.now();
    let mut tx = state.pg.begin().await?;
    store::lock_project(&mut *tx, project.id).await?;
    let row = store::get(&mut *tx, project.id, id.uuid())
        .await?
        .ok_or_else(|| ApiError::not_found("project price"))?;
    if !store::delete_pending(&mut *tx, project.id, row.id, now).await? {
        return Err(ApiError::Conflict(
            "That price has started; set a new price or remove it instead.".to_owned(),
        ));
    }
    ctx.audit(
        Some(OrgId::from_uuid(project.org_id)),
        Action::ProjectPriceCancel,
    )
    .target("project_price", id)
    .before(PriceVersionView::of(&row)?)
    .write(&mut tx)
    .await?;
    tx.commit().await?;
    service::forget(&state, project.id).await;
    Ok(StatusCode::NO_CONTENT)
}

/// Refuses a price change through a model's overrides to a caller without `prices.manage`: the
/// models routes check only `models.manage`.
pub(crate) fn may_set_prices(ctx: &Ctx) -> ApiResult<()> {
    if ctx
        .project()?
        .rights
        .contains(kaeso_core::rights::ProjectRight::PricesManage)
    {
        return Ok(());
    }
    Err(ApiError::PermissionDenied(
        "Changing a model's prices needs the right `prices.manage` in this project.".into(),
    ))
}

/// The project's own prices for a model now, as entered, for its overrides.
pub(crate) async fn own_prices(
    db: impl sqlx::PgExecutor<'_>,
    project: Uuid,
    provider: &str,
    model: &str,
    now: OffsetDateTime,
) -> ApiResult<Option<PriceRow>> {
    Ok(store::in_force(db, project, provider, Some(model), now)
        .await?
        .filter(|v| !v.removed))
}

/// Sets the prices a model's overrides name, from now on: the prices in force with the changed
/// fields, keeping its percentage. Prices that end up empty end the project's price.
pub(crate) async fn set_from_overrides(
    state: &AppState,
    ctx: &Ctx,
    tx: &mut sqlx::PgConnection,
    providers: &OrgProviders,
    (provider, model): (&str, &str),
    patched: Patched,
) -> ApiResult<()> {
    let now = state.clock.now();
    let project = ctx.project()?.project.id;
    store::lock_project(&mut *tx, project).await?;
    if patched.removed
        && own_prices(&mut *tx, project, provider, model, now)
            .await?
            .is_none()
    {
        return Ok(());
    }
    let change = Change {
        provider: provider.to_owned(),
        model: Some(model.to_owned()),
        prices: patched.prices,
        percent: patched.percent,
        removed: patched.removed,
        starts_at: now,
        note: String::new(),
        over: patched.over,
    };
    record(state, ctx, tx, providers, change, now, None).await?;
    Ok(())
}

/// Ends the project's price for a model that leaves its catalogue: scheduled versions go, and
/// one in force ends now.
pub(crate) async fn end_for_model(
    state: &AppState,
    ctx: &Ctx,
    tx: &mut sqlx::PgConnection,
    providers: &OrgProviders,
    (provider, model): (&str, &str),
) -> ApiResult<()> {
    let now = state.clock.now();
    let project = &ctx.project()?.project;
    store::lock_project(&mut *tx, project.id).await?;
    for pending in store::scheduled(&mut *tx, project.id, provider, Some(model), now).await? {
        if store::delete_pending(&mut *tx, project.id, pending.id, now).await? {
            ctx.audit(
                Some(OrgId::from_uuid(project.org_id)),
                Action::ProjectPriceCancel,
            )
            .target("project_price", ProjectPriceId::from_uuid(pending.id))
            .before(PriceVersionView::of(&pending)?)
            .write(&mut *tx)
            .await?;
        }
    }
    set_from_overrides(
        state,
        ctx,
        tx,
        providers,
        (provider, model),
        Patched {
            prices: None,
            percent: None,
            removed: true,
            over: None,
        },
    )
    .await
}
