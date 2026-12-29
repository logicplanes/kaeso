pub mod access;
pub mod agent_protection;
pub mod aliases;
pub mod audit;
pub mod bounds;
pub mod datasets;
pub mod evals;
pub mod key_provisions;
pub mod keys;
pub mod lifecycle;
pub mod limits;
pub mod lines;
pub mod members;
pub mod model_check;
pub mod model_tokens;
pub mod models;
pub mod playground;
pub mod playground_media;
pub mod prices;
pub mod project;
pub mod prompts;
pub mod service_accounts;
pub mod sessions;
pub mod sources;
pub mod tools;

use kaeso_core::rights::{OrgRight, ProjectRight as R};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;
use uuid::Uuid;

use super::access::{Access, Ctx, Secure};
use super::error::{ApiError, ApiResult};
use crate::state::AppState;

pub(crate) const ARCHIVED: &str = "The project is archived and cannot be changed.";
pub(crate) const MODELS_ARCHIVED: &str = "The project is archived; its models cannot change.";
pub(crate) const KEYS_ARCHIVED: &str = "The project is archived; its keys cannot change.";

pub(crate) fn ensure_active(ctx: &Ctx, archived: &str) -> ApiResult<Uuid> {
    let p = &ctx.project()?.project;
    if p.archived_at.is_some() {
        return Err(ApiError::Conflict(archived.to_owned()));
    }
    Ok(p.id)
}

