use axum::Json;
use axum::extract::State;
use kaeso_store::pg::announcements as store;
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::ToSchema;

use crate::platform::access::Ctx;
use crate::platform::audit::Action;
use crate::platform::error::ApiResult;
use crate::platform::json::Body;
use crate::services::announcements as service;
use crate::state::AppState;

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "Whether this install shows what Kaeso's maintainers announce.")]
pub struct InstanceAnnouncementsView {
    #[doc = "The instance admins' switch."]
    pub enabled: bool,
    #[doc = "Whether people are shown announcements: the switch is on and nothing else stops them."]
    pub shown: bool,
    #[doc = "What stops them whatever the switch says: `config`, `demo`, `update_checks` or `release_server`; `null` when nothing does."]
    #[schema(example = json!(null))]
    pub stopped_by: Option<&'static str>,
}

fn view(state: &AppState, enabled: bool) -> InstanceAnnouncementsView {
    let stopped = service::stopped_by(&state.config);
    InstanceAnnouncementsView {
        enabled,
        shown: enabled && stopped.is_none(),
        stopped_by: stopped.map(service::StoppedBy::as_str),
    }
}

#[utoipa::path(
    get,
    path = "/instance/announcements",
    summary = "Whether this install shows what Kaeso's maintainers announce.",
    tag = "instance",
    responses((status = 200, body = InstanceAnnouncementsView))
)]
pub async fn get(State(state): State<AppState>) -> ApiResult<Json<InstanceAnnouncementsView>> {
    let enabled = store::settings(&state.pg).await?.enabled;
    Ok(Json(view(&state, enabled)))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "Whether this install shows announcements.")]
pub struct InstanceAnnouncementsChange {
    #[doc = "On shows each person an announcement once; off fetches and shows none."]
    pub enabled: bool,
}

#[utoipa::path(
    patch,
    path = "/instance/announcements",
    summary = "Turns announcements from Kaeso's maintainers on or off for everyone.",
    tag = "instance",
    request_body = InstanceAnnouncementsChange,
    responses((status = 200, body = InstanceAnnouncementsView))
)]
pub async fn set(
    State(state): State<AppState>,
    ctx: Ctx,
    Body(req): Body<InstanceAnnouncementsChange>,
) -> ApiResult<Json<InstanceAnnouncementsView>> {
    let mut tx = state.pg.begin().await?;
    let before = store::settings(&mut *tx).await?;
    store::set_enabled(&mut *tx, req.enabled).await?;
    // While they are off nobody hears that one was taken back, so none shows again before the next
    // list is read.
    if !req.enabled {
        store::forget_list(&mut *tx).await?;
    }
    ctx.audit(None, Action::InstanceAnnouncements)
        .before(json!({ "enabled": before.enabled }))
        .after(json!({ "enabled": req.enabled }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok(Json(view(&state, req.enabled)))
}
