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
    #[doc = "Whether the gateway sends the report: it has consent, from the configuration or an instance admin, and nothing in its configuration stops it."]
    pub sending: bool,
    #[doc = "Whether an instance admin agreed to send the report, for its current schema; `false` until one does."]
    pub enabled: bool,
    #[doc = "What the gateway's configuration says (`usage_report`): `true` sends it without asking, `false` never sends it, `null` leaves it to instance admins."]
    #[schema(example = json!(null))]
    pub config: Option<bool>,
    #[doc = "What stops the report whatever the switch says: `config` (`usage_report = false`), `update_checks` (`updates.check = false`, so there is no release check to send it after) or `release_server` (the release list comes from GitHub, which takes no reports); `null` when nothing does."]
    #[schema(example = json!(null))]
    pub stopped_by: Option<&'static str>,
    #[doc = "Where the report goes: `/v1/reports` on the server the release list comes from; `null` when that server takes no reports."]
    #[schema(example = "https://update.kaeso.app/v1/reports")]
    pub destination: Option<String>,
    #[doc = "The report as the gateway would send it now, field for field."]
    pub next: UsageReport,
    #[doc = "The earliest time the next report goes out, at a release check from then on; `null` while it is off."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub next_at: Option<OffsetDateTime>,
    #[doc = "When the gateway last sent a report; `null` when it never did."]
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_sent_at: Option<OffsetDateTime>,
    #[doc = "The last report the gateway sent; `null` when it never did."]
    pub last: Option<UsageReport>,
    #[doc = "Why the last attempt failed; `null` when it went through."]
    pub last_error: Option<String>,
    #[doc = "Whether instance admins are still to be asked: the configuration leaves it to them, nothing stops the report and no instance admin answered for its current schema."]
    pub notice: bool,
}

async fn view(state: &AppState) -> ApiResult<UsageReportView> {
    let row = store::get(&state.pg).await?;
    let sending = service::sending(&state.config, &row);
    Ok(UsageReportView {
        sending,
        enabled: service::decided(&row) && row.enabled,
        config: state.config.usage_report,
        stopped_by: service::stopped_by(&state.config).map(service::StoppedBy::as_str),
        destination: service::destination(&state.config).map(|u| crate::telemetry::shown(&u)),
        next: service::report(state).await?,
        next_at: sending.then(|| service::due_at(&row, state.clock.now())),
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
#[schema(
    description = "An instance admin's answer: whether the gateway sends the anonymous usage report."
)]
pub struct UsageReportChange {
    #[doc = "`true` agrees to send it once a day; `false` doesn't. Either answers the question for the report's current schema."]
    pub enabled: bool,
}

#[utoipa::path(
    patch,
    path = "/instance/usage-report",
    summary = "Agrees to the anonymous usage report, or withdraws.",
    description = "Records an instance admin's choice for the report's current schema; a new schema asks again. Either choice answers the question instance admins see. The audit log keeps who chose what, when and for which schema. While the gateway's configuration sets `usage_report`, the configuration decides and the choice waits.",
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
    store::choose(&mut *tx, req.enabled, i16::from(service::SCHEMA)).await?;
    // The consent record: who and when are the audit entry's own.
    ctx.audit(None, Action::InstanceUsageReport)
        .before(json!({ "enabled": before.enabled, "schema": before.consent_schema }))
        .after(json!({ "enabled": req.enabled, "schema": service::SCHEMA }))
        .write(&mut tx)
        .await?;
    tx.commit().await?;
    Ok(Json(view(&state).await?))
}