#[rustfmt::skip]
pub fn routes(s: &Secure) -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(s.route(Access::Org(OrgRight::OrgView), routes!(project::list)))
        .routes(s.route(Access::Org(OrgRight::OrgView), routes!(lifecycle::org_summary)))
        .routes(s.route(Access::Org(OrgRight::ProjectsCreate), routes!(project::create)))
        .routes(s.route(Access::Project(R::ProjectView), routes!(project::get)))
        .routes(s.route(Access::Project(R::ProjectUpdate), routes!(project::update)))
        .routes(s.route(Access::Project(R::SecurityKeyPolicyProjectManage), routes!(project::key_policy)))
        .routes(s.route(Access::ProjectSession(R::SecurityAllowedNetworksProjectManage), routes!(project::allowed_networks)))
        .routes(s.route(Access::Project(R::ProjectUpdate), routes!(project::set_avatar, project::remove_avatar)))
        .routes(s.route(Access::Project(R::ProjectArchive), routes!(project::archive)))
        .routes(s.route(Access::Project(R::ProjectMembersView), routes!(members::list)))
        .routes(s.route(Access::Project(R::ProjectMembersView), routes!(members::get)))
        .routes(s.route(Access::Project(R::ProjectMembersAdd), routes!(members::add)))
        .routes(s.route(Access::Project(R::ProjectMembersRightsUpdate), routes!(members::update)))
        .routes(s.route(Access::Project(R::ProjectMembersRemove), routes!(members::remove)))
        .routes(s.route(Access::Org(OrgRight::OrgView), routes!(service_accounts::list_in_org)))
        .routes(s.route(Access::Project(R::ServiceAccountsView), routes!(service_accounts::list)))
        .routes(s.route(Access::Project(R::ServiceAccountsCreate), routes!(service_accounts::create)))
        .routes(s.route(Access::Project(R::ServiceAccountsView), routes!(service_accounts::get)))
        .routes(s.route(Access::Project(R::ServiceAccountsRightsUpdate), routes!(service_accounts::update)))
        .routes(s.route(Access::Project(R::ServiceAccountsArchive), routes!(service_accounts::archive)))
        .routes(s.route(Access::Project(R::SourcesView), routes!(sources::list)))
        .routes(s.route(Access::Project(R::SourcesManage), routes!(sources::create)))
        .routes(s.route(Access::Project(R::SourcesView), routes!(sources::get)))
        .routes(s.route(Access::Project(R::SourcesManage), routes!(sources::update)))
        .routes(s.route(Access::Project(R::SourcesManage), routes!(sources::rotate)))
        .routes(s.route(Access::Project(R::SourcesManage), routes!(sources::archive)))
        .routes(s.route(Access::Project(R::PromptsView), routes!(prompts::list)))
        .routes(s.route(Access::Project(R::PromptsManage), routes!(prompts::create)))
        .routes(s.route(Access::Project(R::PromptsView), routes!(prompts::get)))
        .routes(s.route(Access::Project(R::PromptsManage), routes!(prompts::update)))
        .routes(s.route(Access::Project(R::PromptsManage), routes!(prompts::archive)))
        .routes(s.route(Access::Project(R::PromptsView), routes!(prompts::versions)))
        .routes(s.route(Access::Project(R::PromptsManage), routes!(prompts::create_version)))
        .routes(s.route(Access::Project(R::PromptsView), routes!(prompts::version)))
        .routes(s.route(Access::Project(R::PromptsManage), routes!(prompts::set_label)))
        .routes(s.route(Access::Project(R::PromptsManage), routes!(prompts::remove_label)))
        .routes(s.route(Access::Project(R::PromptsView), routes!(prompts::usage)))
        .routes(s.route(Access::Project(R::DatasetsView), routes!(datasets::list)))
        .routes(s.route(Access::Project(R::DatasetsManage), routes!(datasets::create)))
        .routes(s.route(Access::Project(R::DatasetsView), routes!(datasets::get)))
        .routes(s.route(Access::Project(R::DatasetsManage), routes!(datasets::update)))
        .routes(s.route(Access::Project(R::DatasetsManage), routes!(datasets::archive)))
        .routes(s.route(Access::Project(R::DatasetsView), routes!(datasets::list_items)))
        .routes(s.route(Access::Project(R::DatasetsManage), routes!(datasets::create_item)))
        .routes(s.route(Access::Project(R::DatasetsManage), routes!(datasets::upload)))
        .routes(s.route(Access::Project(R::DatasetsManage), routes!(datasets::update_item)))
        .routes(s.route(Access::Project(R::DatasetsManage), routes!(datasets::delete_item)))
        .routes(s.route(Access::Project(R::DatasetsLogsAdd), routes!(datasets::from_logs)))
        .routes(s.route(Access::Project(R::DatasetsView), routes!(datasets::export)))
        .routes(s.route(Access::Project(R::EvalsView), routes!(evals::list)))
        .routes(s.route(Access::Project(R::EvalsRun), routes!(evals::create)))
        .routes(s.route(Access::Project(R::EvalsRun), routes!(evals::estimate)))
        .routes(s.route(Access::Project(R::EvalsView), routes!(evals::get)))
        .routes(s.route(Access::Project(R::EvalsRun), routes!(evals::cancel)))
        .routes(s.route(Access::Project(R::EvalsView), routes!(evals::results)))
        .routes(s.route(Access::Project(R::EvalsView), routes!(evals::export)))
        .routes(s.route(Access::Project(R::KeysOwnCreate), routes!(keys::create)))
        .routes(s.route(Access::Project(R::ServiceAccountsKeysCreate), routes!(keys::create_for_service_account)))
        .routes(s.route(Access::ProjectSession(R::KeysAllCreate), routes!(key_provisions::create_for_member)))
        .routes(s.route(Access::Project(R::KeysAllCreate), routes!(key_provisions::provision)))
        .routes(s.route(Access::Project(R::KeysAllView), routes!(key_provisions::list)))
        .routes(s.route(Access::Project(R::KeysAllCreate), routes!(key_provisions::revoke)))
        .routes(s.route(Access::ProjectSession(R::ApiRequest), routes!(key_provisions::claim)))
        .routes(s.route(Access::Project(R::KeysAllView), routes!(keys::list)))
        .routes(s.route(Access::Project(R::KeysAllView), routes!(keys::get)))
        .routes(s.route(Access::Project(R::KeysAllManage), routes!(keys::rename)))
        .routes(s.route(Access::Project(R::KeysAllManage), routes!(keys::allowed_networks)))
        .routes(s.route(Access::Project(R::KeysAllManage), routes!(keys::disable)))
        .routes(s.route(Access::Project(R::KeysAllManage), routes!(keys::enable)))
        .routes(s.route(Access::Project(R::KeysAllManage), routes!(keys::archive)))
        .routes(s.route(Access::Project(R::KeysAllView), routes!(model_tokens::list)))
        .routes(s.route(Access::ProjectSession(R::KeysAllManage), routes!(model_tokens::create)))
        .routes(s.route(Access::ProjectSession(R::KeysAllManage), routes!(model_tokens::update, model_tokens::archive)))
        .routes(s.route(Access::Project(R::KeysOwnCreate), routes!(keys::rotate)))
        .routes(s.route(Access::Project(R::ServiceAccountsKeysCreate), routes!(keys::rotate_for_service_account)))
        .routes(s.route(Access::Project(R::ModelsView), routes!(models::search)))
        .routes(s.route(Access::Project(R::ModelsView), routes!(models::preview)))
        .routes(s.route(Access::Project(R::ModelsManage), routes!(models::offered)))
        .routes(s.route(Access::Project(R::ModelsView), routes!(models::list)))
        .routes(s.route(Access::Project(R::ModelsView), routes!(prices::list)))
        .routes(s.route(Access::Project(R::ModelsView), routes!(prices::history)))
        .routes(s.route(Access::Project(R::PricesManage), routes!(prices::set)))
        .routes(s.route(Access::Project(R::PricesManage), routes!(prices::batch)))
        .routes(s.route(Access::Project(R::ModelsView), routes!(prices::get)))
        .routes(s.route(Access::Project(R::PricesManage), routes!(prices::cancel)))
        .routes(s.route(Access::Project(R::ModelsManage), routes!(models::create)))
        .routes(s.route(Access::Project(R::ModelsManage), routes!(models::batch)))
        .routes(s.route(Access::Project(R::ModelsManage), routes!(model_check::check)))
        .routes(s.route(Access::Project(R::ModelsView), routes!(models::get)))
        .routes(s.route(Access::Project(R::ModelsManage), routes!(models::update)))
        .routes(s.route(Access::Project(R::ModelsManage), routes!(models::delete)))
        .routes(s.route(Access::ProjectSession(R::PlaygroundUse), routes!(playground::responses)))
        .routes(s.route(Access::ProjectSession(R::PlaygroundUse), routes!(playground::models)))
        .routes(s.route(Access::ProjectSession(R::PlaygroundUse), routes!(playground_media::image_generations)))
        .routes(s.route(Access::ProjectSession(R::PlaygroundUse), routes!(playground_media::image_edits)))
        .routes(s.route(Access::ProjectSession(R::PlaygroundUse), routes!(playground_media::speech)))
        .routes(s.route(Access::ProjectSession(R::PlaygroundUse), routes!(playground_media::transcriptions)))
        .routes(s.route(Access::ProjectSession(R::PlaygroundUse), routes!(playground_media::translations)))
        .routes(s.route(Access::ProjectSession(R::PlaygroundUse), routes!(playground_media::sound_effects)))
        .routes(s.route(Access::ProjectSession(R::PlaygroundUse), routes!(playground_media::music)))
        .routes(s.route(Access::ProjectSession(R::PlaygroundUse), routes!(playground_media::video_create)))
        .routes(s.route(Access::ProjectSession(R::PlaygroundUse), routes!(playground_media::video_get, playground_media::video_delete)))
        .routes(s.route(Access::ProjectSession(R::PlaygroundUse), routes!(playground_media::video_content)))
        .routes(s.route(Access::ProjectSession(R::PlaygroundUse), routes!(playground_media::decisions)))
        .routes(s.route(Access::Project(R::ModelsView), routes!(lifecycle::list)))
        .routes(s.route(Access::Project(R::ModelsView), routes!(lifecycle::preview)))
        .routes(s.route(Access::Project(R::ModelsManage), routes!(lifecycle::apply)))
        .routes(s.route(Access::Project(R::ModelsView), routes!(lifecycle::get_settings)))
        .routes(s.route(Access::Project(R::ModelsManage), routes!(lifecycle::set_settings)))
        .routes(s.route(Access::Project(R::ModelsView), routes!(lines::list)))
        .routes(s.route(Access::Project(R::ModelsView), routes!(lines::offered)))
        .routes(s.route(Access::Project(R::ModelsManage), routes!(lines::create)))
        .routes(s.route(Access::Project(R::ModelsManage), routes!(lines::update)))
        .routes(s.route(Access::Project(R::ModelsManage), routes!(lines::move_now)))
        .routes(s.route(Access::Project(R::ModelsManage), routes!(lines::keep)))
        .routes(s.route(Access::Project(R::ModelsManage), routes!(lines::back)))
        .routes(s.route(Access::Project(R::ModelsView), routes!(aliases::list)))
        .routes(s.route(Access::Project(R::ModelsManage), routes!(aliases::create)))
        .routes(s.route(Access::Project(R::ModelsView), routes!(aliases::trace)))
        .routes(s.route(Access::Project(R::ModelsView), routes!(aliases::get)))
        .routes(s.route(Access::Project(R::ModelsManage), routes!(aliases::update)))
        .routes(s.route(Access::Project(R::ModelsManage), routes!(aliases::delete)))
        .routes(s.route(Access::Project(R::LimitsView), routes!(access::member_get)))
        .routes(s.route(Access::Project(R::LimitsManage), routes!(access::member_set)))
        .routes(s.route(Access::Project(R::LimitsView), routes!(access::account_get)))
        .routes(s.route(Access::Project(R::LimitsManage), routes!(access::account_set)))
        .routes(s.route(Access::Project(R::LimitsView), routes!(access::key_get)))
        .routes(s.route(Access::Project(R::LimitsManage), routes!(access::key_set)))
        .routes(s.route(Access::Project(R::ProjectView), routes!(crate::platform::logs::get_project_settings)))
        .routes(s.route(Access::Project(R::LogsContentManage), routes!(crate::platform::logs::update_project_settings)))
        .routes(s.route(Access::Project(R::ProjectView), routes!(crate::platform::response_cache::get_project)))
        .routes(s.route(Access::Project(R::ProjectUpdate), routes!(crate::platform::response_cache::update_project)))
        .routes(s.route(Access::Project(R::ProjectUpdate), routes!(crate::platform::response_cache::clear)))
        .routes(s.route(Access::Project(R::ProjectView), routes!(crate::platform::stored_responses::get_project)))
        .routes(s.route(Access::Project(R::ProjectUpdate), routes!(crate::platform::stored_responses::update_project)))
        .routes(s.route(Access::Project(R::ProjectView), routes!(crate::platform::usage_cost::get_project)))
        .routes(s.route(Access::Project(R::ProjectUpdate), routes!(crate::platform::usage_cost::update_project)))
        .routes(s.route(Access::Project(R::LimitsView), routes!(crate::platform::search_cap::get_project)))
        .routes(s.route(Access::Project(R::LimitsManage), routes!(crate::platform::search_cap::update_project)))
        .routes(s.route(Access::Project(R::LogsMetadataView), routes!(crate::platform::logs::list)))
        .routes(s.route(Access::Project(R::LogsMetadataView), routes!(crate::platform::logs::errors)))
        .routes(s.route(Access::Project(R::LogsMetadataView), routes!(crate::platform::logs::sessions)))
        .routes(s.route(Access::Project(R::LogsMetadataView), routes!(crate::platform::running::running)))
        .routes(s.route(Access::Project(R::LogsExport), routes!(crate::platform::logs::export)))
        .routes(s.route(Access::Project(R::LogsMetadataView), routes!(crate::platform::logs::get)))
        .routes(s.route(Access::Project(R::LogsMetadataView), routes!(crate::platform::logs::list_feedback)))
        .routes(s.route(Access::Project(R::LogsFeedbackManage), routes!(crate::platform::logs::set_feedback)))
        .routes(s.route(Access::Project(R::LogsFeedbackManage), routes!(crate::platform::logs::delete_feedback)))
        .routes(s.route(Access::Project(R::LogsExport), routes!(crate::platform::tool_logs::export)))
        .routes(s.route(Access::Project(R::LogsMetadataView), routes!(crate::platform::tool_logs::list)))
        .routes(s.route(Access::Project(R::LogsMetadataView), routes!(crate::platform::tool_logs::get)))
        .routes(s.route(Access::Project(R::ProjectView), routes!(crate::platform::overview::project)))
        .routes(s.route(Access::Project(R::UsageView), routes!(crate::platform::usage::project)))
        .routes(s.route(Access::Project(R::UsageView), routes!(crate::platform::usage::project_span)))
        .routes(s.route(Access::Project(R::UsageView), routes!(crate::platform::usage_split::project)))
        .routes(s.route(Access::Project(R::UsageView), routes!(crate::platform::usage::project_timeline)))
        .routes(s.route(Access::Project(R::LimitsView), routes!(agent_protection::get)))
        .routes(s.route(Access::Project(R::LimitsManage), routes!(agent_protection::patch)))
        .routes(s.route(Access::Project(R::LogsMetadataView), routes!(sessions::held)))
        .routes(s.route(Access::Project(R::SessionsStop), routes!(sessions::stop)))
        .routes(s.route(Access::Project(R::SessionsStop), routes!(sessions::resume)))
        .routes(s.route(Access::Project(R::LimitsView), routes!(limits::list)))
        .routes(s.route(Access::Project(R::LimitsManage), routes!(limits::create)))
        .routes(s.route(Access::Project(R::LimitsManage), routes!(limits::preview)))
        .routes(s.route(Access::Project(R::LimitsView), routes!(limits::get)))
        .routes(s.route(Access::Project(R::LimitsManage), routes!(limits::update)))
        .routes(s.route(Access::Project(R::LimitsManage), routes!(limits::delete)))
        .routes(s.route(Access::Project(R::ProjectMembersView), routes!(crate::platform::rights::project_member)))
        .routes(s.route(Access::Project(R::ProjectView), routes!(crate::platform::rights::mine)))
        .routes(s.route(Access::Project(R::ProjectMembersView), routes!(crate::platform::rights::project_grantors)))
        .routes(s.route(Access::Project(R::ProjectAuditLogView), routes!(audit::list)))
        .routes(s.route(Access::Project(R::ToolsView), routes!(tools::list_servers)))
        .routes(s.route(Access::Project(R::ToolsManage), routes!(tools::set_servers)))
        .routes(s.route(Access::Project(R::ToolsView), routes!(tools::list_tools)))
        .routes(s.route(Access::Project(R::ToolsManage), routes!(tools::update_tools)))
        .routes(s.route(Access::Project(R::ToolsUse), routes!(tools::call_tool)))
        .routes(s.route(Access::Project(R::ToolsManage), routes!(tools::get_access)))
        .routes(s.route(Access::Project(R::ToolsManage), routes!(tools::set_access)))
        .routes(s.route(Access::Project(R::ToolsView), routes!(tools::list_grants)))
        .routes(s.route(Access::Project(R::ToolsManage), routes!(tools::revoke_grant)))
}
