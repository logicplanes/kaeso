use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use kaeso_core::catalogue::resolve::{Catalogue, spelling, validate_alias_name};
use std::collections::{BTreeSet, HashMap};

use kaeso_codecs::HeaderList;
use kaeso_core::catalogue::route::{self, AppFormat, BestBy, Feature, Step, Traced};
use kaeso_core::id::{
    AliasId, ApiKeyId, CatalogueModelId, OrgId, ProjectId, ServiceAccountId, UserId,
};
use kaeso_store::pg::catalogue::{self, AliasRow};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::{MODELS_ARCHIVED, ensure_active};
use crate::platform::access::Ctx;
use crate::platform::audit::Action;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::json::Body;
use crate::platform::params::Path;
use crate::services::catalogue as service;
use crate::services::measurements;
use crate::state::AppState;

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "An alias: a name apps send as `model`, and the route requests take.")]
pub struct AliasView {
    #[doc = "Id."]
    pub id: AliasId,
    #[doc = "The name apps send as `model`."]
    #[schema(example = "chat-default")]
    pub name: String,
    #[doc = "The route: the steps a request takes, from the first model to its\n\
        fallbacks."]
    pub route: Step,
    #[doc = "Every model the route names, in the order the route first names them."]
    pub models: Vec<RouteModel>,
    #[doc = "Whether the name is also a real model's name, which the alias hides\n\
        in this project."]
    pub shadows_model: bool,
    #[doc = "The project's other aliases whose names differ from this one only in\n\
        case, `_` or `-`. A request that spells the name out, such as `Opus 5.5`\n\
        for `opus-5.5`, reaches neither this alias nor them; exact names still do.\n\
        Creating or renaming refuses such names, so this lists pairs saved before."]
    pub spelled_like: Vec<String>,
    #[doc = "Created."]
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[doc = "Last changed."]
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "A model a route names.")]
pub struct RouteModel {
    #[doc = "The catalogue entry."]
    pub catalogue_model_id: CatalogueModelId,
    #[doc = "The model as `provider/model`, or none when it was removed from the\n\
        catalogue: requests then skip its steps."]
    #[schema(example = "anthropic/claude-sonnet-4-5")]
    pub target: Option<String>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "The project's aliases.")]
pub struct AliasList {
    #[doc = "The aliases."]
    pub data: Vec<AliasView>,
    #[doc = "Whether more items follow: never, the list is complete."]
    pub has_more: bool,
    #[doc = "Always `null`."]
    pub next_cursor: Option<String>,
    #[doc = "The aliases a newer version of Kaeso saved with a step or a rule this\n\
        one doesn't know. Requests that name one are refused until Kaeso is\n\
        updated or the alias is deleted."]
    pub unreadable: Vec<UnreadableAliasView>,
}

#[derive(Clone, Debug, Serialize, ToSchema)]
#[schema(description = "An alias whose route only a newer version of Kaeso can read.")]
pub struct UnreadableAliasView {
    #[doc = "Id."]
    pub id: AliasId,
    #[doc = "The name apps send as `model`."]
    #[schema(example = "chat-default")]
    pub name: String,
    #[doc = "Every model the stored route names."]
    pub models: Vec<RouteModel>,
}

async fn named_models(state: &AppState, project: uuid::Uuid) -> ApiResult<Catalogue> {
    let entries = catalogue::list(&state.pg, project).await?;
    Ok(Catalogue::new(
        entries
            .iter()
            .map(catalogue::EntryRow::entry)
            .collect::<Result<_, _>>()?,
        Vec::new(),
    ))
}

fn route_model(models: &Catalogue, id: CatalogueModelId) -> RouteModel {
    RouteModel {
        catalogue_model_id: id,
        target: models
            .model(id)
            .map(|e| format!("{}/{}", e.provider, e.model_id)),
    }
}

