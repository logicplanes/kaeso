use axum::Json;
use axum::extract::State;
use kaeso_store::pg::usage_report as store;
use serde::{Deserialize, Serialize};
use serde_json::json;
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::platform::access::Ctx;
use crate::platform::audit::Action;
use crate::platform::error::ApiResult;
use crate::platform::json::Body;
use crate::services::usage_report::{self as service, UsageReport};
use crate::state::AppState;

#[derive(Debug, Serialize, ToSchema)]
#[schema(
    description = "The anonymous usage report: whether the gateway sends it, and exactly what it sends."
)]
pub struct UsageReportView {
    #[doc = "Whether the gateway sends the report: the switch is on and nothing in its configuration stops it."]
    pub sending: bool,
    #[doc = "The instance admins' switch."]
    pub enabled: bool,
    #[doc = "What stops the report whatever the switch says: `config` (`usage_report = false`), `update_checks` (`updates.check = false`, so there is no release check to send it after) or `release_server` (the release list comes from GitHub, which takes no reports); `null` when nothing does."]
    #[schema(example = json!(null))]
    pub stopped_by: Option<&'static str>,
    #[doc = "Where the report goes: `/v1/reports` on the server the release list comes from; `null` when that server takes no reports."]
    #[schema(example = "https://update.kaeso.app/v1/reports")]
    pub destination: Option<String>,
    #[doc = "The report as the gateway would send it now, field for field."]
    pub next: UsageReport,
    #[doc = "The earliest time the next report goes out; `null` while it is off."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub next_at: Option<OffsetDateTime>,
    #[doc = "When the gateway last sent a report; `null` when it never did."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_sent_at: Option<OffsetDateTime>,
    #[doc = "The last report the gateway sent; `null` when it never did."]
    pub last: Option<UsageReport>,
    #[doc = "Why the last attempt failed; `null` when it went through."]
    pub last_error: Option<String>,
    #[doc = "Whether instance admins are still to be told about the report: it is on and no instance admin chose yet."]
    pub notice: bool,
}

async fn view(state: &AppState) -> ApiResult<UsageReportView> {
    let row = store::get(&state.pg).await?;
    let sending = service::sending(&state.config, &row);
    Ok(UsageReportView {
        sending,
        enabled: row.enabled,
        stopped_by: service::stopped_by(&state.config).map(service::StoppedBy::as_str),
        destination: service::destination(&state.config).map(|u| u.to_string()),
        next: service::report(state, &row).await?,
        next_at: sending.then(|| service::due_at(&row)),
        last_sent_at: row.last_sent_at,
        last: row
            .last_report
            .as_ref()
            .and_then(|r| serde_json::from_value(r.clone()).ok()),
        last_error: row.last_error.clone(),
        notice: service::notice(&state.config, &row),
    })
}

#[utoipa::path(
    get,
    path = "/instance/usage-report",
    summary = "The anonymous usage report: whether it is sent, and exactly what.",
    tag = "instance",
    responses((status = 200, body = UsageReportView))
)]
pub async fn get(State(state): State<AppState>) -> ApiResult<Json<UsageReportView>> {
    Ok(Json(view(&state).await?))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(description = "Whether the gateway sends the anonymous usage report.")]
pub struct UsageReportChange {
    #[doc = "On sends it once a day; off never sends it. Either answers the notice."]
    pub enabled: bool,
}

#[utoipa::path(
    patch,
    path = "/instance/usage-report",
    summary = "Turns the anonymous usage report on or off.",
    description = "Either choice also answers the notice instance admins see, so the console doesn't show it again. While the gateway's configuration turns the report off, the switch is kept but nothing is sent.",
    tag = "instance",
    request_body = UsageReportChange,
    responses((status = 200, body = UsageReportView))
)]
pub async fn set(
    State(state): State<AppState>,
    ctx: Ctx,
    Body(req): Body<UsageReportChange>,
) -> ApiResult<Json<UsageReportView>> {
    let mut tx = state.pg.begin().await?;
    let before = store::get(&mut *tx).await?;
    store::set_enabled(&mut *tx, req.enabled, ctx.now).await?;
    ctx.audit(None, Action::InstanceUsageReport)
        .before(json!({ "enabled": before.enabled }))
        .after(json!({ "enabled": req.enabled }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok(Json(view(&state).await?))
}

#[utoipa::path(
    post,
    path = "/instance/usage-report/install-id",
    summary = "Gives the install a new random id for the anonymous usage report.",
    description = "Reports from now on can't be told to come from the same install as the earlier ones. The audit log records that it changed, never the id.",
    tag = "instance",
    responses((status = 200, body = UsageReportView))
)]
pub async fn new_install_id(
    State(state): State<AppState>,
    ctx: Ctx,
) -> ApiResult<Json<UsageReportView>> {
    let mut tx = state.pg.begin().await?;
    store::replace_install_id(&mut *tx, &service::new_install_id()).await?;
    ctx.audit(None, Action::InstanceUsageReportId)
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok(Json(view(&state).await?))
}
