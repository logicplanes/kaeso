pub mod account;
pub mod agents;
pub mod announcements;
pub mod kaeso_feedback;
pub mod keys;
pub mod mcp_connections;
pub mod notifications;
pub mod profile;
pub mod security;
pub mod sessions;
pub mod sso;
pub mod whats_new;

use kaeso_store::pg::members;
use kaeso_store::pg::sessions::SessionRow;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use kaeso_core::rights::AccountRight::*;

use super::access::{Access, Area, Secure, managed_by, policy_gap};
use super::error::ApiResult;
use crate::state::AppState;

async fn open_orgs(state: &AppState, session: &SessionRow) -> ApiResult<Vec<uuid::Uuid>> {
    let managed = managed_by(state, session).await?.map(|m| m.org_id);
    Ok(members::orgs_of_user(&state.pg, session.user_id)
        .await?
        .into_iter()
        .filter(|m| {
            let area = Area::Org {
                id: m.org_id,
                require_sso: m.require_sso,
                require_2fa: m.require_2fa,
            };
            policy_gap(session, managed, area).is_none()
        })
        .map(|m| m.org_id)
        .collect())
}

#[rustfmt::skip]
pub fn routes(s: &Secure) -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(s.route(Access::Me(AccountView), routes!(profile::get)))
        .routes(s.route(
            Access::Me(AccountView),
            routes!(crate::platform::exchange_rates::get),
        ))
        .routes(s.route(Access::Session, routes!(agents::list)))
        .routes(s.route(Access::Session, routes!(agents::catalogue)))
        .routes(s.route(Access::Session, routes!(agents::grantable)))
        .routes(s.route(Access::Session, routes!(agents::get, agents::update, agents::revoke)))
        .routes(s.route(Access::Session, routes!(agents::set_rights)))
        .routes(s.route(Access::Session, routes!(agents::activity)))
        .routes(s.route(Access::Session, routes!(agents::device_request)))
        .routes(s.route(Access::Session, routes!(agents::request)))
        .routes(s.route(Access::Session, routes!(agents::approve)))
        .routes(s.route(Access::Session, routes!(agents::approve_portal)))
        .routes(s.route(Access::Session, routes!(agents::deny)))
        .routes(s.route(Access::Me(AccountUpdate), routes!(profile::update)))
        .routes(s.route(Access::Me(AccountUpdate), routes!(profile::set_avatar, profile::remove_avatar)))
        .routes(s.route(Access::Me(AccountView), routes!(crate::platform::avatars::get)))
        .routes(s.route(Access::Account, routes!(profile::change_email)))
        .routes(s.route(Access::Public, routes!(profile::confirm_email)))
        .routes(s.route(Access::Public, routes!(profile::cancel_email)))
        .routes(s.route(Access::Account, routes!(security::change_password)))
        .routes(s.route(Access::Account, routes!(security::totp_begin)))
        .routes(s.route(Access::Account, routes!(security::totp_confirm)))
        .routes(s.route(Access::Account, routes!(security::totp_disable)))
        .routes(s.route(Access::Account, routes!(security::recovery_codes)))
        .routes(s.route(Access::Account, routes!(account::create_org)))
        .routes(s.route(Access::Me(AccountView), routes!(account::memberships)))
        .routes(s.route(Access::Me(AccountMembershipsLeave), routes!(account::leave)))
        .routes(s.route(Access::Me(AccountView), routes!(notifications::get)))
        .routes(s.route(Access::Me(AccountNotificationsManage), routes!(notifications::update)))
        .routes(s.route(Access::Me(AccountNotificationsManage), routes!(notifications::mute)))
        .routes(s.route(Access::Public, routes!(notifications::unsubscribe_link, notifications::unsubscribe)))
        .routes(s.route(Access::Account, routes!(account::delete_account)))
        .routes(s.route(Access::Me(AccountKeysView), routes!(keys::list)))
        .routes(s.route(Access::Me(AccountKeysView), routes!(keys::get)))
        .routes(s.route(Access::Me(AccountKeysView), routes!(keys::provisions)))
        .routes(s.route(Access::Session, routes!(mcp_connections::list)))
        .routes(s.route(Access::Session, routes!(kaeso_feedback::get, kaeso_feedback::send)))
        .routes(s.route(Access::Session, routes!(mcp_connections::connect, mcp_connections::disconnect)))
        .routes(s.route(Access::Session, routes!(crate::platform::overview::glance::today)))
        .routes(s.route(Access::Session, routes!(sessions::list)))
        .routes(s.route(Access::Session, routes!(sessions::address)))
        .routes(s.route(Access::Session, routes!(sessions::revoke)))
        .routes(s.route(Access::Session, routes!(sessions::revoke_all)))
        .routes(s.route(Access::Me(AccountKeysManage), routes!(keys::rename)))
        .routes(s.route(Access::Me(AccountKeysManage), routes!(keys::disable)))
        .routes(s.route(Access::Me(AccountKeysManage), routes!(keys::enable)))
        .routes(s.route(Access::Me(AccountKeysManage), routes!(keys::archive)))
        .routes(s.route(Access::Session, routes!(announcements::list)))
        .routes(s.route(Access::Session, routes!(announcements::seen)))
        .routes(s.route(Access::Session, routes!(announcements::picture)))
        .routes(s.route(Access::Me(AccountView), routes!(whats_new::get)))
        .routes(s.route(Access::Session, routes!(whats_new::seen)))
        .routes(s.route(Access::Session, routes!(sso::list)))
        .routes(s.route(Access::Account, routes!(sso::link)))
        .routes(s.route(Access::Account, routes!(sso::unlink)))
        .routes(s.route(Access::Session, routes!(sso::confirm_ways)))
        .routes(s.route(Access::Session, routes!(sso::confirm)))
}
