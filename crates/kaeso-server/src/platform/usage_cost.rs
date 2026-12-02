use axum::Json;
use axum::extract::State;
use kaeso_core::id::{OrgId, ProjectId};
use kaeso_store::pg::usage_cost as store;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::access::Ctx;
use super::error::{ApiError, ApiResult};
use super::json::Body as JsonBody;
use crate::platform::audit::Action;
use crate::platform::params::Path;
use crate::services::response_cache::forget;
use crate::state::AppState;

const ARCHIVED: &str = "The project is archived; its usage cost setting cannot change.";

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[schema(description = "Whether a project's replies say what each request cost.")]
pub struct ProjectUsageCost {
    #[doc = "Whether a reply's usage object carries `cost`, for the playground and for keys\n\
        whose owner has `costs.view`."]
    pub enabled: bool,
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/usage-cost",
    summary = "Whether the project's replies say what each request cost.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    responses((status = 200, body = ProjectUsageCost))
)]
pub async fn get_project(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
) -> ApiResult<Json<ProjectUsageCost>> {
    let p = &ctx.project()?.project;
    let enabled = store::project(&state.pg, ctx.org()?.org.id, p.id)
        .await?
        .ok_or_else(|| ApiError::not_found("project"))?;
    Ok(Json(ProjectUsageCost { enabled }))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A change to whether a project's replies say what each request cost.")]
pub struct ProjectUsageCostUpdate {
    #[doc = "Put `cost` into the usage object of replies and of a stream's last usage event.\n\
        Off leaves it out, for apps that refuse members their provider's API does not\n\
        define; the `kaeso-cost` header and the request log stay."]
    pub enabled: bool,
}

#[utoipa::path(
    patch,
    path = "/orgs/{org}/projects/{project}/usage-cost",
    summary = "Turns the cost in the usage object of the project's replies on or off.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    request_body = ProjectUsageCostUpdate,
    responses((status = 200, body = ProjectUsageCost))
)]
pub async fn update_project(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    JsonBody(req): JsonBody<ProjectUsageCostUpdate>,
) -> ApiResult<Json<ProjectUsageCost>> {
    let id = crate::platform::projects::ensure_active(&ctx, ARCHIVED)?;
    let org_id = ctx.org()?.org.id;
    let mut tx = state.pg.begin().await?;
    let before = store::project_for_update(&mut *tx, org_id, id)
        .await?
        .ok_or_else(|| ApiError::not_found("project"))?;
    if before != req.enabled {
        store::set_project(&mut *tx, org_id, id, req.enabled).await?;
        ctx.audit(
            Some(OrgId::from_uuid(org_id)),
            Action::UsageCostProjectUpdate,
        )
        .target("project", ProjectId::from_uuid(id))
        .before(serde_json::json!({ "enabled": before }))
        .after(serde_json::json!({ "enabled": req.enabled }))
        .write(&mut tx)
        .await?;
    }
    tx.commit().await?;
    if before != req.enabled {
        forget(&state, id).await;
    }
    Ok(Json(ProjectUsageCost {
        enabled: req.enabled,
    }))
}