async fn views(
    state: &AppState,
    project: uuid::Uuid,
    rows: Vec<AliasRow>,
    names: &[(uuid::Uuid, String)],
) -> ApiResult<Vec<AliasView>> {
    let mut by_spelling: HashMap<String, Vec<(uuid::Uuid, &str)>> = HashMap::new();
    for (id, name) in names {
        by_spelling
            .entry(spelling(name))
            .or_default()
            .push((*id, name));
    }
    let domain = named_models(state, project).await?;
    let loaded = state.kpmr.current();
    Ok(rows
        .into_iter()
        .map(|a| AliasView {
            id: AliasId::from_uuid(a.id),
            shadows_model: domain.shadows(&a.name, &loaded.snapshot),
            spelled_like: by_spelling
                .get(&spelling(&a.name))
                .into_iter()
                .flatten()
                .filter(|(id, _)| *id != a.id)
                .map(|(_, name)| (*name).to_owned())
                .collect(),
            models: a
                .route
                .models_in_order()
                .into_iter()
                .map(|id| route_model(&domain, id))
                .collect(),
            name: a.name,
            route: a.route,
            created_at: a.created_at,
            updated_at: a.updated_at,
        })
        .collect())
}

async fn one(state: &AppState, row: AliasRow) -> ApiResult<AliasView> {
    let project = row.project_id;
    let names = catalogue::alias_names(&state.pg, project).await?;
    views(state, project, vec![row], &names)
        .await?
        .pop()
        .ok_or_else(|| ApiError::not_found("alias"))
}

pub(super) async fn check_route(
    state: &AppState,
    project: uuid::Uuid,
    route: &Step,
) -> ApiResult<()> {
    let rows = catalogue::list(&state.pg, project).await?;
    let providers = service::project_models(state, project)
        .await?
        .providers
        .clone();
    let mut known = HashMap::with_capacity(rows.len());
    for row in &rows {
        let entry = row.entry()?;
        let decides =
            service::effective(state, &entry, &providers).is_some_and(|e| e.labels_requests());
        known.insert(
            row.id,
            if decides {
                route::Known::Decides
            } else {
                route::Known::Model
            },
        );
    }
    route
        .validate(&|m| {
            known
                .get(&m.uuid())
                .copied()
                .unwrap_or(route::Known::Missing)
        })
        .map_err(|e| ApiError::invalid(&e.param, e.message))
}

fn check_name(name: &str) -> ApiResult<()> {
    validate_alias_name(name).map_err(|m| ApiError::invalid("name", format!("An alias {m}.")))
}

// Apps that send display names (`Opus 5.5`) would reach neither of two names that spell alike. A
// name already held is left alone: it is this alias's own, or the unique constraint's 409.
async fn check_spelling(
    db: &mut sqlx::PgConnection,
    project: uuid::Uuid,
    name: &str,
    own: Option<uuid::Uuid>,
) -> ApiResult<()> {
    catalogue::lock_alias_names(&mut *db, project).await?;
    let spelled = spelling(name);
    let names = catalogue::alias_names(&mut *db, project).await?;
    if names.iter().any(|(_, existing)| existing == name) {
        return Ok(());
    }
    match names
        .into_iter()
        .find(|(id, other)| Some(*id) != own && spelling(other) == spelled)
    {
        Some((_, other)) => Err(ApiError::invalid(
            "name",
            format!(
                "The alias `{other}` differs from this name only in case, `_` or `-`; choose another name."
            ),
        )),
        None => Ok(()),
    }
}

