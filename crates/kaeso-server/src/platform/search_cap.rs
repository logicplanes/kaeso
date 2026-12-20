use axum::Json;
use axum::extract::State;
use kaeso_core::id::{OrgId, ProjectId};
use kaeso_store::pg::search_cap as store;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::access::Ctx;
use super::error::{ApiError, ApiResult};
use super::json::Body as JsonBody;
use crate::platform::audit::Action;
use crate::platform::params::Path;
use crate::services::response_cache::forget;
use crate::state::AppState;

const ARCHIVED: &str = "The project is archived; its search cap cannot change.";
const MAX: u16 = 50;

#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
#[schema(
    description = "How many searches Kaeso lets a web search run when a spend budget applies and \
                   the app sent no cap."
)]
pub struct ProjectSearchCap {
    #[doc = "The searches a web search may run, which Kaeso sets as `max_uses` on Claude's\n\
        tool or as `max_tool_calls` on an OpenAI Responses request when the app sent neither and\n\
        a spend budget applies, so the budget holds what it costs at most. 0 sets none, and\n\
        such a request is refused. 5 by default."]
    #[schema(minimum = 0, maximum = 50)]
    pub searches: u16,
}

#[utoipa::path(
    get,
    path = "/orgs/{org}/projects/{project}/search-cap",
    summary = "The searches Kaeso caps an uncapped web search at under a spend budget.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    responses((status = 200, body = ProjectSearchCap))
)]
pub async fn get_project(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
) -> ApiResult<Json<ProjectSearchCap>> {
    let p = &ctx.project()?.project;
    let searches = store::project(&state.pg, ctx.org()?.org.id, p.id)
        .await?
        .ok_or_else(|| ApiError::not_found("project"))?;
    Ok(Json(ProjectSearchCap {
        searches: u16::try_from(searches).unwrap_or(0),
    }))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "A change to the searches Kaeso caps an uncapped web search at.")]
pub struct ProjectSearchCapUpdate {
    #[doc = "0 to 50 searches; 0 refuses a web search without a cap under a spend budget."]
    #[schema(minimum = 0, maximum = 50)]
    pub searches: u16,
}

#[utoipa::path(
    patch,
    path = "/orgs/{org}/projects/{project}/search-cap",
    summary = "Changes the searches Kaeso caps an uncapped web search at under a spend budget.",
    tag = "projects",
    params(("org" = OrgId, Path), ("project" = ProjectId, Path)),
    request_body = ProjectSearchCapUpdate,
    responses((status = 200, body = ProjectSearchCap))
)]
pub async fn update_project(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(_p): Path<(String, String)>,
    JsonBody(req): JsonBody<ProjectSearchCapUpdate>,
) -> ApiResult<Json<ProjectSearchCap>> {
    if req.searches > MAX {
        return Err(ApiError::invalid(
            "searches",
            format!("`searches` is 0 to {MAX}."),
        ));
    }
    let id = crate::platform::projects::ensure_active(&ctx, ARCHIVED)?;
    let org_id = ctx.org()?.org.id;
    let next = i16::try_from(req.searches).unwrap_or(0);
    let mut tx = state.pg.begin().await?;
    let before = store::project_for_update(&mut *tx, org_id, id)
        .await?
        .ok_or_else(|| ApiError::not_found("project"))?;
    if before != next {
        store::set_project(&mut *tx, org_id, id, next).await?;
        ctx.audit(
            Some(OrgId::from_uuid(org_id)),
            Action::SearchCapProjectUpdate,
        )
        .target("project", ProjectId::from_uuid(id))
        .before(serde_json::json!({ "searches": before }))
        .after(serde_json::json!({ "searches": next }))
        .write(&mut tx)
        .await?;
    }
    tx.commit().await?;
    if before != next {
        forget(&state, id).await;
    }
    Ok(Json(ProjectSearchCap {
        searches: req.searches,
    }))
}
