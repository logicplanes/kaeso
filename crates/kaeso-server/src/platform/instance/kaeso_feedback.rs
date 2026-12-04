use axum::Json;
use axum::extract::State;
use kaeso_store::pg::kaeso_feedback as store;
use serde::{Deserialize, Serialize};
use serde_json::json;
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::platform::access::Ctx;
use crate::platform::audit::Action;
use crate::platform::error::ApiResult;
use crate::platform::json::Body;
use crate::services::kaeso_feedback as service;
use crate::state::AppState;

#[derive(Debug, Serialize, ToSchema)]
#[schema(description = "The key this install signs its feedback with.")]
pub struct FeedbackKeyView {
    #[doc = "The first 16 hex characters of the public key's SHA-256; the release server shows the same."]
    #[schema(example = "b600306cfa76723f")]
    pub fingerprint: String,
    #[doc = "When the release server took the key; `null` until the next feedback registers it."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub registered_at: Option<OffsetDateTime>,
}

#[derive(Debug, Serialize, ToSchema)]
#[schema(
    description = "Feedback from the console to Kaeso's maintainers: whether people are offered it, and the install's key."
)]
pub struct InstanceFeedbackView {
    #[doc = "The instance admins' switch."]
    pub enabled: bool,
    #[doc = "Whether signed-in people see Send feedback in the account menu: the switch is on and nothing else stops it."]
    pub offered: bool,
    #[doc = "What stops it whatever the switch says: `config`, `update_checks`, `release_server` or `demo`; `null` when nothing does."]
    #[schema(example = json!(null))]
    pub stopped_by: Option<&'static str>,
    #[doc = "The host feedback goes to; `null` when the release server takes none."]
    #[schema(example = "update.kaeso.app")]
    pub destination: Option<String>,
    #[doc = "The signing key the release server knows this install by; `null` until the first feedback."]
    pub key: Option<FeedbackKeyView>,
    #[doc = "When someone last sent feedback from this install."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_sent_at: Option<OffsetDateTime>,
}

async fn view(state: &AppState) -> ApiResult<InstanceFeedbackView> {
    let row = store::get(&state.pg).await?;
    let stopped = service::stopped_by(&state.config, row.enabled);
    Ok(InstanceFeedbackView {
        enabled: row.enabled,
        offered: stopped.is_none(),
        stopped_by: stopped
            .filter(|s| *s != service::StoppedBy::Admin)
            .map(service::StoppedBy::as_str),
        destination: service::endpoint(&state.config, service::FEEDBACK_PATH)
            .and_then(|u| u.host_str().map(str::to_owned)),
        key: service::public_key(&row).map(|k| FeedbackKeyView {
            fingerprint: service::fingerprint(&k),
            registered_at: row.registered_at,
        }),
        last_sent_at: row.last_sent_at,
    })
}

#[utoipa::path(
    get,
    path = "/instance/feedback",
    summary = "Feedback from the console to Kaeso's maintainers: whether it is offered, and the install's signing key.",
    tag = "instance",
    responses((status = 200, body = InstanceFeedbackView))
)]
pub async fn get(State(state): State<AppState>) -> ApiResult<Json<InstanceFeedbackView>> {
    Ok(Json(view(&state).await?))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "Whether signed-in people may send feedback from the console.")]
pub struct InstanceFeedbackChange {
    #[doc = "On offers Send feedback in the account menu; off hides it for everyone."]
    pub enabled: bool,
}

#[utoipa::path(
    patch,
    path = "/instance/feedback",
    summary = "Turns Send feedback in the console on or off for everyone.",
    tag = "instance",
    request_body = InstanceFeedbackChange,
    responses((status = 200, body = InstanceFeedbackView))
)]
pub async fn set(
    State(state): State<AppState>,
    ctx: Ctx,
    Body(req): Body<InstanceFeedbackChange>,
) -> ApiResult<Json<InstanceFeedbackView>> {
    let mut tx = state.pg.begin().await?;
    let before = store::get(&mut *tx).await?;
    store::set_enabled(&mut *tx, req.enabled).await?;
    ctx.audit(None, Action::InstanceFeedback)
        .before(json!({ "enabled": before.enabled }))
        .after(json!({ "enabled": req.enabled }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok(Json(view(&state).await?))
}