fn audited(name: &str, route: &Step) -> serde_json::Value {
    serde_json::json!({ "name": name, "route": route })
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A new alias.")]
pub struct AliasCreate {
    #[doc = "The name."]
    #[schema(example = "chat-default")]
    pub name: String,
    #[doc = "The route. A single model is `{\"type\": \"model\", \"model\": \"model_…\"}`."]
    pub route: Step,
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/aliases",
    summary = "Creates an alias.",
    description = "Every model the route names must be in the project's catalogue. A\n\
    route has at most 32 steps and is at most 12 steps deep; a refused route\n\
    names the field in `param`, such as `route.fallback.model`. Send a route to\n\
    `POST …/aliases/trace` first to see the models a request would try.",
    tag = "models",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    request_body = AliasCreate,
    responses((status = 201, body = AliasView))
)]
pub async fn create(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Body(req): Body<AliasCreate>,
) -> ApiResult<(StatusCode, Json<AliasView>)> {
    ensure_active(&ctx, MODELS_ARCHIVED)?;
    check_name(&req.name)?;
    let project = ctx.project()?.project.clone();
    check_route(&state, project.id, &req.route).await?;
    let id = AliasId::new();
    let mut tx = state.pg.begin().await?;
    check_spelling(&mut tx, project.id, &req.name, None).await?;
    if !catalogue::insert_alias(
        &mut *tx,
        id.uuid(),
        project.org_id,
        project.id,
        &req.name,
        &req.route,
    )
    .await?
    {
        return Err(ApiError::Conflict(format!(
            "The alias `{}` exists in this project.",
            req.name
        )));
    }
    ctx.audit(Some(ctx.org()?.id()), Action::AliasCreate)
        .target("alias", id)
        .after(audited(&req.name, &req.route))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    service::forget(&state, project.id).await;
    let row = stored_alias(&state, project.id, id.uuid()).await?;
    Ok((StatusCode::CREATED, Json(one(&state, row).await?)))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/aliases",
    summary = "The project's aliases.",
    tag = "models",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    responses((status = 200, body = AliasList))
)]
pub async fn list(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
) -> ApiResult<Json<AliasList>> {
    let project = ctx.project()?.project.id;
    let stored = catalogue::list_aliases(&state.pg, project).await?;
    let names = catalogue::alias_names(&state.pg, project).await?;
    let unreadable = if stored.unreadable.is_empty() {
        Vec::new()
    } else {
        let models = named_models(&state, project).await?;
        stored
            .unreadable
            .into_iter()
            .map(|a| UnreadableAliasView {
                id: AliasId::from_uuid(a.id),
                models: a
                    .models
                    .into_iter()
                    .map(|id| route_model(&models, id))
                    .collect(),
                name: a.name,
            })
            .collect()
    };
    Ok(Json(AliasList {
        data: views(&state, project, stored.readable, &names).await?,
        has_more: false,
        next_cursor: None,
        unreadable,
    }))
}

async fn alias_row(state: &AppState, ctx: &Ctx, id: &str) -> ApiResult<AliasRow> {
    let id: AliasId = id.parse().map_err(|_| ApiError::not_found("alias"))?;
    stored_alias(state, ctx.project()?.project.id, id.uuid()).await
}

async fn stored_alias(
    state: &AppState,
    project: uuid::Uuid,
    id: uuid::Uuid,
) -> ApiResult<AliasRow> {
    catalogue::get_alias(&state.pg, project, id)
        .await?
        .ok_or_else(|| ApiError::not_found("alias"))?
        .map_err(|unreadable| ApiError::Conflict(unreadable.refused().to_string()))
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/aliases/{alias}",
    summary = "One alias.",
    tag = "models",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("alias" = AliasId, Path)),
    responses((status = 200, body = AliasView))
)]
pub async fn get(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
) -> ApiResult<Json<AliasView>> {
    let row = alias_row(&state, &ctx, &id).await?;
    Ok(Json(one(&state, row).await?))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "Alias changes.")]
pub struct AliasUpdate {
    #[doc = "A new name."]
    pub name: Option<String>,
    #[doc = "A new route."]
    pub route: Option<Step>,
}

#[utoipa::path(
    patch,
    path = "/orgs/{org}/projects/{project}/aliases/{alias}",
    summary = "Renames an alias or changes its route. Requests take the new route at once.",
    description = "Send only what changes. The route is checked as on create; send it to\n\
    `POST …/aliases/trace` first to see the models a request would try.",
    tag = "models",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("alias" = AliasId, Path)),
    request_body = AliasUpdate,
    responses((status = 200, body = AliasView))
)]
pub async fn update(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
    Body(req): Body<AliasUpdate>,
) -> ApiResult<Json<AliasView>> {
    ensure_active(&ctx, MODELS_ARCHIVED)?;
    let row = alias_row(&state, &ctx, &id).await?;
    if let Some(name) = &req.name {
        check_name(name)?;
    }
    if let Some(route) = &req.route {
        check_route(&state, row.project_id, route).await?;
    }
    let mut tx = state.pg.begin().await?;
    if let Some(name) = &req.name {
        check_spelling(&mut tx, row.project_id, name, Some(row.id)).await?;
    }
    let name = req.name.clone().unwrap_or_else(|| row.name.clone());
    let route = req.route.clone().unwrap_or_else(|| row.route.clone());
    match catalogue::update_alias(
        &mut tx,
        row.project_id,
        row.id,
        req.name.as_deref(),
        req.route.as_ref(),
    )
    .await?
    {
        None => {
            return Err(ApiError::Conflict(format!(
                "The alias `{name}` exists in this project."
            )));
        }
        Some(false) => return Err(ApiError::not_found("alias")),
        Some(true) => {}
    }
    ctx.audit(Some(ctx.org()?.id()), Action::AliasUpdate)
        .target("alias", AliasId::from_uuid(row.id))
        .before(audited(&row.name, &row.route))
        .after(audited(&name, &route))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    service::forget(&state, row.project_id).await;
    let row = stored_alias(&state, row.project_id, row.id).await?;
    Ok(Json(one(&state, row).await?))
}

#[utoipa::path(
    delete,
    path = "/orgs/{org}/projects/{project}/aliases/{alias}",
    summary = "Removes an alias, also one only a newer version of Kaeso can read.",
    tag = "models",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path), ("alias" = AliasId, Path)),
    responses((status = 204))
)]
pub async fn delete(
    State(state): State<AppState>,
    ctx: Ctx,
    Path((_o, _p, id)): Path<(String, String, String)>,
) -> ApiResult<StatusCode> {
    ensure_active(&ctx, MODELS_ARCHIVED)?;
    let id: AliasId = id.parse().map_err(|_| ApiError::not_found("alias"))?;
    let project = ctx.project()?.project.id;
    let mut tx = state.pg.begin().await?;
    let (name, route) = catalogue::delete_alias(&mut *tx, project, id.uuid())
        .await?
        .ok_or_else(|| ApiError::not_found("alias"))?;
    ctx.audit(Some(ctx.org()?.id()), Action::AliasDelete)
        .target("alias", id)
        .before(serde_json::json!({ "name": name, "route": route }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    service::forget(&state, project).await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A route, saved or not, and a request to send through it.")]
pub struct RouteTraceRequest {
    #[doc = "The route."]
    pub route: Step,
    #[doc = "The alias the route belongs to, so splits draw as they do for its\n\
        requests; none for an alias that isn't saved yet."]
    #[serde(default)]
    pub alias: Option<AliasId>,
    #[doc = "The request."]
    pub request: TracedRequest,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "What the gateway knows about a request when it picks a route's steps.")]
pub struct TracedRequest {
    #[doc = "Headers the app sends, up to 20."]
    #[serde(default)]
    pub headers: Vec<TestHeader>,
    #[doc = "The API format the app speaks."]
    #[serde(default)]
    pub format: Option<AppFormat>,
    #[doc = "What the request uses."]
    #[serde(default)]
    pub features: BTreeSet<Feature>,
    #[doc = "The request's input tokens."]
    #[serde(default)]
    pub input_tokens: u64,
    #[doc = "The request's output limit in tokens. A `best` step by `cost` counts\n\
        the output the route's models wrote for recent requests, but no more than\n\
        this."]
    #[serde(default)]
    pub max_output_tokens: Option<u64>,
    #[doc = "The API key it is sent with."]
    #[serde(default)]
    pub key: Option<ApiKeyId>,
    #[doc = "The member it is sent by, such as the owner of `key`."]
    #[serde(default)]
    pub member: Option<UserId>,
    #[doc = "The service account it is sent by, such as the owner of `key`."]
    #[serde(default)]
    pub service_account: Option<ServiceAccountId>,
    #[doc = "Stands in for the request's id where a split draws anew: the same\n\
        seed draws the same branches."]
    #[serde(default)]
    pub seed: u64,
    #[doc = "The label each `classify` step gives the request, by the step's path,\n\
        such as `route` or `route.else`, or `else`. A step left out takes `else`;\n\
        no decision model is asked."]
    #[serde(default)]
    #[schema(example = json!({ "route": "complex" }))]
    pub labels: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A header a tested request sends.")]
pub struct TestHeader {
    #[doc = "The name, lowercase."]
    #[schema(example = "x-plan")]
    pub name: String,
    #[doc = "The value."]
    #[schema(example = "enterprise")]
    pub value: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "The steps a request takes through a route, in order.")]
pub struct RouteTrace {
    #[doc = "Every condition, split and `best` step the request passes and every\n\
        model it would try, in order; each model after the first is tried when one\n\
        before it fails for a reason its step or a `best` step around it moves on\n\
        for."]
    pub steps: Vec<TraceStep>,
    #[doc = "Every `best` step of the route with its branches' numbers for this\n\
        request, also the ones it doesn't reach, such as behind a condition."]
    pub rankings: Vec<TraceRanking>,
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "A `best` step of a route and how it ranks its branches for a request.")]
pub struct TraceRanking {
    #[doc = "Where the step is in the route."]
    pub path: String,
    #[doc = "What the step compares its branches by."]
    pub by: BestBy,
    #[doc = "The branches in the order it tries them, each from 0."]
    pub order: Vec<u32>,
    #[doc = "Whether the first branch goes first to be measured: it has too few\n\
        recent samples to be compared, and a small share of requests tries it."]
    pub explored: bool,
    #[doc = "Whether measurements could be read. Without them the step takes its\n\
        branches in the route's order."]
    pub measured: bool,
    #[doc = "Every branch in the route's order, with the number it is compared by."]
    pub branches: Vec<TraceBranch>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
#[schema(description = "A step a traced request passes.")]
pub enum TraceStep {
    #[doc = "A model the request would try."]
    Model {
        #[doc = "Where the step is in the route, such as `route.fallback`."]
        path: String,
        #[doc = "The model."]
        catalogue_model_id: CatalogueModelId,
        #[doc = "Which try it is, from 1."]
        attempt: u32,
    },
    #[doc = "A `classify` step the request passes."]
    Classify {
        #[doc = "Where the step is in the route."]
        path: String,
        #[doc = "The decision model the step asks for the request's label."]
        catalogue_model_id: CatalogueModelId,
        #[doc = "The label that chose the branch the request takes, or `else`."]
        label: String,
    },
    #[doc = "A condition the request passes."]
    Condition {
        #[doc = "Where the step is in the route."]
        path: String,
        #[doc = "Whether the request takes `then`."]
        holds: bool,
        #[doc = "Whether each rule holds, in the condition's order."]
        rules: Vec<bool>,
    },
    #[doc = "A split the request passes."]
    Split {
        #[doc = "Where the step is in the route."]
        path: String,
        #[doc = "The branch it takes, from 0."]
        branch: u32,
        #[doc = "The branch's weight in percent."]
        weight: u8,
        #[doc = "Its draw from 0 to 99, which falls into the branch's share."]
        draw: u8,
    },
    #[doc = "A `best` step the request passes."]
    Best {
        #[doc = "Where the step is in the route."]
        path: String,
        #[doc = "What the step compares its branches by."]
        by: BestBy,
        #[doc = "The branch it tries first, from 0."]
        branch: u32,
        #[doc = "The branches in the order it tries them, each from 0."]
        order: Vec<u32>,
        #[doc = "Whether the first branch goes first to be measured: it has too few\n\
            recent samples to be compared, and a small share of requests tries it."]
        explored: bool,
        #[doc = "Whether measurements could be read. Without them the step takes its\n\
            branches in the route's order."]
        measured: bool,
        #[doc = "Every branch in the route's order, with the number it is compared by."]
        branches: Vec<TraceBranch>,
    },
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "A branch of a `best` step and the number it is compared by now.")]
pub struct TraceBranch {
    #[doc = "The first model the request reaches in the branch, whose number counts."]
    pub catalogue_model_id: Option<CatalogueModelId>,
    #[doc = "The number in the unit of the step's `by`: for `latency` milliseconds to\n\
        the first token of a streamed request, or to the whole reply of another, for\n\
        `throughput` output tokens per 1000 seconds, for `cost` billionths of a US\n\
        dollar for this request, for `least_busy` the requests in flight at the\n\
        gateway that answers. None when it isn't known."]
    #[schema(example = 412)]
    pub value: Option<u64>,
    #[doc = "For `latency` and `throughput`: how many recent requests the number\n\
        averages, older ones counting less. Below 5 the branch isn't compared and\n\
        gets a small share of requests instead."]
    #[schema(example = 37)]
    pub samples: Option<u32>,
}

#[utoipa::path(
    post,
    path = "/orgs/{org}/projects/{project}/aliases/trace",
    summary = "Shows the steps a request would take through a route, without sending it.",
    description = "Checks the route as saving it would, then sends the request's facts\n\
    through it: the conditions it passes, the branch each split draws, the branch\n\
    each `classify` step takes for the label the request names, what each `best`\n\
    step chooses by its branches' current numbers and every model it would try in\n\
    order. Nothing is called or logged.",
    tag = "models",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    request_body = RouteTraceRequest,
    responses((status = 200, body = RouteTrace))
)]
pub async fn trace(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    Body(req): Body<RouteTraceRequest>,
) -> ApiResult<Json<RouteTrace>> {
    let project = ctx.project()?.project.id;
    check_route(&state, project, &req.route).await?;
    let r = req.request;
    let pairs: Vec<(String, String)> = r.headers.into_iter().map(|h| (h.name, h.value)).collect();
    route::check_test_headers("request.headers", &pairs)
        .map_err(|e| ApiError::invalid(&e.param, e.message))?;
    let mut headers = HeaderList::new();
    for (name, value) in pairs {
        headers.push(name, value);
    }
    let caller = r
        .key
        .map(|k| k.uuid())
        .or(r.member.map(|m| m.uuid()))
        .or(r.service_account.map(|s| s.uuid()));
    let classify_steps: HashMap<String, &route::ClassifyStep> =
        req.route.classify_steps().into_iter().collect();
    let labels = given_labels(&classify_steps, &r.labels)?;
    let models = service::project_models(&state, project).await?;
    let org = ctx.org()?.id().uuid();
    let named = r.key.is_some() || r.member.is_some() || r.service_account.is_some();
    let access = models.access(
        r.key.map(|k| k.uuid()),
        r.member.map(|m| m.uuid()),
        r.service_account.map(|s| s.uuid()),
    );
    let compared = measurements::Compared::of(&state.valkey, org, &req.route, &models.catalogue);
    let scores = match &compared {
        Some(c) => {
            let read: Option<Vec<Option<measurements::Record>>> =
                measurements::read(&state.valkey, &c.keys())
                    .await
                    .map(|values| {
                        values
                            .iter()
                            .map(|v| v.as_deref().and_then(measurements::Record::parse))
                            .collect()
                    });
            c.scores(
                &state,
                &models.catalogue,
                &models.providers,
                measurements::Ask {
                    input: r.input_tokens,
                    cap: r.max_output_tokens,
                    streamed: r.features.contains(&Feature::Streaming),
                },
                read.as_deref(),
                state.clock.now(),
                &|m| !named || access.allows(m.uuid()),
            )
        }
        None => route::Scores::default(),
    };
    let facts = route::Facts {
        alias: req.alias.map(|a| a.uuid()).unwrap_or_default(),
        request: uuid::Uuid::from_u64_pair(r.seed, 0),
        caller,
        format: r.format,
        headers: &headers,
        uses: &r.features,
        input_tokens: r.input_tokens,
        scores: &scores,
        labels: &labels,
        key: r.key,
        member: r.member,
        service_account: r.service_account,
    };
    let mut attempt = 0;
    let steps = req
        .route
        .trace(&facts)
        .into_iter()
        .filter_map(|t| {
            Some(match t {
                Traced::Classify { path, branch } => {
                    let step = classify_steps.get(&path)?;
                    TraceStep::Classify {
                        label: step.label(branch).to_owned(),
                        catalogue_model_id: step.model,
                        path,
                    }
                }
                Traced::Model { path, step, .. } => {
                    attempt += 1;
                    TraceStep::Model {
                        path,
                        catalogue_model_id: step.model,
                        attempt,
                    }
                }
                Traced::Condition { path, rules, holds } => {
                    TraceStep::Condition { path, holds, rules }
                }
                Traced::Split {
                    path,
                    branch,
                    weight,
                    draw,
                } => TraceStep::Split {
                    path,
                    branch: u32::try_from(branch).unwrap_or(u32::MAX),
                    weight,
                    draw,
                },
                Traced::Best { path, by, ranking } => {
                    let r = ranked(path, by, &ranking, scores.live);
                    TraceStep::Best {
                        branch: r.order.first().copied().unwrap_or(0),
                        path: r.path,
                        by: r.by,
                        order: r.order,
                        explored: r.explored,
                        measured: r.measured,
                        branches: r.branches,
                    }
                }
            })
        })
        .collect();
    let rankings = req
        .route
        .rankings(&facts)
        .into_iter()
        .map(|r| ranked(r.path, r.by, &r.ranking, scores.live))
        .collect();
    Ok(Json(RouteTrace { steps, rankings }))
}

fn given_labels(
    steps: &HashMap<String, &route::ClassifyStep>,
    given: &std::collections::BTreeMap<String, String>,
) -> ApiResult<route::Labels> {
    let mut labels = route::Labels::new();
    for (path, label) in given {
        let Some(step) = steps.get(path) else {
            return Err(ApiError::invalid(
                "request.labels",
                "Name each `classify` step by its path, such as `route.else`.",
            ));
        };
        let branch = if label == route::ELSE_LABEL {
            None
        } else {
            Some(
                step.branches
                    .iter()
                    .position(|b| &b.label == label)
                    .ok_or_else(|| {
                        ApiError::invalid(
                            "request.labels",
                            "Give each `classify` step one of its labels or `else`.",
                        )
                    })?,
            )
        };
        labels.insert(path.clone(), branch);
    }
    Ok(labels)
}

fn ranked(path: String, by: BestBy, ranking: &route::Ranking, measured: bool) -> TraceRanking {
    let at = |b: &usize| u32::try_from(*b).unwrap_or(u32::MAX);
    TraceRanking {
        path,
        by,
        order: ranking.order.iter().map(at).collect(),
        explored: ranking.explored,
        measured,
        branches: ranking
            .candidates
            .iter()
            .map(|c| TraceBranch {
                catalogue_model_id: c.model,
                value: c.value,
                samples: c.samples,
            })
            .collect(),
    }
}
